//! API key material: generation, format validation, hashing and constant-time comparison.
//!
//! An API key is 83 ASCII bytes: `ie_`, the key's public ID as a lowercase hyphenated UUID
//! v7 (36 bytes), `_`, and 32 random bytes from the operating system's CSPRNG as unpadded
//! Base64URL (43 bytes). The secret part may itself contain `_`, so the key is split at fixed
//! offsets, never at separators. IE stores only the SHA-256 of the whole key.
//!
//! Types that hold key material or its hash have a fixed `Debug`, no `Display`, `Serialize`
//! or `Clone`, and erase the buffers they own when dropped. Copies made by the HTTP stack, the
//! SQL driver, standard output or the operating system are outside their reach.

use std::{
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{
    Engine as _,
    engine::general_purpose::{
        GeneralPurpose, STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD,
    },
};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;
use thiserror::Error;
use zeroize::{Zeroize as _, Zeroizing};

use crate::domain::ApiKeyId;

mod external_token;

pub(crate) use external_token::erase;
pub use external_token::{ExternalAccessToken, InvalidExternalToken, MAX_EXTERNAL_TOKEN_LEN};

/// The length of an API key in bytes.
pub const API_KEY_LEN: usize = 83;
const PREFIX: &[u8] = b"ie_";
const ID_START: usize = PREFIX.len();
const ID_END: usize = ID_START + uuid::fmt::Hyphenated::LENGTH;
const SEPARATOR: u8 = b'_';
const SECRET_START: usize = ID_END + 1;
const SECRET_BYTES: usize = 32;
/// Random bytes for an ID: 74 of their 80 bits remain in the UUID.
const ID_RANDOM_BYTES: usize = 10;
/// UUID version 7 holds the Unix time in milliseconds in 48 bits.
const MAX_ID_MILLIS: u64 = 1 << 48;
const SECRET_LEN: usize = 43;
const HASH_LEN: usize = 32;

const _: () = assert!(SECRET_START + SECRET_LEN == API_KEY_LEN);

/// A new API key could not be generated. IE never falls back to another random source.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum GenerateError {
    #[error("the operating system could not provide random bytes for an API key")]
    Random,
    #[error("the system clock is outside the range of an API key ID")]
    Clock,
    #[error("the random part of an API key could not be encoded")]
    Encode,
}

/// A presented value is not an API key of the approved format. Says nothing about where.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("not an API key of the approved format")]
pub struct InvalidApiKey;

/// A stored hash does not have 32 bytes.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("a stored API key hash must have 32 bytes")]
pub struct InvalidHash;

/// A newly generated API key. It is shown once, when its creation is confirmed, and never
/// stored. The bytes live in one heap buffer that is not moved and is erased on drop.
pub struct ApiKeySecret {
    key: Box<[u8; API_KEY_LEN]>,
    id: ApiKeyId,
}

impl ApiKeySecret {
    /// Generates a key with a new ID and 256 bits from the operating system's CSPRNG. The ID
    /// is a UUID version 7 of the current time and 74 bits from the same source.
    pub fn generate() -> Result<Self, GenerateError> {
        Self::generate_with(SystemTime::now(), getrandom::fill)
    }

    /// `now` is the time of the ID and `fill` provides every random byte, first the ID's,
    /// then the secret's. Tests pass a fixed time or a failing source; production passes
    /// the system clock and `getrandom::fill`. Any failure is an error: no key is made.
    pub(crate) fn generate_with(
        now: SystemTime,
        mut fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<Self, GenerateError> {
        let id = new_id(now, &mut fill)?;
        let mut random = [0; SECRET_BYTES];
        if fill(&mut random).is_err() {
            random.zeroize();
            return Err(GenerateError::Random);
        }
        let mut key = Box::new([0; API_KEY_LEN]);
        key[..ID_START].copy_from_slice(PREFIX);
        id.as_uuid()
            .hyphenated()
            .encode_lower(&mut key[ID_START..ID_END]);
        key[ID_END] = SEPARATOR;
        // A slice, not the array by value, so that no unerased copy of the bytes is made.
        let written = URL_SAFE_NO_PAD.encode_slice(random.as_slice(), &mut key[SECRET_START..]);
        random.zeroize();
        // 32 bytes always encode to 43 characters, which is exactly the space left.
        if written != Ok(SECRET_LEN) {
            key.zeroize();
            return Err(GenerateError::Encode);
        }
        Ok(Self { key, id })
    }

    pub fn id(&self) -> ApiKeyId {
        self.id
    }

    pub fn hash(&self) -> ApiKeyHash {
        ApiKeyHash::of(&self.key[..])
    }

    /// The key text, for the one output after its creation is confirmed. Callers must not
    /// copy it into buffers they cannot erase.
    pub fn expose(&self) -> &[u8; API_KEY_LEN] {
        &self.key
    }
}

/// A new key ID. The ID is public, so its random bytes need no erasing.
fn new_id(
    now: SystemTime,
    fill: &mut impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
) -> Result<ApiKeyId, GenerateError> {
    let millis = now
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .filter(|millis| *millis < MAX_ID_MILLIS)
        .ok_or(GenerateError::Clock)?;
    let mut random = [0; ID_RANDOM_BYTES];
    fill(&mut random).map_err(|_| GenerateError::Random)?;
    Ok(ApiKeyId::from_parts(millis, &random))
}

impl Drop for ApiKeySecret {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

impl fmt::Debug for ApiKeySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKeySecret([redacted])")
    }
}

/// A presented API key whose format was checked. It borrows the caller's bytes, such as an
/// HTTP header value, instead of copying them.
pub struct PresentedApiKey<'a> {
    key: &'a [u8],
    id: ApiKeyId,
}

impl<'a> PresentedApiKey<'a> {
    /// Accepts exactly the approved format: the `ie_` prefix, the canonical lowercase hyphenated
    /// UUID v7, `_`, and 43 bytes of canonical unpadded Base64URL that decode to 32 bytes and
    /// encode back to the same text. Anything else, including the earlier 46-byte format and
    /// a hash sent in place of the key, is rejected.
    pub fn parse(key: &'a [u8]) -> Result<Self, InvalidApiKey> {
        if key.len() != API_KEY_LEN || !key.starts_with(PREFIX) || key[ID_END] != SEPARATOR {
            return Err(InvalidApiKey);
        }
        let id = std::str::from_utf8(&key[ID_START..ID_END])
            .ok()
            .and_then(|id| id.parse::<ApiKeyId>().ok())
            .ok_or(InvalidApiKey)?;
        if !is_canonical_secret(&key[SECRET_START..]) {
            return Err(InvalidApiKey);
        }
        Ok(Self { key, id })
    }

    pub fn id(&self) -> ApiKeyId {
        self.id
    }

    pub fn hash(&self) -> ApiKeyHash {
        ApiKeyHash::of(self.key)
    }
}

impl fmt::Debug for PresentedApiKey<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PresentedApiKey")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Whether `text` is the canonical unpadded Base64URL of exactly 32 bytes. base64 0.22 already
/// rejects padding, other alphabets and non-zero trailing bits; encoding back and comparing
/// states the requirement directly. Both buffers hold secret bytes: they are erased on drop
/// from the moment they exist, so on every way out of the function (R2-N03).
fn is_canonical_secret(text: &[u8]) -> bool {
    let mut decoded = Zeroizing::new([0; SECRET_BYTES]);
    let mut encoded = Zeroizing::new([0; SECRET_LEN]);
    text.len() == SECRET_LEN
        && URL_SAFE_NO_PAD.decode_slice(text, &mut *decoded) == Ok(SECRET_BYTES)
        && URL_SAFE_NO_PAD.encode_slice(decoded.as_slice(), &mut *encoded) == Ok(SECRET_LEN)
        && encoded[..] == *text
}

/// Whether `text` as a whole is a secret in a shape IE knows (R1-N04): an API key in the
/// approved format, a SHA-256 hash as 64 hexadecimal digits in either case, or 32 bytes in
/// canonical Base64, standard or URL-safe, padded (44 characters) or not (43). API key names in
/// these shapes are refused, so that a key or a hash pasted into a name is not stored. A name
/// that only contains such a text is not found: this catches plain mistakes, not every secret.
/// `text` is only borrowed, and bytes decoded from it are erased.
pub(crate) fn is_secret_shaped(text: &str) -> bool {
    let text = text.as_bytes();
    PresentedApiKey::parse(text).is_ok()
        || (text.len() == 2 * HASH_LEN && text.iter().all(u8::is_ascii_hexdigit))
        || [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD]
            .into_iter()
            .any(|engine| is_canonical_base64_of_32_bytes(engine, text))
}

/// Whether `text` decodes to exactly 32 bytes with `engine`, whose padding rule it follows, and
/// encodes back to the same text. base64 0.22 rejects non-zero trailing bits and wrong padding.
/// Like those of [`is_canonical_secret`], the buffers are erased on drop from their creation.
fn is_canonical_base64_of_32_bytes(engine: &GeneralPurpose, text: &[u8]) -> bool {
    const PADDED_LEN: usize = 44;
    let mut decoded = Zeroizing::new([0; HASH_LEN]);
    let mut encoded = Zeroizing::new([0; PADDED_LEN]);
    text.len() <= PADDED_LEN
        && engine.decode_slice(text, &mut *decoded) == Ok(HASH_LEN)
        && engine
            .encode_slice(decoded.as_slice(), &mut *encoded)
            .is_ok_and(|len| encoded[..len] == *text)
}

/// The SHA-256 of a whole API key, as stored in `api_keys.key_hash`. Compared only in constant
/// time and erased on drop. Like the key, the bytes live in one heap buffer that moves of the
/// value do not copy, and they are written there directly, never into a local array first.
pub struct ApiKeyHash(Box<[u8; HASH_LEN]>);

impl ApiKeyHash {
    fn of(key: &[u8]) -> Self {
        // With sha2's `zeroize` feature the hasher erases its state and buffered input on drop.
        let mut digest = Sha256::digest(key);
        let mut hash = Self(Box::new([0; HASH_LEN]));
        hash.0.copy_from_slice(&digest);
        digest.zeroize();
        hash
    }

    /// A hash read from PostgreSQL, copied from the driver's row into the erased buffer.
    pub fn from_stored(bytes: &[u8]) -> Result<Self, InvalidHash> {
        if bytes.len() != HASH_LEN {
            return Err(InvalidHash);
        }
        let mut hash = Self(Box::new([0; HASH_LEN]));
        hash.0.copy_from_slice(bytes);
        Ok(hash)
    }

    /// The bytes to bind as `key_hash` when storing a new key.
    pub fn as_bytes(&self) -> &[u8; HASH_LEN] {
        &self.0
    }

    /// Compares two hashes in constant time. This protects the comparison only; it does not
    /// make a whole request take constant time or hide whether a key ID exists.
    pub fn matches(&self, other: &Self) -> bool {
        self.0[..].ct_eq(&other.0[..]).into()
    }
}

impl Drop for ApiKeyHash {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for ApiKeyHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKeyHash([redacted])")
    }
}

/// The subject of a request whose API key was authenticated. Only authentication creates it,
/// and it carries only the key's ID: the key is checked again when access is authorized, so
/// this value grants nothing by itself and is never kept beyond one request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthenticatedKey(ApiKeyId);

impl AuthenticatedKey {
    pub(crate) fn new(id: ApiKeyId) -> Self {
        Self(id)
    }

    pub fn id(&self) -> ApiKeyId {
        self.0
    }
}

#[cfg(test)]
mod tests;

//! The access token of an external service account, such as a Todoist OAuth token.
//!
//! The token is passed by reference into each request and never kept by the HTTP client or
//! a provider. It owns one heap buffer, taken over from the `String` it is made from without
//! a copy, never grown, shrunk or copied, and erased over its whole capacity when dropped.
//! Copies made before it was created (while the caller built the `String`) and copies made by
//! the HTTP stack or the operating system are outside its reach.

use std::fmt;

use thiserror::Error;
use zeroize::Zeroize as _;

/// The longest accepted token in bytes. IE's defensive limit; Todoist documents none.
pub const MAX_EXTERNAL_TOKEN_LEN: usize = 4096;

/// A value is not an acceptable external access token. Says which rule failed, never where
/// or what the value was.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum InvalidExternalToken {
    #[error("an external access token must be 1 to 4096 bytes")]
    Length,
    #[error("an external access token must be an RFC 6750 b64token")]
    Format,
}

/// No `Display`, `Clone` or `Serialize`; `Debug` prints a fixed text.
pub struct ExternalAccessToken {
    bytes: Vec<u8>,
}

impl ExternalAccessToken {
    /// Takes over `value`'s buffer and checks it in place. On failure the buffer is erased
    /// before the error is returned.
    pub fn new(value: String) -> Result<Self, InvalidExternalToken> {
        let mut bytes = value.into_bytes();
        match check(&bytes) {
            Ok(()) => Ok(Self { bytes }),
            Err(error) => {
                erase(&mut bytes);
                Err(error)
            }
        }
    }

    /// The token bytes, for building the `Authorization` header. Only the transport reads
    /// them.
    pub(crate) fn expose(&self) -> &[u8] {
        &self.bytes
    }
}

impl Drop for ExternalAccessToken {
    fn drop(&mut self) {
        erase(&mut self.bytes);
    }
}

impl fmt::Debug for ExternalAccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExternalAccessToken(<redacted>)")
    }
}

/// RFC 6750 `b64token = 1*( ALPHA / DIGIT / "-" / "." / "_" / "~" / "+" / "/" ) *"="`.
fn check(bytes: &[u8]) -> Result<(), InvalidExternalToken> {
    if bytes.is_empty() || bytes.len() > MAX_EXTERNAL_TOKEN_LEN {
        return Err(InvalidExternalToken::Length);
    }
    let body_len = bytes
        .iter()
        .position(|&b| !is_token_char(b))
        .unwrap_or(bytes.len());
    let (body, padding) = bytes.split_at(body_len);
    if body.is_empty() || padding.iter().any(|&b| b != b'=') {
        return Err(InvalidExternalToken::Format);
    }
    Ok(())
}

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'+' | b'/')
}

/// Erases the initialized bytes and the spare capacity of `bytes`, without reallocating.
/// Needs no `alloc` feature of `zeroize`: both are slices.
pub(crate) fn erase(bytes: &mut Vec<u8>) {
    bytes.as_mut_slice().zeroize();
    bytes.spare_capacity_mut().zeroize();
}

#[cfg(test)]
mod tests;

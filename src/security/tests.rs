use std::time::Duration;

use super::*;

/// A key of the approved format: a fixed UUID v7 and 32 zero bytes.
const KNOWN_KEY: &[u8] =
    b"ie_0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
/// `sha256(KNOWN_KEY)`, computed independently.
const KNOWN_KEY_SHA256: &str = "48d8a94f86a088a3fb7f5bba5ec8a7d824250516843e442339c54f8aa0bcb8f9";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn with(key: &[u8], at: usize, byte: u8) -> Vec<u8> {
    let mut changed = key.to_vec();
    changed[at] = byte;
    changed
}

#[test]
fn generated_keys_have_the_approved_format() {
    let secret = ApiKeySecret::generate().unwrap();
    let key = secret.expose();
    assert_eq!(key.len(), 83);
    assert!(key.starts_with(b"ie_"));
    assert_eq!(key[39], b'_');
    assert_eq!(
        std::str::from_utf8(&key[3..39]).unwrap(),
        secret.id().to_string()
    );
    assert_eq!(secret.id().as_uuid().get_version_num(), 7);
    assert!(
        key[40..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
    );
    let presented = PresentedApiKey::parse(key).unwrap();
    assert_eq!(presented.id(), secret.id());
    assert!(presented.hash().matches(&secret.hash()));
}

/// Distinct samples only show that the bytes are not constant; the CSPRNG's quality rests on
/// the operating system source that `getrandom` documents.
#[test]
fn generated_keys_differ() {
    let first = ApiKeySecret::generate().unwrap();
    let second = ApiKeySecret::generate().unwrap();
    assert_ne!(first.id(), second.id());
    assert_ne!(first.expose()[40..], second.expose()[40..]);
}

/// A source that fails on its first draw (the ID's) or its second (the secret's), even after
/// writing some bytes, is an error: no panic, no other source, and no key.
#[test]
fn a_failing_random_source_is_an_error_without_fallback() {
    let now = SystemTime::now();
    for failing in [1, 2] {
        let mut draws = 0;
        let result = ApiKeySecret::generate_with(now, |bytes| {
            draws += 1;
            bytes.fill(7);
            if draws == failing {
                return Err(getrandom::Error::UNEXPECTED);
            }
            Ok(())
        });
        assert_eq!(result.unwrap_err(), GenerateError::Random, "draw {failing}");
        assert_eq!(draws, failing);
    }
    assert_eq!(
        ApiKeySecret::generate_with(now, |_| Err(getrandom::Error::UNSUPPORTED)).unwrap_err(),
        GenerateError::Random
    );
}

/// The ID is an RFC 9562 version 7 UUID of the time in milliseconds and of 74 bits of the first
/// draw; the secret comes from the second. A clock outside the 48-bit millisecond range is an
/// error before anything is drawn.
#[test]
fn generated_ids_are_uuid_v7_of_the_time_and_the_random_source() {
    let now = UNIX_EPOCH + Duration::from_millis(0x0190_f6a8_4b6e);
    let mut draws = Vec::new();
    let key = ApiKeySecret::generate_with(now, |bytes| {
        draws.push(bytes.len());
        bytes.fill(0xff);
        Ok(())
    })
    .unwrap();
    assert_eq!(draws, [10, 32]);
    let uuid = key.id().as_uuid();
    assert_eq!(uuid.get_version_num(), 7);
    assert_eq!(uuid.get_variant(), uuid::Variant::RFC4122);
    // Time, version 7, 12 random bits, the variant, 62 random bits.
    assert_eq!(key.id().to_string(), "0190f6a8-4b6e-7fff-bfff-ffffffffffff");
    // 32 bytes of 0xff in unpadded Base64URL.
    assert_eq!(
        &key.expose()[40..],
        format!("{}8", "_".repeat(42)).as_bytes()
    );

    for now in [
        UNIX_EPOCH - Duration::from_millis(1),
        UNIX_EPOCH + Duration::from_millis(1 << 48),
    ] {
        let mut drawn = false;
        let result = ApiKeySecret::generate_with(now, |_| {
            drawn = true;
            Ok(())
        });
        assert_eq!(result.unwrap_err(), GenerateError::Clock);
        assert!(!drawn);
    }
}

#[test]
fn sha256_matches_known_vectors() {
    // FIPS 180-2, appendix B.1.
    assert_eq!(
        hex(ApiKeyHash::of(b"abc").as_bytes()),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let presented = PresentedApiKey::parse(KNOWN_KEY).unwrap();
    assert_eq!(hex(presented.hash().as_bytes()), KNOWN_KEY_SHA256);
    assert_eq!(
        presented.id().to_string(),
        "0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a"
    );
}

#[test]
fn the_hash_covers_the_whole_key() {
    let original = PresentedApiKey::parse(KNOWN_KEY).unwrap().hash();
    // Another ID with the same secret part, and the same ID with another secret part.
    let other_id = with(KNOWN_KEY, 38, b'b');
    let other_secret = with(KNOWN_KEY, 40, b'B');
    for changed in [other_id, other_secret] {
        let hash = PresentedApiKey::parse(&changed).unwrap().hash();
        assert!(!hash.matches(&original));
    }
}

#[test]
fn only_the_approved_format_is_accepted() {
    let secret = &KNOWN_KEY[40..];
    let mut rejected: Vec<Vec<u8>> = vec![
        Vec::new(),
        KNOWN_KEY[..82].to_vec(),
        [KNOWN_KEY, b"A"].concat(),
        // The earlier 46-byte format: prefix and 43 bytes of secret, no ID.
        [b"ie_".as_slice(), secret].concat(),
        // Wrong prefix and separators.
        with(KNOWN_KEY, 0, b'I'),
        with(KNOWN_KEY, 2, b'-'),
        with(KNOWN_KEY, 39, b'-'),
        // The ID: uppercase, not version 7, wrong variant, not hexadecimal.
        with(KNOWN_KEY, 3, b'A'),
        with(KNOWN_KEY, 17, b'4'),
        with(KNOWN_KEY, 22, b'c'),
        with(KNOWN_KEY, 3, b'g'),
        // The secret: the standard alphabet, padding, a byte outside Base64, and a last
        // character whose trailing bits are not zero (does not encode back to the same text).
        with(KNOWN_KEY, 50, b'+'),
        with(KNOWN_KEY, 50, b'/'),
        with(KNOWN_KEY, 82, b'='),
        with(KNOWN_KEY, 50, b' '),
        with(KNOWN_KEY, 82, b'B'),
        // The hash in place of the key, as hex and as Base64URL.
        KNOWN_KEY_SHA256.as_bytes().to_vec(),
    ];
    let mut b64_hash = [0; 43];
    URL_SAFE_NO_PAD
        .encode_slice(
            PresentedApiKey::parse(KNOWN_KEY).unwrap().hash().as_bytes(),
            &mut b64_hash,
        )
        .unwrap();
    rejected.push(b64_hash.to_vec());
    // The ID in another accepted UUID spelling, keeping the length: braces need 38 bytes, so
    // use the uppercase form of every hexadecimal letter.
    let mut upper = KNOWN_KEY.to_vec();
    upper[3..39].make_ascii_uppercase();
    rejected.push(upper);
    // A non-ASCII byte.
    rejected.push(with(KNOWN_KEY, 60, 0xff));

    for key in &rejected {
        assert_eq!(
            PresentedApiKey::parse(key).map(|_| ()),
            Err(InvalidApiKey),
            "{}",
            String::from_utf8_lossy(key)
        );
    }
    // `_` and `-` inside the secret part are ordinary characters.
    let underscore = with(&with(KNOWN_KEY, 45, b'_'), 46, b'-');
    assert!(PresentedApiKey::parse(&underscore).is_ok());
}

#[test]
fn stored_hashes_must_have_32_bytes() {
    assert_eq!(ApiKeyHash::from_stored(&[0; 31]).unwrap_err(), InvalidHash);
    assert_eq!(ApiKeyHash::from_stored(&[0; 33]).unwrap_err(), InvalidHash);
    let stored = ApiKeyHash::from_stored(&[1; 32]).unwrap();
    assert!(stored.matches(&ApiKeyHash::from_stored(&[1; 32]).unwrap()));
    assert!(!stored.matches(&ApiKeyHash::from_stored(&[2; 32]).unwrap()));
    let mut last = [1; 32];
    last[31] = 0;
    assert!(!stored.matches(&ApiKeyHash::from_stored(&last).unwrap()));
}

#[test]
fn debug_output_never_shows_key_material() {
    let secret = ApiKeySecret::generate().unwrap();
    let text = std::str::from_utf8(secret.expose()).unwrap().to_owned();
    let hash = secret.hash();
    let presented = PresentedApiKey::parse(secret.expose()).unwrap();
    let debug = format!("{secret:?} {hash:?} {presented:?}");
    assert_eq!(format!("{secret:?}"), "ApiKeySecret([redacted])");
    assert_eq!(format!("{hash:?}"), "ApiKeyHash([redacted])");
    assert!(!debug.contains(&text[40..]));
    assert!(!debug.contains(&hex(hash.as_bytes())));
    // The public ID may appear.
    assert!(format!("{presented:?}").contains(&secret.id().to_string()));
}

/// The shapes a name may not have (R1-N04), and texts just outside them.
#[test]
fn secret_shapes_are_recognised_as_a_whole() {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE};

    let key = ApiKeySecret::generate().unwrap();
    let text = std::str::from_utf8(key.expose()).unwrap();
    let hex: String = key
        .hash()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    // 0xfb gives `+` in the standard alphabet and `-` in the URL-safe one.
    let bytes = [0xfb; 32];
    let shaped = [
        text.to_owned(),
        text[40..].to_owned(),
        hex.clone(),
        hex.to_uppercase(),
        format!("{}{}", &hex[..32], hex[32..].to_uppercase()),
        STANDARD.encode(bytes),
        STANDARD_NO_PAD.encode(bytes),
        URL_SAFE.encode(bytes),
        URL_SAFE_NO_PAD.encode(bytes),
        URL_SAFE.encode(key.hash().as_bytes()),
    ];
    assert_eq!(STANDARD.encode(bytes).len(), 44);
    assert!(STANDARD.encode(bytes).contains('+') && URL_SAFE.encode(bytes).contains('-'));
    for (case, shaped) in shaped.iter().enumerate() {
        assert!(is_secret_shaped(shaped), "case {case}");
    }

    let mut uppercase_id = text.to_owned();
    uppercase_id.replace_range(3..39, &text[3..39].to_uppercase());
    let unshaped = [
        "CI runner 1".to_owned(),
        hex[..63].to_owned(),
        format!("{hex}0"),
        format!("{}g", &hex[..63]),
        format!("{} ", &hex[..63]),
        // Base64 of 31 and of 33 bytes.
        STANDARD.encode([0xfb; 31]),
        STANDARD_NO_PAD.encode([0xfb; 33]),
        // 43 characters whose last one leaves non-zero trailing bits: not canonical.
        format!("{}B", "A".repeat(42)),
        // Padding inside the text, and too much of it.
        format!(
            "{}={}",
            &URL_SAFE_NO_PAD.encode(bytes)[..42],
            &URL_SAFE_NO_PAD.encode(bytes)[42..]
        ),
        format!("{}==", STANDARD_NO_PAD.encode(bytes)),
        // Mixed alphabets.
        format!(
            "{}+{}",
            &URL_SAFE_NO_PAD.encode(bytes)[..20],
            &URL_SAFE_NO_PAD.encode(bytes)[21..]
        ),
        // A key that is not in the approved format, and a key inside other text.
        uppercase_id,
        format!("key {text}"),
    ];
    for (case, text) in unshaped.iter().enumerate() {
        assert!(!is_secret_shaped(text), "case {case}");
    }
}

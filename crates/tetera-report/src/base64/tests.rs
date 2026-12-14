//! Base64 against RFC 4648's own vectors, and every byte read back.

use super::*;

#[test]
fn the_rfcs_vectors_are_encoded_as_it_gives_them() {
    // RFC 4648, section 10.
    for (given, made) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(encode(given.as_bytes()), made, "{given:?}");
    }
}

#[test]
fn every_byte_in_every_place_is_read_back() {
    // A decoder of its own, written from the RFC, to read back what was encoded.
    fn decode(text: &str) -> Vec<u8> {
        let value = |c: u8| ALPHABET.iter().position(|&a| a == c).unwrap() as u32;
        let mut out = Vec::new();
        for quad in text.as_bytes().chunks(4) {
            let kept: Vec<u8> = quad.iter().copied().filter(|&c| c != b'=').collect();
            let n = kept
                .iter()
                .enumerate()
                .fold(0, |n, (k, &c)| n | (value(c) << (18 - 6 * k)));
            for k in 0..kept.len() - 1 {
                out.push((n >> (16 - 8 * k)) as u8);
            }
        }
        out
    }
    let bytes: Vec<u8> = (0..=255).collect();
    for start in 0..3 {
        let given = &bytes[start..];
        let text = encode(given);
        assert_eq!(text.len(), given.len().div_ceil(3) * 4);
        assert!(text.bytes().all(|c| ALPHABET.contains(&c) || c == b'='));
        assert_eq!(decode(&text), given, "from {start}");
    }
    assert_eq!(encode(&[0xff, 0xff, 0xfe]), "///+");
    assert_eq!(encode(&[0]), "AA==");
}

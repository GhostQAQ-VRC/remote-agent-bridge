use crate::error::{Error, Result};
use blake2::digest::consts::U32;
use blake2::{Blake2b, Digest};

/// Crockford-like alphabet: no I, O, 0 or 1 to avoid dictation mistakes.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 8 / 5 + 1);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in data {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

pub fn decode(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for ch in text.chars() {
        let idx = ALPHABET
            .iter()
            .position(|&c| c as char == ch)
            .ok_or_else(|| Error::Protocol(format!("invalid device code character: {ch}")))?;
        buffer = (buffer << 5) | idx as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn checksum_hash(pubkey: &[u8]) -> [u8; 32] {
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(b"meshdesk-checksum-v1");
    hasher.update(pubkey);
    hasher.finalize().into()
}

/// Full 18-character device code: 12 base32 data chars + 6 check chars.
pub fn from_public_key(pubkey: &[u8]) -> String {
    let digest = Blake2b::<U32>::digest(pubkey);
    let data = encode(&digest[..8]);
    let data = &data[..12];
    let check = encode(&checksum_hash(pubkey)[..4]);
    format!("{data}{}", &check[..6])
}

pub fn format(code: &str) -> String {
    let clean: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    clean
        .as_bytes()
        .chunks(6)
        .map(|c| String::from_utf8_lossy(c).to_string())
        .collect::<Vec<_>>()
        .join("-")
}

/// Uppercase, strip separators, and validate the alphabet/length.
pub fn normalize(input: &str) -> Option<String> {
    let clean: String = input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if clean.len() != 12 && clean.len() != 18 {
        return None;
    }
    if !clean.bytes().all(|b| ALPHABET.contains(&b)) {
        return None;
    }
    Some(clean)
}

pub fn verify(code: &str, pubkey: &[u8]) -> bool {
    match normalize(code) {
        Some(clean) => {
            let expected = from_public_key(pubkey);
            clean.len() == 18 && expected == clean
        }
        None => false,
    }
}

/// Deterministic virtual LAN address derived from the device code (spec §7.4).
/// Deriving from the code (rather than the raw public key) lets the connecting
/// side compute the peer's virtual address without a directory service.
pub fn virtual_host_for_code(code: &str) -> u16 {
    let clean = normalize(code).unwrap_or_else(|| {
        code.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect()
    });
    let digest = Blake2b::<U32>::digest(clean.as_bytes());
    let n = u16::from_be_bytes([digest[0], digest[1]]);
    1 + (n % 65533)
}

pub fn easytier_ip_for_code(code: &str) -> String {
    let host = virtual_host_for_code(code);
    format!("10.126.{}.{}", host >> 8, host & 0xff)
}

pub fn n2n_ip_for_code(code: &str) -> String {
    let host = virtual_host_for_code(code);
    format!("10.127.{}.{}", host >> 8, host & 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_roundtrip() {
        let data = [0u8, 1, 2, 3, 250, 251, 252, 253, 254, 255];
        let encoded = encode(&data);
        assert_eq!(decode(&encoded).unwrap(), data);
    }

    #[test]
    fn code_shape_and_checksum() {
        let pk = [7u8; 32];
        let code = from_public_key(&pk);
        assert_eq!(code.len(), 18);
        assert!(verify(&code, &pk));
        assert!(!verify(&code, &[8u8; 32]));
        assert!(normalize(&format(&code)).is_some());
    }

    #[test]
    fn virtual_ips_are_stable() {
        let code = from_public_key(&[3u8; 32]);
        assert_eq!(easytier_ip_for_code(&code), easytier_ip_for_code(&code));
        assert_eq!(
            easytier_ip_for_code(&code),
            easytier_ip_for_code(&format(&code))
        );
        assert!(easytier_ip_for_code(&code).starts_with("10.126."));
        assert!(n2n_ip_for_code(&code).starts_with("10.127."));
    }
}

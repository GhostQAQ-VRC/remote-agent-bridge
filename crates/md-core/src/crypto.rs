use crate::error::{Error, Result};
use crypto_secretbox::aead::{Aead, KeyInit};
use crypto_secretbox::{Nonce, XSalsa20Poly1305};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;

pub const PROTOCOL_VERSION: u32 = 1;
/// Nonce direction byte: controller → host.
pub const DIR_CONTROLLER: u8 = 0;
/// Nonce direction byte: host → controller.
pub const DIR_HOST: u8 = 1;

pub struct EphemeralKey {
    secret: x25519_dalek::StaticSecret,
    public: [u8; 32],
}

impl EphemeralKey {
    pub fn generate() -> Self {
        let rng = rand::rngs::OsRng;
        let secret = x25519_dalek::StaticSecret::random_from_rng(rng);
        let public = x25519_dalek::PublicKey::from(&secret).to_bytes();
        Self { secret, public }
    }

    pub fn public(&self) -> [u8; 32] {
        self.public
    }

    pub fn diffie_hellman(&self, peer_public: &[u8]) -> Result<[u8; 32]> {
        if peer_public.len() != 32 {
            return Err(Error::Crypto("peer ephemeral key must be 32 bytes".into()));
        }
        let peer: [u8; 32] = peer_public
            .try_into()
            .map_err(|_| Error::Crypto("peer ephemeral key must be 32 bytes".into()))?;
        let shared = self
            .secret
            .diffie_hellman(&x25519_dalek::PublicKey::from(peer));
        let bytes = shared.as_bytes();
        if bytes.iter().all(|&b| b == 0) {
            return Err(Error::Crypto("degenerate shared secret".into()));
        }
        Ok(*bytes)
    }
}

pub fn random_nonce() -> [u8; 16] {
    let mut nonce = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    nonce
}

/// Canonical transcript covered by the host's Ed25519 signature.
pub fn transcript(
    controller_pub: &[u8],
    controller_eph: &[u8],
    controller_nonce: &[u8],
    host_pub: &[u8],
    host_eph: &[u8],
    host_nonce: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + 32 * 4 + 16 * 2);
    out.extend_from_slice(b"meshdesk-v1");
    out.extend_from_slice(controller_pub);
    out.extend_from_slice(controller_eph);
    out.extend_from_slice(controller_nonce);
    out.extend_from_slice(host_pub);
    out.extend_from_slice(host_eph);
    out.extend_from_slice(host_nonce);
    out
}

fn transcript_digest(transcript: &[u8]) -> [u8; 32] {
    use blake2::digest::consts::U32;
    use blake2::{Blake2b, Digest};
    Blake2b::<U32>::digest(transcript).into()
}

pub fn sign_transcript(signing: &SigningKey, transcript: &[u8]) -> [u8; 64] {
    signing.sign(&transcript_digest(transcript)).to_bytes()
}

pub fn verify_transcript(public: &VerifyingKey, transcript: &[u8], sig: &[u8]) -> bool {
    let Ok(sig) = Signature::from_slice(sig) else {
        return false;
    };
    public.verify(&transcript_digest(transcript), &sig).is_ok()
}

/// BLAKE2b session key: K || nonce_c || nonce_h || pk_c || pk_h || "md-v1".
pub fn derive_session_key(
    shared: &[u8],
    controller_nonce: &[u8],
    host_nonce: &[u8],
    controller_pub: &[u8],
    host_pub: &[u8],
) -> [u8; 32] {
    use blake2::digest::consts::U32;
    use blake2::{Blake2b, Digest};
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(shared);
    hasher.update(controller_nonce);
    hasher.update(host_nonce);
    hasher.update(controller_pub);
    hasher.update(host_pub);
    hasher.update(b"md-v1");
    hasher.finalize().into()
}

/// Six-digit short authentication string shown on both ends.
pub fn sas_code(controller_pub: &[u8], host_pub: &[u8]) -> String {
    use blake2::digest::consts::U32;
    use blake2::{Blake2b, Digest};
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(b"meshdesk-sas");
    hasher.update(controller_pub);
    hasher.update(host_pub);
    let digest = hasher.finalize();
    let n = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Per-direction authenticated encryption state.
pub struct CipherState {
    cipher: XSalsa20Poly1305,
    direction: u8,
    counter: u64,
}

impl CipherState {
    pub fn new(key: &[u8; 32], direction: u8) -> Self {
        Self {
            cipher: XSalsa20Poly1305::new(key.into()),
            direction,
            counter: 0,
        }
    }

    fn next_nonce(&mut self) -> Result<[u8; 24]> {
        let mut nonce = [0u8; 24];
        nonce[0] = self.direction;
        nonce[1..9].copy_from_slice(&self.counter.to_le_bytes());
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or_else(|| Error::Crypto("nonce counter exhausted".into()))?;
        Ok(nonce)
    }

    pub fn seal(&mut self, plaintext: &[u8]) -> Result<Vec<u8>> {
        let nonce = self.next_nonce()?;
        self.cipher
            .encrypt(Nonce::from_slice(&nonce), plaintext)
            .map_err(|_| Error::Crypto("encrypt failed".into()))
    }

    pub fn open(&mut self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        let nonce = self.next_nonce()?;
        self.cipher
            .decrypt(Nonce::from_slice(&nonce), ciphertext)
            .map_err(|_| Error::Crypto("decrypt failed (replay, tampering or wrong key)".into()))
    }
}

pub fn hash_password(password: &str) -> Result<String> {
    use argon2::password_hash::{rand_core::OsRng, SaltString};
    use argon2::{Argon2, PasswordHasher};
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string();
    Ok(hash)
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    use argon2::password_hash::PasswordHash;
    use argon2::{Argon2, PasswordVerifier};
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_key_and_sas_are_deterministic() {
        let rng = rand::rngs::OsRng;
        let a = x25519_dalek::StaticSecret::random_from_rng(rng);
        let b = x25519_dalek::StaticSecret::random_from_rng(rng);
        let a_pub = x25519_dalek::PublicKey::from(&a).to_bytes();
        let b_pub = x25519_dalek::PublicKey::from(&b).to_bytes();
        let ab = a.diffie_hellman(&x25519_dalek::PublicKey::from(b_pub));
        let ba = b.diffie_hellman(&x25519_dalek::PublicKey::from(a_pub));
        assert_eq!(ab.as_bytes(), ba.as_bytes());
        let key = derive_session_key(ab.as_bytes(), &[1; 16], &[2; 16], &[3; 32], &[4; 32]);
        assert_eq!(key.len(), 32);
        let sas = sas_code(&[5; 32], &[6; 32]);
        assert_eq!(sas.len(), 7);
        assert_eq!(sas, sas_code(&[5; 32], &[6; 32]));
    }

    #[test]
    fn secretbox_roundtrip_and_replay_rejected() {
        let key = [9u8; 32];
        let mut tx = CipherState::new(&key, 0);
        let mut rx = CipherState::new(&key, 0);
        let ct = tx.seal(b"hello world").unwrap();
        assert_eq!(rx.open(&ct).unwrap(), b"hello world");
        assert!(rx.open(&ct).is_err(), "replayed frame must fail");
    }

    #[test]
    fn password_hash_roundtrip() {
        let hash = hash_password("correct horse battery staple").unwrap();
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong", &hash));
    }

    #[test]
    fn signature_roundtrip() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let t = b"transcript";
        let sig = sign_transcript(&signing, t);
        assert!(verify_transcript(&signing.verifying_key(), t, &sig));
        assert!(!verify_transcript(&signing.verifying_key(), b"other", &sig));
    }
}

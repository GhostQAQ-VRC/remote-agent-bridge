use crate::crypto;
use crate::device_code;
use crate::error::{Error, Result};
use crate::util::{self, b64, unb64};
use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use std::path::{Path, PathBuf};

/// Long-term device identity (Ed25519). The private seed lives in the OS
/// credential store when available, with a restricted file as fallback.
pub struct Identity {
    signing: SigningKey,
    pub verifying: VerifyingKey,
    pub public_key: [u8; 32],
    pub code: String,
    pub fingerprint: String,
    pub public_key_b64: String,
}

impl Identity {
    pub fn load_or_create(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let seed = load_seed(data_dir)?;
        Ok(Self::from_seed(seed))
    }

    pub fn from_seed(seed: [u8; 32]) -> Self {
        let signing = SigningKey::from_bytes(&seed);
        let verifying = signing.verifying_key();
        let public_key = verifying.to_bytes();
        let code = device_code::from_public_key(&public_key);
        let fingerprint = util::fingerprint(&public_key);
        let public_key_b64 = b64(&public_key);
        Self {
            signing,
            verifying,
            public_key,
            code,
            fingerprint,
            public_key_b64,
        }
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        use ed25519_dalek::Signer;
        self.signing.sign(message).to_bytes()
    }

    pub fn sign_transcript(&self, transcript: &[u8]) -> [u8; 64] {
        crypto::sign_transcript(&self.signing, transcript)
    }

    pub fn verify(&self, message: &[u8], sig: &[u8]) -> bool {
        use ed25519_dalek::Verifier;
        let Ok(sig) = Signature::from_slice(sig) else {
            return false;
        };
        self.verifying.verify(message, &sig).is_ok()
    }

    pub fn easytier_ip(&self) -> String {
        device_code::easytier_ip_for_code(&self.code)
    }

    pub fn n2n_ip(&self) -> String {
        device_code::n2n_ip_for_code(&self.code)
    }

    pub fn formatted_code(&self) -> String {
        device_code::format(&self.code)
    }
}

fn seed_path(data_dir: &Path) -> PathBuf {
    data_dir.join("identity.key")
}

fn keyring_user(data_dir: &Path) -> String {
    use blake2::digest::consts::U32;
    use blake2::{Blake2b, Digest};
    let digest = Blake2b::<U32>::digest(data_dir.to_string_lossy().to_lowercase().as_bytes());
    let suffix: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    format!("identity-seed-v1-{suffix}")
}

fn load_seed(data_dir: &Path) -> Result<[u8; 32]> {
    if let Some(seed) = read_keyring_seed(data_dir) {
        return Ok(seed);
    }

    let path = seed_path(data_dir);
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Some(bytes) = unb64(raw.trim()) {
            if let Ok(seed) = <[u8; 32]>::try_from(bytes.as_slice()) {
                write_keyring_seed(data_dir, &seed);
                return Ok(seed);
            }
        }
        tracing::warn!(path = %path.display(), "ignoring malformed identity seed");
    }

    let seed = util::random_bytes::<32>();
    // Best effort: the credential store is primary, the file is a portable fallback.
    write_keyring_seed(data_dir, &seed);
    write_private_file(&path, b64(&seed).as_bytes())?;
    Ok(seed)
}

fn write_private_file(path: &Path, contents: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(contents)?;
        return Ok(());
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, contents)?;
        Ok(())
    }
}

#[cfg(windows)]
fn read_keyring_seed(data_dir: &Path) -> Option<[u8; 32]> {
    let entry = keyring::Entry::new("MeshDesk", &keyring_user(data_dir)).ok()?;
    let stored = entry.get_password().ok()?;
    let bytes = unb64(stored.trim())?;
    <[u8; 32]>::try_from(bytes.as_slice()).ok()
}

#[cfg(windows)]
fn write_keyring_seed(data_dir: &Path, seed: &[u8; 32]) {
    if let Ok(entry) = keyring::Entry::new("MeshDesk", &keyring_user(data_dir)) {
        if let Err(err) = entry.set_password(&b64(seed)) {
            tracing::warn!(%err, "could not persist identity seed in credential store");
        }
    }
}

#[cfg(not(windows))]
fn read_keyring_seed(_data_dir: &Path) -> Option<[u8; 32]> {
    None
}

#[cfg(not(windows))]
fn write_keyring_seed(_data_dir: &Path, _seed: &[u8; 32]) {}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("code", &self.code)
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

pub fn validate_code(code: &str, pubkey: &[u8]) -> Result<()> {
    if device_code::verify(code, pubkey) {
        Ok(())
    } else {
        Err(Error::Authentication)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_roundtrip() {
        let identity = Identity::from_seed([42u8; 32]);
        assert_eq!(identity.code.len(), 18);
        assert!(device_code::verify(&identity.code, &identity.public_key));
        let sig = identity.sign(b"hello");
        assert!(identity.verify(b"hello", &sig));
    }
}

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub struct PluginSignature;

impl PluginSignature {
    /// Calculate SHA-256 digest of a plugin archive file.
    pub fn compute_sha256<P: AsRef<Path>>(path: P) -> anyhow::Result<String> {
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 8192];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Verify that file hash matches expected hash.
    pub fn verify_hash<P: AsRef<Path>>(path: P, expected_hash: &str) -> anyhow::Result<bool> {
        let actual = Self::compute_sha256(path)?;
        Ok(actual.eq_ignore_ascii_case(expected_hash))
    }
}

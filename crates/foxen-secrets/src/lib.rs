#[cfg(windows)]
pub mod dpapi;
pub mod fallback;
pub mod vault;

use anyhow::Result;
use async_trait::async_trait;
use keyring::Entry;
use secrecy::{ExposeSecret, SecretString};
use std::collections::HashMap;
use std::sync::Mutex;

pub use vault::DpapiVault;

const SERVICE_NAME: &str = "Noctilun";

/// Cryptographic error type for secret storage operations.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("Encryption failed: {0}")]
    EncryptionFailed(String),

    #[error("Decryption failed: {0}")]
    DecryptionFailed(String),

    #[error("Storage error: {0}")]
    StorageError(String),

    #[error("Invalid data encoding or format: {0}")]
    InvalidData(String),

    #[error("Windows DPAPI error ({code}): {message}")]
    PlatformError { code: u32, message: String },

    #[error("Secret not found for key: {0}")]
    NotFound(String),
}

impl From<rusqlite::Error> for SecretError {
    fn from(e: rusqlite::Error) -> Self {
        SecretError::StorageError(e.to_string())
    }
}

impl From<anyhow::Error> for SecretError {
    fn from(e: anyhow::Error) -> Self {
        SecretError::StorageError(e.to_string())
    }
}

/// Primary synchronous trait for secure secret vaults (M1 specification).
pub trait SecretVault: Send + Sync {
    /// Encrypt and store secret under key.
    fn store_secret(&self, key: &str, secret: &str) -> Result<(), SecretError>;

    /// Retrieve and decrypt secret under key.
    fn retrieve_secret(&self, key: &str) -> Result<Option<String>, SecretError>;

    /// Delete secret under key.
    fn delete_secret(&self, key: &str) -> Result<(), SecretError>;
}

/// Abstract asynchronous interface for secret management (backward compatibility).
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn set_secret(&self, key: &str, value: SecretString) -> Result<()>;
    async fn get_secret(&self, key: &str) -> Result<Option<SecretString>>;
    async fn delete_secret(&self, key: &str) -> Result<bool>;
}

/// Windows Credential Manager implementation (maintained for legacy compatibility).
pub struct KeyringStore {
    service: String,
}

impl KeyringStore {
    pub fn new() -> Self {
        Self {
            service: SERVICE_NAME.to_string(),
        }
    }

    pub fn with_service(service: &str) -> Self {
        Self {
            service: service.to_string(),
        }
    }
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl SecretStore for KeyringStore {
    async fn set_secret(&self, key: &str, value: SecretString) -> Result<()> {
        let entry = Entry::new(&self.service, key)?;
        entry.set_password(value.expose_secret())?;
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> Result<Option<SecretString>> {
        let entry = Entry::new(&self.service, key)?;
        match entry.get_password() {
            Ok(pass) => Ok(Some(SecretString::new(pass.into()))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    async fn delete_secret(&self, key: &str) -> Result<bool> {
        let entry = Entry::new(&self.service, key)?;
        match entry.delete_credential() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

/// In-memory mock store for unit testing.
#[derive(Default)]
pub struct MockSecretStore {
    store: Mutex<HashMap<String, String>>,
}

impl MockSecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SecretStore for MockSecretStore {
    async fn set_secret(&self, key: &str, value: SecretString) -> Result<()> {
        let mut map = self.store.lock().unwrap();
        map.insert(key.to_string(), value.expose_secret().to_string());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> Result<Option<SecretString>> {
        let map = self.store.lock().unwrap();
        Ok(map.get(key).cloned().map(|s| SecretString::new(s.into())))
    }

    async fn delete_secret(&self, key: &str) -> Result<bool> {
        let mut map = self.store.lock().unwrap();
        Ok(map.remove(key).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zeroize::Zeroize;

    #[tokio::test]
    async fn test_mock_store() {
        let store = MockSecretStore::new();
        assert!(store.get_secret("golden_key").await.unwrap().is_none());

        store
            .set_secret("golden_key", SecretString::new("secret123".into()))
            .await
            .unwrap();
        let retrieved = store.get_secret("golden_key").await.unwrap().unwrap();
        assert_eq!(retrieved.expose_secret(), "secret123");

        assert!(store.delete_secret("golden_key").await.unwrap());
        assert!(store.get_secret("golden_key").await.unwrap().is_none());
    }

    #[cfg(windows)]
    #[test]
    fn test_dpapi_roundtrip() {
        let plaintext = b"foxen_funpay_golden_key_xyz123";
        let ciphertext = dpapi::dpapi_impl::encrypt(plaintext, None).expect("DPAPI encrypt failed");
        assert_ne!(ciphertext, plaintext);
        assert!(!ciphertext.is_empty());

        let decrypted = dpapi::dpapi_impl::decrypt(&ciphertext, None).expect("DPAPI decrypt failed");
        assert_eq!(&*decrypted, plaintext);
    }

    #[test]
    fn test_fallback_aes_gcm_roundtrip() {
        let plaintext = b"cross_platform_secret_token";
        let password = b"master_encryption_password_999";

        let (ciphertext, nonce, salt) = fallback::encrypt_fallback(plaintext, password, true)
            .expect("AES-GCM encrypt failed");
        assert_ne!(ciphertext, plaintext);
        assert_eq!(nonce.len(), 12);
        assert_eq!(salt.len(), 16);

        let decrypted = fallback::decrypt_fallback(&ciphertext, &nonce, &salt, password, true)
            .expect("AES-GCM decrypt failed");
        assert_eq!(&*decrypted, plaintext);
    }

    #[test]
    fn test_fallback_tampering_detection() {
        let plaintext = b"tamper_proof_secret_value";
        let password = b"strong_test_password";

        let (mut ciphertext, nonce, salt) = fallback::encrypt_fallback(plaintext, password, true)
            .expect("AES-GCM encrypt failed");

        // Tamper with a single byte in ciphertext
        if !ciphertext.is_empty() {
            ciphertext[0] ^= 0xFF;
        }

        let result = fallback::decrypt_fallback(&ciphertext, &nonce, &salt, password, true);
        assert!(result.is_err(), "Decryption of tampered ciphertext must fail");
    }

    #[test]
    fn test_dpapi_vault_sqlite_roundtrip() {
        let vault = DpapiVault::open_in_memory().expect("open vault in memory failed");

        assert_eq!(vault.retrieve_secret("golden_key").unwrap(), None);
        assert!(!vault.has_secret("golden_key").unwrap());

        // Store secret
        vault.store_secret("golden_key", "funpay_golden_key_secret_value_12345").unwrap();
        assert!(vault.has_secret("golden_key").unwrap());

        let retrieved = vault.retrieve_secret("golden_key").unwrap();
        assert_eq!(retrieved.as_deref(), Some("funpay_golden_key_secret_value_12345"));

        // Update secret
        vault.store_secret("golden_key", "new_updated_key_67890").unwrap();
        let updated = vault.retrieve_secret("golden_key").unwrap();
        assert_eq!(updated.as_deref(), Some("new_updated_key_67890"));

        // Delete secret
        vault.delete_secret("golden_key").unwrap();
        assert_eq!(vault.retrieve_secret("golden_key").unwrap(), None);
        assert!(!vault.has_secret("golden_key").unwrap());

        // Idempotent delete on non-existent key succeeds
        vault.delete_secret("golden_key").unwrap();
    }

    #[test]
    fn test_dpapi_vault_forced_fallback_roundtrip() {
        let vault = DpapiVault::open_in_memory()
            .expect("open vault failed")
            .with_force_fallback(true);

        vault.store_secret("oauth_token", "ya29.sample_oauth_token_val").unwrap();
        let retrieved = vault.retrieve_secret("oauth_token").unwrap();
        assert_eq!(retrieved.as_deref(), Some("ya29.sample_oauth_token_val"));

        vault.delete_secret("oauth_token").unwrap();
        assert_eq!(vault.retrieve_secret("oauth_token").unwrap(), None);
    }

    #[tokio::test]
    async fn test_dpapi_vault_secret_store_adapter() {
        let vault = DpapiVault::open_in_memory().unwrap();
        let store: &dyn SecretStore = &vault;

        assert!(store.get_secret("account_101").await.unwrap().is_none());

        store
            .set_secret("account_101", SecretString::new("session_token_abc".into()))
            .await
            .unwrap();

        let retrieved = store.get_secret("account_101").await.unwrap().unwrap();
        assert_eq!(retrieved.expose_secret(), "session_token_abc");

        assert!(store.delete_secret("account_101").await.unwrap());
        assert!(store.get_secret("account_101").await.unwrap().is_none());
    }

    #[test]
    fn test_zeroize_behavior() {
        let mut buffer = vec![0x42u8; 32];
        assert_eq!(buffer[0], 0x42);
        buffer.zeroize();
        assert!(buffer.iter().all(|&b| b == 0));
    }
}

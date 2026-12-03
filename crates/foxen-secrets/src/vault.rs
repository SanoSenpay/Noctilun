use crate::{SecretError, SecretStore, SecretVault};
use async_trait::async_trait;
use foxen_core::storage::{SecretBlobRecord, Storage};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

/// Windows DPAPI credential vault with AES-256-GCM fallback and SQLite persistence.
#[derive(Clone)]
pub struct DpapiVault {
    storage: Storage,
    fallback_password: Option<String>,
    is_test: bool,
    force_fallback: bool,
}

impl DpapiVault {
    /// Creates a new vault backed by the provided SQLite storage.
    pub fn new(storage: Storage) -> Self {
        Self {
            storage,
            fallback_password: None,
            is_test: false,
            force_fallback: false,
        }
    }

    /// Creates a new vault configured with a custom fallback password.
    pub fn with_fallback_password(storage: Storage, password: &str) -> Self {
        Self {
            storage,
            fallback_password: Some(password.to_string()),
            is_test: false,
            force_fallback: false,
        }
    }

    /// Creates an in-memory vault for testing.
    pub fn open_in_memory() -> Result<Self, SecretError> {
        let storage = Storage::open_in_memory()
            .map_err(|e| SecretError::StorageError(e.to_string()))?;
        Ok(Self {
            storage,
            fallback_password: Some("foxen-test-master-key".to_string()),
            is_test: true,
            force_fallback: false,
        })
    }

    /// Controls whether to force AES-256-GCM fallback even on Windows.
    pub fn with_force_fallback(mut self, force: bool) -> Self {
        self.force_fallback = force;
        self
    }

    /// Checks if a secret exists under the given key.
    pub fn has_secret(&self, key: &str) -> Result<bool, SecretError> {
        let record = self.storage.get_secret_blob(key)
            .map_err(|e| SecretError::StorageError(e.to_string()))?;
        Ok(record.is_some())
    }

    /// Access the underlying storage instance.
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    /// Stores secret in vault under key.
    pub fn store_secret(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        <Self as SecretVault>::store_secret(self, key, secret)
    }

    /// Retrieves secret from vault under key.
    pub fn retrieve_secret(&self, key: &str) -> Result<Option<String>, SecretError> {
        <Self as SecretVault>::retrieve_secret(self, key)
    }

    /// Deletes secret from vault under key.
    pub fn delete_secret(&self, key: &str) -> Result<(), SecretError> {
        <Self as SecretVault>::delete_secret(self, key)
    }
}

impl SecretVault for DpapiVault {
    fn store_secret(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| SecretError::InvalidData(e.to_string()))?
            .as_millis() as i64;

        #[cfg(windows)]
        {
            if !self.force_fallback {
                let ciphertext = crate::dpapi::dpapi_impl::encrypt(secret.as_bytes(), None)?;
                let record = SecretBlobRecord {
                    key: key.to_string(),
                    ciphertext,
                    backend: "dpapi".to_string(),
                    nonce: None,
                    salt: None,
                    created_at: now,
                    updated_at: now,
                };
                self.storage.set_secret_blob(&record)
                    .map_err(|e| SecretError::StorageError(e.to_string()))?;
                return Ok(());
            }
        }

        // Fallback AES-256-GCM path (non-Windows or forced fallback)
        let pwd = self.fallback_password.as_deref().ok_or_else(|| {
            SecretError::EncryptionFailed(
                "System DPAPI/keyring is unavailable and no vault password is configured".into(),
            )
        })?;
        let (ciphertext, nonce, salt) = crate::fallback::encrypt_fallback(secret.as_bytes(), pwd.as_bytes(), self.is_test)?;
        let record = SecretBlobRecord {
            key: key.to_string(),
            ciphertext,
            backend: "aes-256-gcm".to_string(),
            nonce: Some(nonce),
            salt: Some(salt),
            created_at: now,
            updated_at: now,
        };
        self.storage.set_secret_blob(&record)
            .map_err(|e| SecretError::StorageError(e.to_string()))?;
        Ok(())
    }

    fn retrieve_secret(&self, key: &str) -> Result<Option<String>, SecretError> {
        let record = match self.storage.get_secret_blob(key)
            .map_err(|e| SecretError::StorageError(e.to_string()))? {
            Some(r) => r,
            None => return Ok(None),
        };

        let plaintext_bytes: Zeroizing<Vec<u8>> = match record.backend.as_str() {
            #[cfg(windows)]
            "dpapi" => crate::dpapi::dpapi_impl::decrypt(&record.ciphertext, None)?,
            #[cfg(not(windows))]
            "dpapi" => {
                return Err(SecretError::DecryptionFailed(
                    "Cannot decrypt DPAPI blob on non-Windows platform".into(),
                ));
            }
            "aes-256-gcm" => {
                let nonce = record.nonce.as_ref()
                    .ok_or_else(|| SecretError::DecryptionFailed("Missing nonce for AES-GCM".into()))?;
                let salt = record.salt.as_ref()
                    .ok_or_else(|| SecretError::DecryptionFailed("Missing salt for AES-GCM".into()))?;
                let pwd = self.fallback_password.as_deref().ok_or_else(|| {
                    SecretError::DecryptionFailed(
                        "Cannot decrypt AES-GCM blob without vault password".into(),
                    )
                })?;
                crate::fallback::decrypt_fallback(&record.ciphertext, nonce, salt, pwd.as_bytes(), self.is_test)?
            }
            "mock" => Zeroizing::new(record.ciphertext),
            other => return Err(SecretError::DecryptionFailed(format!("Unsupported encryption backend: {}", other))),
        };

        let secret_str = String::from_utf8(plaintext_bytes.to_vec())
            .map_err(|e| SecretError::InvalidData(format!("Secret is not valid UTF-8: {}", e)))?;

        Ok(Some(secret_str))
    }

    fn delete_secret(&self, key: &str) -> Result<(), SecretError> {
        self.storage.delete_secret_blob(key)
            .map_err(|e| SecretError::StorageError(e.to_string()))?;
        Ok(())
    }
}

/// Backward compatibility adapter for existing Tauri `SecretStore` trait.
#[async_trait]
impl SecretStore for DpapiVault {
    async fn set_secret(&self, key: &str, value: SecretString) -> anyhow::Result<()> {
        SecretVault::store_secret(self, key, value.expose_secret())
            .map_err(|e| anyhow::anyhow!(e))
    }

    async fn get_secret(&self, key: &str) -> anyhow::Result<Option<SecretString>> {
        match SecretVault::retrieve_secret(self, key) {
            Ok(Some(s)) => Ok(Some(SecretString::new(s.into()))),
            Ok(None) => Ok(None),
            Err(e) => Err(anyhow::anyhow!(e)),
        }
    }

    async fn delete_secret(&self, key: &str) -> anyhow::Result<bool> {
        let existed = self.has_secret(key).unwrap_or(false);
        SecretVault::delete_secret(self, key)
            .map_err(|e| anyhow::anyhow!(e))?;
        Ok(existed)
    }
}

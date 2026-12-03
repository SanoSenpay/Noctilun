use crate::SecretError;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use zeroize::Zeroizing;

const DEFAULT_ITERATIONS: u32 = 100_000;
const TEST_ITERATIONS: u32 = 1_000;

/// Derives a 256-bit symmetric key using PBKDF2-HMAC-SHA256.
pub fn derive_key(password: &[u8], salt: &[u8], iterations: u32) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password, salt, iterations, &mut *key);
    key
}

/// Encrypts plaintext using AES-256-GCM with a randomly generated 16-byte salt and 12-byte nonce.
/// Returns (ciphertext, nonce, salt).
pub fn encrypt_fallback(
    plaintext: &[u8],
    password: &[u8],
    is_test: bool,
) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), SecretError> {
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    let mut rng = rand::thread_rng();
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce_bytes);

    let iters = if is_test { TEST_ITERATIONS } else { DEFAULT_ITERATIONS };
    let key = derive_key(password, &salt, iters);

    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| SecretError::EncryptionFailed(e.to_string()))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| SecretError::EncryptionFailed(e.to_string()))?;

    Ok((ciphertext, nonce_bytes.to_vec(), salt.to_vec()))
}

/// Decrypts ciphertext using AES-256-GCM with the supplied nonce, salt, and password.
/// Returns zeroized plaintext bytes.
pub fn decrypt_fallback(
    ciphertext: &[u8],
    nonce_bytes: &[u8],
    salt: &[u8],
    password: &[u8],
    is_test: bool,
) -> Result<Zeroizing<Vec<u8>>, SecretError> {
    if nonce_bytes.len() != 12 {
        return Err(SecretError::DecryptionFailed("Invalid nonce length: expected 12 bytes".into()));
    }
    if salt.len() != 16 {
        return Err(SecretError::DecryptionFailed("Invalid salt length: expected 16 bytes".into()));
    }

    let iters = if is_test { TEST_ITERATIONS } else { DEFAULT_ITERATIONS };
    let key = derive_key(password, salt, iters);

    let cipher = Aes256Gcm::new_from_slice(&*key)
        .map_err(|e| SecretError::DecryptionFailed(e.to_string()))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| SecretError::DecryptionFailed("Authentication tag mismatch or corrupted ciphertext".into()))?;

    Ok(Zeroizing::new(plaintext))
}

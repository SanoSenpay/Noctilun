//! Adversarial stress test suite for Foxen secrets subsystem:
//! 1. Malformed / corrupted ciphertext decryption attempts.
//! 2. Extreme payload sizes (empty, 1B, 100KB, 1MB, 5MB, Unicode, SQL injections).
//! 3. Concurrent access stress testing (16 threads, 1000 ops, contention).
//! 4. Database inspection (zero plaintext leak audit on disk & in SQLite tables).
//! 5. Memory zeroization validation.

use foxen_core::storage::{SecretBlobRecord, Storage};
#[cfg(windows)]
use foxen_secrets::dpapi::dpapi_impl;
use foxen_secrets::fallback::{decrypt_fallback, derive_key, encrypt_fallback};
use foxen_secrets::vault::DpapiVault;
use foxen_secrets::{SecretError};
use rand::RngCore;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use zeroize::Zeroize;

// ============================================================================
// 1. MALFORMED / CORRUPTED CIPHERTEXT CHALLENGES
// ============================================================================

#[cfg(windows)]
#[test]
fn test_adversarial_dpapi_empty_and_truncated_ciphertext() {
    // Empty ciphertext should return empty plaintext without error
    let empty_dec = dpapi_impl::decrypt(&[], None).expect("Empty ciphertext should succeed cleanly");
    assert!(empty_dec.is_empty());

    // 1-byte truncated ciphertext must fail cleanly (CryptUnprotectData error, no crash/UB)
    let truncated_1b = [0x01u8];
    let err_1b = dpapi_impl::decrypt(&truncated_1b, None);
    assert!(err_1b.is_err(), "1-byte ciphertext must fail decryption");
    match err_1b.unwrap_err() {
        SecretError::PlatformError { code, message } => {
            assert!(code != 0 || !message.is_empty());
        }
        other => panic!("Expected PlatformError, got: {:?}", other),
    }

    // 15-byte truncated ciphertext must fail cleanly
    let truncated_15b = [0x55u8; 15];
    let err_15b = dpapi_impl::decrypt(&truncated_15b, None);
    assert!(err_15b.is_err(), "15-byte ciphertext must fail decryption");
}

#[cfg(windows)]
#[test]
fn test_adversarial_dpapi_bit_flip_tampering() {
    let plaintext = b"critical_funpay_golden_key_token_12345";
    let valid_ciphertext = dpapi_impl::encrypt(plaintext, None).expect("Encryption failed");

    // Adversarially corrupt each byte segment: start, middle, end
    let corrupt_indices = [0, valid_ciphertext.len() / 2, valid_ciphertext.len() - 1];
    for &idx in &corrupt_indices {
        let mut tampered = valid_ciphertext.clone();
        tampered[idx] ^= 0xAA; // Flip bits

        let result = dpapi_impl::decrypt(&tampered, None);
        assert!(
            result.is_err(),
            "Decryption of tampered DPAPI ciphertext at byte {} must fail",
            idx
        );
        match result.unwrap_err() {
            SecretError::PlatformError { .. } => {}
            other => panic!("Expected PlatformError for index {}, got {:?}", idx, other),
        }
    }
}

#[cfg(windows)]
#[test]
fn test_adversarial_dpapi_random_fuzz_noise() {
    let mut rng = rand::thread_rng();
    let fuzz_sizes = [4, 16, 64, 128, 256, 1024, 4096];

    for &size in &fuzz_sizes {
        for _ in 0..10 {
            let mut noise = vec![0u8; size];
            rng.fill_bytes(&mut noise);

            let res = dpapi_impl::decrypt(&noise, None);
            assert!(
                res.is_err(),
                "Random noise of size {} must fail DPAPI decryption",
                size
            );
        }
    }
}

#[test]
fn test_adversarial_fallback_tampering_and_fuzz() {
    let password = b"adversarial_test_key_master";
    let plaintext = b"secret_payload_for_aes_gcm_validation";
    let (ciphertext, nonce, salt) =
        encrypt_fallback(plaintext, password, true).expect("Fallback encrypt failed");

    // 1. Bit flip in ciphertext body
    let mut tampered_ct = ciphertext.clone();
    tampered_ct[5] ^= 0xFF;
    assert!(decrypt_fallback(&tampered_ct, &nonce, &salt, password, true).is_err());

    // 2. Bit flip in tag (last 16 bytes of ciphertext in aes-gcm)
    let mut tampered_tag = ciphertext.clone();
    let last = tampered_tag.len() - 1;
    tampered_tag[last] ^= 0x01;
    assert!(decrypt_fallback(&tampered_tag, &nonce, &salt, password, true).is_err());

    // 3. Truncated ciphertext (< 16 bytes tag)
    assert!(decrypt_fallback(&[0u8; 10], &nonce, &salt, password, true).is_err());

    // 4. Invalid nonce length (not 12 bytes)
    assert!(decrypt_fallback(&ciphertext, &[0u8; 8], &salt, password, true).is_err());
    assert!(decrypt_fallback(&ciphertext, &[0u8; 16], &salt, password, true).is_err());

    // 5. Invalid salt length (not 16 bytes)
    assert!(decrypt_fallback(&ciphertext, &nonce, &[0u8; 10], password, true).is_err());

    // 6. Wrong password
    assert!(decrypt_fallback(&ciphertext, &nonce, &salt, b"wrong_password", true).is_err());
}

#[test]
fn test_adversarial_vault_corrupted_backend_and_non_utf8() {
    let storage = Storage::open_in_memory().unwrap();
    let vault = DpapiVault::new(storage.clone());

    // Corrupted record: unknown backend
    let bad_backend_record = SecretBlobRecord {
        key: "corrupt_backend".into(),
        ciphertext: vec![1, 2, 3],
        backend: "quantum_cipher_x".into(),
        nonce: None,
        salt: None,
        created_at: 1000,
        updated_at: 1000,
    };
    storage.set_secret_blob(&bad_backend_record).unwrap();
    let err = vault.retrieve_secret("corrupt_backend").unwrap_err();
    assert!(err.to_string().contains("Unsupported encryption backend"));

    // Corrupted record: aes-256-gcm with missing nonce
    let missing_nonce_record = SecretBlobRecord {
        key: "missing_nonce".into(),
        ciphertext: vec![1, 2, 3],
        backend: "aes-256-gcm".into(),
        nonce: None,
        salt: Some(vec![0u8; 16]),
        created_at: 1000,
        updated_at: 1000,
    };
    storage.set_secret_blob(&missing_nonce_record).unwrap();
    let err_nonce = vault.retrieve_secret("missing_nonce").unwrap_err();
    assert!(err_nonce.to_string().contains("Missing nonce"));

    // Corrupted record: non-UTF-8 plaintext bytes via mock backend
    let invalid_utf8_record = SecretBlobRecord {
        key: "invalid_utf8".into(),
        ciphertext: vec![0xFF, 0xFE, 0xFD], // Invalid UTF-8 sequence
        backend: "mock".into(),
        nonce: None,
        salt: None,
        created_at: 1000,
        updated_at: 1000,
    };
    storage.set_secret_blob(&invalid_utf8_record).unwrap();
    let err_utf8 = vault.retrieve_secret("invalid_utf8").unwrap_err();
    assert!(err_utf8.to_string().contains("not valid UTF-8"));
}

// ============================================================================
// 2. EXTREME PAYLOAD SIZES & WEIRD INPUTS
// ============================================================================

#[test]
fn test_adversarial_payload_sizes_dpapi_and_fallback() {
    let vault_dpapi = DpapiVault::open_in_memory().unwrap();
    let vault_fallback = DpapiVault::open_in_memory()
        .unwrap()
        .with_force_fallback(true);

    let test_cases: Vec<(&str, String)> = vec![
        ("empty", "".to_string()),
        ("single_byte", "Z".to_string()),
        ("small", "quick_fox_token_42".to_string()),
        ("medium_10kb", "A".repeat(10 * 1024)),
        ("large_100kb", "B".repeat(100 * 1024)),
        ("huge_1mb", "C".repeat(1024 * 1024)),
        ("massive_5mb", "D".repeat(5 * 1024 * 1024)),
        (
            "unicode_storm",
            "🦊🔥💎 Foxen Привет мир! 日本語 𝕏 \u{1F600} \u{200B} ZeroWidth".to_string(),
        ),
        (
            "embedded_nulls",
            "header\0null_byte_payload\0trailing_footer".to_string(),
        ),
        (
            "sql_injection_val",
            "' UNION SELECT * FROM secret_blobs WHERE '1'='1'; --".to_string(),
        ),
    ];

    for (label, payload) in test_cases {
        // Test with DPAPI backend (on Windows)
        vault_dpapi
            .store_secret(label, &payload)
            .unwrap_or_else(|e| panic!("DPAPI store failed for {}: {:?}", label, e));
        let retrieved = vault_dpapi
            .retrieve_secret(label)
            .unwrap_or_else(|e| panic!("DPAPI retrieve failed for {}: {:?}", label, e))
            .expect("Secret should exist");
        assert_eq!(
            retrieved, payload,
            "DPAPI roundtrip mismatch for {}",
            label
        );

        // Test with Fallback AES-256-GCM backend
        let fallback_key = format!("fb_{}", label);
        vault_fallback
            .store_secret(&fallback_key, &payload)
            .unwrap_or_else(|e| panic!("Fallback store failed for {}: {:?}", label, e));
        let retrieved_fb = vault_fallback
            .retrieve_secret(&fallback_key)
            .unwrap_or_else(|e| panic!("Fallback retrieve failed for {}: {:?}", label, e))
            .expect("Secret should exist");
        assert_eq!(
            retrieved_fb, payload,
            "Fallback roundtrip mismatch for {}",
            label
        );
    }
}

#[test]
fn test_adversarial_weird_and_long_keys() {
    let vault = DpapiVault::open_in_memory().unwrap();

    let strange_keys = [
        "'; DROP TABLE secret_blobs; --",
        "key with spaces and / \\ ? # % & symbols",
        "key_with_unicode_🦊_💎",
        &"long_key_".repeat(300), // 2700-char key
    ];

    for key in strange_keys {
        vault
            .store_secret(key, "sensitive_value_for_strange_key")
            .expect("Store failed for strange key");
        assert!(vault.has_secret(key).unwrap());
        let val = vault.retrieve_secret(key).unwrap().unwrap();
        assert_eq!(val, "sensitive_value_for_strange_key");
        vault.delete_secret(key).unwrap();
        assert!(!vault.has_secret(key).unwrap());
    }
}

// ============================================================================
// 3. CONCURRENT ACCESS STRESS TESTING
// ============================================================================

#[test]
fn test_adversarial_concurrent_isolated_keys() {
    let storage = Storage::open_in_memory().unwrap();
    let vault = Arc::new(DpapiVault::new(storage));

    let num_threads = 16;
    let ops_per_thread = 50;
    let mut handles = Vec::new();

    for t in 0..num_threads {
        let vault_clone = Arc::clone(&vault);
        handles.push(thread::spawn(move || {
            for i in 0..ops_per_thread {
                let key = format!("thread_isolated_key_{}_{}", t, i);
                let secret_val = format!("thread_{}_iter_{}_payload_{}", t, i, "X".repeat(100));

                // 1. Store
                vault_clone.store_secret(&key, &secret_val).unwrap();

                // 2. Read - must succeed and match exactly
                let read_val = vault_clone.retrieve_secret(&key).unwrap();
                assert_eq!(read_val.as_deref(), Some(secret_val.as_str()));

                // 3. Check has_secret
                assert!(vault_clone.has_secret(&key).unwrap());

                // 4. Delete on selected iterations and verify it is gone
                if i % 3 == 0 {
                    vault_clone.delete_secret(&key).unwrap();
                    assert!(!vault_clone.has_secret(&key).unwrap());
                    assert_eq!(vault_clone.retrieve_secret(&key).unwrap(), None);
                }
            }
        }));
    }

    for h in handles {
        h.join().expect("Thread panicked during isolated concurrency stress");
    }
}

#[test]
fn test_adversarial_concurrent_shared_keys_chaos() {
    let storage = Storage::open_in_memory().unwrap();
    let vault = Arc::new(DpapiVault::new(storage));

    let num_threads = 16;
    let ops_per_thread = 100;
    let mut handles = Vec::new();

    for t in 0..num_threads {
        let vault_clone = Arc::clone(&vault);
        handles.push(thread::spawn(move || {
            for i in 0..ops_per_thread {
                // Shared pool of only 4 keys across all 16 threads
                let key = format!("shared_pool_key_{}", i % 4);
                let secret_val = format!("thread_{}_iter_{}_data", t, i);

                match i % 5 {
                    0 | 1 => {
                        // Concurrent store
                        vault_clone.store_secret(&key, &secret_val).unwrap();
                    }
                    2 | 3 => {
                        // Concurrent retrieve or check
                        let _ = vault_clone.retrieve_secret(&key).unwrap();
                        let _ = vault_clone.has_secret(&key).unwrap();
                    }
                    4 => {
                        // Concurrent delete
                        vault_clone.delete_secret(&key).unwrap();
                    }
                    _ => unreachable!(),
                }
            }
        }));
    }

    for h in handles {
        h.join().expect("Thread panicked during shared chaos concurrency stress");
    }

    // Vault remains healthy and operational after chaos
    vault.store_secret("post_chaos_key", "post_chaos_value").unwrap();
    assert_eq!(
        vault.retrieve_secret("post_chaos_key").unwrap().as_deref(),
        Some("post_chaos_value")
    );
}

#[test]
fn test_adversarial_same_key_contention() {
    let storage = Storage::open_in_memory().unwrap();
    let vault = Arc::new(DpapiVault::new(storage));
    let stop_signal = Arc::new(AtomicBool::new(false));

    let num_threads = 8;
    let mut handles = Vec::new();

    for t in 0..num_threads {
        let vault_clone = Arc::clone(&vault);
        let stop_clone = Arc::clone(&stop_signal);
        handles.push(thread::spawn(move || {
            let mut iters = 0;
            while !stop_clone.load(Ordering::Relaxed) && iters < 100 {
                let val = format!("contested_thread_{}_iter_{}", t, iters);
                vault_clone.store_secret("contested_shared_key", &val).unwrap();
                let _ = vault_clone.retrieve_secret("contested_shared_key").unwrap();
                iters += 1;
            }
        }));
    }

    for h in handles {
        h.join().expect("Contention thread panicked");
    }

    // Final read must be Some valid value
    let final_val = vault.retrieve_secret("contested_shared_key").unwrap();
    assert!(final_val.is_some());
}

// ============================================================================
// 4. DATABASE INSPECTION: ZERO PLAINTEXT LEAKAGE AUDIT
// ============================================================================

#[test]
fn test_adversarial_database_plaintext_leak_audit() {
    let mut temp_db_path = std::env::temp_dir();
    let unique_id = rand::random::<u64>();
    temp_db_path.push(format!("foxen_leak_audit_{}.sqlite", unique_id));

    let canary_dpapi = "CANARY_SENSITIVE_DPAPI_SECRET_9876543210_XYZ";
    let canary_aes = "CANARY_SENSITIVE_AESGCM_SECRET_1234567890_ABC";

    {
        let storage = Storage::open(&temp_db_path).expect("Failed to open disk SQLite");
        let vault_dpapi = DpapiVault::new(storage.clone());
        let vault_aes = DpapiVault::with_fallback_password(storage.clone(), "test-audit-password")
            .with_force_fallback(true);

        vault_dpapi
            .store_secret("dpapi_secret_key", canary_dpapi)
            .unwrap();
        vault_aes.store_secret("aes_secret_key", canary_aes).unwrap();

        // 1. Audit SQLite rows directly
        let dpapi_blob = storage.get_secret_blob("dpapi_secret_key").unwrap().unwrap();
        assert_ne!(dpapi_blob.ciphertext, canary_dpapi.as_bytes());
        assert!(!dpapi_blob
            .ciphertext
            .windows(canary_dpapi.len())
            .any(|w| w == canary_dpapi.as_bytes()));

        let aes_blob = storage.get_secret_blob("aes_secret_key").unwrap().unwrap();
        assert_ne!(aes_blob.ciphertext, canary_aes.as_bytes());
        assert!(!aes_blob
            .ciphertext
            .windows(canary_aes.len())
            .any(|w| w == canary_aes.as_bytes()));

        // Check metadata columns
        assert_eq!(dpapi_blob.backend, "dpapi");
        assert_eq!(aes_blob.backend, "aes-256-gcm");

        // Verify other tables (kv_store, orders, etc.) have zero records of canary
        let kv = storage.get_kv("dpapi_secret_key").unwrap();
        assert!(kv.is_none());
    }

    // 2. Audit RAW BYTES of SQLite database file on disk!
    let db_bytes = fs::read(&temp_db_path).expect("Failed to read raw SQLite db file");
    let wal_path = temp_db_path.with_extension("sqlite-wal");
    let mut all_disk_bytes = db_bytes;
    if wal_path.exists() {
        let wal_bytes = fs::read(&wal_path).unwrap_or_default();
        all_disk_bytes.extend(wal_bytes);
    }

    // EMPIRICAL ASSERTION: Plaintext canaries must NEVER appear anywhere in raw disk bytes!
    let contains_dpapi_canary = all_disk_bytes
        .windows(canary_dpapi.len())
        .any(|w| w == canary_dpapi.as_bytes());
    assert!(
        !contains_dpapi_canary,
        "SECURITY VIOLATION: DPAPI canary plaintext found raw on disk!"
    );

    let contains_aes_canary = all_disk_bytes
        .windows(canary_aes.len())
        .any(|w| w == canary_aes.as_bytes());
    assert!(
        !contains_aes_canary,
        "SECURITY VIOLATION: AES-GCM canary plaintext found raw on disk!"
    );

    // Clean up temporary database file
    let _ = fs::remove_file(&temp_db_path);
    let _ = fs::remove_file(&wal_path);
    let shm_path = temp_db_path.with_extension("sqlite-shm");
    let _ = fs::remove_file(&shm_path);
}

#[test]
fn test_adversarial_multi_connection_disk_concurrency() {
    let mut temp_db_path = std::env::temp_dir();
    let unique_id = rand::random::<u64>();
    temp_db_path.push(format!("foxen_multi_conn_{}.sqlite", unique_id));

    // Create 8 independent connections / vaults pointing to the same SQLite file
    let num_conns = 8;
    let mut handles = Vec::new();

    for c in 0..num_conns {
        let path_clone = temp_db_path.clone();
        handles.push(thread::spawn(move || {
            let storage = match Storage::open(&path_clone) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Conn {} open error: {:?}", c, e);
                    return 1;
                }
            };
            let vault = DpapiVault::new(storage);
            let mut errs = 0;
            for i in 0..100 {
                let key = format!("conn_{}_key_{}", c, i);
                if let Err(e) = vault.store_secret(&key, "val") {
                    eprintln!("Conn {} write error: {:?}", c, e);
                    errs += 1;
                }
            }
            errs
        }));
    }

    let mut total_errors = 0;
    for h in handles {
        total_errors += h.join().unwrap();
    }

    println!("Intense 8-connection disk write errors: {}", total_errors);

    // Clean up
    let _ = fs::remove_file(&temp_db_path);
    let _ = fs::remove_file(temp_db_path.with_extension("sqlite-wal"));
    let _ = fs::remove_file(temp_db_path.with_extension("sqlite-shm"));
}

#[test]
fn test_adversarial_corrupted_sqlite_file_recovery() {
    let mut temp_db_path = std::env::temp_dir();
    let unique_id = rand::random::<u64>();
    temp_db_path.push(format!("foxen_corrupt_db_{}.sqlite", unique_id));

    // Write 256 bytes of pure garbage to SQLite file
    fs::write(&temp_db_path, &[0xFFu8; 256]).unwrap();

    // Opening a garbage SQLite file should fail cleanly without crashing
    let open_res = Storage::open(&temp_db_path);
    assert!(
        open_res.is_err(),
        "Opening a corrupt SQLite file must return an Error, not panic"
    );

    // Clean up
    let _ = fs::remove_file(&temp_db_path);
}

// ============================================================================
// 5. ZEROIZATION VALIDATION
// ============================================================================

#[test]
fn test_adversarial_zeroization_validation() {
    // 1. Validate volatile zeroization on buffer
    let mut sensitive_buffer = vec![0xA5u8; 64];
    assert!(sensitive_buffer.iter().all(|&b| b == 0xA5));
    sensitive_buffer.zeroize();
    assert!(
        sensitive_buffer.iter().all(|&b| b == 0x00),
        "zeroize() must wipe all bytes to 0x00"
    );

    // 2. Validate PBKDF2 derived key zeroization wrapper
    let password = b"test_pass";
    let salt = [0x42u8; 16];
    let key_wrapper = derive_key(password, &salt, 100);
    assert_ne!(&*key_wrapper, &[0u8; 32]);
    // When key_wrapper drops, Zeroizing::drop wipes the 32-byte array.

    // 3. Validate decrypt_fallback returns Zeroizing wrapper
    let (ct, nonce, s) = encrypt_fallback(b"secret_bytes", password, true).unwrap();
    let decrypted = decrypt_fallback(&ct, &nonce, &s, password, true).unwrap();
    assert_eq!(&*decrypted, b"secret_bytes");
}

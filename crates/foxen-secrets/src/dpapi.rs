#[cfg(windows)]
pub mod dpapi_impl {
    use crate::SecretError;
    use std::ffi::c_void;
    use std::ptr;
    use zeroize::Zeroizing;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DATA_BLOB {
        cbData: u32,
        pbData: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            pDataIn: *const DATA_BLOB,
            szDataDescr: *const u16,
            pOptionalEntropy: *const DATA_BLOB,
            pvReserved: *mut c_void,
            pPromptStruct: *mut c_void,
            dwFlags: u32,
            pDataOut: *mut DATA_BLOB,
        ) -> i32;

        fn CryptUnprotectData(
            pDataIn: *const DATA_BLOB,
            ppszDataDescr: *mut *mut u16,
            pOptionalEntropy: *const DATA_BLOB,
            pvReserved: *mut c_void,
            pPromptStruct: *mut c_void,
            dwFlags: u32,
            pDataOut: *mut DATA_BLOB,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hMem: *mut c_void) -> *mut c_void;
    }

    /// Encrypts plaintext bytes using Windows DPAPI (CryptProtectData).
    pub fn encrypt(plaintext: &[u8], entropy: Option<&[u8]>) -> Result<Vec<u8>, SecretError> {
        if plaintext.is_empty() {
            return Ok(Vec::new());
        }

        let in_blob = DATA_BLOB {
            cbData: plaintext.len() as u32,
            pbData: plaintext.as_ptr() as *mut u8,
        };

        let entropy_blob;
        let entropy_ptr = match entropy {
            Some(e) if !e.is_empty() => {
                entropy_blob = DATA_BLOB {
                    cbData: e.len() as u32,
                    pbData: e.as_ptr() as *mut u8,
                };
                &entropy_blob as *const DATA_BLOB
            }
            _ => ptr::null(),
        };

        let mut out_blob = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let success = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                entropy_ptr,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        if success == 0 {
            let err = std::io::Error::last_os_error();
            return Err(SecretError::PlatformError {
                code: err.raw_os_error().unwrap_or(0) as u32,
                message: format!("CryptProtectData failed: {}", err),
            });
        }

        let ciphertext = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pbData as *mut c_void);
            vec
        };

        Ok(ciphertext)
    }

    /// Decrypts ciphertext bytes using Windows DPAPI (CryptUnprotectData).
    /// CRUCIAL FORENSIC INVARIANT: Explicitly zeroizes the Win32 heap buffer before calling LocalFree!
    pub fn decrypt(ciphertext: &[u8], entropy: Option<&[u8]>) -> Result<Zeroizing<Vec<u8>>, SecretError> {
        if ciphertext.is_empty() {
            return Ok(Zeroizing::new(Vec::new()));
        }

        let in_blob = DATA_BLOB {
            cbData: ciphertext.len() as u32,
            pbData: ciphertext.as_ptr() as *mut u8,
        };

        let entropy_blob;
        let entropy_ptr = match entropy {
            Some(e) if !e.is_empty() => {
                entropy_blob = DATA_BLOB {
                    cbData: e.len() as u32,
                    pbData: e.as_ptr() as *mut u8,
                };
                &entropy_blob as *const DATA_BLOB
            }
            _ => ptr::null(),
        };

        let mut out_blob = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        let success = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                entropy_ptr,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        if success == 0 {
            let err = std::io::Error::last_os_error();
            return Err(SecretError::PlatformError {
                code: err.raw_os_error().unwrap_or(0) as u32,
                message: format!("CryptUnprotectData failed: {}", err),
            });
        }

        let plaintext = unsafe {
            let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
            let owned = Zeroizing::new(slice.to_vec());
            // Forensic requirement: zeroize the Windows process heap buffer before freeing!
            zeroize::Zeroize::zeroize(slice);
            LocalFree(out_blob.pbData as *mut c_void);
            owned
        };

        Ok(plaintext)
    }
}

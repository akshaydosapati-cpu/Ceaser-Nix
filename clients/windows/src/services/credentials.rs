use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Vec<u8>);

impl Secret {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialError {
    Unavailable,
    Denied,
    Locked,
    InvalidAccount,
    Io,
}

pub trait CredentialStore {
    fn read(&self, account: &str) -> Result<Option<Secret>, CredentialError>;
    fn write(&mut self, account: &str, secret: Secret) -> Result<(), CredentialError>;
    fn delete(&mut self, account: &str) -> Result<(), CredentialError>;
    fn contains(&self, account: &str) -> Result<bool, CredentialError>;
}

#[derive(Default)]
pub struct InMemoryCredentialStore {
    secrets: HashMap<String, Vec<u8>>,
}

impl CredentialStore for InMemoryCredentialStore {
    fn read(&self, account: &str) -> Result<Option<Secret>, CredentialError> {
        validate_account(account)?;
        Ok(self.secrets.get(account).map(|bytes| Secret(bytes.clone())))
    }

    fn write(&mut self, account: &str, secret: Secret) -> Result<(), CredentialError> {
        validate_account(account)?;
        self.secrets.insert(account.to_string(), secret.expose().to_vec());
        Ok(())
    }

    fn delete(&mut self, account: &str) -> Result<(), CredentialError> {
        validate_account(account)?;
        self.secrets.remove(account);
        Ok(())
    }

    fn contains(&self, account: &str) -> Result<bool, CredentialError> {
        validate_account(account)?;
        Ok(self.secrets.contains_key(account))
    }
}

fn validate_account(account: &str) -> Result<(), CredentialError> {
    if account.trim().is_empty() || account.len() > 1024 {
        return Err(CredentialError::InvalidAccount);
    }
    Ok(())
}

fn account_filename(account: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in account.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}.credential")
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[cfg(windows)]
unsafe extern "system" {
    fn CryptProtectData(
        input: *const DataBlob,
        description: *const u16,
        entropy: *const std::ffi::c_void,
        reserved: *mut std::ffi::c_void,
        prompt: *mut std::ffi::c_void,
        flags: u32,
        output: *mut DataBlob,
    ) -> i32;
    fn CryptUnprotectData(
        input: *const DataBlob,
        description: *mut *mut u16,
        entropy: *const std::ffi::c_void,
        reserved: *mut std::ffi::c_void,
        prompt: *mut std::ffi::c_void,
        flags: u32,
        output: *mut DataBlob,
    ) -> i32;
    fn LocalFree(value: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}

#[cfg(windows)]
pub struct WindowsProtectedCredentialStore {
    directory: std::path::PathBuf,
}

#[cfg(windows)]
impl WindowsProtectedCredentialStore {
    pub fn for_current_user() -> Result<Self, CredentialError> {
        let local_app_data = std::env::var_os("LOCALAPPDATA").ok_or(CredentialError::Unavailable)?;
        let directory = std::path::PathBuf::from(local_app_data)
            .join("CEASER-NIX")
            .join("credentials");
        std::fs::create_dir_all(&directory).map_err(|_| CredentialError::Unavailable)?;
        Ok(Self { directory })
    }

    fn path(&self, account: &str) -> Result<std::path::PathBuf, CredentialError> {
        validate_account(account)?;
        Ok(self.directory.join(account_filename(account)))
    }
}

#[cfg(windows)]
impl CredentialStore for WindowsProtectedCredentialStore {
    fn read(&self, account: &str) -> Result<Option<Secret>, CredentialError> {
        let path = self.path(account)?;
        let encrypted = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(CredentialError::Io),
        };
        let mut input = DataBlob {
            cb_data: encrypted.len().try_into().map_err(|_| CredentialError::Io)?,
            pb_data: encrypted.as_ptr() as *mut u8,
        };
        let mut output = DataBlob::default();
        let ok = unsafe {
            CryptUnprotectData(
                &mut input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(CredentialError::Denied);
        }
        let bytes = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            let _ = LocalFree(output.pb_data as *mut std::ffi::c_void);
        }
        Ok(Some(Secret::new(bytes)))
    }

    fn write(&mut self, account: &str, secret: Secret) -> Result<(), CredentialError> {
        let path = self.path(account)?;
        let encrypted_path = path.with_extension("credential.tmp");
        let mut input = DataBlob {
            cb_data: secret.expose().len().try_into().map_err(|_| CredentialError::Io)?,
            pb_data: secret.expose().as_ptr() as *mut u8,
        };
        let mut output = DataBlob::default();
        let ok = unsafe {
            CryptProtectData(
                &mut input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(CredentialError::Denied);
        }
        let encrypted = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            let _ = LocalFree(output.pb_data as *mut std::ffi::c_void);
        }
        std::fs::write(&encrypted_path, encrypted).map_err(|_| CredentialError::Io)?;
        match std::fs::rename(&encrypted_path, &path) {
            Ok(()) => Ok(()),
            Err(_) => {
                let _ = std::fs::remove_file(&path);
                std::fs::rename(&encrypted_path, &path).map_err(|_| CredentialError::Io)
            }
        }
    }

    fn delete(&mut self, account: &str) -> Result<(), CredentialError> {
        let path = self.path(account)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(CredentialError::Io),
        }
    }

    fn contains(&self, account: &str) -> Result<bool, CredentialError> {
        Ok(self.path(account)?.is_file())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_store_cruds_and_redacts_debug() {
        let mut store = InMemoryCredentialStore::default();
        assert!(!store.contains("provider").unwrap());
        store.write("provider", Secret::new(b"top-secret")).unwrap();
        assert!(store.contains("provider").unwrap());
        assert_eq!(store.read("provider").unwrap().unwrap().expose(), b"top-secret");
        assert_eq!(format!("{:?}", Secret::new(b"x")), "Secret([REDACTED])");
        store.delete("provider").unwrap();
        assert!(!store.contains("provider").unwrap());
    }

    #[test]
    fn account_validation_fails_closed() {
        let store = InMemoryCredentialStore::default();
        assert_eq!(store.read(""), Err(CredentialError::InvalidAccount));
    }
}

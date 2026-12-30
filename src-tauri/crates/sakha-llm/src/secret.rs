// Penyimpanan secret di OS Keychain untuk koneksi AI.
// secret_ref berformat sakha:<connection_id> (SCHEMA.md Section 1).
// Backend Windows: Windows Credential Manager via keyring-core +
// windows-native-keyring-store (hanya target Windows).

use keyring_core::Entry;

/// Referensi secret untuk sebuah koneksi AI, sesuai konvensi SCHEMA.md §1.
pub fn secret_ref(connection_id: &str) -> String {
    format!("sakha:{}", connection_id)
}

/// Inisialisasi default credential store sekali saja, tanpa unwrap/expect.
/// Hanya dijalankan pada target Windows; di platform lain operasi akan
/// menghasilkan SecretError::Platform("no default store").
fn ensure_default_store() {
    #[cfg(target_os = "windows")]
    fn init_windows() {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            if let Ok(store) = windows_native_keyring_store::Store::new() {
                keyring_core::set_default_store(store);
            }
        });
    }

    #[cfg(not(target_os = "windows"))]
    fn init_windows() {}

    init_windows();
}

/// Simpan secret (berupa bytes) ke OS Keychain untuk `connection_id`.
pub fn set_secret(connection_id: &str, secret: &[u8]) -> Result<(), SecretError> {
    ensure_default_store();
    let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
    entry.set_secret(secret).map_err(SecretError::from)
}

/// Ambil secret (berupa bytes) dari OS Keychain untuk `connection_id`.
pub fn get_secret(connection_id: &str) -> Result<Vec<u8>, SecretError> {
    ensure_default_store();
    let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
    entry.get_secret().map_err(SecretError::from)
}

/// Hapus secret dari OS Keychain untuk `connection_id`.
pub fn delete_secret(connection_id: &str) -> Result<(), SecretError> {
    ensure_default_store();
    let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
    entry.delete_credential().map_err(SecretError::from)
}

/// Simpan secret berupa string (API key / password) ke OS Keychain.
pub fn set_password(connection_id: &str, password: &str) -> Result<(), SecretError> {
    set_secret(connection_id, password.as_bytes())
}

/// Ambil secret berupa string (API key / password) dari OS Keychain.
pub fn get_password(connection_id: &str) -> Result<String, SecretError> {
    let bytes = get_secret(connection_id)?;
    String::from_utf8(bytes).map_err(SecretError::from_utf8)
}

/// Kesalahan operasi secret. Tidak pernah menyertakan nilai secret itu sendiri
/// dalam pesan atau output Debug, agar tidak bocor ke log.
#[derive(Debug)]
pub enum SecretError {
    /// Secret tidak ditemukan di keychain.
    NoEntry,
    /// Lebih dari satu credential cocok (ambiguous).
    Ambiguous,
    /// Kesalahan platform (dibungkus, tanpa detail secret).
    Platform(String),
    /// Kesalahan lain (mis. konversi UTF-8).
    Other(String),
}

impl From<keyring_core::Error> for SecretError {
    fn from(err: keyring_core::Error) -> Self {
        match err {
            keyring_core::Error::NoEntry => SecretError::NoEntry,
            keyring_core::Error::Ambiguous(_) => SecretError::Ambiguous,
            keyring_core::Error::PlatformFailure(err) => {
                SecretError::Platform(format!("platform failure: {err}"))
            }
            keyring_core::Error::NoStorageAccess(err) => {
                SecretError::Platform(format!("no storage access: {err}"))
            }
            keyring_core::Error::BadEncoding(_) => {
                SecretError::Platform("bad encoding".to_string())
            }
            keyring_core::Error::BadDataFormat(_, _) => {
                SecretError::Platform("bad data format".to_string())
            }
            keyring_core::Error::BadStoreFormat(msg) => {
                SecretError::Platform(format!("bad store format: {msg}"))
            }
            keyring_core::Error::TooLong(name, len) => {
                SecretError::Platform(format!("attribute '{name}' too long: {len}"))
            }
            keyring_core::Error::Invalid(attr, reason) => {
                SecretError::Platform(format!("invalid attribute '{attr}': {reason}"))
            }
            keyring_core::Error::NoDefaultStore => {
                SecretError::Platform("no default store".to_string())
            }
            keyring_core::Error::NotSupportedByStore(msg) => {
                SecretError::Platform(format!("not supported by store: {msg}"))
            }
            _ => SecretError::Platform("unknown keyring error".to_string()),
        }
    }
}

impl SecretError {
    fn from_utf8(err: std::string::FromUtf8Error) -> Self {
        SecretError::Other(format!("invalid utf8: {err}"))
    }
}

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SecretError::NoEntry => write!(f, "secret tidak ditemukan di keychain"),
            SecretError::Ambiguous => write!(f, "secret ambiguous di keychain"),
            SecretError::Platform(msg) => write!(f, "kesalahan platform keychain: {msg}"),
            SecretError::Other(msg) => write!(f, "kesalahan secret: {msg}"),
        }
    }
}

impl std::error::Error for SecretError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// RAII guard: membersihkan entry test saat guard di-drop, termasuk
    /// saat assertion dalam test panic.
    struct TestEntryGuard {
        connection_id: String,
    }

    impl Drop for TestEntryGuard {
        fn drop(&mut self) {
            let _ = delete_secret(&self.connection_id);
        }
    }

    fn test_connection_id(suffix: &str) -> String {
        format!("sakha_test_conn_keychain_{suffix}")
    }

    const TEST_SECRET: &[u8] = b"test-secret-value-do-not-use-in-production";

    #[test]
    fn set_and_get_secret() {
        let connection_id = test_connection_id("set_get");
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = set_secret(&connection_id, TEST_SECRET);
        assert!(
            result.is_ok(),
            "set_secret harus berhasil: {:?}",
            result.err()
        );

        let got = get_secret(&connection_id);
        assert!(got.is_ok(), "get_secret harus berhasil: {:?}", got.err());
        assert_eq!(got.unwrap(), TEST_SECRET.to_vec());
    }

    #[test]
    fn get_missing_secret_returns_noentry() {
        let connection_id = test_connection_id("missing");
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = get_secret(&connection_id);
        assert!(matches!(result, Err(SecretError::NoEntry)));
    }

    #[test]
    fn set_password_and_get_password() {
        let connection_id = test_connection_id("password");
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let password = "test-api-key-value";
        let result = set_password(&connection_id, password);
        assert!(
            result.is_ok(),
            "set_password harus berhasil: {:?}",
            result.err()
        );

        let got = get_password(&connection_id);
        assert!(got.is_ok(), "get_password harus berhasil: {:?}", got.err());
        assert_eq!(got.unwrap(), password);
    }

    #[test]
    fn secret_ref_format() {
        assert_eq!(secret_ref("conn_nvidia_free"), "sakha:conn_nvidia_free");
    }

    #[test]
    fn delete_nonexistent_is_noentry() {
        let connection_id = test_connection_id("delete_missing");
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = delete_secret(&connection_id);
        assert!(matches!(result, Err(SecretError::NoEntry)));
    }

    #[test]
    fn secret_error_debug_does_not_leak_secret() {
        // Konstruksi SecretError tanpa secret asli, pastikan Debug aman.
        let err = SecretError::NoEntry;
        let debug = format!("{err:?}");
        assert!(!debug.contains("test-secret"));
        assert!(!debug.contains("api-key"));
    }
}

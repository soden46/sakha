// Penyimpanan secret di OS Keychain untuk koneksi AI.
// secret_ref berformat sakha:<connection_id> (SCHEMA.md Section 1).
// Backend Windows: Windows Credential Manager via keyring-core +
// windows-native-keyring-store (hanya target Windows).

use keyring_core::Entry;

const SECRET_REF_PREFIX: &str = "sakha:";

/// Referensi secret untuk sebuah koneksi AI, sesuai konvensi SCHEMA.md §1.
pub fn secret_ref(connection_id: &str) -> String {
    format!("{SECRET_REF_PREFIX}{connection_id}")
}

/// Ekstrak connection_id dari secret_ref.
/// Tolak prefix yang salah atau connection_id kosong dengan error khusus.
fn parse_secret_ref(secret_ref: &str) -> Result<&str, SecretError> {
    let connection_id = secret_ref.strip_prefix(SECRET_REF_PREFIX).ok_or_else(|| {
        SecretError::Other(format!(
            "secret_ref harus diawali dengan '{SECRET_REF_PREFIX}'"
        ))
    })?;
    if connection_id.is_empty() {
        return Err(SecretError::Other(
            "connection_id tidak boleh kosong".to_string(),
        ));
    }
    Ok(connection_id)
}

/// Hasil inisialisasi default credential store, disimpan sekali saja.
/// Kesalahan inisialisasi disimpan dan disebarkan sebagai SecretError.
static DEFAULT_STORE: std::sync::OnceLock<Result<(), SecretError>> = std::sync::OnceLock::new();

/// Mutex untuk menyerealisasi operasi set/get/delete pada keychain.
static OPERATION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Jalankan f dengan hold pada OPERATION_LOCK.
/// Lock yang poisoned ditangani tanpa unwrap/expect.
fn with_lock<F, R>(f: F) -> Result<R, SecretError>
where
    F: FnOnce() -> Result<R, SecretError>,
{
    let _guard = match OPERATION_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f()
}

/// Pastikan default credential store sudah diinisialisasi (sekali saja).
fn ensure_default_store() -> Result<(), SecretError> {
    DEFAULT_STORE.get_or_init(init_default_store).clone()
}

#[cfg(target_os = "windows")]
fn init_default_store() -> Result<(), SecretError> {
    match windows_native_keyring_store::Store::new() {
        Ok(store) => {
            keyring_core::set_default_store(store);
            Ok(())
        }
        Err(e) => Err(SecretError::Platform(format!(
            "tidak dapat membuat store Windows: {e}"
        ))),
    }
}

#[cfg(not(target_os = "windows"))]
fn init_default_store() -> Result<(), SecretError> {
    Err(SecretError::Platform(
        "tidak ada default store untuk platform ini".to_string(),
    ))
}

/// Simpan secret (berupa bytes) ke OS Keychain untuk `secret_ref`.
pub fn set_secret(secret_ref: &str, secret: &[u8]) -> Result<(), SecretError> {
    with_lock(|| {
        ensure_default_store()?;
        let connection_id = parse_secret_ref(secret_ref)?;
        let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
        entry.set_secret(secret).map_err(SecretError::from)
    })
}

/// Ambil secret (berupa bytes) dari OS Keychain untuk `secret_ref`.
pub fn get_secret(secret_ref: &str) -> Result<Vec<u8>, SecretError> {
    with_lock(|| {
        ensure_default_store()?;
        let connection_id = parse_secret_ref(secret_ref)?;
        let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
        entry.get_secret().map_err(SecretError::from)
    })
}

/// Hapus secret dari OS Keychain untuk `secret_ref`.
pub fn delete_secret(secret_ref: &str) -> Result<(), SecretError> {
    with_lock(|| {
        ensure_default_store()?;
        let connection_id = parse_secret_ref(secret_ref)?;
        let entry = Entry::new("sakha", connection_id).map_err(SecretError::from)?;
        entry.delete_credential().map_err(SecretError::from)
    })
}

/// Simpan secret berupa string (API key / password) ke OS Keychain.
pub fn set_password(secret_ref: &str, password: &str) -> Result<(), SecretError> {
    set_secret(secret_ref, password.as_bytes())
}

/// Ambil secret berupa string (API key / password) dari OS Keychain.
pub fn get_password(secret_ref: &str) -> Result<String, SecretError> {
    let bytes = get_secret(secret_ref)?;
    String::from_utf8(bytes).map_err(SecretError::from_utf8)
}

/// Kesalahan operasi secret. Tidak pernah menyertakan nilai secret itu sendiri
/// dalam pesan atau output Debug, agar tidak bocor ke log.
#[derive(Debug, Clone)]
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
            let _ = delete_secret(&secret_ref(&self.connection_id));
        }
    }

    fn test_connection_id(suffix: &str) -> String {
        format!("sakha_test_conn_keychain_{suffix}")
    }

    const TEST_SECRET: &[u8] = b"test-secret-value-do-not-use-in-production";

    #[test]
    fn set_and_get_secret() {
        let connection_id = test_connection_id("set_get");
        let secret_ref = secret_ref(&connection_id);
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = set_secret(&secret_ref, TEST_SECRET);
        assert!(
            result.is_ok(),
            "set_secret harus berhasil: {:?}",
            result.err()
        );

        let got = get_secret(&secret_ref);
        assert!(got.is_ok(), "get_secret harus berhasil: {:?}", got.err());
        assert_eq!(got.unwrap(), TEST_SECRET.to_vec());
    }

    #[test]
    fn get_missing_secret_returns_noentry() {
        let connection_id = test_connection_id("missing");
        let secret_ref = secret_ref(&connection_id);
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = get_secret(&secret_ref);
        assert!(matches!(result, Err(SecretError::NoEntry)));
    }

    #[test]
    fn set_password_and_get_password() {
        let connection_id = test_connection_id("password");
        let secret_ref = secret_ref(&connection_id);
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let password = "test-api-key-value";
        let result = set_password(&secret_ref, password);
        assert!(
            result.is_ok(),
            "set_password harus berhasil: {:?}",
            result.err()
        );

        let got = get_password(&secret_ref);
        assert!(got.is_ok(), "get_password harus berhasil: {:?}", got.err());
        assert_eq!(got.unwrap(), password);
    }

    #[test]
    fn secret_ref_format() {
        assert_eq!(secret_ref("conn_nvidia_free"), "sakha:conn_nvidia_free");
    }

    #[test]
    fn reject_wrong_prefix() {
        let result = set_secret("lain:conn", TEST_SECRET);
        assert!(matches!(
            result,
            Err(SecretError::Other(msg)) if msg.contains("sakha:")
        ));
    }

    #[test]
    fn reject_empty_connection_id() {
        let result = set_secret("sakha:", TEST_SECRET);
        assert!(matches!(
            result,
            Err(SecretError::Other(msg)) if msg.contains("kosong")
        ));
    }

    #[test]
    fn delete_nonexistent_is_noentry() {
        let connection_id = test_connection_id("delete_missing");
        let secret_ref = secret_ref(&connection_id);
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        let result = delete_secret(&secret_ref);
        assert!(matches!(result, Err(SecretError::NoEntry)));
    }

    #[test]
    fn get_password_non_utf8_does_not_leak() {
        let connection_id = test_connection_id("non_utf8_leak");
        let secret_ref = secret_ref(&connection_id);
        let _guard = TestEntryGuard {
            connection_id: connection_id.clone(),
        };

        // Bytes non-UTF-8 dengan penanda unik
        let marker: &[u8] = b"MARKER_UNIQUE_12345";
        let mut non_utf8: Vec<u8> = vec![0x80, 0x81, 0x82];
        non_utf8.extend_from_slice(marker);
        non_utf8.extend_from_slice(&[0x83, 0x84, 0x85]);

        assert!(set_secret(&secret_ref, &non_utf8).is_ok());

        let err = get_password(&secret_ref).unwrap_err();

        let display = format!("{err}");
        let debug = format!("{err:?}");

        // Penanda tidak boleh muncul dalam Display atau Debug
        assert!(
            !display.contains("MARKER_UNIQUE_12345"),
            "Display mencakup penanda: {display}"
        );
        assert!(
            !debug.contains("MARKER_UNIQUE_12345"),
            "Debug mencakup penanda: {debug}"
        );

        // Nilai byte individual tidak boleh muncul sebagai heksadesimal
        for &b in &non_utf8 {
            let hex = format!("{b:02x}");
            assert!(
                !display.contains(&hex),
                "Display mencakup byte {b:02x}: {display}"
            );
            assert!(
                !debug.contains(&hex),
                "Debug mencakup byte {b:02x}: {debug}"
            );
        }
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

//! Integration test: config file save/load on the real filesystem.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct UserConfig {
    language: String,
    mode: String,
    animate: bool,
}

#[test]
fn save_then_load_creates_parent_dirs_and_roundtrips() {
    let dir: PathBuf = std::env::temp_dir().join("hash-core-it-config");
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("nested").join("user.toml");

    let cfg = UserConfig {
        language: "zh_CN".into(),
        mode: "light".into(),
        animate: false,
    };

    hash_core::config::save(&path, &cfg).expect("save config");
    let loaded: UserConfig = hash_core::config::load(&path).expect("load config");
    assert_eq!(loaded, cfg);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_missing_file_returns_config_not_found() {
    let path = std::env::temp_dir().join("hash-core-it-missing.toml");
    let _ = std::fs::remove_file(&path);
    let err = hash_core::config::load::<UserConfig>(&path).unwrap_err();
    assert!(matches!(err, hash_core::Error::ConfigNotFound(_)));
}

#[test]
fn corrupted_config_returns_parse_error_not_panic() {
    let dir: PathBuf = std::env::temp_dir().join("hash-core-it-corrupt");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("user.toml");
    std::fs::write(&path, "language = [broken").unwrap();
    let err = hash_core::config::load::<UserConfig>(&path).unwrap_err();
    assert!(matches!(err, hash_core::Error::TomlParse(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_field_type_returns_parse_error() {
    let dir: PathBuf = std::env::temp_dir().join("hash-core-it-wrongtype");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("user.toml");
    std::fs::write(&path, "language = 1\nmode = 2\nanimate = 3").unwrap();
    let err = hash_core::config::load::<UserConfig>(&path).unwrap_err();
    assert!(matches!(err, hash_core::Error::TomlParse(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn unreadable_config_returns_io_error() {
    use std::os::unix::fs::PermissionsExt;
    // Root ignores permission bits; skip the assertion when running as root.
    if unsafe { libc_geteuid() } == 0 {
        return;
    }
    let dir: PathBuf = std::env::temp_dir().join("hash-core-it-perm");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("user.toml");
    std::fs::write(&path, "language = 'zh'\nmode = 'dark'\nanimate = true").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = hash_core::config::load::<UserConfig>(&path);
    // Restore permissions before asserting so cleanup always works.
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    assert!(matches!(result, Err(hash_core::Error::Io(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
fn libc_geteuid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    unsafe { geteuid() }
}

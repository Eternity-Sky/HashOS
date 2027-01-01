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

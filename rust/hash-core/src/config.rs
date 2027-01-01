//! TOML configuration helpers.
//!
//! Every HashOS component stores user configuration as TOML under
//! `$XDG_CONFIG_HOME/hashos/`. These helpers keep load/save behavior
//! consistent (UTF-8, pretty output, parent directory creation).

use crate::error::{Error, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Parse a TOML document from a string.
pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T> {
    Ok(toml::from_str(text)?)
}

/// Serialize a value to a TOML document string.
pub fn to_string<T: Serialize>(value: &T) -> Result<String> {
    Ok(toml::to_string_pretty(value)?)
}

/// Load and parse a TOML file.
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    if !path.exists() {
        return Err(Error::ConfigNotFound(path.to_path_buf()));
    }
    let text = fs::read_to_string(path)?;
    from_str(&text)
}

/// Serialize a value and write it to `path`, creating parent directories.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = to_string(value)?;
    fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Demo {
        name: String,
        scale: u32,
    }

    #[test]
    fn roundtrip_string() {
        let value = Demo {
            name: "hash".into(),
            scale: 2,
        };
        let text = to_string(&value).unwrap();
        let parsed: Demo = from_str(&text).unwrap();
        assert_eq!(parsed, value);
    }

    #[test]
    fn parse_error_is_reported() {
        let err = from_str::<Demo>("not = [valid").unwrap_err();
        assert!(matches!(err, Error::TomlParse(_)));
    }

    #[test]
    fn missing_file_is_config_not_found() {
        let path = std::env::temp_dir().join("hash-core-definitely-missing.toml");
        let _ = fs::remove_file(&path);
        let err = load::<Demo>(&path).unwrap_err();
        assert!(matches!(err, Error::ConfigNotFound(_)));
    }
}

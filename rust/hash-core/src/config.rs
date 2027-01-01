//! TOML configuration helpers.
//!
//! Every HashOS component stores user configuration as TOML under
//! `$XDG_CONFIG_HOME/hashos/`. These helpers keep load/save behavior
//! consistent (UTF-8, pretty output, parent directory creation, atomic
//! replace on POSIX).

use crate::error::{Error, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fs;
use std::io::Write;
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
///
/// The write goes to a temporary file in the same directory and is then
/// renamed over `path`, so an interrupted write cannot leave a truncated
/// configuration file on POSIX systems.
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = to_string(value)?;
    let tmp = temp_path(path);
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        // On some platforms rename cannot replace an existing file.
        let _ = fs::remove_file(&tmp);
        if path.exists() {
            fs::write(path, text)?;
        } else {
            return Err(err.into());
        }
    }
    Ok(())
}

fn temp_path(path: &Path) -> std::path::PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "config.toml".into());
    name.push(format!(".tmp.{}", std::process::id()));
    path.with_file_name(name)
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

    #[test]
    fn save_overwrites_existing_file_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("hash-core-save-{}", std::process::id()));
        let path = dir.join("config.toml");
        let first = Demo {
            name: "one".into(),
            scale: 1,
        };
        let second = Demo {
            name: "two".into(),
            scale: 2,
        };
        save(&path, &first).unwrap();
        save(&path, &second).unwrap();
        let loaded: Demo = load(&path).unwrap();
        assert_eq!(loaded, second);
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}

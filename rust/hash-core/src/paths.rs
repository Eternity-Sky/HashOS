//! XDG base directory helpers.
//!
//! Pure functions resolve paths from an injected environment lookup so
//! they can be tested without touching process-wide environment state.

use crate::error::{Error, Result};
use std::path::PathBuf;

/// Environment lookup abstraction used for testability.
pub type EnvLookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

/// Resolve `$XDG_CONFIG_HOME`, falling back to `<home>/.config`.
pub fn config_home_with(env: EnvLookup<'_>) -> Result<PathBuf> {
    xdg_or_home(env, "XDG_CONFIG_HOME", ".config")
}

/// Resolve `$XDG_DATA_HOME`, falling back to `<home>/.local/share`.
pub fn data_home_with(env: EnvLookup<'_>) -> Result<PathBuf> {
    xdg_or_home(env, "XDG_DATA_HOME", ".local/share")
}

/// Resolve `$XDG_CACHE_HOME`, falling back to `<home>/.cache`.
pub fn cache_home_with(env: EnvLookup<'_>) -> Result<PathBuf> {
    xdg_or_home(env, "XDG_CACHE_HOME", ".cache")
}

fn xdg_or_home(env: EnvLookup<'_>, xdg_var: &str, home_suffix: &str) -> Result<PathBuf> {
    if let Some(dir) = non_empty(env(xdg_var)) {
        return Ok(PathBuf::from(dir));
    }
    let home = non_empty(env("HOME")).ok_or(Error::MissingEnv("HOME"))?;
    Ok(PathBuf::from(home).join(home_suffix))
}

/// HashOS user configuration directory (`$XDG_CONFIG_HOME/hashos`).
pub fn config_dir() -> Result<PathBuf> {
    Ok(config_home_with(&|key| std::env::var(key).ok())?.join("hashos"))
}

/// HashOS user data directory (`$XDG_DATA_HOME/hashos`).
pub fn data_dir() -> Result<PathBuf> {
    Ok(data_home_with(&|key| std::env::var(key).ok())?.join("hashos"))
}

/// HashOS user cache directory (`$XDG_CACHE_HOME/hashos`).
pub fn cache_dir() -> Result<PathBuf> {
    Ok(cache_home_with(&|key| std::env::var(key).ok())?.join("hashos"))
}

/// HashOS user theme directory (`$XDG_DATA_HOME/hashos/themes`).
pub fn user_themes_dir() -> Result<PathBuf> {
    Ok(data_dir()?.join("themes"))
}

/// System theme directory.
pub fn system_themes_dir() -> PathBuf {
    PathBuf::from("/usr/share/hashos/themes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_string())
        }
    }

    #[test]
    fn respects_xdg_variable() {
        let e = env(&[("XDG_CONFIG_HOME", "/custom/cfg"), ("HOME", "/home/u")]);
        assert_eq!(config_home_with(&e).unwrap(), PathBuf::from("/custom/cfg"));
    }

    #[test]
    fn falls_back_to_home() {
        let e = env(&[("HOME", "/home/u")]);
        assert_eq!(
            config_home_with(&e).unwrap(),
            PathBuf::from("/home/u/.config")
        );
        assert_eq!(
            data_home_with(&e).unwrap(),
            PathBuf::from("/home/u/.local/share")
        );
        assert_eq!(
            cache_home_with(&e).unwrap(),
            PathBuf::from("/home/u/.cache")
        );
    }

    #[test]
    fn empty_xdg_value_falls_back() {
        let e = env(&[("XDG_CONFIG_HOME", "   "), ("HOME", "/home/u")]);
        assert_eq!(
            config_home_with(&e).unwrap(),
            PathBuf::from("/home/u/.config")
        );
    }

    #[test]
    fn missing_home_is_an_error() {
        let e = env(&[]);
        assert!(matches!(
            config_home_with(&e),
            Err(Error::MissingEnv("HOME"))
        ));
    }
}

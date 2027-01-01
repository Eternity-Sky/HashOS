//! HashOS design token system.
//!
//! HashTheme is the shared theme API, token model and data format used by
//! every HashOS application. It is **not** a Wayland protocol: components
//! read theme data through this crate's public API.
//!
//! Built-in themes live in `themes/*.toml` and are compiled in via
//! `include_str!`. Loading user themes from disk is supported through
//! [`load_theme`] / [`load_theme_dir`].

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Embedded built-in dark theme data.
pub const HASH_DARK_TOML: &str = include_str!("../themes/hash-dark.toml");
/// Embedded built-in light theme data.
pub const HASH_LIGHT_TOML: &str = include_str!("../themes/hash-light.toml");

/// Theme parsing/serialization error.
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    /// I/O error while reading or writing a theme file.
    #[error("theme I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Invalid TOML or invalid token value.
    #[error("invalid theme data: {0}")]
    Parse(#[from] toml::de::Error),
    /// Serialization error.
    #[error("cannot serialize theme: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// Token values are internally inconsistent.
    #[error("invalid theme: {0}")]
    Invalid(String),
}

/// sRGB color channel values, 0-255.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Convert to `#RRGGBB` hex string.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// Core palette tokens shared by all HashOS UI components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_alt: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub accent: Rgb,
    pub accent_foreground: Rgb,
    pub border: Rgb,
    pub error: Rgb,
}

/// Spacing scale in logical pixels, 4pt base grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    pub xs: u32,
    pub sm: u32,
    pub md: u32,
    pub lg: u32,
    pub xl: u32,
}

/// Corner radius tokens in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Radii {
    pub sm: u32,
    pub md: u32,
    pub lg: u32,
    pub full: u32,
}

/// Animation durations in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub fast_ms: u32,
    pub normal_ms: u32,
    pub slow_ms: u32,
}

/// A complete HashOS theme.
///
/// Unknown fields are rejected so typos in user theme files fail loudly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    pub palette: Palette,
    pub spacing: Spacing,
    pub radii: Radii,
    pub motion: Motion,
}

impl Theme {
    /// Check token invariants (spacing grid, motion order, name).
    pub fn validate(&self) -> Result<(), ThemeError> {
        if self.name.trim().is_empty() {
            return Err(ThemeError::Invalid("theme name is empty".into()));
        }
        for (label, v) in [
            ("spacing.xs", self.spacing.xs),
            ("spacing.sm", self.spacing.sm),
            ("spacing.md", self.spacing.md),
            ("spacing.lg", self.spacing.lg),
            ("spacing.xl", self.spacing.xl),
        ] {
            if v % 4 != 0 {
                return Err(ThemeError::Invalid(format!(
                    "{label} value {v} is off the 4pt grid"
                )));
            }
        }
        let m = self.motion;
        if !(m.fast_ms < m.normal_ms && m.normal_ms < m.slow_ms) {
            return Err(ThemeError::Invalid(
                "motion durations must be fast < normal < slow".into(),
            ));
        }
        Ok(())
    }

    /// Serialize this theme to a TOML document.
    pub fn to_toml_string(&self) -> Result<String, ThemeError> {
        Ok(toml::to_string_pretty(self)?)
    }
}

/// Parse a theme from TOML text and validate it.
pub fn from_toml_str(text: &str) -> Result<Theme, ThemeError> {
    let theme: Theme = toml::from_str(text)?;
    theme.validate()?;
    Ok(theme)
}

/// Parse a theme from bytes (file content).
pub fn from_toml_slice(bytes: &[u8]) -> Result<Theme, ThemeError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| ThemeError::Invalid(format!("theme file is not UTF-8: {e}")))?;
    from_toml_str(text)
}

/// Load a theme from a TOML file on disk.
pub fn load_theme(path: &Path) -> Result<Theme, ThemeError> {
    let bytes = std::fs::read(path)?;
    from_toml_slice(&bytes)
}

/// Save a theme to a TOML file, creating parent directories.
///
/// The data is written to a temporary file and renamed over `path` so an
/// interrupted write cannot leave a truncated theme file.
pub fn save_theme(path: &Path, theme: &Theme) -> Result<(), ThemeError> {
    theme.validate()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = theme.to_toml_string()?;
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "theme.toml".into());
    name.push(format!(".tmp.{}", std::process::id()));
    let tmp = path.with_file_name(name);
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        if path.exists() {
            std::fs::write(path, text)?;
        } else {
            return Err(err.into());
        }
    }
    Ok(())
}

/// Load all `*.toml` themes from a directory, sorted by file name.
///
/// The whole directory load fails on the first invalid file. Use
/// [`load_theme`] directly when you want to handle each file separately.
pub fn load_theme_dir(dir: &Path) -> Result<Vec<Theme>, ThemeError> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("toml"))
        .collect();
    files.sort();
    files.iter().map(|p| load_theme(p)).collect()
}

/// Built-in dark theme (Hash Dark, the default).
pub fn dark_theme() -> Theme {
    from_toml_str(HASH_DARK_TOML).expect("embedded hash-dark.toml must be valid")
}

/// Built-in light theme (Hash Light).
pub fn light_theme() -> Theme {
    from_toml_str(HASH_LIGHT_TOML).expect("embedded hash-light.toml must be valid")
}

/// All built-in themes.
pub fn builtin_themes() -> Vec<Theme> {
    vec![dark_theme(), light_theme()]
}

/// Resolve a theme by name.
pub fn theme_by_name(name: &str) -> Option<Theme> {
    builtin_themes().into_iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_theme_is_dark() {
        let t = dark_theme();
        assert!(t.dark);
        assert_eq!(t.name, "hash-dark");
    }

    #[test]
    fn light_theme_is_light() {
        let t = light_theme();
        assert!(!t.dark);
        assert_eq!(t.name, "hash-light");
    }

    #[test]
    fn builtin_themes_are_unique_and_valid() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 2);
        assert_ne!(themes[0].name, themes[1].name);
        for t in &themes {
            t.validate().expect("builtin theme must validate");
        }
    }

    #[test]
    fn theme_by_name_resolves() {
        assert!(theme_by_name("hash-dark").is_some());
        assert!(theme_by_name("hash-light").is_some());
        assert!(theme_by_name("nonexistent").is_none());
    }

    #[test]
    fn spacing_follows_4pt_grid() {
        let s = dark_theme().spacing;
        for v in [s.xs, s.sm, s.md, s.lg, s.xl] {
            assert_eq!(v % 4, 0, "spacing value {v} off 4pt grid");
        }
    }

    #[test]
    fn motion_durations_are_ordered() {
        let m = dark_theme().motion;
        assert!(m.fast_ms < m.normal_ms);
        assert!(m.normal_ms < m.slow_ms);
    }

    #[test]
    fn toml_roundtrip_preserves_theme() {
        for theme in builtin_themes() {
            let text = theme.to_toml_string().expect("serialize theme");
            let parsed = from_toml_str(&text).expect("parse theme");
            assert_eq!(parsed, theme);
        }
    }

    #[test]
    fn rejects_off_grid_spacing() {
        let mut t = dark_theme();
        t.spacing.md = 13;
        let err = t.validate().unwrap_err();
        assert!(matches!(err, ThemeError::Invalid(_)));
    }

    #[test]
    fn rgb_to_hex_is_uppercase() {
        assert_eq!(Rgb::new(0x0a, 0xbc, 0xde).to_hex(), "#0ABCDE");
    }

    #[test]
    fn rejects_unknown_field() {
        let text = format!("{}\nunknown_token = 1\n", HASH_DARK_TOML);
        let err = from_toml_str(&text).unwrap_err();
        assert!(matches!(err, ThemeError::Parse(_)));
    }

    #[test]
    fn rejects_missing_field() {
        let text = HASH_DARK_TOML.replace("normal_ms = 200", "");
        let err = from_toml_str(&text).unwrap_err();
        assert!(matches!(err, ThemeError::Parse(_)));
    }

    #[test]
    fn rejects_invalid_utf8_bytes() {
        let err = from_toml_slice(&[0xff, 0xfe]).unwrap_err();
        assert!(matches!(err, ThemeError::Invalid(_)));
    }

    #[test]
    fn rejects_out_of_order_motion() {
        let mut t = dark_theme();
        t.motion.normal_ms = 50;
        assert!(matches!(t.validate(), Err(ThemeError::Invalid(_))));
    }

    #[test]
    fn rejects_empty_name() {
        let mut t = dark_theme();
        t.name = "  ".into();
        assert!(matches!(t.validate(), Err(ThemeError::Invalid(_))));
    }

    #[test]
    fn missing_theme_file_is_io_error() {
        let path = std::env::temp_dir().join("hash-theme-missing-theme.toml");
        let _ = std::fs::remove_file(&path);
        let err = load_theme(&path).unwrap_err();
        assert!(matches!(err, ThemeError::Io(_)));
    }

    #[test]
    fn load_save_dir_roundtrip_ignores_non_toml() {
        let dir = std::env::temp_dir().join(format!("hash-theme-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        save_theme(&dir.join("hash-dark.toml"), &dark_theme()).unwrap();
        save_theme(&dir.join("hash-light.toml"), &light_theme()).unwrap();
        std::fs::write(dir.join("README.txt"), "not a theme").unwrap();
        let themes = load_theme_dir(&dir).unwrap();
        assert_eq!(themes.len(), 2);
        assert_eq!(themes[0].name, "hash-dark");
        assert_eq!(themes[1].name, "hash-light");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_file_in_dir_fails_load() {
        let dir = std::env::temp_dir().join(format!("hash-theme-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bad.toml"), "name = [broken").unwrap();
        let err = load_theme_dir(&dir).unwrap_err();
        assert!(matches!(err, ThemeError::Parse(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

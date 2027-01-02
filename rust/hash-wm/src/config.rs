//! HashWM configuration.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Configuration error.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("invalid config: {0}")]
    Invalid(String),
}

/// Top-level compositor configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WmConfig {
    /// Default toplevel width in logical pixels.
    pub window_width: i32,
    /// Default toplevel height in logical pixels.
    pub window_height: i32,
    /// Gap between the output edge and the first window.
    pub gap: i32,
    /// Cascade offset between new windows.
    pub cascade: i32,
    /// Pixels moved by a Super+Left/Right shortcut.
    pub move_step: i32,
    /// Background clear color in `#RRGGBB` form.
    pub background: String,
    /// XKB layout for the seat keyboard.
    pub keyboard_layout: String,
}

impl Default for WmConfig {
    fn default() -> Self {
        Self {
            window_width: 720,
            window_height: 480,
            gap: 24,
            cascade: 28,
            move_step: 40,
            background: "#1b1d23".into(),
            keyboard_layout: "us".into(),
        }
    }
}

impl WmConfig {
    /// Parse and validate TOML text.
    pub fn from_toml_str(text: &str) -> Result<Self, ConfigError> {
        let cfg: WmConfig = toml::from_str(text)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Load from `path`; returns the defaults when the file is missing.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        Self::from_toml_str(&text)
    }

    /// Validate dimensions and colors.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.window_width < 160 || self.window_height < 120 {
            return Err(ConfigError::Invalid(
                "window_width/window_height are too small".into(),
            ));
        }
        if !(240..=16384).contains(&self.window_width)
            || !(180..=16384).contains(&self.window_height)
        {
            return Err(ConfigError::Invalid("window size out of range".into()));
        }
        if self.gap < 0 || self.cascade < 0 || self.move_step <= 0 || self.move_step > 2000 {
            return Err(ConfigError::Invalid(
                "gap/cascade/move_step out of range".into(),
            ));
        }
        parse_hex_color(&self.background)?;
        if self.keyboard_layout.trim().is_empty() {
            return Err(ConfigError::Invalid("keyboard_layout is empty".into()));
        }
        Ok(())
    }

    /// Clear color as RGBA floats in 0.0..=1.0.
    pub fn clear_color(&self) -> [f32; 4] {
        let [r, g, b] = parse_hex_color(&self.background).unwrap_or([27, 29, 35]);
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
    }
}

/// Parse `#RRGGBB` into RGB bytes.
pub fn parse_hex_color(text: &str) -> Result<[u8; 3], ConfigError> {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 {
        return Err(ConfigError::Invalid(format!(
            "background must be #RRGGBB, got {text:?}"
        )));
    }
    let parse = |i: usize| {
        u8::from_str_radix(&s[i..i + 2], 16)
            .map_err(|_| ConfigError::Invalid(format!("invalid hex color {text:?}")))
    };
    Ok([parse(0)?, parse(2)?, parse(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let cfg = WmConfig::default();
        cfg.validate().unwrap();
        assert_eq!(cfg.window_width, 720);
        assert_eq!(cfg.clear_color()[3], 1.0);
    }

    #[test]
    fn parses_partial_toml() {
        let cfg =
            WmConfig::from_toml_str("window_width = 640\nbackground = \"#102030\"\n").unwrap();
        assert_eq!(cfg.window_width, 640);
        assert_eq!(cfg.window_height, 480);
        assert_eq!(
            parse_hex_color(&cfg.background).unwrap(),
            [0x10, 0x20, 0x30]
        );
    }

    #[test]
    fn rejects_unknown_field() {
        assert!(WmConfig::from_toml_str("mystery = 1").is_err());
    }

    #[test]
    fn rejects_bad_size_and_color() {
        let cfg = WmConfig {
            window_width: 10,
            ..WmConfig::default()
        };
        assert!(cfg.validate().is_err());
        let cfg = WmConfig {
            background: "blue".into(),
            ..WmConfig::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let p = std::env::temp_dir().join("hashwm-missing-config-xyz.toml");
        let _ = std::fs::remove_file(&p);
        assert_eq!(WmConfig::load_or_default(&p).unwrap(), WmConfig::default());
    }
}

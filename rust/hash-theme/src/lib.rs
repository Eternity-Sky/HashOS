//! HashOS design token system.
//!
//! Provides the shared visual tokens (colors, spacing, corner radii,
//! animation durations) and built-in themes used by every HashOS
//! application. Token data files (TOML/JSON) and runtime hot-reload
//! are planned for Phase 3; this module defines the in-code model.

/// sRGB color channel values, 0-255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Core palette tokens shared by all HashOS UI components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spacing {
    pub xs: u32,
    pub sm: u32,
    pub md: u32,
    pub lg: u32,
    pub xl: u32,
}

/// Corner radius tokens in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Radii {
    pub sm: u32,
    pub md: u32,
    pub lg: u32,
    pub full: u32,
}

/// Animation durations in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    pub fast_ms: u32,
    pub normal_ms: u32,
    pub slow_ms: u32,
}

/// A complete HashOS theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub dark: bool,
    pub palette: Palette,
    pub spacing: Spacing,
    pub radii: Radii,
    pub motion: Motion,
}

/// Built-in dark theme (Hash Dark, the default).
pub fn dark_theme() -> Theme {
    Theme {
        name: "hash-dark",
        dark: true,
        palette: Palette {
            background: Rgb::new(0x14, 0x16, 0x1A),
            surface: Rgb::new(0x1E, 0x21, 0x28),
            surface_alt: Rgb::new(0x26, 0x2A, 0x33),
            text_primary: Rgb::new(0xEC, 0xED, 0xF0),
            text_secondary: Rgb::new(0x9A, 0xA0, 0xAE),
            accent: Rgb::new(0x5B, 0x8C, 0xFF),
            accent_foreground: Rgb::new(0xFF, 0xFF, 0xFF),
            border: Rgb::new(0x33, 0x37, 0x42),
            error: Rgb::new(0xE5, 0x48, 0x4D),
        },
        spacing: Spacing {
            xs: 4,
            sm: 8,
            md: 12,
            lg: 16,
            xl: 24,
        },
        radii: Radii {
            sm: 4,
            md: 8,
            lg: 12,
            full: 9999,
        },
        motion: Motion {
            fast_ms: 100,
            normal_ms: 200,
            slow_ms: 350,
        },
    }
}

/// Built-in light theme (Hash Light).
pub fn light_theme() -> Theme {
    Theme {
        name: "hash-light",
        dark: false,
        palette: Palette {
            background: Rgb::new(0xF7, 0xF8, 0xFA),
            surface: Rgb::new(0xFF, 0xFF, 0xFF),
            surface_alt: Rgb::new(0xEE, 0xF0, 0xF4),
            text_primary: Rgb::new(0x1B, 0x1D, 0x23),
            text_secondary: Rgb::new(0x5C, 0x63, 0x70),
            accent: Rgb::new(0x2F, 0x6B, 0xE4),
            accent_foreground: Rgb::new(0xFF, 0xFF, 0xFF),
            border: Rgb::new(0xD8, 0xDB, 0xE0),
            error: Rgb::new(0xC9, 0x28, 0x28),
        },
        spacing: dark_theme().spacing,
        radii: dark_theme().radii,
        motion: dark_theme().motion,
    }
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
    fn builtin_themes_are_unique() {
        let themes = builtin_themes();
        assert_eq!(themes.len(), 2);
        assert_ne!(themes[0].name, themes[1].name);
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
}

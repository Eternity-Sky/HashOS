//! Version and build information.

use std::fmt;

/// Static version information for a HashOS binary or library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionInfo {
    /// Component name (crate name).
    pub name: &'static str,
    /// Semantic version from `Cargo.toml`.
    pub version: &'static str,
    /// Target OS.
    pub os: &'static str,
    /// Target architecture.
    pub arch: &'static str,
}

impl VersionInfo {
    /// Version information of this crate at compile time.
    pub const fn current() -> Self {
        Self {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
        }
    }
}

impl fmt::Display for VersionInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} ({}-{})",
            self.name, self.version, self.os, self.arch
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_has_expected_fields() {
        let v = VersionInfo::current();
        assert_eq!(v.name, "hash-core");
        assert!(!v.version.is_empty());
        assert!(!v.os.is_empty());
        assert!(!v.arch.is_empty());
    }

    #[test]
    fn display_contains_name_and_version() {
        let text = VersionInfo::current().to_string();
        assert!(text.starts_with("hash-core "));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
    }
}

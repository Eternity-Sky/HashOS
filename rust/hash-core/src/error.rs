//! Common error type for HashOS components.
//!
//! Components should return [`Result<T>`] from public APIs and add their
//! own domain-specific variants where needed. Messages must be safe to
//! show in logs (never include secrets or credentials).

use std::path::PathBuf;

/// HashOS foundation error type.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Filesystem operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// TOML parsing failed.
    #[error("invalid TOML: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// TOML serialization failed.
    #[error("cannot serialize TOML: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    /// Configuration file is missing.
    #[error("config file not found: {0}")]
    ConfigNotFound(PathBuf),

    /// Configuration or argument is invalid.
    #[error("invalid data: {0}")]
    InvalidData(String),

    /// A required environment variable is missing.
    #[error("environment variable not set: {0}")]
    MissingEnv(&'static str),
}

/// Convenience result alias used across HashOS crates.
pub type Result<T> = std::result::Result<T, Error>;

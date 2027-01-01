//! HashOS shared foundation crate.
//!
//! Small, low-coupling building blocks shared by every HashOS component:
//! - [`error`]: common error type and result alias
//! - [`logging`]: tiny stderr logger (`HASH_LOG` level control)
//! - [`paths`]: XDG base directory helpers
//! - [`config`]: TOML load/save helpers
//! - [`version`]: build and version information
//!
//! This crate must stay lightweight: no GUI, no async runtime and no
//! platform-specific dependencies.

pub mod config;
pub mod error;
pub mod logging;
pub mod paths;
pub mod version;

pub use error::{Error, Result};

//! Minimal stderr logger.
//!
//! Intent: keep logging dependency-light and predictable. Level is taken
//! from `HASH_LOG` (`error`, `warn`, `info`, `debug`, `trace`), default
//! `info`. No timestamps or ANSI colors are added yet; formatting stays
//! cheap for low-end machines.

use log::{LevelFilter, Log, Metadata, Record};
use std::io::Write;

/// Parse a log level name (case-insensitive). Unknown values return `None`.
pub fn parse_level(value: &str) -> Option<LevelFilter> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" => Some(LevelFilter::Off),
        "error" => Some(LevelFilter::Error),
        "warn" | "warning" => Some(LevelFilter::Warn),
        "info" => Some(LevelFilter::Info),
        "debug" => Some(LevelFilter::Debug),
        "trace" => Some(LevelFilter::Trace),
        _ => None,
    }
}

/// Resolve level from `HASH_LOG`, falling back to `info`.
pub fn level_from_env_value(value: Option<&str>) -> LevelFilter {
    value.and_then(parse_level).unwrap_or(LevelFilter::Info)
}

struct StderrLogger;

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let _ = writeln!(
            std::io::stderr(),
            "[{}] {}: {}",
            record.level(),
            record.target(),
            record.args()
        );
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

/// Initialize the global logger once. Safe to call multiple times.
///
/// If another logger is already installed, this is a no-op and does not
/// change the global max level of that logger.
pub fn init() {
    let level = level_from_env_value(std::env::var("HASH_LOG").ok().as_deref());
    if log::set_logger(&StderrLogger).is_ok() {
        log::set_max_level(level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_levels() {
        assert_eq!(parse_level("debug"), Some(LevelFilter::Debug));
        assert_eq!(parse_level(" WARN "), Some(LevelFilter::Warn));
        assert_eq!(parse_level("warning"), Some(LevelFilter::Warn));
        assert_eq!(parse_level("OFF"), Some(LevelFilter::Off));
    }

    #[test]
    fn unknown_level_falls_back_to_info() {
        assert_eq!(parse_level("verbose"), None);
        assert_eq!(level_from_env_value(Some("verbose")), LevelFilter::Info);
        assert_eq!(level_from_env_value(None), LevelFilter::Info);
    }

    #[test]
    fn env_value_overrides_default() {
        assert_eq!(level_from_env_value(Some("trace")), LevelFilter::Trace);
    }

    #[test]
    fn empty_value_falls_back_to_info() {
        assert_eq!(level_from_env_value(Some("")), LevelFilter::Info);
    }
}

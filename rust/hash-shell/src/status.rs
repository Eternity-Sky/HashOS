//! HashShell runtime status written for tests and live verification.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Status snapshot of the running shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellStatus {
    pub pid: u32,
    pub theme: String,
    pub dark: bool,
    pub panel_ready: bool,
    pub panel_size: [i32; 2],
    pub background_ready: bool,
    pub launcher_open: bool,
    pub layer: String,
    pub cjk_font: Option<String>,
    pub cjk_glyph_ok: bool,
    pub memory_percent: u32,
    pub clock: String,
    pub frames: u64,
    pub launcher_entries: Vec<String>,
}

impl ShellStatus {
    /// Write the status atomically to `path`.
    pub fn write_to(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut name = path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| "status.json".into());
        name.push(format!(".tmp.{}", std::process::id()));
        let tmp = path.with_file_name(name);
        std::fs::write(&tmp, &text)?;
        match std::fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                if path.exists() {
                    std::fs::write(path, text)?;
                    Ok(())
                } else {
                    Err(err)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ShellStatus {
        ShellStatus {
            pid: 7,
            theme: "hash-dark".into(),
            dark: true,
            panel_ready: true,
            panel_size: [1280, 36],
            background_ready: true,
            launcher_open: false,
            layer: "top".into(),
            cjk_font: Some("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".into()),
            cjk_glyph_ok: true,
            memory_percent: 35,
            clock: "09:05  2027-01-02 周五".into(),
            frames: 4,
            launcher_entries: vec!["终端 Terminal".into(), "命令行 Shell".into()],
        }
    }

    #[test]
    fn status_json_roundtrip() {
        let s = sample();
        let text = serde_json::to_string(&s).unwrap();
        let parsed: ShellStatus = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, s);
    }

    #[test]
    fn status_write_is_atomic() {
        let dir = std::env::temp_dir().join(format!("hashshell-status-{}", std::process::id()));
        let path = dir.join("shell.json");
        sample().write_to(&path).unwrap();
        let loaded: ShellStatus =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded, sample());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

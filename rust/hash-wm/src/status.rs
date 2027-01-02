//! Runtime status written by HashWM for tests and live verification.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// One managed toplevel window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowStatus {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub mapped: bool,
    pub focused: bool,
}

/// One mapped layer-shell surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerStatus {
    pub namespace: String,
    pub layer: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Complete HashWM status snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusSnapshot {
    pub pid: u32,
    pub backend: String,
    pub socket: String,
    pub output: [i32; 2],
    pub frames: u64,
    pub windows: usize,
    pub layers: usize,
    pub layer_background: usize,
    pub layer_bottom: usize,
    pub layer_top: usize,
    pub layer_overlay: usize,
    pub focused_id: Option<u64>,
    pub focus: Option<String>,
    pub windows_info: Vec<WindowStatus>,
    pub layer_info: Vec<LayerStatus>,
}

impl StatusSnapshot {
    /// Write the snapshot atomically to `path`.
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

    /// Parse a snapshot from JSON.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Total mapped layer surfaces.
    pub fn count_layers(&self) -> usize {
        self.layer_background + self.layer_bottom + self.layer_top + self.layer_overlay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> StatusSnapshot {
        StatusSnapshot {
            pid: 42,
            backend: "headless".into(),
            socket: "wayland-test".into(),
            output: [1280, 800],
            frames: 3,
            windows: 1,
            layers: 2,
            layer_background: 1,
            layer_bottom: 0,
            layer_top: 1,
            layer_overlay: 0,
            focused_id: Some(1),
            focus: Some("Test".into()),
            windows_info: vec![WindowStatus {
                id: 1,
                title: "Test".into(),
                app_id: "hashos-test-client".into(),
                x: 24,
                y: 24,
                width: 720,
                height: 480,
                mapped: true,
                focused: true,
            }],
            layer_info: vec![LayerStatus {
                namespace: "hash-shell-panel".into(),
                layer: "top".into(),
                x: 0,
                y: 0,
                width: 1280,
                height: 32,
            }],
        }
    }

    #[test]
    fn json_roundtrip() {
        let s = sample();
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(StatusSnapshot::from_json(&text).unwrap(), s);
        assert_eq!(s.count_layers(), 2);
    }

    #[test]
    fn write_is_atomic_and_readable() {
        let dir = std::env::temp_dir().join(format!("hashwm-status-{}", std::process::id()));
        let path = dir.join("status.json");
        let s = sample();
        s.write_to(&path).unwrap();
        let loaded = StatusSnapshot::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded, s);
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Integration test: run hash-wm (headless) + hash-shell together and verify
//! layer surfaces, status files, theme rendering and launcher interaction.

use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn bin_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("target")
        .join("debug")
}

fn binary(name: &str) -> PathBuf {
    let path = bin_dir().join(name);
    assert!(
        path.exists(),
        "missing binary {}; run `cargo build --workspace --bins` before integration tests",
        path.display()
    );
    path
}

struct ChildGuard(Child);

impl ChildGuard {
    fn spawn(mut cmd: Command, label: &str) -> Self {
        cmd.stdout(Stdio::null()).stderr(Stdio::piped());
        let child = cmd.spawn().unwrap_or_else(|e| panic!("spawn {label}: {e}"));
        ChildGuard(child)
    }

    fn spawn_logged(mut cmd: Command, label: &str, log: &Path) -> Self {
        let file =
            File::create(log).unwrap_or_else(|e| panic!("create log {}: {e}", log.display()));
        cmd.stdout(Stdio::null()).stderr(Stdio::from(file));
        let child = cmd.spawn().unwrap_or_else(|e| panic!("spawn {label}: {e}"));
        ChildGuard(child)
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn unique_dir(tag: &str) -> PathBuf {
    let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("hashshell-it-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn send_control(path: &Path, cmd: &str) {
    let mut stream = UnixStream::connect(path).unwrap();
    stream.write_all(cmd.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.flush().unwrap();
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn parse_ppm(path: &Path) -> (usize, usize, Vec<u8>) {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(data.starts_with(b"P6"));
    let mut fields = Vec::new();
    let mut idx = 0;
    while fields.len() < 4 && idx < data.len() {
        while idx < data.len() && data[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let start = idx;
        while idx < data.len() && !data[idx].is_ascii_whitespace() {
            idx += 1;
        }
        fields.push(String::from_utf8_lossy(&data[start..idx]).to_string());
    }
    idx += 1;
    let w: usize = fields[1].parse().unwrap();
    let h: usize = fields[2].parse().unwrap();
    assert_eq!(fields[3], "255");
    let rgb = data[idx..].to_vec();
    assert_eq!(rgb.len(), w * h * 3);
    (w, h, rgb)
}

fn pixel(rgb: &[u8], w: usize, x: usize, y: usize) -> [u8; 3] {
    let i = (y * w + x) * 3;
    [rgb[i], rgb[i + 1], rgb[i + 2]]
}

fn wait_file(path: &Path, timeout: Duration) {
    let start = Instant::now();
    while !path.exists() && start.elapsed() < timeout {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(path.exists(), "missing file {}", path.display());
}

fn wait_json<F: Fn(&Value) -> bool>(path: &Path, timeout: Duration, pred: F) -> Value {
    let start = Instant::now();
    let mut last = Value::Null;
    while start.elapsed() < timeout {
        if let Some(v) = read_json(path) {
            if pred(&v) {
                return v;
            }
            last = v;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut logs = String::new();
    if let Some(dir) = path.parent() {
        for name in ["wm.log", "shell.log"] {
            let log_path = dir.join(name);
            if let Ok(text) = std::fs::read_to_string(&log_path) {
                logs.push_str(&format!("\n--- {name} ---\n{text}"));
            }
        }
    }
    panic!(
        "JSON condition not met in {}; last={last}{logs}",
        path.display()
    );
}

struct Session {
    dir: PathBuf,
    wm: ChildGuard,
    shell: ChildGuard,
    wm_status: PathBuf,
    control: PathBuf,
    shell_status: PathBuf,
}

impl Session {
    fn start(tag: &str, theme: &str) -> Self {
        let dir = unique_dir(tag);
        let wm_status = dir.join("wm.json");
        let shell_status = dir.join("shell.json");
        let control = dir.join("control.sock");
        let socket = "wayland-test";

        let mut wm = Command::new(binary("hash-wm"));
        wm.args([
            "--backend",
            "headless",
            "--socket",
            socket,
            "--status-file",
            wm_status.to_str().unwrap(),
            "--control",
            control.to_str().unwrap(),
            "--size",
            "1024x640",
        ])
        .env("XDG_RUNTIME_DIR", &dir)
        .env("HASH_LOG", "info");
        let wm = ChildGuard::spawn_logged(wm, "hash-wm", &dir.join("wm.log"));
        wait_json(&wm_status, Duration::from_secs(10), |v| {
            v["backend"] == "headless"
        });

        let mut shell = Command::new(binary("hash-shell"));
        shell
            .args([
                "--theme",
                theme,
                "--status-file",
                shell_status.to_str().unwrap(),
                "--terminal-cmd",
                "/bin/true",
            ])
            .env("XDG_RUNTIME_DIR", &dir)
            .env("WAYLAND_DISPLAY", socket)
            .env("HASH_LOG", "info");
        let shell = ChildGuard::spawn_logged(shell, "hash-shell", &dir.join("shell.log"));
        Self {
            dir,
            wm,
            shell,
            wm_status,
            control,
            shell_status,
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn hashshell_panel_background_and_launcher() {
    let s = Session::start("panel", "hash-light");

    let shell = wait_json(&s.shell_status, Duration::from_secs(15), |v| {
        v["panel_ready"] == true && v["background_ready"] == true
    });
    assert_eq!(shell["theme"], "hash-light");
    assert_eq!(shell["dark"], false);
    assert_eq!(shell["layer"], "top");
    assert_eq!(shell["panel_size"], serde_json::json!([1024, 36]));
    let cjk_font = shell["cjk_font"]
        .as_str()
        .expect("a UI font should load; install fonts-noto-cjk");
    assert_eq!(
        shell["cjk_glyph_ok"], true,
        "CJK font must load with real glyph coverage (got font {cjk_font:?})"
    );
    assert!(
        !cjk_font.contains("DejaVu") && !cjk_font.contains("Liberation"),
        "Latin-only fallback must not be selected when a CJK font is installed: {cjk_font:?}"
    );
    assert!(shell["memory_percent"].is_u64());
    let clock = shell["clock"].as_str().unwrap();
    assert!(clock.len() >= 5 && clock.contains(':'), "clock={clock:?}");
    assert!(shell["frames"].as_u64().unwrap() > 0);

    // Compositor reports the two layer surfaces with the right layers/geometry.
    let wm = wait_json(&s.wm_status, Duration::from_secs(10), |v| {
        if !(v["layer_background"] == 1 && v["layer_top"] == 1 && v["layer_overlay"] == 0) {
            return false;
        }
        v["layer_info"]
            .as_array()
            .and_then(|layers| {
                layers
                    .iter()
                    .find(|l| l["namespace"] == "hash-shell-background")
            })
            .map(|bg| {
                bg["width"].as_i64().unwrap_or(0) > 0 && bg["height"].as_i64().unwrap_or(0) > 0
            })
            .unwrap_or(false)
    });
    let layers = wm["layer_info"].as_array().unwrap();
    let bg = layers
        .iter()
        .find(|l| l["namespace"] == "hash-shell-background")
        .unwrap();
    assert_eq!(bg["layer"], "background");
    assert_eq!((bg["x"].as_i64(), bg["y"].as_i64()), (Some(0), Some(0)));
    assert_eq!(
        (bg["width"].as_i64(), bg["height"].as_i64()),
        (Some(1024), Some(640))
    );
    let panel = layers
        .iter()
        .find(|l| l["namespace"] == "hash-shell-panel")
        .unwrap();
    assert_eq!(panel["layer"], "top");
    assert_eq!(
        (panel["x"].as_i64(), panel["y"].as_i64()),
        (Some(0), Some(0))
    );
    assert_eq!(
        (panel["width"].as_i64(), panel["height"].as_i64()),
        (Some(1024), Some(36))
    );

    // Screenshot: panel pixels use the light theme surface color, desktop uses background.
    let shot = s.dir.join("shell-light.ppm");
    send_control(&s.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (w, h, rgb) = parse_ppm(&shot);
    assert_eq!((w, h), (1024, 640));
    assert_eq!(
        pixel(&rgb, w, 512, 18),
        [0xff, 0xff, 0xff],
        "panel center uses light surface color"
    );
    assert_eq!(
        pixel(&rgb, w, 512, 320),
        [247, 248, 250],
        "desktop background uses light background color"
    );

    // Click the launcher button (panel-local coordinates 8..112, 4..32).
    send_control(&s.control, "pointer-move 60 18");
    send_control(&s.control, "pointer-button left down");
    send_control(&s.control, "pointer-button left up");
    let shell = wait_json(&s.shell_status, Duration::from_secs(10), |v| {
        v["launcher_open"] == true
    });
    assert_eq!(shell["launcher_open"], true);
    let wm = wait_json(&s.wm_status, Duration::from_secs(10), |v| {
        if v["layer_overlay"] != 1 {
            return false;
        }
        v["layer_info"]
            .as_array()
            .and_then(|layers| {
                layers
                    .iter()
                    .find(|l| l["namespace"] == "hash-shell-launcher")
            })
            .map(|l| l["width"].as_i64().unwrap_or(0) > 0)
            .unwrap_or(false)
    });
    let overlay = wm["layer_info"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["namespace"] == "hash-shell-launcher")
        .unwrap()
        .clone();
    assert_eq!(overlay["layer"], "overlay");
    assert_eq!(overlay["width"], 1024);
    assert_eq!(overlay["height"], 640);

    // Overlay screenshot: the card is drawn over the dimmed desktop.
    let shot2 = s.dir.join("launcher.ppm");
    send_control(&s.control, &format!("screenshot {}", shot2.display()));
    wait_file(&shot2, Duration::from_secs(5));
    let (w, _, rgb2) = parse_ppm(&shot2);
    let card_pixel = pixel(&rgb2, w, 512, 200);
    assert_eq!(
        card_pixel,
        [0xff, 0xff, 0xff],
        "launcher card uses light surface color"
    );

    // Click the first entry (card at x=302,y=170; entry 0 at 318..706, 234..278).
    send_control(&s.control, "pointer-move 400 250");
    send_control(&s.control, "pointer-button left down");
    send_control(&s.control, "pointer-button left up");
    wait_json(&s.shell_status, Duration::from_secs(10), |v| {
        v["launcher_open"] == false
    });
    wait_json(&s.wm_status, Duration::from_secs(10), |v| {
        v["layer_overlay"] == 0
    });
}

#[test]
fn hashshell_dark_theme_and_cjk_status() {
    let mut s = Session::start("dark", "hash-dark");
    let shell = wait_json(&s.shell_status, Duration::from_secs(15), |v| {
        v["panel_ready"] == true && v["background_ready"] == true
    });
    assert_eq!(shell["theme"], "hash-dark");
    assert_eq!(shell["dark"], true);
    assert_eq!(shell["cjk_glyph_ok"], true, "CJK glyph coverage required");
    let entries = shell["launcher_entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);

    let _wm = wait_json(&s.wm_status, Duration::from_secs(10), |v| {
        v["layer_info"]
            .as_array()
            .and_then(|layers| layers.iter().find(|l| l["namespace"] == "hash-shell-panel"))
            .map(|p| p["width"].as_i64().unwrap_or(0) > 0)
            .unwrap_or(false)
    });

    let shot = s.dir.join("shell-dark.ppm");
    send_control(&s.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (w, _, rgb) = parse_ppm(&shot);
    assert_eq!(
        pixel(&rgb, w, 512, 18),
        [30, 33, 40],
        "panel center uses dark surface color"
    );

    // Shell process is still running.
    let child = &mut s.shell.0;
    assert!(child.try_wait().unwrap().is_none());
}

#[test]
fn hashshell_exits_cleanly_when_compositor_disappears() {
    let mut s = Session::start("wm-exit", "hash-dark");
    wait_json(&s.shell_status, Duration::from_secs(15), |v| {
        v["panel_ready"] == true && v["background_ready"] == true
    });

    // Simulate an abnormal HashWM exit: terminate the compositor process.
    let _ = s.wm.0.kill();
    let _ = s.wm.0.wait();

    // HashShell must observe the closed Wayland connection and terminate
    // instead of hanging or spinning forever.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut exited = false;
    while Instant::now() < deadline {
        if let Some(status) = s.shell.0.try_wait().unwrap() {
            assert!(
                status.success(),
                "hash-shell should exit cleanly, got {status:?}"
            );
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(exited, "hash-shell did not exit after HashWM disappeared");
    assert!(
        s.shell_status.exists(),
        "hash-shell status should remain readable"
    );
}

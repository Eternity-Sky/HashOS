//! Integration tests: run the real hash-wm process (headless backend), connect
//! real Wayland clients (hashos-test-client), and inspect status/screenshots.

use hash_wm::status::StatusSnapshot;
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

    fn try_wait_exit(&mut self) -> Option<std::process::ExitStatus> {
        self.0.try_wait().ok().flatten()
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
    let dir = std::env::temp_dir().join(format!("hashwm-it-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn send_control(path: &Path, cmd: &str) {
    let mut stream = UnixStream::connect(path).unwrap_or_else(|e| {
        panic!("connect control {}: {e}", path.display());
    });
    stream.write_all(cmd.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    stream.flush().unwrap();
}

fn read_status(path: &Path) -> Option<StatusSnapshot> {
    let text = std::fs::read_to_string(path).ok()?;
    StatusSnapshot::from_json(&text).ok()
}

fn wait_status<F: Fn(&StatusSnapshot) -> bool>(
    path: &Path,
    timeout: Duration,
    pred: F,
) -> StatusSnapshot {
    let start = Instant::now();
    let mut last: Option<StatusSnapshot> = None;
    while start.elapsed() < timeout {
        if let Some(s) = read_status(path) {
            if pred(&s) {
                return s;
            }
            last = Some(s);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("status condition not met within {timeout:?}; last={last:?}");
}

fn wait_file_contains(path: &Path, needle: &str, timeout: Duration) -> String {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Ok(text) = std::fs::read_to_string(path) {
            if text.contains(needle) {
                return text;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    panic!(
        "expected {needle:?} in {}; content={text:?}",
        path.display()
    );
}

fn wait_file(path: &Path, timeout: Duration) {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if path.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("file not created: {}", path.display());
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

/// Check the invariants that must hold for every status snapshot:
/// at most one window is focused, `focused_id` and the per-window `focused`
/// flag agree, `focus` matches the focused window title, and an empty session
/// has `focused_id == None`.
fn assert_status_consistent(s: &StatusSnapshot) {
    assert_eq!(s.windows, s.windows_info.len(), "windows count vs list");
    assert_eq!(s.layers, s.layer_info.len(), "layers count vs list");
    assert_eq!(
        s.layers,
        s.layer_background + s.layer_bottom + s.layer_top + s.layer_overlay
    );
    let focused: Vec<_> = s.windows_info.iter().filter(|w| w.focused).collect();
    assert!(
        focused.len() <= 1,
        "more than one window focused: {:?}",
        focused.iter().map(|w| w.id).collect::<Vec<_>>()
    );
    match s.focused_id {
        Some(id) => {
            assert_eq!(
                focused.len(),
                1,
                "focused_id={id} but focused flags are {focused:?}"
            );
            assert_eq!(focused[0].id, id, "focused_id and focused flag disagree");
            assert_eq!(
                s.focus.as_deref(),
                Some(focused[0].title.as_str()),
                "focus title and focused window disagree"
            );
        }
        None => {
            assert!(
                focused.is_empty(),
                "focused_id is None but a window is flagged focused"
            );
            assert!(s.focus.is_none(), "focused_id is None but focus is set");
        }
    }
}

fn window_by_id(s: &StatusSnapshot, id: u64) -> &hash_wm::status::WindowStatus {
    s.windows_info
        .iter()
        .find(|w| w.id == id)
        .unwrap_or_else(|| panic!("window {id} missing from status: {s:?}"))
}

struct Harness {
    dir: PathBuf,
    wm: ChildGuard,
    status: PathBuf,
    control: PathBuf,
    socket: String,
}

impl Harness {
    fn start(tag: &str, size: &str) -> Self {
        let dir = unique_dir(tag);
        let status = dir.join("status.json");
        let control = dir.join("control.sock");
        let socket = "wayland-test".to_string();
        let mut cmd = Command::new(binary("hash-wm"));
        cmd.args([
            "--backend",
            "headless",
            "--socket",
            &socket,
            "--status-file",
            status.to_str().unwrap(),
            "--control",
            control.to_str().unwrap(),
            "--size",
            size,
        ])
        .env("XDG_RUNTIME_DIR", &dir)
        .env("HASH_LOG", "info");
        let wm = ChildGuard::spawn(cmd, "hash-wm");
        wait_status(&status, Duration::from_secs(10), |s| {
            s.backend == "headless" && s.socket == socket
        });
        Self {
            dir,
            wm,
            status,
            control,
            socket,
        }
    }

    fn client(&self, args: &[&str], log_name: &str) -> (ChildGuard, PathBuf) {
        let log = self.dir.join(log_name);
        let mut cmd = Command::new(binary("hashos-test-client"));
        cmd.args(args)
            .args(["--event-log", log.to_str().unwrap()])
            .env("XDG_RUNTIME_DIR", &self.dir)
            .env("WAYLAND_DISPLAY", &self.socket);
        let child = ChildGuard::spawn(cmd, "hashos-test-client");
        (child, log)
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.wm.0.kill();
        let _ = self.wm.0.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn window_lifecycle_focus_keyboard_move_and_close() {
    let mut h = Harness::start("windows", "1024x768");

    let (mut client1, log1) = h.client(
        &[
            "--title",
            "Window One",
            "--app-id",
            "test-one",
            "--width",
            "400",
            "--height",
            "300",
        ],
        "client1.log",
    );
    wait_file_contains(&log1, "configured", Duration::from_secs(10));
    wait_status(&h.status, Duration::from_secs(10), |s| {
        s.windows == 1 && s.windows_info.iter().any(|w| w.title == "Window One")
    });

    let (mut client2, log2) = h.client(
        &[
            "--title",
            "Window Two",
            "--app-id",
            "test-two",
            "--width",
            "400",
            "--height",
            "300",
            "--color",
            "cc5533",
            "--move-on-drag",
        ],
        "client2.log",
    );
    wait_file_contains(&log2, "configured", Duration::from_secs(10));

    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.windows == 2 && s.windows_info.iter().all(|w| w.mapped)
    });
    assert_status_consistent(&s);
    let w1 = window_by_id(&s, 1);
    let w2 = window_by_id(&s, 2);
    assert_eq!(w1.title, "Window One");
    assert_eq!(w2.title, "Window Two");
    assert_eq!(w1.app_id, "test-one");
    assert_eq!(w2.app_id, "test-two");
    assert!(w1.x < w2.x, "windows cascade");
    assert_eq!(s.focused_id, Some(2));
    assert!(w2.focused);
    assert!(!w1.focused);

    // Click inside window 1's exposed top-left corner to focus it. The point
    // must be inside window 1 (24..424, 24..324) but outside the overlapping
    // window 2 (52..452, 52..452), otherwise window 2 receives the click.
    send_control(&h.control, "pointer-move 35 35");
    std::thread::sleep(Duration::from_millis(100));
    send_control(&h.control, "pointer-button left down");
    send_control(&h.control, "pointer-button left up");
    let s = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.focused_id == Some(1)
    });
    assert_status_consistent(&s);
    assert!(window_by_id(&s, 1).focused);
    assert!(!window_by_id(&s, 2).focused);

    // Keyboard event must reach the focused window (evdev 30 = KEY_A).
    send_control(&h.control, "key 30 down");
    send_control(&h.control, "key 30 up");
    wait_file_contains(&log1, "key 30 pressed", Duration::from_secs(5));
    let log2_text = std::fs::read_to_string(&log2).unwrap_or_default();
    assert!(
        !log2_text.contains("key 30 pressed"),
        "unfocused window got key"
    );

    // Shortcut Super+Tab moves focus to the next window.
    send_control(&h.control, "key 125 down"); // KEY_LEFTMETA
    send_control(&h.control, "key 15 down"); // KEY_TAB
    send_control(&h.control, "key 15 up");
    send_control(&h.control, "key 125 up");
    let s = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.focused_id == Some(2)
    });
    assert_status_consistent(&s);
    assert!(window_by_id(&s, 2).focused);
    assert!(!window_by_id(&s, 1).focused);

    // Super+Right moves the focused window by config.move_step (40px).
    let before = read_status(&h.status).unwrap();
    assert_status_consistent(&before);
    let before_x = window_by_id(&before, 2).x;
    send_control(&h.control, "key 125 down");
    send_control(&h.control, "key 106 down"); // KEY_RIGHT
    send_control(&h.control, "key 106 up");
    send_control(&h.control, "key 125 up");
    let moved = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.windows_info
            .iter()
            .find(|w| w.id == 2)
            .map(|w| w.x == before_x + 40)
            .unwrap_or(false)
    });
    assert_eq!(
        moved.windows_info.iter().find(|w| w.id == 2).unwrap().x,
        before_x + 40
    );

    // Pointer click + drag on window 2 triggers xdg_toplevel.move request.
    send_control(&h.control, "pointer-move 320 300");
    send_control(&h.control, "pointer-button left down");
    wait_file_contains(&log2, "move-request", Duration::from_secs(5));
    send_control(&h.control, "pointer-move 420 350");
    send_control(&h.control, "pointer-button left up");
    let dragged = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.windows_info
            .iter()
            .find(|w| w.id == 2)
            .map(|w| w.x != before_x + 40)
            .unwrap_or(false)
    });
    let w2 = dragged.windows_info.iter().find(|w| w.id == 2).unwrap();
    assert!(w2.x > before_x + 40);

    // Control window-move places the focused window exactly.
    send_control(&h.control, "window-move 100 120");
    let placed = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.windows_info
            .iter()
            .find(|w| w.id == 2)
            .map(|w| (w.x, w.y) == (100, 120))
            .unwrap_or(false)
    });
    assert_eq!(
        placed
            .windows_info
            .iter()
            .find(|w| w.id == 2)
            .map(|w| (w.x, w.y)),
        Some((100, 120))
    );

    // Screenshot: window 2 color (0xcc5533) appears at its center, background elsewhere.
    let shot = h.dir.join("shot.ppm");
    send_control(&h.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (pw, ph, rgb) = parse_ppm(&shot);
    assert_eq!((pw, ph), (1024, 768));
    let px = pixel(&rgb, pw, 300, 270);
    assert_eq!(
        px,
        [0xcc, 0x55, 0x33],
        "window 2 pixels visible at its center"
    );
    let bg = pixel(&rgb, pw, 1000, 700);
    assert_eq!(
        bg,
        [0x1b, 0x1d, 0x23],
        "background clear color outside windows"
    );

    // Ask window 1 to close and verify it exits and disappears from status.
    send_control(&h.control, "focus 1");
    wait_status(&h.status, Duration::from_secs(5), |s| {
        s.focused_id == Some(1)
    });
    send_control(&h.control, "close");
    wait_file_contains(&log1, "close", Duration::from_secs(5));
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut exited = false;
    while Instant::now() < deadline {
        if client1.try_wait_exit().is_some() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(exited, "closed client should exit");
    let s = wait_status(&h.status, Duration::from_secs(5), |s| s.windows == 1);
    assert_status_consistent(&s);
    assert_eq!(window_by_id(&s, 2).title, "Window Two");
    assert_eq!(s.focused_id, Some(2));
    assert!(window_by_id(&s, 2).focused);

    // Second client is still alive.
    assert!(client2.try_wait_exit().is_none());

    // Clean quit.
    send_control(&h.control, "quit");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut status = None;
    while Instant::now() < deadline {
        if let Some(st) = h.wm.0.try_wait().unwrap() {
            status = Some(st);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let st = status.expect("hash-wm should exit after quit");
    assert!(st.success(), "hash-wm exit status: {st:?}");
}

#[test]
fn layer_shell_layers_anchors_exclusive_zone_and_rendering() {
    let h = Harness::start("layers", "1280x800");

    let (_bg, bg_log) = h.client(
        &[
            "--layer",
            "background",
            "--namespace",
            "test-background",
            "--color",
            "102030",
            "--solid",
        ],
        "bg.log",
    );
    let (panel, panel_log) = h.client(
        &[
            "--layer",
            "top",
            "--namespace",
            "test-panel",
            "--anchor",
            "top",
            "--layer-height",
            "32",
            "--exclusive",
            "32",
            "--color",
            "405060",
            "--solid",
        ],
        "panel.log",
    );
    let (_ov, ov_log) = h.client(
        &[
            "--layer",
            "overlay",
            "--namespace",
            "test-overlay",
            "--anchor",
            "fill",
            "--exclusive",
            "-1",
            "--color",
            "708090",
            "--solid",
        ],
        "overlay.log",
    );
    wait_file_contains(&bg_log, "configured", Duration::from_secs(10));
    wait_file_contains(&panel_log, "configured", Duration::from_secs(10));
    wait_file_contains(&ov_log, "configured", Duration::from_secs(10));

    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.layer_background == 1
            && s.layer_top == 1
            && s.layer_overlay == 1
            && s.layers == 3
            && s.layer_info.len() == 3
            && s.layer_info.iter().all(|l| l.width > 0 && l.height > 0)
    });
    assert_eq!(s.layer_bottom, 0);
    let find = |ns: &str| s.layer_info.iter().find(|l| l.namespace == ns).unwrap();
    let bg = find("test-background");
    assert_eq!(
        (bg.layer.as_str(), bg.x, bg.y, bg.width, bg.height),
        ("background", 0, 0, 1280, 800)
    );
    let top = find("test-panel");
    assert_eq!(
        (top.layer.as_str(), top.x, top.y, top.width, top.height),
        ("top", 0, 0, 1280, 32)
    );
    let ov = find("test-overlay");
    assert_eq!(
        (ov.layer.as_str(), ov.x, ov.y, ov.width, ov.height),
        ("overlay", 0, 0, 1280, 800)
    );

    // Overlay is topmost: its color covers the panel area.
    let shot = h.dir.join("shot1.ppm");
    send_control(&h.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (w, _, rgb) = parse_ppm(&shot);
    assert_eq!(pixel(&rgb, w, 640, 16), [0x70, 0x80, 0x90]);
    assert_eq!(pixel(&rgb, w, 640, 500), [0x70, 0x80, 0x90]);

    // Clients stay alive until the harness drops them.
    drop(panel);
    let _ = w;
}

#[test]
fn layer_shell_destroy_updates_status() {
    let h = Harness::start("layer-destroy", "1024x640");
    let (bg, bg_log) = h.client(
        &[
            "--layer",
            "background",
            "--namespace",
            "bg-only",
            "--color",
            "112233",
            "--solid",
        ],
        "bg.log",
    );
    wait_file_contains(&bg_log, "configured", Duration::from_secs(10));
    let (overlay, ov_log) = h.client(
        &[
            "--layer",
            "overlay",
            "--namespace",
            "ov",
            "--color",
            "445566",
            "--solid",
        ],
        "ov.log",
    );
    wait_file_contains(&ov_log, "configured", Duration::from_secs(10));
    wait_status(&h.status, Duration::from_secs(10), |s| {
        s.layer_background == 1
            && s.layer_overlay == 1
            && s.layer_info
                .iter()
                .any(|l| l.namespace == "bg-only" && l.width > 0 && l.height > 0)
    });

    // Kill the overlay client and sync: overlay layer must disappear.
    drop(overlay);
    send_control(&h.control, "sync");
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.layer_overlay == 0);
    assert_eq!(s.layer_background, 1);
    assert!(s.layer_info.iter().all(|l| l.namespace != "ov"));
    assert!(s.layer_info.iter().any(|l| l.namespace == "bg-only"));

    let shot = h.dir.join("shot.ppm");
    send_control(&h.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (w, _, rgb) = parse_ppm(&shot);
    assert_eq!(pixel(&rgb, w, 512, 320), [0x11, 0x22, 0x33]);
    drop(bg);
}

#[test]
fn layer_shell_four_layers_margins_and_exclusive_zone() {
    let h = Harness::start("four-layers", "1280x800");

    // Insertion order matters for the exclusive zone: background, bottom,
    // top, overlay. Background and overlay use exclusive -1 (DontCare) and a
    // 0x0 size with a fill anchor, so they must stretch to the whole output.
    let (_bg, bg_log) = h.client(
        &[
            "--layer",
            "background",
            "--namespace",
            "four-bg",
            "--anchor",
            "fill",
            "--exclusive",
            "-1",
            "--color",
            "102030",
            "--solid",
        ],
        "bg.log",
    );
    let (_bottom, bottom_log) = h.client(
        &[
            "--layer",
            "bottom",
            "--namespace",
            "four-bottom",
            "--anchor",
            "bottom",
            "--layer-height",
            "24",
            "--exclusive",
            "24",
            "--margin",
            "10",
            "--color",
            "203040",
            "--solid",
        ],
        "bottom.log",
    );
    let (_top, top_log) = h.client(
        &[
            "--layer",
            "top",
            "--namespace",
            "four-top",
            "--anchor",
            "top",
            "--layer-height",
            "32",
            "--exclusive",
            "32",
            "--margin",
            "8",
            "--color",
            "405060",
            "--solid",
        ],
        "top.log",
    );
    let (overlay, overlay_log) = h.client(
        &[
            "--layer",
            "overlay",
            "--namespace",
            "four-overlay",
            "--anchor",
            "fill",
            "--exclusive",
            "-1",
            "--color",
            "708090",
            "--solid",
        ],
        "overlay.log",
    );
    wait_file_contains(&bg_log, "configured", Duration::from_secs(10));
    wait_file_contains(&bottom_log, "configured", Duration::from_secs(10));
    wait_file_contains(&top_log, "configured", Duration::from_secs(10));
    wait_file_contains(&overlay_log, "configured", Duration::from_secs(10));

    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.layer_background == 1
            && s.layer_bottom == 1
            && s.layer_top == 1
            && s.layer_overlay == 1
            && s.layers == 4
            && s.layer_info.len() == 4
            && s.layer_info.iter().all(|l| l.width > 0 && l.height > 0)
    });
    let find = |ns: &str| s.layer_info.iter().find(|l| l.namespace == ns).unwrap();
    let bg = find("four-bg");
    assert_eq!(
        (bg.layer.as_str(), bg.x, bg.y, bg.width, bg.height),
        ("background", 0, 0, 1280, 800)
    );
    let bottom = find("four-bottom");
    assert_eq!(
        (
            bottom.layer.as_str(),
            bottom.x,
            bottom.y,
            bottom.width,
            bottom.height
        ),
        ("bottom", 10, 766, 1260, 24)
    );
    let top = find("four-top");
    assert_eq!(
        (top.layer.as_str(), top.x, top.y, top.width, top.height),
        ("top", 8, 8, 1264, 32)
    );
    let ov = find("four-overlay");
    assert_eq!(
        (ov.layer.as_str(), ov.x, ov.y, ov.width, ov.height),
        ("overlay", 0, 0, 1280, 800)
    );

    // Overlay is topmost and stretches over the full output.
    let shot = h.dir.join("four1.ppm");
    send_control(&h.control, &format!("screenshot {}", shot.display()));
    wait_file(&shot, Duration::from_secs(5));
    let (w, _, rgb) = parse_ppm(&shot);
    assert_eq!(pixel(&rgb, w, 640, 16), [0x70, 0x80, 0x90]);
    assert_eq!(pixel(&rgb, w, 640, 776), [0x70, 0x80, 0x90]);

    // Destroy the overlay: top panel, bottom bar and background show through
    // at their arranged positions.
    drop(overlay);
    send_control(&h.control, "sync");
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.layer_overlay == 0);
    assert_eq!(s.layer_background, 1);
    assert_eq!(s.layer_bottom, 1);
    assert_eq!(s.layer_top, 1);
    assert!(s.layer_info.iter().all(|l| l.namespace != "four-overlay"));

    let shot2 = h.dir.join("four2.ppm");
    send_control(&h.control, &format!("screenshot {}", shot2.display()));
    wait_file(&shot2, Duration::from_secs(5));
    let (w, _, rgb) = parse_ppm(&shot2);
    assert_eq!(pixel(&rgb, w, 640, 16), [0x40, 0x50, 0x60], "top panel");
    assert_eq!(pixel(&rgb, w, 640, 776), [0x20, 0x30, 0x40], "bottom bar");
    assert_eq!(
        pixel(&rgb, w, 640, 400),
        [0x10, 0x20, 0x30],
        "background layer"
    );
}

#[test]
fn client_disconnect_removes_window_and_refocuses() {
    let h = Harness::start("disconnect", "1024x768");
    let (mut client1, log1) = h.client(
        &[
            "--title", "Keep One", "--app-id", "keep-one", "--width", "400", "--height", "300",
        ],
        "c1.log",
    );
    wait_file_contains(&log1, "configured", Duration::from_secs(10));
    wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 1);

    let (mut client2, log2) = h.client(
        &[
            "--title", "Go Away", "--app-id", "go-away", "--width", "400", "--height", "300",
        ],
        "c2.log",
    );
    wait_file_contains(&log2, "configured", Duration::from_secs(10));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 2);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, Some(2));

    // Killing a client without a close request must remove its window and
    // move focus back to the remaining mapped window.
    let _ = client2.0.kill();
    let _ = client2.0.wait();
    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.windows == 1 && s.focused_id == Some(1)
    });
    assert_status_consistent(&s);
    assert_eq!(window_by_id(&s, 1).title, "Keep One");
    assert!(window_by_id(&s, 1).focused);
    assert!(
        client1.0.try_wait().unwrap().is_none(),
        "unrelated client must stay alive"
    );

    // Super+Q closes the focused window through the keyboard shortcut path.
    send_control(&h.control, "key 125 down");
    send_control(&h.control, "key 16 down"); // KEY_Q
    send_control(&h.control, "key 16 up");
    send_control(&h.control, "key 125 up");
    wait_file_contains(&log1, "close", Duration::from_secs(5));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 0);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, None);
    let log1_text = std::fs::read_to_string(&log1).unwrap_or_default();
    assert!(
        !log1_text.contains("key 16 pressed"),
        "Super+Q press must not be forwarded to the client: {log1_text}"
    );
    assert!(
        !log1_text.contains("key 16 released"),
        "Super+Q release must not be forwarded to the client: {log1_text}"
    );
}

#[test]
fn keyboard_shortcuts_modifiers_and_normal_keys() {
    let h = Harness::start("keyboard", "1024x768");
    let (_client1, log1) = h.client(
        &[
            "--title", "Key One", "--app-id", "key-one", "--width", "400", "--height", "300",
        ],
        "k1.log",
    );
    wait_file_contains(&log1, "configured", Duration::from_secs(10));
    wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 1);
    let (_client2, log2) = h.client(
        &[
            "--title", "Key Two", "--app-id", "key-two", "--width", "400", "--height", "300",
        ],
        "k2.log",
    );
    wait_file_contains(&log2, "configured", Duration::from_secs(10));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 2);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, Some(2));

    // Normal keys are forwarded with Linux evdev keycodes: KEY_A = 30.
    send_control(&h.control, "key 30 down");
    send_control(&h.control, "key 30 up");
    wait_file_contains(&log2, "key 30 pressed", Duration::from_secs(5));
    wait_file_contains(&log2, "key 30 released", Duration::from_secs(5));

    // Several keys pressed and released in sequence keep their order.
    send_control(&h.control, "key 30 down"); // A
    send_control(&h.control, "key 48 down"); // B
    send_control(&h.control, "key 48 up");
    send_control(&h.control, "key 30 up");
    wait_file_contains(&log2, "key 48 released", Duration::from_secs(5));
    let text2 = std::fs::read_to_string(&log2).unwrap();
    let last = |needle: &str| {
        text2
            .rfind(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    };
    assert!(last("key 30 pressed") < last("key 48 pressed"));
    assert!(last("key 48 pressed") < last("key 48 released"));
    assert!(last("key 48 released") < last("key 30 released"));

    // Super+Tab switches focus to window 1 and is consumed by the compositor.
    send_control(&h.control, "key 125 down"); // KEY_LEFTMETA
    send_control(&h.control, "key 15 down"); // KEY_TAB
    send_control(&h.control, "key 15 up");
    send_control(&h.control, "key 125 up");
    let s = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.focused_id == Some(1)
    });
    assert_status_consistent(&s);
    let t1 = std::fs::read_to_string(&log1).unwrap_or_default();
    let t2 = std::fs::read_to_string(&log2).unwrap_or_default();
    assert!(
        !t1.contains("key 15") && !t2.contains("key 15"),
        "Super+Tab must not forward Tab: k1={t1:?} k2={t2:?}"
    );

    // Super+Right moves window 1 by move_step (40 px) and is consumed.
    let before_x = window_by_id(&read_status(&h.status).unwrap(), 1).x;
    send_control(&h.control, "key 125 down");
    send_control(&h.control, "key 106 down"); // KEY_RIGHT
    send_control(&h.control, "key 106 up");
    send_control(&h.control, "key 125 up");
    let s = wait_status(&h.status, Duration::from_secs(5), |s| {
        s.windows_info
            .iter()
            .find(|w| w.id == 1)
            .map(|w| w.x == before_x + 40)
            .unwrap_or(false)
    });
    assert_status_consistent(&s);
    let t1 = std::fs::read_to_string(&log1).unwrap_or_default();
    assert!(
        !t1.contains("key 106"),
        "Super+Right must not forward Right: {t1:?}"
    );

    // After Super is released, Q is a normal key again (no stale modifier).
    send_control(&h.control, "key 16 down"); // KEY_Q
    send_control(&h.control, "key 16 up");
    wait_file_contains(&log1, "key 16 pressed", Duration::from_secs(5));
    wait_file_contains(&log1, "key 16 released", Duration::from_secs(5));

    // Super+Q closes the focused window and its press/release are consumed.
    send_control(&h.control, "key 125 down");
    send_control(&h.control, "key 16 down");
    send_control(&h.control, "key 16 up");
    send_control(&h.control, "key 125 up");
    wait_file_contains(&log1, "close", Duration::from_secs(5));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.windows == 1 && s.focused_id == Some(2)
    });
    assert_status_consistent(&s);
    let t1 = std::fs::read_to_string(&log1).unwrap_or_default();
    assert_eq!(
        t1.matches("key 16 pressed").count(),
        1,
        "only the normal Q press may reach the client: {t1:?}"
    );
    assert_eq!(
        t1.matches("key 16 released").count(),
        1,
        "only the normal Q release may reach the client: {t1:?}"
    );
}

#[test]
fn status_focus_is_consistent_across_window_lifecycle() {
    let h = Harness::start("focus-consistency", "1024x768");
    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.backend == "headless"
    });
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, None);
    assert!(s.windows_info.is_empty());

    let (_c1, log1) = h.client(
        &[
            "--title",
            "Consistency One",
            "--app-id",
            "consistency-one",
            "--width",
            "400",
            "--height",
            "300",
        ],
        "f1.log",
    );
    wait_file_contains(&log1, "configured", Duration::from_secs(10));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 1);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, Some(1));

    let (mut c2, log2) = h.client(
        &[
            "--title",
            "Consistency Two",
            "--app-id",
            "consistency-two",
            "--width",
            "400",
            "--height",
            "300",
        ],
        "f2.log",
    );
    wait_file_contains(&log2, "configured", Duration::from_secs(10));
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 2);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, Some(2));

    for id in [1u64, 2, 1, 2] {
        send_control(&h.control, &format!("focus {id}"));
        let s = wait_status(&h.status, Duration::from_secs(5), |s| {
            s.focused_id == Some(id)
        });
        assert_status_consistent(&s);
    }

    // Kill the focused window: focus falls back to the remaining window.
    let _ = c2.0.kill();
    let _ = c2.0.wait();
    let s = wait_status(&h.status, Duration::from_secs(10), |s| {
        s.windows == 1 && s.focused_id == Some(1)
    });
    assert_status_consistent(&s);

    // Close the last window with Super+Q: focused_id must become None.
    send_control(&h.control, "key 125 down");
    send_control(&h.control, "key 16 down");
    send_control(&h.control, "key 16 up");
    send_control(&h.control, "key 125 up");
    let s = wait_status(&h.status, Duration::from_secs(10), |s| s.windows == 0);
    assert_status_consistent(&s);
    assert_eq!(s.focused_id, None);
    assert_eq!(s.focus, None);
}

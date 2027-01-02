//! HashWM compositor entry point.

use hash_wm::compositor::HashWm;
use hash_wm::config::WmConfig;
use hash_wm::drm::DrmOptions;
use hash_wm::headless::HeadlessOptions;
use smithay::reexports::wayland_server::Display;
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Args {
    backend: String,
    socket: Option<String>,
    status_file: Option<PathBuf>,
    control: Option<PathBuf>,
    size: (i32, i32),
    config_path: Option<PathBuf>,
}

fn usage() {
    println!(
        "hash-wm {VERSION} — HashOS Wayland compositor\n\
         \n\
         USAGE:\n  hash-wm [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \x20 --backend auto|headless|drm   Backend to use (default: auto)\n\
         \x20 --socket NAME                 Wayland socket name (default: auto)\n\
         \x20 --status-file PATH            Write runtime status JSON to PATH\n\
         \x20 --control PATH                Listen for test/automation commands on PATH\n\
         \x20 --size WxH                    Virtual output size (default: 1280x800)\n\
         \x20 --config PATH                 TOML configuration file\n\
         \x20 --version                     Print version\n\
         \x20 --help                        Print this help"
    );
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args {
        backend: "auto".into(),
        socket: None,
        status_file: None,
        control: None,
        size: (1280, 800),
        config_path: None,
    };
    let mut raw = std::env::args().skip(1);
    while let Some(arg) = raw.next() {
        let mut next = |name: &str| -> Result<String, String> {
            raw.next().ok_or_else(|| format!("{name} requires a value"))
        };
        match arg.as_str() {
            "--backend" => args.backend = next("--backend")?,
            "--socket" => args.socket = Some(next("--socket")?),
            "--status-file" => args.status_file = Some(PathBuf::from(next("--status-file")?)),
            "--control" => args.control = Some(PathBuf::from(next("--control")?)),
            "--config" => args.config_path = Some(PathBuf::from(next("--config")?)),
            "--size" => {
                let value = next("--size")?;
                let (w, h) = value
                    .split_once('x')
                    .or_else(|| value.split_once('X'))
                    .ok_or_else(|| format!("invalid --size {value:?}; expected WxH"))?;
                let w: i32 = w
                    .parse()
                    .map_err(|_| format!("invalid width in {value:?}"))?;
                let h: i32 = h
                    .parse()
                    .map_err(|_| format!("invalid height in {value:?}"))?;
                args.size = (w, h);
            }
            "--version" | "-V" => {
                println!("hash-wm {VERSION}");
                return Ok(None);
            }
            "--help" | "-h" => {
                usage();
                return Ok(None);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if !matches!(args.backend.as_str(), "auto" | "headless" | "drm") {
        return Err(format!(
            "invalid --backend {:?}; expected auto, headless or drm",
            args.backend
        ));
    }
    if args.size.0 < 320 || args.size.1 < 240 {
        return Err(format!(
            "invalid --size {}x{}; minimum is 320x240",
            args.size.0, args.size.1
        ));
    }
    Ok(Some(args))
}

fn new_display() -> Result<Display<HashWm>, Box<dyn std::error::Error>> {
    let display: Display<HashWm> = Display::new()?;
    Ok(display)
}

fn main() {
    hash_core::logging::init();

    let args = match parse_args() {
        Ok(Some(args)) => args,
        Ok(None) => return,
        Err(err) => {
            eprintln!("hash-wm: {err}");
            std::process::exit(2);
        }
    };

    let config = match args.config_path.as_deref() {
        Some(path) => match WmConfig::load_or_default(path) {
            Ok(cfg) => cfg,
            Err(err) => {
                log::error!("failed to load config {}: {err}", path.display());
                std::process::exit(2);
            }
        },
        None => WmConfig::default(),
    };

    let status_path = args.status_file.clone();
    let control_path = args.control.clone();

    if args.backend == "drm" || args.backend == "auto" {
        let display = match new_display() {
            Ok(d) => d,
            Err(err) => {
                log::error!("failed to create Wayland display: {err}");
                std::process::exit(1);
            }
        };
        let opts = DrmOptions {
            socket: args.socket.clone(),
            status_path: status_path.clone(),
            control_path: control_path.clone(),
            config: config.clone(),
        };
        match hash_wm::drm::run_drm(display, opts) {
            Ok(()) => return,
            Err(err) if args.backend == "drm" => {
                log::error!("drm backend failed: {err}");
                std::process::exit(1);
            }
            Err(err) => {
                log::warn!("drm backend unavailable ({err}); falling back to headless backend");
            }
        }
    }

    let display = match new_display() {
        Ok(d) => d,
        Err(err) => {
            log::error!("failed to create Wayland display: {err}");
            std::process::exit(1);
        }
    };
    let opts = HeadlessOptions {
        socket: args.socket.clone(),
        status_path,
        control_path,
        size: args.size,
        config,
    };
    if let Err(err) = hash_wm::headless::run_headless(display, opts) {
        log::error!("headless backend failed: {err}");
        std::process::exit(1);
    }
}

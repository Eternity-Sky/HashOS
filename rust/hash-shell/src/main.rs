//! HashShell — HashOS desktop shell for HashWM.

mod font;
mod layout;
mod render;
mod status;
mod wayland;

use wayland::ShellOptions;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() {
    println!(
        "hash-shell {VERSION} — HashOS desktop shell\n\
         \n\
         USAGE:\n  hash-shell [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \x20 --theme hash-dark|hash-light   Theme (default: env HASH_SHELL_THEME or hash-dark)\n\
         \x20 --status-file PATH            Write runtime status JSON to PATH\n\
         \x20 --font PATH                   UI font file (CJK preferred)\n\
         \x20 --terminal-cmd CMD            Terminal command used by the launcher\n\
         \x20 --version                     Print version\n\
         \x20 --help                        Print this help"
    );
}

fn parse_args() -> Result<Option<ShellOptions>, String> {
    let mut opts = ShellOptions {
        theme_name: std::env::var("HASH_SHELL_THEME")
            .ok()
            .or_else(|| std::env::var("HASH_THEME").ok()),
        status_file: std::env::var("HASH_SHELL_STATUS_FILE")
            .ok()
            .filter(|s| !s.is_empty())
            .map(Into::into),
        terminal_cmd: "foot".into(),
        font_path: None,
    };
    let mut raw = std::env::args().skip(1);
    while let Some(arg) = raw.next() {
        let mut value = |name: &str| -> Result<String, String> {
            raw.next().ok_or_else(|| format!("{name} requires a value"))
        };
        match arg.as_str() {
            "--theme" => opts.theme_name = Some(value("--theme")?),
            "--status-file" => opts.status_file = Some(value("--status-file")?.into()),
            "--font" => opts.font_path = Some(value("--font")?),
            "--terminal-cmd" => opts.terminal_cmd = value("--terminal-cmd")?,
            "--version" | "-V" => {
                println!("hash-shell {VERSION}");
                return Ok(None);
            }
            "--help" | "-h" => {
                usage();
                return Ok(None);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Some(opts))
}

fn main() {
    hash_core::logging::init();
    let opts = match parse_args() {
        Ok(Some(o)) => o,
        Ok(None) => return,
        Err(err) => {
            eprintln!("hash-shell: {err}");
            std::process::exit(2);
        }
    };
    if let Err(err) = wayland::run(opts) {
        log::error!("hash-shell failed: {err}");
        std::process::exit(1);
    }
}

//! Test/automation control channel for HashWM.
//!
//! The compositor listens on a Unix socket and accepts newline-delimited
//! commands. Commands are injected into the same input/rendering paths as
//! real libinput events and client commits. Used by automated tests and by
//! the live verification probe; disabled unless `--control <path>` is given.
//!
//! Connections are handled one at a time, in accept order, so commands sent
//! on sequential connections can never be reordered relative to each other
//! (important for pointer-motion followed by pointer-button sequences).

use crate::compositor::CalloopData;
use smithay::reexports::calloop::{
    channel::{channel, Event as ChannelEvent},
    LoopHandle,
};
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::thread;

/// Bind the control socket and wire its command channel into `loop_handle`.
pub fn setup_control(
    path: &Path,
    loop_handle: &LoopHandle<'static, CalloopData>,
) -> std::io::Result<()> {
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let listener = UnixListener::bind(path)?;
    let (tx, rx) = channel::<String>();

    loop_handle
        .insert_source(rx, |event, _, data| {
            if let ChannelEvent::Msg(line) = event {
                data.state.handle_control(&line);
                data.state.redraw();
                let _ = data.display_handle.flush_clients();
            }
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    thread::Builder::new()
        .name("hashwm-control".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let reader = BufReader::new(stream);
                for line in reader.lines() {
                    match line {
                        Ok(line) => {
                            let line = line.trim().to_string();
                            if !line.is_empty() && tx.send(line).is_err() {
                                return;
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    Ok(())
}

/// Send one control command to a compositor control socket.
pub fn send_control(path: &Path, command: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut stream = std::os::unix::net::UnixStream::connect(path)?;
    stream.write_all(command.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()
}

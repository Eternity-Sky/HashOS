//! Headless (virtual output) backend for CI and automated tests.
//!
//! Uses the same Smithay state, protocol handlers and pixman rendering path
//! as the DRM backend, but renders into an offscreen image and exposes a
//! Wayland socket. Frames are rendered only when the scene changes.

use crate::compositor::{CalloopData, ClientState, HashWm};
use crate::config::WmConfig;
use smithay::{
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        wayland_server::Display,
    },
    wayland::socket::ListeningSocketSource,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Options for the headless backend.
pub struct HeadlessOptions {
    pub socket: Option<String>,
    pub status_path: Option<PathBuf>,
    pub control_path: Option<PathBuf>,
    pub size: (i32, i32),
    pub config: WmConfig,
}

/// Run the compositor with the headless backend until asked to quit.
pub fn run_headless(
    mut display: Display<HashWm>,
    opts: HeadlessOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<CalloopData> = EventLoop::try_new()?;
    let display_handle = display.handle();
    let mut state = HashWm::new(
        &display_handle,
        opts.size,
        opts.config,
        "headless",
        opts.status_path.clone(),
    )?;
    state.loop_signal = Some(event_loop.get_signal());

    let listening_socket = match &opts.socket {
        Some(name) => ListeningSocketSource::with_name(name)?,
        None => ListeningSocketSource::new_auto()?,
    };
    let socket_name = listening_socket.socket_name().to_os_string();
    state.socket_name = socket_name.clone();
    std::env::set_var("WAYLAND_DISPLAY", &socket_name);
    log::info!(
        "hashwm headless backend: wayland socket {:?} size {}x{}",
        socket_name,
        opts.size.0,
        opts.size.1
    );

    let loop_handle = event_loop.handle();
    loop_handle
        .insert_source(
            listening_socket,
            |client_stream, _, data: &mut CalloopData| {
                if let Err(err) = data
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                {
                    log::warn!("failed to insert client: {err}");
                }
            },
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

    loop_handle
        .insert_source(
            Generic::new(display, Interest::READ, Mode::Level),
            |_, display, data: &mut CalloopData| {
                // Safety: the display is owned by the event loop and not dropped here.
                unsafe {
                    display
                        .get_mut()
                        .dispatch_clients(&mut data.state)
                        .map_err(|e| {
                            std::io::Error::new(std::io::ErrorKind::Other, e.to_string())
                        })?;
                }
                data.state.cleanup_dead();
                if data.state.dirty {
                    data.state.redraw();
                }
                let _ = data.display_handle.flush_clients();
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

    if let Some(control_path) = &opts.control_path {
        crate::control::setup_control(control_path, &loop_handle)?;
    }

    state.write_status();
    state.redraw();

    let mut data = CalloopData {
        state,
        display_handle,
    };
    event_loop.run(None, &mut data, |_| {})?;
    data.state.redraw();
    data.state.write_status();
    log::info!("hashwm headless backend exited cleanly");
    Ok(())
}

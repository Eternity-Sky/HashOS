//! DRM/KMS + libinput + libseat backend for real hardware.
//!
//! Rendering uses the same Smithay state and pixman renderer as the headless
//! backend. Each rendered frame is copied into a DRM dumb buffer and presented
//! with a modeset commit (first frame) or page flip (later frames).

use crate::compositor::{CalloopData, ClientState, HashWm};
use crate::config::WmConfig;
use smithay::{
    backend::{
        drm::{
            DrmDevice, DrmDeviceFd, DrmDeviceNotifier, DrmEvent, DrmSurface, PlaneConfig,
            PlaneState,
        },
        input::{
            AbsolutePositionEvent, Event, InputBackend, InputEvent, KeyboardKeyEvent,
            PointerButtonEvent, PointerMotionEvent,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::primary_gpu,
    },
    reexports::{
        calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction},
        drm::{
            self,
            buffer::Buffer as _,
            buffer::DrmFourcc,
            control::{connector, crtc, framebuffer, Device as DrmControlDevice},
        },
        input::Libinput,
        rustix::fs::OFlags,
        wayland_server::Display,
    },
    utils::{
        Buffer as BufferCoords, DeviceFd, Logical, Physical, Point, Rectangle, Size, Transform,
    },
    wayland::socket::ListeningSocketSource,
};
use std::path::PathBuf;
use std::sync::Arc;

/// Options for the DRM backend.
pub struct DrmOptions {
    pub socket: Option<String>,
    pub status_path: Option<PathBuf>,
    pub control_path: Option<PathBuf>,
    pub config: WmConfig,
}

/// DRM output state used to present rendered frames.
pub struct DrmPresent {
    pub surface: DrmSurface,
    pub device: DrmDeviceFd,
    pub framebuffer: framebuffer::Handle,
    pub buffer: drm::control::dumbbuffer::DumbBuffer,
    pub size: (u32, u32),
    first_frame: bool,
}

impl DrmPresent {
    /// Copy the rendered image into the dumb buffer and present it.
    pub fn present_image(
        &mut self,
        image: &smithay::reexports::pixman::Image<'static, 'static>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let width = image.width();
        let height = image.height();
        let stride = image.stride();
        let src = unsafe { std::slice::from_raw_parts(image.data() as *const u8, stride * height) };
        let (w, h) = self.size;
        let copy_w = width.min(w as usize) * 4;
        let copy_h = height.min(h as usize);
        {
            let mut mapping = self.device.map_dumb_buffer(&mut self.buffer)?;
            let dst: &mut [u8] = mapping.as_mut();
            let pitch = self.buffer.pitch() as usize;
            for y in 0..copy_h {
                let src_start = y * stride;
                let dst_start = y * pitch;
                if src_start + copy_w <= src.len() && dst_start + copy_w <= dst.len() {
                    dst[dst_start..dst_start + copy_w]
                        .copy_from_slice(&src[src_start..src_start + copy_w]);
                }
            }
        }

        let plane_config = PlaneConfig {
            src: Rectangle::<f64, BufferCoords>::from_size(
                Size::from((width as i32, height as i32)).to_f64(),
            ),
            dst: Rectangle::<i32, Physical>::from_size((w as i32, h as i32).into()),
            transform: Transform::Normal,
            alpha: 1.0,
            damage_clips: None,
            fb: self.framebuffer,
            fence: None,
        };
        let planes = [PlaneState {
            handle: self.surface.plane(),
            config: Some(plane_config),
        }];
        if self.first_frame {
            self.surface.commit(planes, false)?;
            self.first_frame = false;
        } else {
            self.surface.page_flip(planes, true)?;
        }
        Ok(())
    }
}

fn find_output(
    device: &DrmDeviceFd,
) -> Result<(crtc::Handle, connector::Handle, drm::control::Mode), Box<dyn std::error::Error>> {
    let resources = device.resource_handles()?;
    let mut last_err: Option<String> = None;
    for conn_handle in resources.connectors() {
        let conn = match device.get_connector(*conn_handle, true) {
            Ok(c) => c,
            Err(err) => {
                last_err = Some(format!("connector probe failed: {err}"));
                continue;
            }
        };
        if conn.state() != connector::State::Connected || conn.modes().is_empty() {
            continue;
        }
        let mode = conn.modes()[0];
        for enc_handle in conn.encoders() {
            if let Ok(enc) = device.get_encoder(*enc_handle) {
                if let Some(crtc) = enc.crtc() {
                    return Ok((crtc, *conn_handle, mode));
                }
                let _ = enc;
            }
        }
        last_err = Some("connected connector has no CRTC".into());
    }
    Err(last_err
        .unwrap_or_else(|| "no connected DRM connector with a mode found".into())
        .into())
}

/// Run the compositor with the DRM/KMS backend until asked to quit.
pub fn run_drm(
    display: Display<HashWm>,
    opts: DrmOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut session, session_notifier) = LibSeatSession::new()?;
    let seat_name = session.seat();

    let gpu_path = primary_gpu(&seat_name)?
        .ok_or_else(|| format!("no primary GPU found for seat {seat_name}"))?;
    log::info!("drm backend: seat={seat_name} gpu={}", gpu_path.display());

    let fd = session.open(&gpu_path, OFlags::RDWR | OFlags::CLOEXEC)?;
    let drm_fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (mut drm_device, drm_notifier) = DrmDevice::new(drm_fd.clone(), true)?;
    let (crtc, connector, mode) = find_output(&drm_fd)?;
    let (mw, mh) = mode.size();
    log::info!("drm backend: using crtc={crtc:?} connector={connector:?} mode={mw}x{mh}");

    let surface = drm_device.create_surface(crtc, mode, &[connector])?;
    let size = (mw as u32, mh as u32);
    let buffer = drm_fd.create_dumb_buffer((size.0, size.1), DrmFourcc::Argb8888, 32)?;
    let framebuffer = drm_fd.add_framebuffer(&buffer, 32, 32)?;

    let mut event_loop: EventLoop<CalloopData> = EventLoop::try_new()?;
    let display_handle = display.handle();
    let mut state = HashWm::new(
        &display_handle,
        (size.0 as i32, size.1 as i32),
        opts.config,
        "drm",
        opts.status_path.clone(),
    )?;
    state.loop_signal = Some(event_loop.get_signal());
    state.present = Some(DrmPresent {
        surface,
        device: drm_fd,
        framebuffer,
        buffer,
        size,
        first_frame: true,
    });

    let listening_socket = match &opts.socket {
        Some(name) => ListeningSocketSource::with_name(name)?,
        None => ListeningSocketSource::new_auto()?,
    };
    let socket_name = listening_socket.socket_name().to_os_string();
    state.socket_name = socket_name.clone();
    std::env::set_var("WAYLAND_DISPLAY", &socket_name);
    log::info!(
        "hashwm drm backend: wayland socket {:?} size {}x{}",
        socket_name,
        size.0,
        size.1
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

    // libseat session events (VT switch / pause).
    loop_handle
        .insert_source(
            session_notifier,
            |event, _, data: &mut CalloopData| match event {
                SessionEvent::PauseSession => {
                    log::info!("session paused");
                }
                SessionEvent::ActivateSession => {
                    log::info!("session activated");
                    if let Some(present) = data.state.present.as_ref() {
                        if let Err(err) = present.surface.reset_state() {
                            log::warn!("drm reset_state failed: {err}");
                        }
                    }
                    data.state.dirty = true;
                    data.state.redraw();
                }
            },
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

    // DRM events (vblank / errors).
    loop_handle
        .insert_source(
            drm_notifier,
            |event, _, _data: &mut CalloopData| match event {
                DrmEvent::VBlank(_) => {}
                DrmEvent::Error(err) => log::warn!("drm event error: {err}"),
            },
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

    // libinput (udev, libseat device access).
    let mut libinput =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput
        .udev_assign_seat(&seat_name)
        .map_err(|_| format!("failed to assign libinput to seat {seat_name}"))?;
    let input_backend = LibinputInputBackend::new(libinput);
    loop_handle
        .insert_source(input_backend, |event, _, data: &mut CalloopData| {
            process_input(&mut data.state, event);
            if data.state.dirty {
                data.state.redraw();
            }
            let _ = data.display_handle.flush_clients();
        })
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

    if let Some(control_path) = &opts.control_path {
        crate::control::setup_control(control_path, &loop_handle)?;
    }

    state.write_status();
    state.redraw();

    // Keep the DRM device alive for the lifetime of the event loop.
    let _keep_device: DrmDevice = drm_device;

    let mut data = CalloopData {
        state,
        display_handle,
    };
    let result = event_loop.run(None, &mut data, |_| {});
    if let Err(err) = result {
        log::error!("event loop error: {err}");
    }
    data.state.write_status();
    log::info!("hashwm drm backend exited cleanly");
    Ok(())
}

fn process_input<I: InputBackend>(state: &mut HashWm, event: InputEvent<I>) {
    match event {
        InputEvent::Keyboard { event } => {
            let time = Event::time_msec(&event);
            state.handle_keyboard(event.key_code().raw(), event.state(), time);
        }
        InputEvent::PointerMotion { event } => {
            let time = Event::time_msec(&event);
            let delta = event.delta();
            let pos: Point<f64, Logical> = state.pointer_location + delta;
            state.handle_pointer_motion(pos, time);
        }
        InputEvent::PointerMotionAbsolute { event } => {
            let time = Event::time_msec(&event);
            let size = Size::from(state.output_size);
            let pos = event.position_transformed(size);
            state.handle_pointer_motion(pos, time);
        }
        InputEvent::PointerButton { event } => {
            let time = Event::time_msec(&event);
            state.handle_pointer_button(event.button_code(), event.state(), time);
        }
        _ => {}
    }
}

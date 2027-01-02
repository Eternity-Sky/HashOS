//! Core Smithay state and Wayland protocol handlers for HashWM.

use crate::config::WmConfig;
use crate::drm::DrmPresent;
use crate::grabs::MoveSurfaceGrab;
use crate::status::{LayerStatus, StatusSnapshot, WindowStatus};
use crate::wm::WmState;
use smithay::{
    backend::{
        allocator::Fourcc,
        input::{ButtonState, KeyState},
        renderer::{
            damage::OutputDamageTracker, element::surface::WaylandSurfaceRenderElement,
            pixman::PixmanRenderer, utils::on_commit_buffer_handler, Bind, Offscreen,
        },
    },
    desktop::{
        find_popup_root_surface, get_popup_toplevel_coords, layer_map_for_output, LayerSurface,
        PopupKind, PopupManager, Space, Window, WindowSurfaceType,
    },
    input::{
        keyboard::{keysyms, FilterResult, XkbConfig},
        pointer::{ButtonEvent, CursorImageStatus, Focus, MotionEvent},
        Seat, SeatHandler, SeatState,
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::LoopSignal,
        pixman::Image,
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            backend::ClientData,
            protocol::{wl_buffer, wl_output, wl_seat, wl_surface::WlSurface},
            Client, DisplayHandle, Resource,
        },
    },
    utils::{IsAlive, Logical, Point, Rectangle, Serial, Size, Transform, SERIAL_COUNTER},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            get_parent, is_sync_subsurface, with_states, CompositorClientState, CompositorHandler,
            CompositorState,
        },
        output::OutputManagerState,
        selection::{
            data_device::{
                set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState,
                ServerDndGrabHandler,
            },
            SelectionHandler,
        },
        shell::{
            wlr_layer::{
                Layer as WlrLayer, LayerSurface as WlrLayerSurface, LayerSurfaceData,
                WlrLayerShellHandler, WlrLayerShellState,
            },
            xdg::{
                PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
                XdgToplevelSurfaceData,
            },
        },
        shm::{ShmHandler, ShmState},
    },
};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

/// Calloop shared data.
pub struct CalloopData {
    pub state: HashWm,
    pub display_handle: DisplayHandle,
}

/// Default client data attached to every Wayland client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: smithay::reexports::wayland_server::backend::ClientId) {}
    fn disconnected(
        &self,
        _client_id: smithay::reexports::wayland_server::backend::ClientId,
        _reason: smithay::reexports::wayland_server::backend::DisconnectReason,
    ) {
    }
}

/// HashWM compositor state.
pub struct HashWm {
    pub start_time: Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub loop_signal: Option<LoopSignal>,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<HashWm>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,
    pub seat: Seat<HashWm>,

    pub output: Output,
    pub renderer: PixmanRenderer,
    pub screen: Image<'static, 'static>,
    pub damage_tracker: OutputDamageTracker,
    pub present: Option<DrmPresent>,

    pub wm: WmState,
    pub window_ids: HashMap<Window, u64>,
    pub windows: Vec<(u64, Window)>,
    pub pointer_location: Point<f64, Logical>,

    pub dirty: bool,
    pub frames: u64,
    pub output_size: (i32, i32),
    pub config: WmConfig,
    pub backend: String,
    pub status_path: Option<PathBuf>,
    pub closing: bool,
}

impl HashWm {
    /// Build compositor state with a single output of `size`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        display_handle: &DisplayHandle,
        size: (i32, i32),
        config: WmConfig,
        backend: &str,
        status_path: Option<PathBuf>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let start_time = Instant::now();
        let size = (size.0.max(320), size.1.max(240));

        let compositor_state = CompositorState::new::<Self>(display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(display_handle);
        let layer_shell_state = WlrLayerShellState::new::<Self>(display_handle);
        let shm_state = ShmState::new::<Self>(display_handle, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(display_handle);
        let data_device_state = DataDeviceState::new::<Self>(display_handle);
        let popups = PopupManager::default();

        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(display_handle, "seat0");
        let xkb = XkbConfig {
            layout: &config.keyboard_layout,
            ..Default::default()
        };
        seat.add_keyboard(xkb, 200, 25)?;
        seat.add_pointer();

        let output = Output::new(
            "hashwm-0".to_string(),
            PhysicalProperties {
                size: (size.0 * 264 / 1000, size.1 * 264 / 1000).into(),
                subpixel: Subpixel::Unknown,
                make: "HashOS".into(),
                model: "Virtual Output".into(),
            },
        );
        let mode = Mode {
            size: Size::from(size),
            refresh: 60000,
        };
        output.set_preferred(mode);
        output.change_current_state(
            Some(mode),
            Some(Transform::Normal),
            Some(Scale::Integer(1)),
            Some((0, 0).into()),
        );

        output.create_global::<Self>(display_handle);

        let mut space = Space::default();
        space.map_output(&output, (0, 0));

        let mut renderer = PixmanRenderer::new()?;
        let screen = renderer.create_buffer(Fourcc::Argb8888, Size::from(size))?;
        let damage_tracker = OutputDamageTracker::from_output(&output);

        let wm = WmState::new(
            size,
            config.gap,
            config.cascade,
            (config.window_width, config.window_height),
        );

        Ok(Self {
            start_time,
            socket_name: OsString::new(),
            display_handle: display_handle.clone(),
            space,
            loop_signal: None,
            compositor_state,
            xdg_shell_state,
            layer_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            popups,
            seat,
            output,
            renderer,
            screen,
            damage_tracker,
            present: None,
            wm,
            window_ids: HashMap::new(),
            windows: Vec::new(),
            pointer_location: (size.0 as f64 / 2.0, size.1 as f64 / 2.0).into(),
            dirty: true,
            frames: 0,
            output_size: size,
            config,
            backend: backend.to_string(),
            status_path,
            closing: false,
        })
    }

    /// Mark the scene dirty so the next event loop turn renders a frame.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Render a frame if the scene is dirty.
    pub fn redraw(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if let Err(err) = self.render_frame() {
            log::warn!("render error: {err}");
            self.dirty = true;
        }
    }

    fn render_frame(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.space.refresh();
        self.popups.cleanup();
        self.damage_tracker = OutputDamageTracker::from_output(&self.output);
        {
            let mut map = layer_map_for_output(&self.output);
            map.cleanup();
            map.arrange();
            // Ensure background layer has the correct size when anchor is all
            // and no size has been set yet (initial configure).
            if let Some(layer) = map.layers().find(|l| l.layer() == WlrLayer::Background) {
                layer.layer_surface().with_pending_state(|state| {
                    if state.size.w == 0
                        && state.size.h == 0
                        && state.anchor.anchored_horizontally()
                        && state.anchor.anchored_vertically()
                    {
                        state.size = (self.output_size.0 as i32, self.output_size.1 as i32).into();
                    }
                });
            }
        }

        let output = self.output.clone();
        {
            let mut framebuffer = self.renderer.bind(&mut self.screen)?;
            let no_custom: &[WaylandSurfaceRenderElement<PixmanRenderer>] = &[];
            let clear = self.config.clear_color();
            let result = smithay::desktop::space::render_output(
                &output,
                &mut self.renderer,
                &mut framebuffer,
                1.0,
                0,
                [&self.space],
                no_custom,
                &mut self.damage_tracker,
                clear,
            )?;
            let _ = result.damage;
        }

        if let Some(present) = self.present.as_mut() {
            present.present_image(&self.screen)?;
        }

        let time = self.start_time.elapsed();
        let output_for_frame = output.clone();
        for window in self.space.elements() {
            window.send_frame(&output, time, Some(Duration::ZERO), |_, _| {
                Some(output_for_frame.clone())
            });
        }
        {
            let map = layer_map_for_output(&output);
            for layer in map.layers() {
                layer.send_frame(&output, time, Some(Duration::ZERO), |_, _| {
                    Some(output_for_frame.clone())
                });
            }
        }

        self.frames += 1;
        Ok(())
    }

    /// Write the pixel buffer as binary PPM (P6) to `path`.
    pub fn write_ppm(&self, path: &Path) -> std::io::Result<()> {
        let width = self.screen.width();
        let height = self.screen.height();
        let stride = self.screen.stride();
        let data = unsafe { self.screen.data() };
        if data.is_null() {
            return Err(std::io::Error::other("null pixman buffer"));
        }
        let mut rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            let row = unsafe { std::slice::from_raw_parts(data.add(y * stride / 4), width) };
            for px in row {
                let v = *px;
                rgb.push(((v >> 16) & 0xff) as u8);
                rgb.push(((v >> 8) & 0xff) as u8);
                rgb.push((v & 0xff) as u8);
            }
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut out = Vec::with_capacity(rgb.len() + 32);
        out.extend_from_slice(format!("P6\n{width} {height}\n255\n").as_bytes());
        out.extend_from_slice(&rgb);
        std::fs::write(path, out)
    }

    /// Build a status snapshot of the current compositor state.
    pub fn snapshot(&self) -> StatusSnapshot {
        let mut windows_info = Vec::new();
        for w in self.wm.windows() {
            let focused = self.wm.focused() == Some(w.id);
            windows_info.push(WindowStatus {
                id: w.id,
                title: w.title.clone(),
                app_id: w.app_id.clone(),
                x: w.x,
                y: w.y,
                width: w.width,
                height: w.height,
                mapped: w.mapped,
                focused,
            });
        }

        let mut layer_info = Vec::new();
        let mut layer_background = 0;
        let mut layer_bottom = 0;
        let mut layer_top = 0;
        let mut layer_overlay = 0;
        {
            let mut map = layer_map_for_output(&self.output);
            map.arrange();
            for layer in map.layers() {
                let name = match layer.layer() {
                    WlrLayer::Background => {
                        layer_background += 1;
                        "background"
                    }
                    WlrLayer::Bottom => {
                        layer_bottom += 1;
                        "bottom"
                    }
                    WlrLayer::Top => {
                        layer_top += 1;
                        "top"
                    }
                    WlrLayer::Overlay => {
                        layer_overlay += 1;
                        "overlay"
                    }
                };
                let geo = map.layer_geometry(layer).unwrap_or_else(Rectangle::zero);
                layer_info.push(LayerStatus {
                    namespace: layer.namespace().to_string(),
                    layer: name.to_string(),
                    x: geo.loc.x,
                    y: geo.loc.y,
                    width: geo.size.w,
                    height: geo.size.h,
                });
            }
        }
        let layers = layer_background + layer_bottom + layer_top + layer_overlay;

        let focused_id = self.wm.focused();
        let focus = focused_id
            .and_then(|id| self.wm.get(id))
            .map(|w| w.title.clone());

        StatusSnapshot {
            pid: std::process::id(),
            backend: self.backend.clone(),
            socket: self.socket_name.to_string_lossy().to_string(),
            output: [self.output_size.0, self.output_size.1],
            frames: self.frames,
            windows: windows_info.len(),
            layers,
            layer_background,
            layer_bottom,
            layer_top,
            layer_overlay,
            focused_id,
            focus,
            windows_info,
            layer_info,
        }
    }

    /// Write status JSON if a status path is configured.
    pub fn write_status(&self) {
        if let Some(path) = &self.status_path {
            if let Err(err) = self.snapshot().write_to(path) {
                log::warn!("failed to write status {}: {err}", path.display());
            }
        }
    }

    /// Handle one control-channel command.
    pub fn handle_control(&mut self, line: &str) {
        let mut parts = line.split_whitespace();
        let Some(cmd) = parts.next() else {
            return;
        };
        let now = self.start_time.elapsed().as_millis() as u32;
        match cmd {
            "sync" => {
                self.cleanup_dead();
            }
            "quit" => {
                self.closing = true;
                if let Some(signal) = &self.loop_signal {
                    signal.stop();
                }
            }
            "screenshot" => {
                if let Some(path) = parts.next() {
                    self.dirty = true;
                    self.redraw();
                    if let Err(err) = self.write_ppm(Path::new(path)) {
                        log::warn!("screenshot failed: {err}");
                    }
                }
            }
            "pointer-move" => {
                let x: f64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let y: f64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                self.handle_pointer_motion((x, y).into(), now);
            }
            "pointer-button" => {
                let button = match parts.next().unwrap_or("left") {
                    "right" => BTN_RIGHT,
                    "middle" => BTN_MIDDLE,
                    _ => BTN_LEFT,
                };
                let pressed = parts.next().unwrap_or("down") == "down";
                let state = if pressed {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                self.handle_pointer_button(button, state, now);
            }
            "key" => {
                let code: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let pressed = parts.next().unwrap_or("down") == "down";
                let state = if pressed {
                    KeyState::Pressed
                } else {
                    KeyState::Released
                };
                self.handle_keyboard(code, state, now);
            }
            "focus" => {
                if let Some(id) = parts.next().and_then(|v| v.parse::<u64>().ok()) {
                    if self.wm.focus_window(id) {
                        self.apply_focus(0.into());
                    }
                }
            }
            "window-move" => {
                let x: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                let y: i32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                if let Some(id) = self.wm.focused() {
                    if let Some(pos) = self.wm.set_position(id, x, y) {
                        self.sync_window_locations();
                        let _ = pos;
                        self.mark_dirty();
                    }
                }
            }
            "close" => self.close_focused(),
            "windows" => self.log_windows(),
            _ => {
                log::warn!("unknown control command: {line}");
            }
        }
        self.write_status();
    }

    fn log_windows(&self) {
        for w in self.wm.windows() {
            log::info!(
                "window id={} title={:?} app_id={:?} pos=({}, {}) size={}x{} focused={}",
                w.id,
                w.title,
                w.app_id,
                w.x,
                w.y,
                w.width,
                w.height,
                self.wm.focused() == Some(w.id)
            );
        }
    }

    /// Mirror WM positions into the Smithay space.
    pub fn sync_window_locations(&mut self) {
        let updates: Vec<(Window, Point<i32, Logical>)> = self
            .windows
            .iter()
            .filter_map(|(id, window)| {
                self.wm
                    .get(*id)
                    .map(|w| (window.clone(), Point::from((w.x, w.y))))
            })
            .collect();
        for (window, loc) in updates {
            self.space.map_element(window, loc, false);
        }
    }

    /// Focus the WM-focused window and send activation state to clients.
    pub fn apply_focus(&mut self, serial: Serial) {
        let focused = self.wm.focused();
        let target = focused.and_then(|id| {
            self.windows
                .iter()
                .find(|(wid, _)| *wid == id)
                .map(|(_, window)| window.clone())
        });
        if let Some(window) = target {
            self.space.raise_element(&window, true);
            if let Some(toplevel) = window.toplevel() {
                let surface = toplevel.wl_surface().clone();
                if let Some(keyboard) = self.seat.get_keyboard() {
                    keyboard.set_focus(self, Some(surface), serial);
                }
            }
        } else if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, None::<WlSurface>, serial);
        }
        for (id, window) in &self.windows {
            let active = Some(*id) == focused;
            if window.set_activated(active) {
                if let Some(toplevel) = window.toplevel() {
                    toplevel.send_pending_configure();
                }
            }
        }
        self.mark_dirty();
    }

    fn layer_surface_at(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let map = layer_map_for_output(&self.output);
        for layer in [
            WlrLayer::Overlay,
            WlrLayer::Top,
            WlrLayer::Bottom,
            WlrLayer::Background,
        ] {
            if let Some(surface) = map.layer_under(layer, pos) {
                let geo = map
                    .layer_geometry(surface)
                    .unwrap_or_else(|| Rectangle::from_size((0, 0).into()));
                let local = pos - geo.loc.to_f64();
                if let Some((wl, p)) = surface.surface_under(local, WindowSurfaceType::ALL) {
                    return Some((wl, p.to_f64() + geo.loc.to_f64()));
                }
            }
        }
        None
    }

    /// Topmost surface (layer or window) under `pos`.
    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        if let Some(hit) = self.layer_surface_at(pos) {
            return Some(hit);
        }
        self.space
            .element_under(pos)
            .and_then(|(window, location)| {
                window
                    .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + location).to_f64()))
            })
    }

    /// Find a managed window by its toplevel surface.
    pub fn window_by_surface(&self, surface: &WlSurface) -> Option<Window> {
        self.windows
            .iter()
            .find(|(_, w)| {
                w.toplevel()
                    .map(|t| t.wl_surface() == surface)
                    .unwrap_or(false)
            })
            .map(|(_, w)| w.clone())
    }

    /// Handle pointer motion (used by libinput and control channel).
    pub fn handle_pointer_motion(&mut self, pos: Point<f64, Logical>, time: u32) {
        let clamped = Point::from((
            pos.x.clamp(0.0, (self.output_size.0 - 1).max(0) as f64),
            pos.y.clamp(0.0, (self.output_size.1 - 1).max(0) as f64),
        ));
        self.pointer_location = clamped;
        let serial = SERIAL_COUNTER.next_serial();
        let under = self.surface_under(clamped);
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.motion(
                self,
                under,
                &MotionEvent {
                    location: clamped,
                    serial,
                    time,
                },
            );
            pointer.frame(self);
        }
    }

    /// Handle pointer button (used by libinput and control channel).
    pub fn handle_pointer_button(&mut self, button: u32, state: ButtonState, time: u32) {
        let serial = SERIAL_COUNTER.next_serial();
        let location = self.pointer_location;
        let pointer = self.seat.get_pointer();
        if state == ButtonState::Pressed
            && !pointer.as_ref().map(|p| p.is_grabbed()).unwrap_or(false)
        {
            let layer_under = self.layer_surface_at(location).and_then(|(surface, _)| {
                let map = layer_map_for_output(&self.output);
                map.layer_for_surface(&surface, WindowSurfaceType::TOPLEVEL)
                    .map(|l| {
                        l.can_receive_keyboard_focus()
                            .then(|| l.wl_surface().clone())
                    })
            });
            match layer_under {
                Some(Some(layer_surface)) => {
                    // A layer surface is under the pointer: focus it only when
                    // it asks for keyboard interactivity, never a window behind it.
                    if let Some(keyboard) = self.seat.get_keyboard() {
                        keyboard.set_focus(self, Some(layer_surface), serial);
                    }
                }
                Some(None) => {}
                None => {
                    if let Some((window, _)) = self
                        .space
                        .element_under(location)
                        .map(|(w, l)| (w.clone(), l))
                    {
                        if let Some(id) = self.window_ids.get(&window).copied() {
                            if self.wm.focus_window(id) {
                                self.apply_focus(serial);
                            }
                        }
                    } else if let Some(keyboard) = self.seat.get_keyboard() {
                        keyboard.set_focus(self, None::<WlSurface>, serial);
                    }
                }
            }
        }
        if let Some(pointer) = pointer {
            pointer.button(
                self,
                &ButtonEvent {
                    button,
                    state,
                    serial,
                    time,
                },
            );
            pointer.frame(self);
            if state == ButtonState::Pressed {
                self.log_windows();
            }
        }
        self.write_status();
    }

    /// Handle a keyboard key (used by libinput and control channel).
    pub fn handle_keyboard(&mut self, keycode: u32, state: KeyState, time: u32) {
        let serial = SERIAL_COUNTER.next_serial();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let xkb_keycode = smithay::input::keyboard::Keycode::new(keycode);
        let result = keyboard.input::<(), _>(
            self,
            xkb_keycode,
            state,
            serial,
            time,
            |data, mods, keysym| {
                if state == KeyState::Pressed && mods.logo {
                    let sym = keysym.modified_sym().raw();
                    if let Some(cmd) = data.shortcut_for_sym(sym) {
                        data.run_shortcut(cmd, serial);
                        return FilterResult::Intercept(());
                    }
                }
                FilterResult::Forward
            },
        );
        let _ = result;
        self.write_status();
    }

    fn shortcut_for_sym(&self, sym: u32) -> Option<Shortcut> {
        match sym {
            s if s == keysyms::KEY_q || s == keysyms::KEY_Q => Some(Shortcut::Close),
            s if s == keysyms::KEY_Tab || s == keysyms::KEY_ISO_Left_Tab => {
                Some(Shortcut::NextWindow)
            }
            s if s == keysyms::KEY_Left => Some(Shortcut::Move(-1, 0)),
            s if s == keysyms::KEY_Right => Some(Shortcut::Move(1, 0)),
            s if s == keysyms::KEY_Up => Some(Shortcut::Move(0, -1)),
            s if s == keysyms::KEY_Down => Some(Shortcut::Move(0, 1)),
            _ => None,
        }
    }

    fn run_shortcut(&mut self, cmd: Shortcut, serial: Serial) {
        match cmd {
            Shortcut::Close => self.close_focused(),
            Shortcut::NextWindow => {
                if self.wm.focus_next().is_some() {
                    self.apply_focus(serial);
                }
            }
            Shortcut::Move(dx, dy) => {
                let step = self.config.move_step;
                if self.wm.move_focused(dx * step, dy * step).is_some() {
                    self.sync_window_locations();
                    self.mark_dirty();
                }
            }
        }
    }

    /// Ask the focused client to close.
    pub fn close_focused(&mut self) {
        let Some(id) = self.wm.focused() else {
            return;
        };
        if let Some((_, window)) = self.windows.iter().find(|(wid, _)| *wid == id) {
            if let Some(toplevel) = window.toplevel() {
                toplevel.send_close();
            }
        }
    }

    /// Remove a window from management (client destroyed or closed).
    fn destroy_window(&mut self, window: &Window) {
        let Some(id) = self.window_ids.remove(window) else {
            return;
        };
        self.windows.retain(|(wid, _)| *wid != id);
        self.space.unmap_elem(window);
        self.wm.remove_window(id);
        self.apply_focus(0.into());
        self.write_status();
        self.mark_dirty();
    }

    pub fn set_status_path(&mut self, path: Option<PathBuf>) {
        self.status_path = path;
    }

    /// Remove windows and layer surfaces whose clients disconnected.
    pub fn cleanup_dead(&mut self) {
        let dead: Vec<Window> = self
            .windows
            .iter()
            .filter(|(_, w)| !w.alive())
            .map(|(_, w)| w.clone())
            .collect();
        for window in dead {
            self.destroy_window(&window);
        }
        let layers_changed = {
            let mut map = layer_map_for_output(&self.output);
            let before = map.len();
            map.cleanup();
            map.len() != before
        };
        if layers_changed {
            self.mark_dirty();
            self.write_status();
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Shortcut {
    Close,
    NextWindow,
    Move(i32, i32),
}

impl CompositorHandler for HashWm {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);

        let mut root = surface.clone();
        if !is_sync_subsurface(surface) {
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
        }

        // Toplevel commit.
        if let Some(window) = self.window_by_surface(&root) {
            window.on_commit();
            let id = self.window_ids.get(&window).copied();
            if let Some(id) = id {
                let (title, app_id, initial_configure_sent) = with_states(&root, |states| {
                    let mut title = String::new();
                    let mut app = String::new();
                    if let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() {
                        let attrs = data.lock().unwrap();
                        if let Some(t) = &attrs.title {
                            title = t.clone();
                        }
                        if let Some(a) = &attrs.app_id {
                            app = a.clone();
                        }
                    }
                    let initial = states
                        .data_map
                        .get::<XdgToplevelSurfaceData>()
                        .map(|d| d.lock().unwrap().initial_configure_sent)
                        .unwrap_or(false);
                    (title, app, initial)
                });
                self.wm.set_metadata(id, &title, &app_id);
                let geo = window.geometry();
                if geo.size.w > 0 && geo.size.h > 0 {
                    self.wm.set_size(id, geo.size.w, geo.size.h);
                }
                if !initial_configure_sent {
                    if let Some(toplevel) = window.toplevel() {
                        toplevel.send_configure();
                    }
                }
                if let Some((x, y)) = self.wm.get(id).map(|w| (w.x, w.y)) {
                    if self.space.element_location(&window) != Some((x, y).into()) {
                        self.space.map_element(window.clone(), (x, y), false);
                    }
                }
            }
            self.write_status();
            self.mark_dirty();
        }

        // Layer surface commit.
        let layer_match = {
            let map = layer_map_for_output(&self.output);
            let found = map.layers().find(|l| l.wl_surface() == &root).cloned();
            found
        };
        if let Some(layer) = layer_match {
            let initial_configure_sent = with_states(layer.wl_surface(), |states| {
                states
                    .data_map
                    .get::<LayerSurfaceData>()
                    .map(|d| d.lock().unwrap().initial_configure_sent)
                    .unwrap_or(false)
            });
            let mut map = layer_map_for_output(&self.output);
            map.arrange();
            if layer.layer() == WlrLayer::Background {
                layer.layer_surface().with_pending_state(|state| {
                    if state.size.w == 0
                        && state.size.h == 0
                        && state.anchor.anchored_horizontally()
                        && state.anchor.anchored_vertically()
                    {
                        state.size = (self.output_size.0 as i32, self.output_size.1 as i32).into();
                    }
                });
            }
            drop(map);
            if !initial_configure_sent {
                layer.layer_surface().send_configure();
            } else {
                layer.layer_surface().send_pending_configure();
            }
            self.write_status();
            self.mark_dirty();
        }

        // Popups.
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(xdg)) = self.popups.find_popup(&root) {
            if !xdg.is_initial_configure_sent() {
                let _ = xdg.send_configure();
            }
        }

        // Drop windows whose client destroyed the toplevel.
        let dead: Vec<Window> = self
            .windows
            .iter()
            .filter(|(_, w)| !w.alive())
            .map(|(_, w)| w.clone())
            .collect();
        for window in dead {
            self.destroy_window(&window);
        }
    }
}

impl BufferHandler for HashWm {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for HashWm {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for HashWm {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let (title, app_id) = with_states(surface.wl_surface(), |states| {
            let mut title = String::new();
            let mut app = String::new();
            if let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() {
                let attrs = data.lock().unwrap();
                if let Some(t) = &attrs.title {
                    title = t.clone();
                }
                if let Some(a) = &attrs.app_id {
                    app = a.clone();
                }
            }
            (title, app)
        });
        let window = Window::new_wayland_window(surface);
        let id = self.wm.add_window(&title, &app_id);
        let (x, y) = self.wm.get(id).map(|w| (w.x, w.y)).unwrap_or((0, 0));
        window.set_activated(true);
        self.window_ids.insert(window.clone(), id);
        self.windows.push((id, window.clone()));
        self.space.map_element(window, (x, y), true);
        self.apply_focus(0.into());
        log::info!("new toplevel id={id} title={title:?} app_id={app_id:?} at=({x}, {y})");
        self.write_status();
        self.mark_dirty();
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        if let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(surface.clone())) {
            let output = self.output.clone();
            let output_geo = self
                .space
                .output_geometry(&output)
                .unwrap_or_else(Rectangle::zero);
            let mut target = output_geo;
            target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(surface.clone()));
            if let Some(window) = self.window_by_surface(&root) {
                if let Some(geo) = self.space.element_geometry(&window) {
                    target.loc -= geo.loc;
                }
            }
            surface.with_pending_state(|state| {
                state.geometry = state.positioner.get_unconstrained_geometry(target);
            });
        }
        if let Err(err) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            log::warn!("popup tracking failed: {err}");
        }
        self.mark_dirty();
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        surface.send_repositioned(token);
        self.mark_dirty();
    }

    fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::from_resource(&seat) else {
            return;
        };
        let wl_surface = surface.wl_surface().clone();
        let Some(pointer) = seat.get_pointer() else {
            return;
        };
        if !pointer.has_grab(serial) {
            return;
        }
        let Some(start_data) = pointer.grab_start_data() else {
            return;
        };
        if let Some((focus, _)) = start_data.focus.as_ref() {
            let focus_surface: &WlSurface = focus;
            if !focus_surface.id().same_client_as(&wl_surface.id()) {
                return;
            }
        }
        let Some(window) = self.window_by_surface(&wl_surface) else {
            return;
        };
        let Some(initial_window_location) = self.space.element_location(&window) else {
            return;
        };
        let grab = MoveSurfaceGrab {
            start_data,
            window,
            initial_window_location,
        };
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: wl_seat::WlSeat,
        _serial: Serial,
        _edges: xdg_toplevel::ResizeEdge,
    ) {
        let _ = surface;
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        let Some(window) = self.window_by_surface(surface.wl_surface()) else {
            return;
        };
        let Some(id) = self.window_ids.get(&window).copied() else {
            return;
        };
        surface.with_pending_state(|state| {
            state.size = Some(Size::from(self.output_size));
            state.states.set(xdg_toplevel::State::Maximized);
        });
        surface.send_pending_configure();
        self.wm.set_size(id, self.output_size.0, self.output_size.1);
        let (x, y) = (0, 0);
        if let Some(w) = self.wm.get_mut(id) {
            w.x = x;
            w.y = y;
        }
        self.space.map_element(window, (x, y), false);
        self.write_status();
        self.mark_dirty();
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|state| {
            state.states.unset(xdg_toplevel::State::Maximized);
        });
        surface.send_pending_configure();
        self.mark_dirty();
    }

    fn fullscreen_request(
        &mut self,
        surface: ToplevelSurface,
        _output: Option<wl_output::WlOutput>,
    ) {
        surface.with_pending_state(|state| {
            state.size = Some(Size::from(self.output_size));
            state.states.set(xdg_toplevel::State::Fullscreen);
        });
        surface.send_pending_configure();
        self.mark_dirty();
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|state| {
            state.states.unset(xdg_toplevel::State::Fullscreen);
        });
        surface.send_pending_configure();
        self.mark_dirty();
    }
}

impl WlrLayerShellHandler for HashWm {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        output: Option<wl_output::WlOutput>,
        layer: WlrLayer,
        namespace: String,
    ) {
        if let Some(wl_output) = output {
            if let Some(out) = smithay::output::Output::from_resource(&wl_output) {
                if out != self.output {
                    log::warn!(
                        "layer surface {} requested unknown output; using primary output",
                        namespace
                    );
                }
            }
        }
        let desktop = LayerSurface::new(surface, namespace.clone());
        {
            let mut map = layer_map_for_output(&self.output);
            if let Err(err) = map.map_layer(&desktop) {
                log::warn!("failed to map layer surface {namespace}: {err}");
                return;
            }
            let _ = map.arrange();
        }
        log::info!("new layer surface namespace={namespace:?} layer={layer:?}");
        self.write_status();
        self.mark_dirty();
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        let target = surface.wl_surface().clone();
        {
            let mut map = layer_map_for_output(&self.output);
            let found = map.layers().find(|l| l.wl_surface() == &target).cloned();
            if let Some(layer) = found {
                log::info!("layer destroyed namespace={:?}", layer.namespace());
                map.unmap_layer(&layer);
            }
        }
        self.write_status();
        self.mark_dirty();
    }

    fn ack_configure(
        &mut self,
        _surface: WlSurface,
        _configure: smithay::wayland::shell::wlr_layer::LayerSurfaceConfigure,
    ) {
    }
}

impl SeatHandler for HashWm {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<HashWm> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: CursorImageStatus) {}

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client);
    }
}

impl SelectionHandler for HashWm {
    type SelectionUserData = ();
}

impl DataDeviceHandler for HashWm {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for HashWm {}
impl ServerDndGrabHandler for HashWm {}

impl smithay::wayland::output::OutputHandler for HashWm {}

smithay::delegate_compositor!(HashWm);
smithay::delegate_shm!(HashWm);
smithay::delegate_xdg_shell!(HashWm);
smithay::delegate_layer_shell!(HashWm);
smithay::delegate_seat!(HashWm);
smithay::delegate_data_device!(HashWm);
smithay::delegate_output!(HashWm);

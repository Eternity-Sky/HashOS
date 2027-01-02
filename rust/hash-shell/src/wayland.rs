//! Wayland client runtime for HashShell: layer-shell surfaces, input handling
//! and the frame loop.

use crate::font::{load_font, FontSet};
use crate::layout::{
    self, launcher_button_rect, launcher_card_rect, launcher_entry_rect, memory_percent, ClockParts,
};
use crate::render::{pixmap_to_argb, render_background, render_overlay, render_panel};
use crate::status::ShellStatus;
use hash_theme::{dark_theme, light_theme, Theme};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsFd;
use std::path::PathBuf;
use std::time::Duration;
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

/// Options for the shell runtime.
#[derive(Debug, Clone)]
pub struct ShellOptions {
    pub theme_name: Option<String>,
    pub status_file: Option<PathBuf>,
    pub terminal_cmd: String,
    pub font_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayerRole {
    Background,
    Panel,
    Overlay,
}

struct LayerState {
    surface: wl_surface::WlSurface,
    layer_surface: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    width: u32,
    height: u32,
    configured: bool,
    buffer: Option<wl_buffer::WlBuffer>,
    pool_file: Option<File>,
    last_argb: Vec<u8>,
}

struct ShellUi {
    opts: ShellOptions,
    theme: Theme,
    fonts: Option<FontSet>,
    running: bool,
    start: std::time::Instant,

    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,

    bg: Option<LayerState>,
    panel: Option<LayerState>,
    overlay: Option<LayerState>,
    created: bool,

    pointer_surface: Option<wl_surface::WlSurface>,
    pointer_pos: (f64, f64),
    hover_launcher: bool,
    hover_entry: Option<usize>,

    clock: ClockParts,
    clock_text: String,
    memory_pct: u32,
    frames: u64,
    last_status: Option<ShellStatus>,
    last_clock_tick: i64,
    last_memory_tick: i64,
}

fn select_theme(name: Option<&str>) -> Theme {
    match name.unwrap_or("hash-dark") {
        "hash-light" | "light" => light_theme(),
        _ => dark_theme(),
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn clock_now() -> ClockParts {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        layout::clock_parts(
            tm.tm_year + 1900,
            (tm.tm_mon + 1) as u32,
            tm.tm_mday.clamp(1, 31) as u32,
            tm.tm_hour.clamp(0, 23) as u32,
            tm.tm_min.clamp(0, 59) as u32,
            tm.tm_wday.clamp(0, 6) as u32,
        )
    }
}

fn read_memory() -> (u64, u64) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let mut total = 0u64;
    let mut avail = 0u64;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        match key {
            "MemTotal:" => total = val,
            "MemAvailable:" => avail = val,
            _ => {}
        }
    }
    (total, avail)
}

impl ShellUi {
    fn new(opts: ShellOptions) -> Self {
        let theme = select_theme(opts.theme_name.as_deref());
        let fonts = load_font(opts.font_path.as_deref());
        let clock = clock_now();
        let cjk = fonts.as_ref().map(|f| f.cjk).unwrap_or(false);
        let clock_text = clock.panel_text(cjk);
        let (total, avail) = read_memory();
        let memory_pct = memory_percent(total, avail);
        Self {
            opts,
            theme,
            fonts,
            running: true,
            start: std::time::Instant::now(),
            compositor: None,
            shm: None,
            layer_shell: None,
            seat: None,
            pointer: None,
            keyboard: None,
            bg: None,
            panel: None,
            overlay: None,
            created: false,
            pointer_surface: None,
            pointer_pos: (0.0, 0.0),
            hover_launcher: false,
            hover_entry: None,
            clock,
            clock_text,
            memory_pct,
            frames: 0,
            last_status: None,
            last_clock_tick: 0,
            last_memory_tick: 0,
        }
    }

    fn cjk(&self) -> bool {
        self.fonts.as_ref().map(|f| f.cjk).unwrap_or(false)
    }

    fn maybe_init(&mut self, qh: &QueueHandle<Self>) {
        if self.created {
            return;
        }
        let (Some(compositor), Some(layer_shell)) =
            (self.compositor.clone(), self.layer_shell.clone())
        else {
            return;
        };

        // Background layer.
        let bg_surface = compositor.create_surface(qh, ());
        let bg_layer = layer_shell.get_layer_surface(
            &bg_surface,
            None,
            zwlr_layer_shell_v1::Layer::Background,
            "hash-shell-background".into(),
            qh,
            LayerRole::Background,
        );
        bg_layer.set_size(0, 0);
        bg_layer.set_anchor(zwlr_layer_surface_v1::Anchor::all());
        bg_layer.set_exclusive_zone(-1);
        bg_layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::None);
        bg_surface.commit();
        self.bg = Some(LayerState {
            surface: bg_surface,
            layer_surface: bg_layer,
            width: 0,
            height: 0,
            configured: false,
            buffer: None,
            pool_file: None,
            last_argb: Vec::new(),
        });

        // Top panel layer.
        let panel_surface = compositor.create_surface(qh, ());
        let panel_layer = layer_shell.get_layer_surface(
            &panel_surface,
            None,
            zwlr_layer_shell_v1::Layer::Top,
            "hash-shell-panel".into(),
            qh,
            LayerRole::Panel,
        );
        panel_layer.set_size(0, layout::PANEL_HEIGHT as u32);
        panel_layer.set_anchor(
            zwlr_layer_surface_v1::Anchor::Top
                | zwlr_layer_surface_v1::Anchor::Left
                | zwlr_layer_surface_v1::Anchor::Right,
        );
        panel_layer.set_exclusive_zone(layout::PANEL_HEIGHT);
        panel_layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::None);
        panel_surface.commit();
        self.panel = Some(LayerState {
            surface: panel_surface,
            layer_surface: panel_layer,
            width: 0,
            height: 0,
            configured: false,
            buffer: None,
            pool_file: None,
            last_argb: Vec::new(),
        });

        self.created = true;
        log::info!("requested layer-shell surfaces (background + top panel)");
        self.write_status_if_changed();
    }

    fn create_shm_buffer(
        &self,
        shm: &wl_shm::WlShm,
        qh: &QueueHandle<Self>,
        width: u32,
        height: u32,
        argb: &[u8],
    ) -> Option<(wl_buffer::WlBuffer, File)> {
        let stride = (width * 4) as i32;
        let size = (stride as usize) * (height as usize);
        if argb.len() < size || size == 0 {
            return None;
        }
        let path = std::env::temp_dir().join(format!(
            "hash-shell-{}-{}-{}.draw",
            std::process::id(),
            width,
            height
        ));
        let _ = std::fs::remove_file(&path);
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .ok()?;
        let _ = std::fs::remove_file(&path);
        if file.write_all(&argb[..size]).is_err() {
            return None;
        }
        let _ = file.flush();
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        Some((buffer, file))
    }

    fn attach_role(&mut self, qh: &QueueHandle<Self>, role: LayerRole, argb: Vec<u8>) {
        let Some(shm) = self.shm.clone() else {
            return;
        };
        let (width, height) = match role {
            LayerRole::Background => self.bg.as_ref().map(|l| (l.width, l.height)),
            LayerRole::Panel => self.panel.as_ref().map(|l| (l.width, l.height)),
            LayerRole::Overlay => self.overlay.as_ref().map(|l| (l.width, l.height)),
        }
        .unwrap_or((0, 0));
        if width == 0 || height == 0 {
            return;
        }
        let Some((buffer, file)) = self.create_shm_buffer(&shm, qh, width, height, &argb) else {
            log::warn!("failed to create shm buffer for {role:?}");
            return;
        };
        let layer = match role {
            LayerRole::Background => self.bg.as_mut(),
            LayerRole::Panel => self.panel.as_mut(),
            LayerRole::Overlay => self.overlay.as_mut(),
        };
        let Some(layer) = layer else {
            return;
        };
        layer.surface.attach(Some(&buffer), 0, 0);
        layer
            .surface
            .damage_buffer(0, 0, layer.width as i32, layer.height as i32);
        layer.surface.commit();
        layer.buffer = Some(buffer);
        layer.pool_file = Some(file);
        layer.last_argb = argb;
        self.frames += 1;
    }

    fn redraw_background(&mut self, qh: &QueueHandle<Self>) {
        let Some(layer) = self.bg.as_ref() else {
            return;
        };
        if !layer.configured || layer.width == 0 || layer.height == 0 {
            return;
        }
        let (w, h) = (layer.width, layer.height);
        let Some(pix) = render_background(&self.theme, w, h) else {
            return;
        };
        let argb = pixmap_to_argb(&pix);
        self.attach_role(qh, LayerRole::Background, argb);
        self.write_status_if_changed();
    }

    fn redraw_panel(&mut self, qh: &QueueHandle<Self>) {
        let cjk = self.cjk();
        let Some(layer) = self.panel.as_ref() else {
            return;
        };
        if !layer.configured || layer.width == 0 || layer.height == 0 {
            return;
        }
        let (w, h) = (layer.width, layer.height);
        let clock_text = self.clock.panel_text(cjk);
        let memory_text = layout::memory_label(cjk, self.memory_pct);
        let Some(pix) = render_panel(
            &self.theme,
            self.fonts.as_ref(),
            w,
            h,
            &clock_text,
            &memory_text,
            self.overlay.is_some(),
            self.hover_launcher,
        ) else {
            return;
        };
        let argb = pixmap_to_argb(&pix);
        self.clock_text = clock_text;
        self.attach_role(qh, LayerRole::Panel, argb);
        self.write_status_if_changed();
    }

    fn redraw_overlay(&mut self, qh: &QueueHandle<Self>) {
        let Some(layer) = self.overlay.as_ref() else {
            return;
        };
        if !layer.configured || layer.width == 0 || layer.height == 0 {
            return;
        }
        let (w, h) = (layer.width, layer.height);
        let Some(pix) = render_overlay(&self.theme, self.fonts.as_ref(), w, h, self.hover_entry)
        else {
            return;
        };
        let argb = pixmap_to_argb(&pix);
        self.attach_role(qh, LayerRole::Overlay, argb);
        self.write_status_if_changed();
    }

    fn open_overlay(&mut self, qh: &QueueHandle<Self>) {
        if self.overlay.is_some() {
            return;
        }
        let (Some(compositor), Some(layer_shell)) =
            (self.compositor.clone(), self.layer_shell.clone())
        else {
            return;
        };
        let surface = compositor.create_surface(qh, ());
        let layer_surface = layer_shell.get_layer_surface(
            &surface,
            None,
            zwlr_layer_shell_v1::Layer::Overlay,
            "hash-shell-launcher".into(),
            qh,
            LayerRole::Overlay,
        );
        layer_surface.set_size(0, 0);
        layer_surface.set_anchor(zwlr_layer_surface_v1::Anchor::all());
        layer_surface.set_exclusive_zone(-1);
        layer_surface
            .set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::OnDemand);
        surface.commit();
        self.overlay = Some(LayerState {
            surface,
            layer_surface,
            width: 0,
            height: 0,
            configured: false,
            buffer: None,
            pool_file: None,
            last_argb: Vec::new(),
        });
        self.hover_entry = None;
        log::info!("launcher overlay opened");
        self.redraw_panel(qh);
        self.write_status_if_changed();
    }

    fn close_overlay(&mut self, qh: &QueueHandle<Self>) {
        if let Some(overlay) = self.overlay.take() {
            overlay.layer_surface.destroy();
            overlay.surface.destroy();
            log::info!("launcher overlay closed");
        }
        self.hover_entry = None;
        self.hover_launcher = false;
        self.redraw_panel(qh);
        self.write_status_if_changed();
    }

    fn toggle_launcher(&mut self, qh: &QueueHandle<Self>) {
        if self.overlay.is_some() {
            self.close_overlay(qh);
        } else {
            self.open_overlay(qh);
        }
    }

    fn spawn_command(&self, cmd: &str) {
        let mut parts = cmd.split_whitespace();
        let Some(program) = parts.next() else {
            return;
        };
        let args: Vec<&str> = parts.collect();
        match std::process::Command::new(program).args(&args).spawn() {
            Ok(child) => log::info!("launched {cmd:?} pid={}", child.id()),
            Err(err) => log::warn!("failed to launch {cmd:?}: {err}"),
        }
    }

    fn entry_commands(&self) -> [String; 2] {
        [
            self.opts.terminal_cmd.clone(),
            format!("{} -e sh", self.opts.terminal_cmd),
        ]
    }

    fn pointer_target(&self) -> Option<LayerRole> {
        let surface = self.pointer_surface.as_ref()?;
        if self
            .overlay
            .as_ref()
            .map(|l| &l.surface == surface)
            .unwrap_or(false)
        {
            return Some(LayerRole::Overlay);
        }
        if self
            .panel
            .as_ref()
            .map(|l| &l.surface == surface)
            .unwrap_or(false)
        {
            return Some(LayerRole::Panel);
        }
        None
    }

    fn update_hover(&mut self) -> (bool, bool) {
        let (x, y) = self.pointer_pos;
        let target = self.pointer_target();
        let hover_btn = match (target, self.panel.as_ref()) {
            (Some(LayerRole::Panel), Some(panel)) if panel.width > 0 => {
                launcher_button_rect(panel.width as i32, panel.height as i32).contains(x, y)
            }
            _ => false,
        };
        let hover_entry = match (target, self.overlay.as_ref()) {
            (Some(LayerRole::Overlay), Some(overlay)) if overlay.width > 0 => {
                let card = launcher_card_rect(overlay.width as i32, overlay.height as i32);
                (0..2).find(|i| launcher_entry_rect(card, *i).contains(x, y))
            }
            _ => None,
        };
        let changed = (hover_btn != self.hover_launcher) || (hover_entry != self.hover_entry);
        self.hover_launcher = hover_btn;
        self.hover_entry = hover_entry;
        (changed, hover_btn)
    }

    fn handle_click(&mut self, qh: &QueueHandle<Self>) {
        let (x, y) = self.pointer_pos;
        match self.pointer_target() {
            Some(LayerRole::Panel) => {
                if let Some(panel) = self.panel.as_ref() {
                    let btn = launcher_button_rect(panel.width as i32, panel.height as i32);
                    if btn.contains(x, y) {
                        self.toggle_launcher(qh);
                    }
                }
            }
            Some(LayerRole::Overlay) => {
                let Some(overlay) = self.overlay.as_ref() else {
                    return;
                };
                let card = launcher_card_rect(overlay.width as i32, overlay.height as i32);
                let cmds = self.entry_commands();
                let mut launch: Option<String> = None;
                for (i, cmd) in cmds.iter().enumerate() {
                    if launcher_entry_rect(card, i).contains(x, y) {
                        launch = Some(cmd.clone());
                        break;
                    }
                }
                if let Some(cmd) = launch {
                    self.spawn_command(&cmd);
                }
                self.close_overlay(qh);
            }
            _ => {}
        }
    }

    fn tick(&mut self, qh: &QueueHandle<Self>) {
        let now = now_seconds();
        if now != self.last_clock_tick {
            let new_clock = clock_now();
            let cjk = self.cjk();
            let new_text = new_clock.panel_text(cjk);
            let changed = new_clock != self.clock || new_text != self.clock_text;
            self.clock = new_clock;
            self.last_clock_tick = now;
            if changed {
                self.redraw_panel(qh);
            }
        }
        if now - self.last_memory_tick >= 2 || self.last_memory_tick == 0 {
            let (total, avail) = read_memory();
            let pct = memory_percent(total, avail);
            self.last_memory_tick = now;
            if pct != self.memory_pct {
                self.memory_pct = pct;
                self.redraw_panel(qh);
            }
        }
    }

    fn status(&self) -> ShellStatus {
        let (panel_ready, panel_size) = match &self.panel {
            Some(p) if p.configured => (true, [p.width as i32, p.height as i32]),
            _ => (false, [0, 0]),
        };
        let background_ready = self.bg.as_ref().map(|b| b.configured).unwrap_or(false);
        ShellStatus {
            pid: std::process::id(),
            theme: self.theme.name.clone(),
            dark: self.theme.dark,
            panel_ready,
            panel_size,
            background_ready,
            launcher_open: self.overlay.is_some(),
            layer: "top".into(),
            cjk_font: self.fonts.as_ref().map(|f| f.path.clone()),
            cjk_glyph_ok: self.cjk(),
            memory_percent: self.memory_pct,
            clock: self.clock_text.clone(),
            frames: self.frames,
            launcher_entries: layout::launcher_entries(self.cjk())
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }

    fn write_status_if_changed(&mut self) {
        let status = self.status();
        if self.last_status.as_ref() == Some(&status) {
            return;
        }
        if let Some(path) = &self.opts.status_file {
            if let Err(err) = status.write_to(path) {
                log::warn!("failed to write shell status {}: {err}", path.display());
            }
        }
        self.last_status = Some(status);
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for ShellUi {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => {
                state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                    name,
                    version.min(4),
                    qh,
                    (),
                ));
                state.maybe_init(qh);
            }
            "wl_shm" => {
                state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
            }
            "wl_seat" => {
                state.seat =
                    Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(1), qh, ()));
            }
            "zwlr_layer_shell_v1" => {
                state.layer_shell = Some(
                    registry.bind::<zwlr_layer_shell_v1::ZwlrLayerShellV1, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ),
                );
                state.maybe_init(qh);
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, LayerRole> for ShellUi {
    fn event(
        state: &mut Self,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        role: &LayerRole,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer_surface.ack_configure(serial);
                let slot = match role {
                    LayerRole::Background => state.bg.as_mut(),
                    LayerRole::Panel => state.panel.as_mut(),
                    LayerRole::Overlay => state.overlay.as_mut(),
                };
                if let Some(layer) = slot {
                    if width > 0 {
                        layer.width = width;
                    }
                    if height > 0 {
                        layer.height = height;
                    }
                    layer.configured = true;
                }
                match role {
                    LayerRole::Background => state.redraw_background(qh),
                    LayerRole::Panel => state.redraw_panel(qh),
                    LayerRole::Overlay => state.redraw_overlay(qh),
                }
            }
            zwlr_layer_surface_v1::Event::Closed => match role {
                LayerRole::Overlay => state.close_overlay(qh),
                _ => {
                    log::info!("compositor closed {role:?} layer surface; exiting");
                    state.running = false;
                }
            },
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ShellUi {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for ShellUi {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_surface = Some(surface);
                state.pointer_pos = (surface_x, surface_y);
                let (changed, _) = state.update_hover();
                if changed {
                    match state.pointer_target() {
                        Some(LayerRole::Panel) => state.redraw_panel(qh),
                        Some(LayerRole::Overlay) => state.redraw_overlay(qh),
                        _ => {}
                    }
                }
            }
            wl_pointer::Event::Leave { surface, .. } => {
                if state.pointer_surface.as_ref() == Some(&surface) {
                    state.pointer_surface = None;
                    let (changed, _) = state.update_hover();
                    if changed {
                        state.redraw_panel(qh);
                        if state.overlay.is_some() {
                            state.redraw_overlay(qh);
                        }
                    }
                }
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_pos = (surface_x, surface_y);
                let (changed, _) = state.update_hover();
                if changed {
                    match state.pointer_target() {
                        Some(LayerRole::Panel) => state.redraw_panel(qh),
                        Some(LayerRole::Overlay) => state.redraw_overlay(qh),
                        _ => {}
                    }
                }
            }
            wl_pointer::Event::Button {
                button,
                state: button_state,
                ..
            } => {
                let pressed =
                    matches!(button_state, WEnum::Value(wl_pointer::ButtonState::Pressed));
                if button == 0x110 && pressed {
                    state.handle_click(qh);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for ShellUi {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key,
            state: key_state,
            ..
        } = event
        {
            let pressed = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Pressed));
            // KEY_ESC = 1 (evdev code as sent by wl_keyboard).
            if pressed && key == 1 && state.overlay.is_some() {
                state.close_overlay(qh);
            }
        }
    }
}

delegate_noop!(ShellUi: ignore wl_compositor::WlCompositor);
delegate_noop!(ShellUi: ignore wl_surface::WlSurface);
delegate_noop!(ShellUi: ignore wl_shm::WlShm);
delegate_noop!(ShellUi: ignore wl_shm_pool::WlShmPool);
delegate_noop!(ShellUi: ignore wl_buffer::WlBuffer);
delegate_noop!(ShellUi: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);

/// Run the shell event loop until the compositor closes surfaces or the
/// process is terminated.
pub fn run(opts: ShellOptions) -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut state = ShellUi::new(opts);
    log::info!(
        "hash-shell starting: theme={} font={:?} cjk={}",
        state.theme.name,
        state.fonts.as_ref().map(|f| f.path.clone()),
        state.cjk()
    );
    if let Err(err) = event_queue.roundtrip(&mut state) {
        log::info!("compositor connection closed during startup: {err}");
        state.running = false;
    }
    state.tick(&qh);
    while state.running {
        if let Err(err) = event_queue.roundtrip(&mut state) {
            // HashWM exited or the Wayland connection broke: clean up and exit.
            log::info!("compositor connection closed: {err}");
            state.running = false;
            break;
        }
        state.tick(&qh);
        state.write_status_if_changed();
        std::thread::sleep(Duration::from_millis(100));
    }
    state.write_status_if_changed();
    let elapsed = state.start.elapsed();
    log::info!(
        "hash-shell exited after {:.1}s, {} frames",
        elapsed.as_secs_f64(),
        state.frames
    );
    Ok(())
}

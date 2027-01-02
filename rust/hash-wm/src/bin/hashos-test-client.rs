//! HashOS Wayland test client.
//!
//! Used by integration tests and live verification to create a real Wayland
//! client surface on HashWM: either an xdg-shell toplevel window (default) or
//! a wlr-layer-shell surface (background / top / overlay). It draws a solid
//! color buffer through wl_shm and logs input events.

use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::io::AsFd;
use std::path::PathBuf;
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayerMode {
    Toplevel,
    Background,
    Bottom,
    Top,
    Overlay,
}

struct Opts {
    title: String,
    app_id: String,
    width: u32,
    height: u32,
    color: [u8; 3],
    mode: LayerMode,
    namespace: String,
    layer_width: u32,
    layer_height: u32,
    exclusive: i32,
    anchor: String,
    margin_top: i32,
    margin_right: i32,
    margin_bottom: i32,
    margin_left: i32,
    solid: bool,
    keyboard: bool,
    move_on_drag: bool,
    event_log: Option<PathBuf>,
    fullscreen: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            title: "HashOS Test Window".into(),
            app_id: "hashos-test-client".into(),
            width: 480,
            height: 320,
            color: [0x33, 0x66, 0xcc],
            mode: LayerMode::Toplevel,
            namespace: "hashos-test-layer".into(),
            layer_width: 0,
            layer_height: 0,
            exclusive: 0,
            anchor: "fill".into(),
            margin_top: 0,
            margin_right: 0,
            margin_bottom: 0,
            margin_left: 0,
            solid: false,
            keyboard: false,
            move_on_drag: false,
            event_log: None,
            fullscreen: false,
        }
    }
}

fn parse_hex(text: &str) -> [u8; 3] {
    let s = text.trim().trim_start_matches('#');
    if s.len() != 6 {
        return [0x33, 0x66, 0xcc];
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    [p(0), p(2), p(4)]
}

fn parse_args() -> Result<Opts, String> {
    let mut opts = Opts::default();
    let mut raw = std::env::args().skip(1);
    while let Some(arg) = raw.next() {
        let mut value = |name: &str| -> Result<String, String> {
            raw.next().ok_or_else(|| format!("{name} requires a value"))
        };
        match arg.as_str() {
            "--title" => opts.title = value("--title")?,
            "--app-id" => opts.app_id = value("--app-id")?,
            "--width" => opts.width = value("--width")?.parse().map_err(|_| "bad width")?,
            "--height" => opts.height = value("--height")?.parse().map_err(|_| "bad height")?,
            "--color" => opts.color = parse_hex(&value("--color")?),
            "--namespace" => opts.namespace = value("--namespace")?,
            "--layer-width" => {
                opts.layer_width = value("--layer-width")?
                    .parse()
                    .map_err(|_| "bad layer-width")?
            }
            "--layer-height" => {
                opts.layer_height = value("--layer-height")?
                    .parse()
                    .map_err(|_| "bad layer-height")?
            }
            "--exclusive" => {
                opts.exclusive = value("--exclusive")?.parse().map_err(|_| "bad exclusive")?
            }
            "--anchor" => opts.anchor = value("--anchor")?,
            "--margin" => {
                let m: i32 = value("--margin")?.parse().map_err(|_| "bad margin")?;
                opts.margin_top = m;
                opts.margin_right = m;
                opts.margin_bottom = m;
                opts.margin_left = m;
            }
            "--margin-top" => {
                opts.margin_top = value("--margin-top")?
                    .parse()
                    .map_err(|_| "bad margin-top")?
            }
            "--margin-right" => {
                opts.margin_right = value("--margin-right")?
                    .parse()
                    .map_err(|_| "bad margin-right")?
            }
            "--margin-bottom" => {
                opts.margin_bottom = value("--margin-bottom")?
                    .parse()
                    .map_err(|_| "bad margin-bottom")?
            }
            "--margin-left" => {
                opts.margin_left = value("--margin-left")?
                    .parse()
                    .map_err(|_| "bad margin-left")?
            }
            "--solid" => opts.solid = true,
            "--event-log" => opts.event_log = Some(PathBuf::from(value("--event-log")?)),
            "--layer" => {
                opts.mode = match value("--layer")?.as_str() {
                    "background" => LayerMode::Background,
                    "bottom" => LayerMode::Bottom,
                    "top" => LayerMode::Top,
                    "overlay" => LayerMode::Overlay,
                    other => return Err(format!("invalid --layer {other}")),
                }
            }
            "--keyboard" => opts.keyboard = true,
            "--move-on-drag" => opts.move_on_drag = true,
            "--fullscreen" => opts.fullscreen = true,
            "--help" | "-h" => {
                println!(
                    "hashos-test-client [--title T] [--app-id A] [--width N] [--height N]\n\
                     \x20 [--color RRGGBB] [--layer background|bottom|top|overlay] [--namespace N]\n\
                     \x20 [--layer-width N] [--layer-height N] [--exclusive N] [--anchor top|bottom|left|right|fill]\n\
                     \x20 [--margin N] [--margin-top N] [--margin-right N] [--margin-bottom N] [--margin-left N]\n\
                     \x20 [--solid] [--keyboard] [--move-on-drag] [--fullscreen] [--event-log PATH]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(opts)
}

struct State {
    opts: Opts,
    running: bool,
    log: Option<File>,

    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,

    surface: Option<wl_surface::WlSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    layer_surface: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,

    buffer: Option<wl_buffer::WlBuffer>,
    pool_file: Option<File>,
    created: bool,
    configured: bool,
    draw_width: u32,
    draw_height: u32,
}

impl State {
    fn log(&mut self, line: &str) {
        if let Some(file) = self.log.as_mut() {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
    }

    fn maybe_create(&mut self, qh: &QueueHandle<Self>) {
        if self.created {
            return;
        }
        let Some(compositor) = self.compositor.clone() else {
            return;
        };
        let surface = compositor.create_surface(qh, ());
        match self.opts.mode {
            LayerMode::Toplevel => {
                let Some(wm_base) = self.wm_base.clone() else {
                    return;
                };
                let xdg_surface = wm_base.get_xdg_surface(&surface, qh, ());
                let toplevel = xdg_surface.get_toplevel(qh, ());
                toplevel.set_title(self.opts.title.clone());
                toplevel.set_app_id(self.opts.app_id.clone());
                if self.opts.fullscreen {
                    toplevel.set_fullscreen(None);
                }
                surface.commit();
                self.toplevel = Some(toplevel);
            }
            mode => {
                let Some(layer_shell) = self.layer_shell.clone() else {
                    return;
                };
                let layer = match mode {
                    LayerMode::Background => zwlr_layer_shell_v1::Layer::Background,
                    LayerMode::Bottom => zwlr_layer_shell_v1::Layer::Bottom,
                    LayerMode::Top => zwlr_layer_shell_v1::Layer::Top,
                    _ => zwlr_layer_shell_v1::Layer::Overlay,
                };
                let ls = layer_shell.get_layer_surface(
                    &surface,
                    None,
                    layer,
                    self.opts.namespace.clone(),
                    qh,
                    (),
                );
                ls.set_size(self.opts.layer_width, self.opts.layer_height);
                let mut anchor = zwlr_layer_surface_v1::Anchor::empty();
                match self.opts.anchor.as_str() {
                    "top" => {
                        anchor |= zwlr_layer_surface_v1::Anchor::Top
                            | zwlr_layer_surface_v1::Anchor::Left
                            | zwlr_layer_surface_v1::Anchor::Right
                    }
                    "bottom" => {
                        anchor |= zwlr_layer_surface_v1::Anchor::Bottom
                            | zwlr_layer_surface_v1::Anchor::Left
                            | zwlr_layer_surface_v1::Anchor::Right
                    }
                    "left" => {
                        anchor |= zwlr_layer_surface_v1::Anchor::Left
                            | zwlr_layer_surface_v1::Anchor::Top
                            | zwlr_layer_surface_v1::Anchor::Bottom
                    }
                    "right" => {
                        anchor |= zwlr_layer_surface_v1::Anchor::Right
                            | zwlr_layer_surface_v1::Anchor::Top
                            | zwlr_layer_surface_v1::Anchor::Bottom
                    }
                    _ => {
                        anchor |= zwlr_layer_surface_v1::Anchor::Top
                            | zwlr_layer_surface_v1::Anchor::Bottom
                            | zwlr_layer_surface_v1::Anchor::Left
                            | zwlr_layer_surface_v1::Anchor::Right
                    }
                }
                ls.set_anchor(anchor);
                ls.set_margin(
                    self.opts.margin_top,
                    self.opts.margin_right,
                    self.opts.margin_bottom,
                    self.opts.margin_left,
                );
                ls.set_exclusive_zone(self.opts.exclusive);
                ls.set_keyboard_interactivity(if self.opts.keyboard {
                    zwlr_layer_surface_v1::KeyboardInteractivity::OnDemand
                } else {
                    zwlr_layer_surface_v1::KeyboardInteractivity::None
                });
                surface.commit();
                self.layer_surface = Some(ls);
            }
        }
        self.surface = Some(surface);
        self.created = true;
        self.log("created");
    }

    fn draw_and_commit(&mut self, qh: &QueueHandle<Self>, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        let Some(shm) = self.shm.clone() else {
            return;
        };
        let Some(surface) = self.surface.clone() else {
            return;
        };
        let stride = (width * 4) as i32;
        let size = (stride as usize) * (height as usize);
        let path = std::env::temp_dir().join(format!(
            "hashos-test-client-{}-{}.draw",
            std::process::id(),
            width
        ));
        let _ = std::fs::remove_file(&path);
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
        else {
            log::error!("failed to create shm backing file");
            return;
        };
        let _ = std::fs::remove_file(&path);
        let _ = file.set_len(size as u64);
        let _ = file.seek(SeekFrom::Start(0));
        let [r, g, b] = self.opts.color;
        let mut pixels = Vec::with_capacity(size);
        for y in 0..height {
            for x in 0..width {
                // Solid color with a light border and a diagonal stripe so
                // the window content is visible and easy to identify.
                let border =
                    x < 4 || y < 4 || x >= width.saturating_sub(4) || y >= height.saturating_sub(4);
                let stripe = (x + y) % 64 < 6;
                let (pr, pg, pb) = if self.opts.solid {
                    (r, g, b)
                } else if border {
                    (0xf0, 0xf0, 0xf0)
                } else if stripe {
                    (200, 210, 230)
                } else {
                    (r, g, b)
                };
                pixels.extend_from_slice(&[pb, pg, pr, 0xff]);
            }
        }
        if file.write_all(&pixels).is_err() {
            return;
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
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, width as i32, height as i32);
        surface.commit();
        self.buffer = Some(buffer);
        self.pool_file = Some(file);
        self.draw_width = width;
        self.draw_height = height;
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
                    state.maybe_create(qh);
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "wl_seat" => {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(1), qh, ());
                    state.seat = Some(seat);
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(1),
                        qh,
                        (),
                    ));
                    state.maybe_create(qh);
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
                    state.maybe_create(qh);
                }
                _ => {}
            }
        } else if let wl_registry::Event::GlobalRemove { name } = event {
            let _ = name;
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        xdg_surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial, .. } = event {
            xdg_surface.ack_configure(serial);
            if !state.configured {
                state.configured = true;
                state.log("configured");
            }
            let (w, h) = (state.opts.width, state.opts.height);
            state.draw_and_commit(qh, w, h);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Close => {
                state.log("close");
                state.running = false;
            }
            xdg_toplevel::Event::Configure { width, height, .. } => {
                state.log(&format!("toplevel-configure {width} {height}"));
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_shell_v1::ZwlrLayerShellV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        layer_surface: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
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
                let w = if width > 0 {
                    width
                } else {
                    state.opts.layer_width.max(1)
                };
                let h = if height > 0 {
                    height
                } else {
                    state.opts.layer_height.max(1)
                };
                if !state.configured {
                    state.configured = true;
                    state.log(&format!("configured {w} {h}"));
                }
                state.draw_and_commit(qh, w, h);
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.log("close");
                state.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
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

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { .. } => state.log("pointer-enter"),
            wl_pointer::Event::Leave { .. } => state.log("pointer-leave"),
            wl_pointer::Event::Button {
                serial,
                button,
                state: button_state,
                ..
            } => {
                let pressed =
                    matches!(button_state, WEnum::Value(wl_pointer::ButtonState::Pressed));
                state.log(&format!(
                    "pointer-button {button} {}",
                    if pressed { "pressed" } else { "released" }
                ));
                if pressed && state.opts.move_on_drag {
                    if let (Some(toplevel), Some(seat)) =
                        (state.toplevel.as_ref(), state.seat.as_ref())
                    {
                        toplevel._move(seat, serial);
                        state.log("move-request");
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Key {
                key,
                state: key_state,
                ..
            } => {
                let pressed = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Pressed));
                state.log(&format!(
                    "key {key} {}",
                    if pressed { "pressed" } else { "released" }
                ));
            }
            wl_keyboard::Event::Enter { .. } => state.log("keyboard-enter"),
            wl_keyboard::Event::Leave { .. } => state.log("keyboard-leave"),
            _ => {}
        }
    }
}

delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_buffer::WlBuffer);

fn main() {
    hash_core::logging::init();
    let opts = match parse_args() {
        Ok(o) => o,
        Err(err) => {
            eprintln!("hashos-test-client: {err}");
            std::process::exit(2);
        }
    };
    let log = opts.event_log.as_ref().and_then(|p| {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        File::create(p).ok()
    });

    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(err) => {
            log::error!("failed to connect to Wayland display: {err}");
            std::process::exit(1);
        }
    };
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut state = State {
        opts,
        running: true,
        log,
        compositor: None,
        shm: None,
        seat: None,
        pointer: None,
        keyboard: None,
        wm_base: None,
        layer_shell: None,
        surface: None,
        toplevel: None,
        layer_surface: None,
        buffer: None,
        pool_file: None,
        created: false,
        configured: false,
        draw_width: 0,
        draw_height: 0,
    };

    if let Err(err) = event_queue.roundtrip(&mut state) {
        log::error!("initial roundtrip failed: {err}");
        std::process::exit(1);
    }
    if !state.created {
        log::error!("required Wayland globals not available");
        std::process::exit(1);
    }
    while state.running {
        if let Err(err) = event_queue.blocking_dispatch(&mut state) {
            log::warn!("dispatch ended: {err}");
            break;
        }
    }
    state.log("exiting");
}

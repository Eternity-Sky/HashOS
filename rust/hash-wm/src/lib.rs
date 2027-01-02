//! HashWM — HashOS Wayland compositor built on Smithay.
//!
//! Modules:
//! - [`config`]: compositor configuration (TOML, env, defaults)
//! - [`wm`]: pure window-management state (lifecycle, focus, layout)
//! - [`status`]: machine-readable runtime status for tests / verification
//! - [`compositor`]: Smithay state and Wayland protocol handlers
//! - [`grabs`]: interactive pointer move grab
//! - [`headless`]: CI/QEMU-compatible virtual output backend (pixman)
//! - [`drm`]: DRM/KMS + libinput + libseat real hardware backend

pub mod compositor;
pub mod config;
pub mod control;
pub mod drm;
pub mod grabs;
pub mod headless;
pub mod status;
pub mod wm;

pub use compositor::HashWm;
pub use config::WmConfig;

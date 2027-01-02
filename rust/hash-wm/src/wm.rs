//! Pure window-management state for HashWM.
//!
//! This module has no Wayland dependency so lifecycle, focus and layout rules
//! are unit-tested directly. The compositor mirrors the results into a
//! Smithay `Space<Window>`.

/// A managed toplevel window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedWindow {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub mapped: bool,
}

/// Window-management state: stacking order, focus, cascade placement.
#[derive(Debug, Clone)]
pub struct WmState {
    windows: Vec<ManagedWindow>,
    focused: Option<u64>,
    next_id: u64,
    output_width: i32,
    output_height: i32,
    gap: i32,
    cascade: i32,
    default_width: i32,
    default_height: i32,
    cascade_slot: usize,
}

impl WmState {
    /// Create empty state for an output of `size` and placement parameters.
    pub fn new(size: (i32, i32), gap: i32, cascade: i32, default_size: (i32, i32)) -> Self {
        Self {
            windows: Vec::new(),
            focused: None,
            next_id: 1,
            output_width: size.0.max(1),
            output_height: size.1.max(1),
            gap: gap.max(0),
            cascade: cascade.max(0),
            default_width: default_size.0.max(1),
            default_height: default_size.1.max(1),
            cascade_slot: 0,
        }
    }

    /// Output size.
    pub fn output_size(&self) -> (i32, i32) {
        (self.output_width, self.output_height)
    }

    /// Change output size and clamp all windows into the new bounds.
    pub fn set_output_size(&mut self, width: i32, height: i32) {
        self.output_width = width.max(1);
        self.output_height = height.max(1);
        for w in &mut self.windows {
            w.width = w.width.min(self.output_width);
            w.height = w.height.min(self.output_height);
            w.x = w.x.clamp(0, (self.output_width - w.width).max(0));
            w.y = w.y.clamp(0, (self.output_height - w.height).max(0));
        }
    }

    /// All windows in stacking order (bottom to top).
    pub fn windows(&self) -> &[ManagedWindow] {
        &self.windows
    }

    /// Focused window id.
    pub fn focused(&self) -> Option<u64> {
        self.focused
    }

    /// Find a window by id.
    pub fn get(&self, id: u64) -> Option<&ManagedWindow> {
        self.windows.iter().find(|w| w.id == id)
    }

    /// Find a mutable window by id.
    pub fn get_mut(&mut self, id: u64) -> Option<&mut ManagedWindow> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// Add a window with cascade placement and focus it.
    pub fn add_window(&mut self, title: &str, app_id: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let w = self
            .default_width
            .min(self.output_width.saturating_sub(self.gap * 2).max(160));
        let h = self
            .default_height
            .min(self.output_height.saturating_sub(self.gap * 2).max(120));
        let slots = 6usize;
        let step = self.cascade_slot % slots;
        let base_x = self.gap + (step as i32) * self.cascade;
        let base_y = self.gap + (step as i32) * self.cascade;
        let x = base_x.clamp(0, (self.output_width - w).max(0));
        let y = base_y.clamp(0, (self.output_height - h).max(0));
        self.cascade_slot = self.cascade_slot.wrapping_add(1);
        self.windows.push(ManagedWindow {
            id,
            title: title.to_string(),
            app_id: app_id.to_string(),
            x,
            y,
            width: w,
            height: h,
            mapped: true,
        });
        self.focused = Some(id);
        id
    }

    /// Remove a window; focus moves to the topmost remaining window.
    pub fn remove_window(&mut self, id: u64) -> bool {
        let before = self.windows.len();
        self.windows.retain(|w| w.id != id);
        if self.windows.len() == before {
            return false;
        }
        if self.focused == Some(id) {
            self.focused = self.windows.iter().rev().find(|w| w.mapped).map(|w| w.id);
        }
        true
    }

    /// Focus a window and raise it to the top of the stack.
    pub fn focus_window(&mut self, id: u64) -> bool {
        let Some(pos) = self.windows.iter().position(|w| w.id == id) else {
            return false;
        };
        if !self.windows[pos].mapped {
            return false;
        }
        let w = self.windows.remove(pos);
        self.windows.push(w);
        self.focused = Some(id);
        true
    }

    /// Cycle focus to the next mapped window.
    pub fn focus_next(&mut self) -> Option<u64> {
        self.cycle_focus(true)
    }

    /// Cycle focus to the previous mapped window.
    pub fn focus_prev(&mut self) -> Option<u64> {
        self.cycle_focus(false)
    }

    fn cycle_focus(&mut self, forward: bool) -> Option<u64> {
        let mapped: Vec<u64> = self
            .windows
            .iter()
            .filter(|w| w.mapped)
            .map(|w| w.id)
            .collect();
        if mapped.is_empty() {
            self.focused = None;
            return None;
        }
        let current = self
            .focused
            .and_then(|id| mapped.iter().position(|m| *m == id));
        let next = match (current, forward) {
            (Some(i), true) => (i + 1) % mapped.len(),
            (Some(i), false) => (i + mapped.len() - 1) % mapped.len(),
            (None, true) => 0,
            (None, false) => mapped.len() - 1,
        };
        let id = mapped[next];
        self.focus_window(id);
        Some(id)
    }

    /// Move a window by (dx, dy), clamped to the output. Returns the new location.
    pub fn move_window(&mut self, id: u64, dx: i32, dy: i32) -> Option<(i32, i32)> {
        let (ow, oh) = (self.output_width, self.output_height);
        let w = self.windows.iter_mut().find(|w| w.id == id)?;
        w.x = (w.x + dx).clamp(0, (ow - w.width).max(0));
        w.y = (w.y + dy).clamp(0, (oh - w.height).max(0));
        Some((w.x, w.y))
    }

    /// Set an absolute window position (clamped). Returns the final location.
    pub fn set_position(&mut self, id: u64, x: i32, y: i32) -> Option<(i32, i32)> {
        let (ow, oh) = (self.output_width, self.output_height);
        let w = self.windows.iter_mut().find(|w| w.id == id)?;
        w.x = x.clamp(0, (ow - w.width).max(0));
        w.y = y.clamp(0, (oh - w.height).max(0));
        Some((w.x, w.y))
    }

    /// Move the focused window.
    pub fn move_focused(&mut self, dx: i32, dy: i32) -> Option<(i32, i32)> {
        let id = self.focused?;
        self.move_window(id, dx, dy)
    }

    /// Update a window's committed size from the surface geometry.
    pub fn set_size(&mut self, id: u64, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            return;
        }
        let (ow, oh) = (self.output_width, self.output_height);
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.width = width.min(ow);
            w.height = height.min(oh);
            w.x = w.x.clamp(0, (ow - w.width).max(0));
            w.y = w.y.clamp(0, (oh - w.height).max(0));
        }
    }

    /// Update metadata (title/app_id) for a window.
    pub fn set_metadata(&mut self, id: u64, title: &str, app_id: &str) {
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            if !title.is_empty() {
                w.title = title.to_string();
            }
            if !app_id.is_empty() {
                w.app_id = app_id.to_string();
            }
        }
    }

    /// Hide (unmap) or show (map) a window.
    pub fn set_mapped(&mut self, id: u64, mapped: bool) -> bool {
        let Some(w) = self.windows.iter_mut().find(|w| w.id == id) else {
            return false;
        };
        w.mapped = mapped;
        if !mapped && self.focused == Some(id) {
            self.focused = self.windows.iter().rev().find(|w| w.mapped).map(|w| w.id);
        }
        true
    }

    /// Show all windows (used on session resume).
    pub fn map_all(&mut self) {
        for w in &mut self.windows {
            w.mapped = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> WmState {
        WmState::new((1024, 768), 24, 28, (720, 480))
    }

    #[test]
    fn add_window_cascades_and_focuses() {
        let mut s = state();
        let a = s.add_window("Terminal", "foot");
        let b = s.add_window("Editor", "editor");
        assert_eq!(a, 1);
        assert_eq!(b, 2);
        assert_eq!(s.focused(), Some(b));
        assert_eq!((s.get(a).unwrap().x, s.get(a).unwrap().y), (24, 24));
        assert_eq!((s.get(b).unwrap().x, s.get(b).unwrap().y), (52, 52));
        assert!(s.get(a).unwrap().mapped);
    }

    #[test]
    fn focus_switch_and_remove_refocuses() {
        let mut s = state();
        let a = s.add_window("A", "a");
        let b = s.add_window("B", "b");
        assert!(s.focus_window(a));
        assert_eq!(s.focused(), Some(a));
        assert_eq!(s.windows().last().unwrap().id, a, "focus raises to top");
        assert!(!s.focus_window(999));
        assert!(s.remove_window(a));
        assert_eq!(s.focused(), Some(b));
        assert!(!s.remove_window(a));
    }

    #[test]
    fn focus_cycle_wraps() {
        let mut s = state();
        let a = s.add_window("A", "a");
        let b = s.add_window("B", "b");
        let c = s.add_window("C", "c");
        s.focus_window(a);
        assert_eq!(s.focus_next(), Some(b));
        assert_eq!(s.focus_next(), Some(c));
        assert_eq!(s.focus_next(), Some(a));
        assert_eq!(s.focus_prev(), Some(c));
        assert!(s.remove_window(b));
        assert!(s.remove_window(c));
        assert_eq!(s.focus_prev(), Some(a));
    }

    #[test]
    fn move_clamps_to_output() {
        let mut s = state();
        let a = s.add_window("A", "a");
        assert_eq!(s.move_window(a, 100, 50), Some((124, 74)));
        assert_eq!(s.move_window(a, -9999, -9999), Some((0, 0)));
        assert_eq!(s.move_window(a, 9999, 9999), Some((304, 288)));
        assert_eq!(s.move_focused(10, 20), Some((314, 308)));
        assert_eq!(s.set_position(a, 200, 100), Some((200, 100)));
    }

    #[test]
    fn hide_and_show_windows() {
        let mut s = state();
        let a = s.add_window("A", "a");
        let b = s.add_window("B", "b");
        assert!(s.set_mapped(b, false));
        assert_eq!(s.focused(), Some(a));
        assert!(!s.focus_window(b));
        assert!(s.set_mapped(b, true));
        s.map_all();
        assert!(s.get(b).unwrap().mapped);
    }

    #[test]
    fn output_resize_clamps_windows() {
        let mut s = state();
        let a = s.add_window("A", "a");
        s.set_size(a, 1200, 900);
        assert_eq!(s.get(a).unwrap().width, 1024);
        s.set_output_size(640, 480);
        let w = s.get(a).unwrap();
        assert!(w.width <= 640 && w.height <= 480);
        assert!(w.x >= 0 && w.y >= 0);
    }

    #[test]
    fn metadata_updates() {
        let mut s = state();
        let a = s.add_window("A", "a");
        s.set_metadata(a, "HashOS Terminal", "foot");
        assert_eq!(s.get(a).unwrap().title, "HashOS Terminal");
        assert_eq!(s.get(a).unwrap().app_id, "foot");
    }

    #[test]
    fn empty_focus_cycle_is_none() {
        let mut s = state();
        assert_eq!(s.focus_next(), None);
        assert_eq!(s.focused(), None);
    }
}

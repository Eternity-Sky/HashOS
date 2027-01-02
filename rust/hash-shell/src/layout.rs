//! Pure layout and formatting helpers for HashShell (unit-tested).

/// Integer rectangle in surface-local pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && x < self.right() as f64
            && y >= self.y as f64
            && y < self.bottom() as f64
    }
}

/// Panel height in logical pixels.
pub const PANEL_HEIGHT: i32 = 36;
/// Launcher button width in logical pixels.
pub const LAUNCHER_BUTTON_WIDTH: i32 = 104;
/// Launcher overlay card width in logical pixels.
pub const LAUNCHER_CARD_WIDTH: i32 = 420;
/// Launcher overlay card height in logical pixels.
pub const LAUNCHER_CARD_HEIGHT: i32 = 300;
/// Single launcher entry height in logical pixels.
pub const LAUNCHER_ENTRY_HEIGHT: i32 = 44;

/// Rect of the launcher button inside the top panel.
pub fn launcher_button_rect(panel_w: i32, panel_h: i32) -> RectI {
    let h = (panel_h - 8).clamp(20, 32);
    let w = LAUNCHER_BUTTON_WIDTH.min((panel_w - 16).max(40));
    RectI::new(8, (panel_h - h) / 2, w, h)
}

/// Rect of the centered launcher overlay card.
pub fn launcher_card_rect(screen_w: i32, screen_h: i32) -> RectI {
    let w = LAUNCHER_CARD_WIDTH.min((screen_w - 40).max(160));
    let h = LAUNCHER_CARD_HEIGHT.min((screen_h - 40).max(140));
    RectI::new((screen_w - w) / 2, (screen_h - h) / 2, w, h)
}

/// Rect of one launcher entry inside the card.
pub fn launcher_entry_rect(card: RectI, index: usize) -> RectI {
    let top = card.y + 64 + (index as i32) * (LAUNCHER_ENTRY_HEIGHT + 8);
    RectI::new(card.x + 16, top, card.w - 32, LAUNCHER_ENTRY_HEIGHT)
}

/// Clock/date strings derived from broken-down local time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockParts {
    pub time: String,
    pub date: String,
    pub weekday_cjk: String,
    pub weekday_ascii: String,
}

/// Convert broken-down local time fields into display strings.
pub fn clock_parts(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    weekday: u32,
) -> ClockParts {
    const CJK: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    const ASCII: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let idx = (weekday % 7) as usize;
    ClockParts {
        time: format!("{hour:02}:{minute:02}"),
        date: format!("{year:04}-{month:02}-{day:02}"),
        weekday_cjk: CJK[idx].to_string(),
        weekday_ascii: ASCII[idx].to_string(),
    }
}

impl ClockParts {
    /// Combined clock/date text for the panel center.
    pub fn panel_text(&self, cjk: bool) -> String {
        if cjk {
            format!("{}  {} {}", self.time, self.date, self.weekday_cjk)
        } else {
            format!("{}  {} {}", self.time, self.date, self.weekday_ascii)
        }
    }
}

/// Memory usage percent from `/proc/meminfo` style values (KiB).
pub fn memory_percent(total_kb: u64, available_kb: u64) -> u32 {
    if total_kb == 0 {
        return 0;
    }
    let used = total_kb.saturating_sub(available_kb);
    ((used * 100 + total_kb / 2) / total_kb).min(100) as u32
}

/// Memory status label.
pub fn memory_label(cjk: bool, pct: u32) -> String {
    if cjk {
        format!("内存 {pct}%")
    } else {
        format!("MEM {pct}%")
    }
}

/// Launcher button label.
pub fn launcher_label(cjk: bool) -> &'static str {
    if cjk {
        "启动器"
    } else {
        "Menu"
    }
}

/// Launcher card title.
pub fn launcher_title(cjk: bool) -> &'static str {
    if cjk {
        "应用"
    } else {
        "Applications"
    }
}

/// Launcher hint line.
pub fn launcher_hint(cjk: bool) -> &'static str {
    if cjk {
        "点击启动 · Esc 关闭"
    } else {
        "Click to launch · Esc to close"
    }
}

/// Launcher entries as `(cjk label, ascii label)`.
pub fn launcher_entries(cjk: bool) -> [&'static str; 2] {
    if cjk {
        ["终端 Terminal", "命令行 Shell"]
    } else {
        ["Terminal", "Shell"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_hit_testing() {
        let r = RectI::new(10, 20, 100, 40);
        assert!(r.contains(10.0, 20.0));
        assert!(r.contains(109.9, 59.9));
        assert!(!r.contains(110.0, 20.0));
        assert!(!r.contains(10.0, 60.0));
        assert!(!r.contains(9.9, 20.0));
        assert_eq!((r.right(), r.bottom()), (110, 60));
    }

    #[test]
    fn launcher_button_stays_inside_panel() {
        let panel = launcher_button_rect(1280, PANEL_HEIGHT);
        assert!(panel.x >= 0 && panel.right() <= 1280);
        assert!(panel.y >= 0 && panel.bottom() <= PANEL_HEIGHT);
        assert!(panel.contains(20.0, 18.0));
        let narrow = launcher_button_rect(120, PANEL_HEIGHT);
        assert!(narrow.right() <= 120);
    }

    #[test]
    fn launcher_card_is_centered_and_entries_fit() {
        let card = launcher_card_rect(1280, 800);
        assert_eq!(card.w, LAUNCHER_CARD_WIDTH);
        assert_eq!(card.h, LAUNCHER_CARD_HEIGHT);
        assert_eq!(card.x, (1280 - card.w) / 2);
        assert_eq!(card.y, (800 - card.h) / 2);
        for i in 0..2 {
            let entry = launcher_entry_rect(card, i);
            assert!(entry.x >= card.x && entry.right() <= card.right());
            assert!(entry.y >= card.y && entry.bottom() <= card.bottom());
        }
        let small = launcher_card_rect(300, 200);
        assert!(small.w <= 260 && small.h <= 160);
    }

    #[test]
    fn clock_formats_with_zero_padding() {
        let c = clock_parts(2027, 1, 2, 9, 5, 5);
        assert_eq!(c.time, "09:05");
        assert_eq!(c.date, "2027-01-02");
        assert_eq!(c.weekday_cjk, "周五");
        assert_eq!(c.weekday_ascii, "Fri");
        assert_eq!(c.panel_text(true), "09:05  2027-01-02 周五");
        assert_eq!(c.panel_text(false), "09:05  2027-01-02 Fri");
    }

    #[test]
    fn weekday_wraps_at_seven() {
        assert_eq!(clock_parts(2027, 1, 3, 0, 0, 0).weekday_cjk, "周日");
        assert_eq!(clock_parts(2027, 1, 3, 0, 0, 7).weekday_cjk, "周日");
        assert_eq!(clock_parts(2027, 1, 9, 0, 0, 6).weekday_cjk, "周六");
    }

    #[test]
    fn memory_percent_rounds_and_clamps() {
        assert_eq!(memory_percent(0, 0), 0);
        assert_eq!(memory_percent(1000, 1000), 0);
        assert_eq!(memory_percent(1000, 0), 100);
        assert_eq!(memory_percent(16000, 8000), 50);
        assert_eq!(memory_percent(1000, 2000), 0);
        assert_eq!(memory_label(true, 42), "内存 42%");
        assert_eq!(memory_label(false, 42), "MEM 42%");
    }

    #[test]
    fn labels_switch_with_language() {
        assert_eq!(launcher_label(true), "启动器");
        assert_eq!(launcher_label(false), "Menu");
        assert_eq!(launcher_title(true), "应用");
        assert_eq!(launcher_entries(false)[0], "Terminal");
    }
}

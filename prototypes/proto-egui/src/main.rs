//! HashOS UI prototype on egui/eframe.
//!
//! Maps HashTheme tokens to egui visuals and renders sample Chinese and
//! Latin text. `--probe` prints mapped tokens without opening a window.

use eframe::egui;
use hash_theme::{Rgb, Theme};

fn color(c: Rgb) -> egui::Color32 {
    egui::Color32::from_rgb(c.r, c.g, c.b)
}

fn apply_theme(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let p = &theme.palette;
    visuals.panel_fill = color(p.background);
    visuals.window_fill = color(p.surface);
    visuals.extreme_bg_color = color(p.surface_alt);
    visuals.override_text_color = Some(color(p.text_primary));
    visuals.selection.bg_fill = color(p.accent);
    visuals.selection.stroke.color = color(p.accent_foreground);
    visuals.widgets.noninteractive.bg_stroke.color = color(p.border);
    visuals.widgets.inactive.bg_fill = color(p.surface_alt);
    visuals.widgets.hovered.bg_fill = color(p.accent);
    visuals.widgets.active.bg_fill = color(p.accent);
    visuals.error_fg_color = color(p.error);
    ctx.set_visuals(visuals);
}

/// Try to load a CJK system font. Returns false if none was found.
fn install_cjk_font(ctx: &egui::Context) -> bool {
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:/Windows/Fonts/msyh.ttc",
    ];
    for path in CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("hash-cjk".into(), egui::FontData::from_owned(bytes));
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                family.insert(0, "hash-cjk".into());
            }
            ctx.set_fonts(fonts);
            return true;
        }
    }
    false
}

struct App {
    theme: Theme,
    cjk: bool,
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("HashOS UI 原型 — egui");
            ui.label(format!("主题 / Theme: {}", self.theme.name));
            ui.label(format!("中文字体已加载: {}", self.cjk));
            ui.separator();
            ui.horizontal(|ui| {
                ui.colored_label(
                    color(self.theme.palette.accent_foreground),
                    egui::RichText::new("强调色按钮 Accent")
                        .color(color(self.theme.palette.accent_foreground)),
                );
                if ui.button("按钮 Button").clicked() {
                    log_click();
                }
            });
            ui.label("示例文本：HashOS 桌面基础原型，中文与 English mixed text 0123456789。");
            ui.label(format!(
                "spacing.md = {}, radii.md = {}, motion.normal = {} ms",
                self.theme.spacing.md, self.theme.radii.md, self.theme.motion.normal_ms
            ));
        });
    }
}

fn log_click() {
    println!("button clicked");
}

fn probe(theme: &Theme) {
    println!("framework=egui");
    println!("theme={}", theme.name);
    println!("background={}", theme.palette.background.to_hex());
    println!("accent={}", theme.palette.accent.to_hex());
    println!("text={}", theme.palette.text_primary.to_hex());
    println!("spacing_md={}", theme.spacing.md);
}

fn main() -> eframe::Result {
    let theme = hash_theme::dark_theme();
    if std::env::args().any(|a| a == "--probe") {
        probe(&theme);
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 420.0])
            .with_title("HashOS UI 原型 — egui"),
        ..Default::default()
    };
    eframe::run_native(
        "HashOS UI 原型 — egui",
        options,
        Box::new(move |cc| {
            apply_theme(&cc.egui_ctx, &theme);
            let cjk = install_cjk_font(&cc.egui_ctx);
            Ok(Box::new(App { theme, cjk }))
        }),
    )
}

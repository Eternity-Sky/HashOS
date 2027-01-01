//! HashOS UI prototype on Slint.
//!
//! Maps HashTheme tokens to Slint properties and renders sample text.
//! `--probe` prints mapped tokens without opening a window.

slint::slint! {
    #[edition = "1.19"]
    import { VerticalBox, HorizontalBox, Button } from "std-widgets.slint";

    export component MainWindow inherits Window {
        in property <string> title-text;
        in property <string> theme-text;
        in property <string> sample-text;
        in property <string> token-text;
        in property <color> bg-color;
        in property <color> surface-color;
        in property <color> text-color;
        in property <color> accent-color;
        in property <length> spacing-md;

        background: bg-color;
        VerticalBox {
            padding: 16px;
            spacing: spacing-md;
            Text { text: root.title-text; font-size: 24px; color: root.text-color; }
            Text { text: root.theme-text; color: root.text-color; }
            Rectangle {
                background: surface-color;
                border-radius: 8px;
                border-width: 1px;
                border-color: accent-color;
                HorizontalBox {
                    padding: 12px;
                    spacing: 8px;
                    Text { text: root.sample-text; color: root.text-color; }
                    Button { text: "按钮 Button"; }
                }
            }
            Text { text: root.token-text; color: root.text-color; }
        }
    }
}

fn probe(theme: &hash_theme::Theme) {
    println!("framework=slint");
    println!("theme={}", theme.name);
    println!("background={}", theme.palette.background.to_hex());
    println!("accent={}", theme.palette.accent.to_hex());
    println!("text={}", theme.palette.text_primary.to_hex());
    println!("spacing_md={}", theme.spacing.md);
}

fn to_color(c: hash_theme::Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(c.r, c.g, c.b)
}

fn main() -> Result<(), slint::PlatformError> {
    let theme = hash_theme::dark_theme();
    if std::env::args().any(|a| a == "--probe") {
        probe(&theme);
        return Ok(());
    }
    let window = MainWindow::new()?;
    window.set_title_text("HashOS UI 原型 — Slint".into());
    window.set_theme_text(format!("主题 / Theme: {}", theme.name).into());
    window.set_sample_text(
        "示例文本：HashOS 桌面基础原型，中文与 English mixed text 0123456789。".into(),
    );
    window.set_token_text(
        format!(
            "spacing.md = {}, radii.md = {}, motion.normal = {} ms",
            theme.spacing.md, theme.radii.md, theme.motion.normal_ms
        )
        .into(),
    );
    window.set_bg_color(to_color(theme.palette.background));
    window.set_surface_color(to_color(theme.palette.surface));
    window.set_text_color(to_color(theme.palette.text_primary));
    window.set_accent_color(to_color(theme.palette.accent));
    window.set_spacing_md(theme.spacing.md as f32);
    window.run()
}

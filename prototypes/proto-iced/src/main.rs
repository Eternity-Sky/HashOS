//! HashOS UI prototype on iced.
//!
//! Maps HashTheme tokens to an iced custom theme and renders sample text.
//! `--probe` prints mapped tokens without opening a window.

use hash_theme::{Rgb, Theme};
use iced::widget::{column, container, text};
use iced::{Border, Element, Length};

#[derive(Debug, Clone)]
enum Message {}

struct App {
    theme: Theme,
}

fn color(c: Rgb) -> iced::Color {
    iced::Color::from_rgb8(c.r, c.g, c.b)
}

fn iced_theme(theme: &Theme) -> iced::Theme {
    let p = &theme.palette;
    let palette = iced::theme::Palette {
        background: color(p.background),
        text: color(p.text_primary),
        primary: color(p.accent),
        success: color(p.accent),
        danger: color(p.error),
    };
    iced::Theme::custom(theme.name.clone(), palette)
}

fn update(_state: &mut App, _message: Message) {}

fn view(state: &App) -> Element<'_, Message> {
    let p = &state.theme.palette;
    let title = text("HashOS UI 原型 — iced").size(24);
    let theme_line = text(format!("主题 / Theme: {}", state.theme.name));
    let sample = text("示例文本：HashOS 桌面基础原型，中文与 English mixed text 0123456789。");
    let tokens = text(format!(
        "spacing.md = {}, radii.md = {}, motion.normal = {} ms",
        state.theme.spacing.md, state.theme.radii.md, state.theme.motion.normal_ms
    ));
    let card = container(column![title, theme_line, sample, tokens].spacing(state.theme.spacing.md as f32))
        .padding(state.theme.spacing.lg as f32)
        .style(move |_theme: &iced::Theme| container::Style {
            background: Some(color(p.surface).into()),
            border: Border {
                color: color(p.border),
                width: 1.0,
                radius: (state.theme.radii.md as f32).into(),
            },
            ..Default::default()
        });
    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center(Length::Fill)
        .into()
}

fn probe(theme: &Theme) {
    println!("framework=iced");
    println!("theme={}", theme.name);
    println!("background={}", theme.palette.background.to_hex());
    println!("accent={}", theme.palette.accent.to_hex());
    println!("text={}", theme.palette.text_primary.to_hex());
    println!("spacing_md={}", theme.spacing.md);
}

fn main() -> iced::Result {
    let theme = hash_theme::dark_theme();
    if std::env::args().any(|a| a == "--probe") {
        probe(&theme);
        return Ok(());
    }
    let iced_theme_value = iced_theme(&theme);
    iced::application("HashOS UI 原型 — iced", update, view)
        .theme(move |_state| iced_theme_value.clone())
        .run_with(move || (App { theme }, iced::Task::none()))
}

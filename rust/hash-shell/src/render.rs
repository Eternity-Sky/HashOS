//! Software rendering of HashShell surfaces using tiny-skia.

use crate::font::{draw_text, text_width, FontSet};
use crate::layout::{
    launcher_button_rect, launcher_card_rect, launcher_entries, launcher_entry_rect, launcher_hint,
    launcher_label, launcher_title, RectI,
};
use hash_theme::{Rgb, Theme};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

fn color(rgb: Rgb, alpha: u8) -> Color {
    Color::from_rgba8(rgb.r, rgb.g, rgb.b, alpha)
}

fn rgb_array(rgb: Rgb) -> [u8; 3] {
    [rgb.r, rgb.g, rgb.b]
}

fn new_pixmap(width: u32, height: u32) -> Option<Pixmap> {
    Pixmap::new(width.max(1), height.max(1))
}

/// Build a rounded rectangle path (modest radii only; no heavy rounding).
pub fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    let mut pb = PathBuilder::new();
    if r <= 0.0 {
        pb.move_to(x, y);
        pb.line_to(x + w, y);
        pb.line_to(x + w, y + h);
        pb.line_to(x, y + h);
        pb.close();
        return pb.finish();
    }
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_rounded(pix: &mut Pixmap, rect: RectI, radius: f32, rgb: Rgb, alpha: u8) {
    let Some(path) = rounded_rect_path(
        rect.x as f32,
        rect.y as f32,
        rect.w as f32,
        rect.h as f32,
        radius,
    ) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color(rgb, alpha));
    paint.anti_alias = true;
    pix.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn stroke_rounded(pix: &mut Pixmap, rect: RectI, radius: f32, rgb: Rgb, alpha: u8) {
    let Some(path) = rounded_rect_path(
        rect.x as f32,
        rect.y as f32,
        rect.w as f32,
        rect.h as f32,
        radius,
    ) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color(rgb, alpha));
    paint.anti_alias = true;
    let stroke = Stroke {
        width: 1.0,
        ..Default::default()
    };
    pix.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

fn fill_rect(pix: &mut Pixmap, rect: RectI, rgb: Rgb, alpha: u8) {
    let Some(r) = Rect::from_xywh(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
    else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color(rgb, alpha));
    paint.anti_alias = false;
    pix.fill_rect(r, &paint, Transform::identity(), None);
}

/// Render the desktop background layer.
pub fn render_background(theme: &Theme, width: u32, height: u32) -> Option<Pixmap> {
    let mut pix = new_pixmap(width, height)?;
    pix.fill(color(theme.palette.background, 255));
    // Subtle solid accent bar at the bottom edge for visual identity.
    let bar = RectI::new(0, height as i32 - 3, width as i32, 3);
    fill_rect(&mut pix, bar, theme.palette.surface_alt, 255);
    Some(pix)
}

/// Render the top panel (clock/date, launcher button, system status).
#[allow(clippy::too_many_arguments)]
pub fn render_panel(
    theme: &Theme,
    fonts: Option<&FontSet>,
    width: u32,
    height: u32,
    clock_text: &str,
    memory_text: &str,
    launcher_open: bool,
    hover_launcher: bool,
) -> Option<Pixmap> {
    let mut pix = new_pixmap(width, height)?;
    let w = width as i32;
    let h = height as i32;
    pix.fill(color(theme.palette.surface, 255));
    // Bottom border.
    fill_rect(
        &mut pix,
        RectI::new(0, h - 1, w, 1),
        theme.palette.border,
        255,
    );

    // Launcher button.
    let btn = launcher_button_rect(w, h);
    let radius = theme.radii.md as f32;
    let btn_bg = if launcher_open || hover_launcher {
        theme.palette.accent
    } else {
        theme.palette.surface_alt
    };
    let btn_fg = if launcher_open || hover_launcher {
        theme.palette.accent_foreground
    } else {
        theme.palette.text_primary
    };
    fill_rounded(&mut pix, btn, radius, btn_bg, 255);

    if let Some(set) = fonts {
        let cjk = set.cjk;
        let font = &set.font;
        let px = 14.0f32;
        let baseline = (h as f32 / 2.0 + px * 0.36).round();
        let label = launcher_label(cjk);
        let lw = text_width(font, label, px);
        let lx = btn.x as f32 + (btn.w as f32 - lw) / 2.0;
        draw_text(
            &mut pix,
            font,
            label,
            lx,
            baseline,
            px,
            rgb_array(btn_fg),
            1.0,
        );

        // Centered clock and date.
        let cw = text_width(font, clock_text, px);
        let cx = (w as f32 - cw) / 2.0;
        draw_text(
            &mut pix,
            font,
            clock_text,
            cx.max(btn.right() as f32 + 8.0),
            baseline,
            px,
            rgb_array(theme.palette.text_primary),
            1.0,
        );

        // Right-aligned system status.
        let px_status = 13.0f32;
        let sw = text_width(font, memory_text, px_status);
        let sx = (w as f32 - 16.0 - sw).max(cx + cw + 8.0);
        draw_text(
            &mut pix,
            font,
            memory_text,
            sx,
            (h as f32 / 2.0 + px_status * 0.36).round(),
            px_status,
            rgb_array(theme.palette.text_secondary),
            1.0,
        );
    }
    Some(pix)
}

/// Render the launcher overlay (dim backdrop + centered card with entries).
pub fn render_overlay(
    theme: &Theme,
    fonts: Option<&FontSet>,
    width: u32,
    height: u32,
    hover_entry: Option<usize>,
) -> Option<Pixmap> {
    let mut pix = new_pixmap(width, height)?;
    let w = width as i32;
    let h = height as i32;
    // Transparent base; dim backdrop.
    fill_rect(
        &mut pix,
        RectI::new(0, 0, w, h),
        theme.palette.background,
        150,
    );

    let card = launcher_card_rect(w, h);
    let radius = theme.radii.lg as f32;
    fill_rounded(&mut pix, card, radius, theme.palette.surface, 255);
    stroke_rounded(&mut pix, card, radius, theme.palette.border, 255);

    let cjk = fonts.map(|f| f.cjk).unwrap_or(false);
    let labels = launcher_entries(cjk);
    if let Some(set) = fonts {
        let font = &set.font;
        let title = launcher_title(cjk);
        draw_text(
            &mut pix,
            font,
            title,
            card.x as f32 + 20.0,
            card.y as f32 + 36.0,
            18.0,
            rgb_array(theme.palette.text_primary),
            1.0,
        );
    }

    for (i, label) in labels.iter().enumerate() {
        let entry = launcher_entry_rect(card, i);
        let entry_bg = if hover_entry == Some(i) {
            theme.palette.accent
        } else {
            theme.palette.surface_alt
        };
        let fg = if hover_entry == Some(i) {
            theme.palette.accent_foreground
        } else {
            theme.palette.text_primary
        };
        fill_rounded(
            &mut pix,
            entry,
            theme.radii.md.min(10) as f32,
            entry_bg,
            255,
        );
        if let Some(set) = fonts {
            draw_text(
                &mut pix,
                &set.font,
                label,
                entry.x as f32 + 16.0,
                entry.y as f32 + (entry.h as f32 / 2.0 + 5.0).round(),
                15.0,
                rgb_array(fg),
                1.0,
            );
        }
    }

    if let Some(set) = fonts {
        draw_text(
            &mut pix,
            &set.font,
            launcher_hint(cjk),
            card.x as f32 + 20.0,
            card.y as f32 + card.h as f32 - 18.0,
            12.0,
            rgb_array(theme.palette.text_secondary),
            1.0,
        );
    }
    Some(pix)
}

/// Convert a tiny-skia RGBA premultiplied pixmap to wl_shm ARGB8888 bytes.
pub fn pixmap_to_argb(pixmap: &Pixmap) -> Vec<u8> {
    let data = pixmap.data();
    let mut out = vec![0u8; data.len()];
    for (src, dst) in data.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        dst[0] = src[2]; // B
        dst[1] = src[1]; // G
        dst[2] = src[0]; // R
        dst[3] = src[3]; // A
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use hash_theme::{dark_theme, light_theme};

    #[test]
    fn background_uses_theme_color() {
        let theme = dark_theme();
        let pix = render_background(&theme, 64, 48).unwrap();
        let px = &pix.data()[0..4];
        assert_eq!(
            px,
            &[
                theme.palette.background.r,
                theme.palette.background.g,
                theme.palette.background.b,
                255
            ]
        );
    }

    #[test]
    fn panel_draws_theme_surface_and_border() {
        let theme = light_theme();
        let pix = render_panel(&theme, None, 800, 36, "09:05", "MEM 10%", false, false).unwrap();
        let at = |x: usize, y: usize| {
            let i = (y * 800 + x) * 4;
            [
                pix.data()[i],
                pix.data()[i + 1],
                pix.data()[i + 2],
                pix.data()[i + 3],
            ]
        };
        // Middle of panel: surface color.
        assert_eq!(
            at(400, 10),
            [
                theme.palette.surface.r,
                theme.palette.surface.g,
                theme.palette.surface.b,
                255
            ]
        );
        // Bottom row: border color.
        assert_eq!(
            at(400, 35),
            [
                theme.palette.border.r,
                theme.palette.border.g,
                theme.palette.border.b,
                255
            ]
        );
        // Launcher button area has surface_alt color.
        let btn = launcher_button_rect(800, 36);
        let bx = (btn.x + btn.w / 2) as usize;
        let by = (btn.y + btn.h / 2) as usize;
        let px = at(bx, by);
        assert_ne!(
            px[0..3],
            [
                theme.palette.surface.r,
                theme.palette.surface.g,
                theme.palette.surface.b
            ]
        );
    }

    #[test]
    fn overlay_is_transparent_outside_card() {
        let theme = dark_theme();
        let pix = render_overlay(&theme, None, 640, 480, None).unwrap();
        // Dim backdrop alpha < 255.
        assert!(pix.data()[3] < 255);
        let card = launcher_card_rect(640, 480);
        let cx = (card.x + 4) as usize;
        let cy = (card.y + 4) as usize;
        let i = (cy * 640 + cx) * 4;
        assert_eq!(pix.data()[i + 3], 255);
    }

    #[test]
    fn argb_conversion_swizzles_channels() {
        let mut pix = Pixmap::new(2, 2).unwrap();
        pix.fill(Color::from_rgba8(0x11, 0x22, 0x33, 0xff));
        let bytes = pixmap_to_argb(&pix);
        assert_eq!(&bytes[0..4], &[0x33, 0x22, 0x11, 0xff]);
        assert_eq!(bytes.len(), 16);
    }

    #[test]
    fn rounded_rect_path_builds() {
        assert!(rounded_rect_path(0.0, 0.0, 10.0, 10.0, 4.0).is_some());
        assert!(rounded_rect_path(0.0, 0.0, 10.0, 10.0, 0.0).is_some());
        assert!(rounded_rect_path(0.0, 0.0, 10.0, 10.0, 50.0).is_some());
    }
}

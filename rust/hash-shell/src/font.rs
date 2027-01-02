//! Font loading (with CJK detection) and text rasterization into tiny-skia pixmaps.

use fontdue::{Font, FontSettings};
use tiny_skia::Pixmap;

/// Candidates searched for a UI font, CJK-capable fonts first.
pub const FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

/// A loaded font plus metadata.
pub struct FontSet {
    pub font: Font,
    pub path: String,
    pub cjk: bool,
}

/// Check if the font has a real, rasterizable glyph for `ch`.
pub fn has_glyph(font: &Font, ch: char) -> bool {
    if font.lookup_glyph_index(ch) == 0 {
        return false;
    }
    let (metrics, bitmap) = font.rasterize(ch, 24.0);
    metrics.width > 0 && metrics.height > 0 && bitmap.iter().any(|&b| b > 0)
}

/// Check CJK coverage by rasterizing a common Han character.
pub fn has_cjk(font: &Font) -> bool {
    has_glyph(font, '中')
}

/// Load the best available font: preferred/env path first, then CJK
/// candidates, then any parseable Latin fallback.
pub fn load_font(preferred: Option<&str>) -> Option<FontSet> {
    let env = std::env::var("HASH_SHELL_FONT").ok();
    let mut paths: Vec<String> = Vec::new();
    for p in [preferred, env.as_deref()].into_iter().flatten() {
        if !p.trim().is_empty() {
            paths.push(p.to_string());
        }
    }
    for p in FONT_CANDIDATES {
        paths.push(p.to_string());
    }
    let mut fallback: Option<FontSet> = None;
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) else {
            continue;
        };
        let cjk = has_cjk(&font);
        let set = FontSet {
            font,
            path: path.clone(),
            cjk,
        };
        if cjk {
            log::info!("loaded CJK UI font: {path}");
            return Some(set);
        }
        if fallback.is_none() {
            fallback = Some(set);
        }
    }
    if let Some(f) = &fallback {
        log::warn!("no CJK font found; using Latin fallback {}", f.path);
    }
    fallback
}

/// Advance width of `text` at `px` size.
pub fn text_width(font: &Font, text: &str, px: f32) -> f32 {
    text.chars()
        .map(|ch| font.metrics(ch, px).advance_width)
        .sum()
}

/// Draw `text` with its left edge at `x` and baseline at `baseline_y`.
/// Returns the advance width.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    pixmap: &mut Pixmap,
    font: &Font,
    text: &str,
    x: f32,
    baseline_y: f32,
    px: f32,
    rgb: [u8; 3],
    alpha: f32,
) -> f32 {
    let width = pixmap.width() as i32;
    let height = pixmap.height() as i32;
    let mut pen = x;
    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, px);
        if metrics.width > 0 && metrics.height > 0 {
            let gx = pen.round() as i32 + metrics.xmin;
            let gy = baseline_y.round() as i32 - metrics.ymin - metrics.height as i32;
            let data = pixmap.data_mut();
            let gw = metrics.width as i32;
            let gh = metrics.height as i32;
            for row in 0..gh {
                let py = gy + row;
                if py < 0 || py >= height {
                    continue;
                }
                for col in 0..gw {
                    let pxx = gx + col;
                    if pxx < 0 || pxx >= width {
                        continue;
                    }
                    let cov = bitmap[(row * gw + col) as usize];
                    if cov == 0 {
                        continue;
                    }
                    let a = (cov as f32 / 255.0) * alpha;
                    let idx = ((py * width + pxx) * 4) as usize;
                    let inv = 1.0 - a;
                    data[idx] = (rgb[0] as f32 * a + data[idx] as f32 * inv)
                        .round()
                        .min(255.0) as u8;
                    data[idx + 1] = (rgb[1] as f32 * a + data[idx + 1] as f32 * inv)
                        .round()
                        .min(255.0) as u8;
                    data[idx + 2] = (rgb[2] as f32 * a + data[idx + 2] as f32 * inv)
                        .round()
                        .min(255.0) as u8;
                    data[idx + 3] =
                        (255.0 * a + data[idx + 3] as f32 * inv).round().min(255.0) as u8;
                }
            }
        }
        pen += metrics.advance_width;
    }
    pen - x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_width_scales_with_length() {
        if let Some(set) = load_font(None) {
            let a = text_width(&set.font, "HashOS", 16.0);
            let b = text_width(&set.font, "HashOS HashOS", 16.0);
            assert!(a > 0.0);
            assert!(b > a);
        }
    }

    #[test]
    fn draw_text_marks_pixels() {
        let Some(set) = load_font(None) else {
            return;
        };
        let mut pix = Pixmap::new(200, 48).unwrap();
        pix.fill(tiny_skia::Color::from_rgba8(0, 0, 0, 255));
        let advance = draw_text(
            &mut pix,
            &set.font,
            "HashOS",
            4.0,
            30.0,
            20.0,
            [255, 255, 255],
            1.0,
        );
        assert!(advance > 0.0);
        assert!(pix
            .data()
            .chunks(4)
            .any(|p| p[0] > 0 || p[1] > 0 || p[2] > 0));
    }
}

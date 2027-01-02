//! Font loading (with CJK detection) and text rasterization into tiny-skia pixmaps.
//!
//! Font selection is explicit and diagnosable:
//! 1. `--font` / `HASH_SHELL_FONT` (if given)
//! 2. the system CJK match from fontconfig (`fc-match :lang=zh-cn :lang=zh`)
//! 3. well-known Noto CJK / WenQuanYi paths
//! 4. well-known Latin fallback paths (DejaVu / Liberation)
//!
//! A font is only reported as `cjk` after it rasterizes a set of common
//! Simplified Chinese glyphs. A Latin-only font is kept only as an explicit
//! fallback with `cjk == false`; it is never misreported as a CJK font.

use fontdue::{Font, FontSettings};
use std::collections::HashSet;
use tiny_skia::Pixmap;

/// Candidates searched for a UI font, CJK-capable fonts first.
pub const FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

/// Common Simplified Chinese characters that a CJK UI font must cover.
pub const CJK_TEST_CHARS: &[char] = &['中', '文', '汉', '字', '体', '门', '发', '国', '常', '用'];

/// A loaded font plus metadata.
pub struct FontSet {
    pub font: Font,
    pub path: String,
    /// True only when the face really rasterizes common CJK glyphs.
    pub cjk: bool,
    /// Face index inside a font collection (0 for single-face files).
    pub face_index: u32,
}

/// Check if the font has a real, rasterizable glyph for `ch`.
pub fn has_glyph(font: &Font, ch: char) -> bool {
    if font.lookup_glyph_index(ch) == 0 {
        return false;
    }
    let (metrics, bitmap) = font.rasterize(ch, 24.0);
    metrics.width > 0 && metrics.height > 0 && bitmap.iter().any(|&b| b > 0)
}

/// Check CJK coverage by rasterizing common Simplified Chinese characters.
pub fn has_cjk(font: &Font) -> bool {
    CJK_TEST_CHARS.iter().all(|ch| has_glyph(font, *ch))
}

fn cjk_score(font: &Font) -> usize {
    CJK_TEST_CHARS
        .iter()
        .filter(|ch| has_glyph(font, **ch))
        .count()
}

/// Parse a font file. For TrueType collections (`.ttc`) all faces are
/// inspected and the face with the best CJK glyph coverage is selected.
fn parse_font(bytes: &[u8], path: &str) -> Result<(Font, u32), String> {
    if bytes.is_empty() {
        return Err(format!("{path}: empty font file"));
    }
    let is_collection = bytes.len() >= 12 && &bytes[0..4] == b"ttcf";
    let face_count = if is_collection {
        let n = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        n.clamp(1, 32)
    } else {
        1
    };
    let mut best: Option<(Font, u32, usize)> = None;
    let mut last_error = String::new();
    for index in 0..face_count {
        let settings = FontSettings {
            collection_index: index,
            ..FontSettings::default()
        };
        match Font::from_bytes(bytes.to_vec(), settings) {
            Ok(font) => {
                let score = cjk_score(&font);
                if score == CJK_TEST_CHARS.len() {
                    return Ok((font, index));
                }
                if best.as_ref().map(|b| score > b.2).unwrap_or(true) {
                    best = Some((font, index, score));
                }
            }
            Err(err) => {
                last_error = format!("{path}: face {index}: {err}");
            }
        }
    }
    if let Some((font, index, _)) = best {
        return Ok((font, index));
    }
    if last_error.is_empty() {
        Err(format!("{path}: unsupported or corrupt font data"))
    } else {
        Err(last_error)
    }
}

/// Load one specific font file and report whether it can render CJK.
pub fn load_font_at(path: &str) -> Result<FontSet, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let (font, face_index) = parse_font(&bytes, path)?;
    let cjk = has_cjk(&font);
    Ok(FontSet {
        font,
        path: path.to_string(),
        cjk,
        face_index,
    })
}

/// Ask fontconfig for the installed font that covers Simplified Chinese.
fn fontconfig_paths() -> Vec<String> {
    #[cfg(unix)]
    {
        let mut out = Vec::new();
        for pattern in [":lang=zh-cn", ":lang=zh"] {
            let Ok(output) = std::process::Command::new("fc-match")
                .args(["-f", "%{file}\n", pattern])
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let line = line.trim();
                if !line.is_empty() {
                    out.push(line.to_string());
                }
            }
        }
        out
    }
    #[cfg(not(unix))]
    {
        Vec::new()
    }
}

fn candidate_paths(preferred: Option<&str>) -> Vec<String> {
    let env = std::env::var("HASH_SHELL_FONT").ok();
    let mut seen: HashSet<String> = HashSet::new();
    let mut paths: Vec<String> = Vec::new();
    for p in [preferred, env.as_deref()]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        if seen.insert(p.to_string()) {
            paths.push(p.to_string());
        }
    }
    for p in fontconfig_paths()
        .into_iter()
        .chain(FONT_CANDIDATES.iter().map(|p| p.to_string()))
    {
        if seen.insert(p.clone()) {
            paths.push(p);
        }
    }
    paths
}

/// Load the best available font: preferred/env path first, then the
/// fontconfig CJK match, then well-known CJK candidates, then a Latin-only
/// fallback. A font without CJK coverage is returned only with `cjk == false`.
pub fn load_font(preferred: Option<&str>) -> Option<FontSet> {
    let paths = candidate_paths(preferred);
    let mut fallback: Option<FontSet> = None;
    let mut failures: Vec<String> = Vec::new();
    for path in paths {
        match load_font_at(&path) {
            Ok(set) => {
                if set.cjk {
                    log::info!("loaded CJK UI font: {} (face {})", set.path, set.face_index);
                    return Some(set);
                }
                if fallback.is_none() {
                    fallback = Some(set);
                }
            }
            Err(err) => failures.push(err),
        }
    }
    if let Some(f) = &fallback {
        log::warn!(
            "no CJK-capable UI font found; using Latin fallback {} (CJK text will not render). install fonts-noto-cjk. tried: {}",
            f.path,
            failures.join("; ")
        );
    } else {
        log::error!(
            "no usable UI font found; text rendering is disabled. install fonts-noto-cjk. tried: {}",
            failures.join("; ")
        );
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

    fn required_cjk_font() -> FontSet {
        let set = load_font(None)
            .expect("no UI font found; install fonts-noto-cjk (and fonts-dejavu-core)");
        assert!(
            set.cjk,
            "loaded font {} is not CJK-capable; install fonts-noto-cjk",
            set.path
        );
        set
    }

    #[test]
    fn text_width_scales_with_length() {
        let set = required_cjk_font();
        let a = text_width(&set.font, "HashOS", 16.0);
        let b = text_width(&set.font, "HashOS HashOS", 16.0);
        assert!(a > 0.0);
        assert!(b > a);
    }

    #[test]
    fn draw_text_marks_pixels() {
        let set = required_cjk_font();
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

    #[test]
    fn cjk_common_glyphs_are_covered() {
        let set = required_cjk_font();
        assert!(has_cjk(&set.font), "{} failed CJK coverage", set.path);
        for ch in CJK_TEST_CHARS {
            assert!(
                has_glyph(&set.font, *ch),
                "{} has no rasterizable glyph for {ch:?}",
                set.path
            );
        }
    }

    #[test]
    fn mixed_cjk_and_latin_render() {
        let set = required_cjk_font();
        for ch in "HashOS 中文界面 2027 周六"
            .chars()
            .filter(|c| !c.is_whitespace())
        {
            assert!(
                has_glyph(&set.font, ch),
                "{} missing mixed-text glyph for {ch:?}",
                set.path
            );
        }
        let latin = text_width(&set.font, "HashOS 2027", 16.0);
        let mixed = text_width(&set.font, "HashOS 2027 中文界面", 16.0);
        assert!(mixed > latin, "CJK glyphs must add advance width");

        let mut pix = Pixmap::new(320, 48).unwrap();
        pix.fill(tiny_skia::Color::from_rgba8(0, 0, 0, 255));
        let advance = draw_text(
            &mut pix,
            &set.font,
            "HashOS 中文 2027",
            4.0,
            32.0,
            20.0,
            [255, 255, 255],
            1.0,
        );
        assert!(advance > 0.0);
        let lit = pix
            .data()
            .chunks(4)
            .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
            .count();
        assert!(lit > 100, "mixed text should mark many pixels, got {lit}");
    }

    #[test]
    fn missing_preferred_font_falls_back() {
        let missing = "/nonexistent/hashos-no-such-font.ttf";
        assert!(load_font_at(missing).is_err());
        let set = load_font(Some(missing)).expect("fallback font should load");
        assert_ne!(set.path, missing);
        assert!(set.cjk, "fallback should be the installed CJK font");
        assert!(has_glyph(&set.font, '中'));
    }

    #[test]
    fn corrupt_font_file_is_rejected() {
        let path =
            std::env::temp_dir().join(format!("hashshell-corrupt-font-{}.ttf", std::process::id()));
        std::fs::write(&path, b"this is not a font file").unwrap();
        let path_str = path.to_string_lossy().to_string();
        assert!(
            load_font_at(&path_str).is_err(),
            "corrupt font must fail to parse"
        );
        let set = load_font(Some(&path_str)).expect("system font should still load");
        assert_ne!(set.path, path_str, "corrupt font must not be selected");
        assert!(set.cjk);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn latin_only_font_is_not_misreported_as_cjk() {
        // DejaVu/Liberation are Latin-only; loading them directly must set
        // cjk = false and must not pass the CJK glyph check.
        let latin_path = FONT_CANDIDATES
            .iter()
            .filter(|p| p.contains("DejaVu") || p.contains("Liberation"))
            .find(|p| std::path::Path::new(p).is_file())
            .unwrap_or_else(|| panic!("no Latin-only test font found; install fonts-dejavu-core"));
        let set = load_font_at(latin_path).expect("latin font should parse");
        assert!(!set.cjk, "{latin_path} must not be reported as CJK");
        assert!(!has_cjk(&set.font), "{latin_path} must fail has_cjk");
        // Selection with only a Latin font available must still not mark it CJK.
        assert!(
            !FONT_CANDIDATES
                .iter()
                .filter(|p| p.contains("DejaVu") || p.contains("Liberation"))
                .any(|p| load_font_at(p).map(|s| s.cjk).unwrap_or(false)),
            "Latin fallback candidates must never be flagged as CJK"
        );
    }
}

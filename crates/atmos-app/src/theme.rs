use gpui_kit::{hsla, Hsla};

/// Atmos `atmos-dark` theme palette (`atmos-desktop/core/js/boot/theme.js`).
pub const INK: [u8; 3] = [255, 255, 255];
pub const SURFACE: [u8; 3] = [22, 22, 24];
pub const NEGATIVE: [u8; 3] = [248, 113, 113]; // #f87171
pub const CLOSE_HOVER: [u8; 3] = [196, 43, 28]; // #c42b1c

pub const TITLEBAR_HEIGHT_PX: f32 = 38.0;
pub const TOOLBAR_HEIGHT_PX: f32 = 40.0;
pub const TIMELINE_HEIGHT_PX: f32 = 54.0;

#[inline]
pub fn rgb(c: [u8; 3]) -> Hsla {
    rgba(c, 1.0)
}

#[inline]
pub fn rgba(c: [u8; 3], a: f32) -> Hsla {
    let r = c[0] as f32 / 255.0;
    let g = c[1] as f32 / 255.0;
    let b = c[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-6 {
        return hsla(0.0, 0.0, l, a);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    hsla(h, s, l, a)
}

/// Resolves Atmos's Linux default font stack: `'JetBrains Mono', 'JetBrainsMono Nerd Font', sans-serif`.
pub fn resolve_font_family(all_fonts: &[String]) -> Option<String> {
    for candidate in [
        "JetBrains Mono",
        "JetBrainsMono Nerd Font",
        "JetBrainsMono NF",
    ] {
        if let Some(found) = all_fonts.iter().find(|f| f.eq_ignore_ascii_case(candidate)) {
            return Some(found.clone());
        }
    }
    None
}

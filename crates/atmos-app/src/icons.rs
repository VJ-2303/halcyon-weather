use std::borrow::Cow;

use atmos_print::{colour_of, icon_grid, ink_icon_grid, Rgb, GRID};
use gpui_kit::{
    bounds, canvas, fill, point, px, size, AssetSource, Bounds, IntoElement, Pixels, Result,
    SharedString, Styled,
};

use crate::theme::{rgb, rgba};

pub struct EmbeddedAssets;

impl EmbeddedAssets {
    fn lookup(path: &str) -> Option<&'static [u8]> {
        match path {
            "icon.svg" => Some(include_bytes!("../../../assets/icon.svg")),
            "icons/close.svg" => Some(include_bytes!("../../../assets/icons/close.svg")),
            "icons/menu-place.svg" => Some(include_bytes!("../../../assets/icons/menu-place.svg")),
            "icons/menu-places.svg" => Some(include_bytes!("../../../assets/icons/menu-places.svg")),
            "icons/menu-temperature.svg" => {
                Some(include_bytes!("../../../assets/icons/menu-temperature.svg"))
            }
            "icons/menu-clock.svg" => Some(include_bytes!("../../../assets/icons/menu-clock.svg")),
            "icons/menu-refresh.svg" => {
                Some(include_bytes!("../../../assets/icons/menu-refresh.svg"))
            }
            "icons/menu-forecast.svg" => {
                Some(include_bytes!("../../../assets/icons/menu-forecast.svg"))
            }
            "icons/menu-art.svg" => Some(include_bytes!("../../../assets/icons/menu-art.svg")),
            _ => None,
        }
    }
}

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::lookup(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let all = [
            "icon.svg",
            "icons/close.svg",
            "icons/menu-place.svg",
            "icons/menu-places.svg",
            "icons/menu-temperature.svg",
            "icons/menu-clock.svg",
            "icons/menu-refresh.svg",
            "icons/menu-forecast.svg",
            "icons/menu-art.svg",
        ];
        Ok(all
            .iter()
            .filter(|item| item.starts_with(path))
            .map(|&s| SharedString::from(s))
            .collect())
    }
}

/// Paints a crisp 16×16 weather icon quantized into the picture's inks (`ink_1..ink_3`).
/// Horizontal run-length encoding matches `pixel-icons.js` and cuts quad count ~5×.
pub fn ink_icon_element(
    name: &'static str,
    icon_px: f32,
    ink1: Rgb,
    ink2: Rgb,
    ink3: Rgb,
    opacity: f32,
) -> impl IntoElement {
    let grid = ink_icon_grid(name);
    let mut runs: Vec<(usize, usize, usize, u8)> = Vec::with_capacity(48);
    for y in 0..GRID {
        let mut x = 0;
        while x < GRID {
            let bucket = grid[y * GRID + x];
            let mut end = x + 1;
            while end < GRID && grid[y * GRID + end] == bucket {
                end += 1;
            }
            if bucket != 0 {
                runs.push((x, y, end - x, bucket));
            }
            x = end;
        }
    }
    let c1 = rgba(ink1, opacity);
    let c2 = rgba(ink2, opacity);
    let c3 = rgba(ink3, opacity);
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let step = (b.size.width / GRID as f32).min(b.size.height / GRID as f32);
            let ox = b.origin.x.as_f32();
            let oy = b.origin.y.as_f32();
            let s = step.as_f32();
            for &(x, y, len, bucket) in &runs {
                let color = match bucket {
                    1 => c1,
                    2 => c2,
                    3 => c3,
                    _ => continue,
                };
                let x0 = ox + x as f32 * s;
                let y0 = oy + y as f32 * s;
                let x1 = ox + (x + len) as f32 * s;
                let y1 = oy + (y + 1) as f32 * s;
                window.paint_quad(fill(
                    bounds(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0))),
                    color,
                ));
            }
        },
    )
    .w(px(icon_px))
    .h(px(icon_px))
    .flex_shrink_0()
}

/// Paints a crisp 16×16 full-color weather icon (night-tinted, `SELF_LIT` un-dimmed).
pub fn color_icon_element(name: &'static str, night: bool, icon_px: f32) -> impl IntoElement {
    let rows = icon_grid(name);
    let mut cells: Vec<(usize, usize, Rgb)> = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch != '.' {
                if let Some(c) = colour_of(ch, night) {
                    cells.push((x, y, c));
                }
            }
        }
    }
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let step = (b.size.width / GRID as f32).min(b.size.height / GRID as f32);
            let ox = b.origin.x.as_f32();
            let oy = b.origin.y.as_f32();
            let s = step.as_f32();
            for &(x, y, c) in &cells {
                let x0 = ox + x as f32 * s;
                let y0 = oy + y as f32 * s;
                let x1 = ox + (x + 1) as f32 * s;
                let y1 = oy + (y + 1) as f32 * s;
                window.paint_quad(fill(
                    bounds(point(px(x0), px(y0)), size(px(x1 - x0), px(y1 - y0))),
                    rgb(c),
                ));
            }
        },
    )
    .w(px(icon_px))
    .h(px(icon_px))
    .flex_shrink_0()
}

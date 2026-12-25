use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use halcyon_print::{colour_of, icon_grid, ink_icon_grid, Rgb, GRID};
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
            "icons/menu-places.svg" => {
                Some(include_bytes!("../../../assets/icons/menu-places.svg"))
            }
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
            "icons/settings.svg" => Some(include_bytes!("../../../assets/icons/settings.svg")),
            _ => None,
        }
    }
}

impl AssetSource for EmbeddedAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::lookup(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        const ALL: &[&str] = &[
            "icon.svg",
            "icons/close.svg",
            "icons/menu-place.svg",
            "icons/menu-places.svg",
            "icons/menu-temperature.svg",
            "icons/menu-clock.svg",
            "icons/menu-refresh.svg",
            "icons/settings.svg",
            "icons/menu-forecast.svg",
            "icons/menu-art.svg",
        ];
        Ok(ALL
            .iter()
            .filter(|item| item.starts_with(path))
            .map(|&s| SharedString::from(s))
            .collect())
    }
}

type InkRuns = &'static [(u8, u8, u8, u8)]; // (x, y, len, bucket)
type ColorRuns = &'static [(u8, u8, u8, Rgb)]; // (x, y, len, rgb)

fn cached_ink_runs(name: &'static str) -> InkRuns {
    static CACHE: OnceLock<RwLock<HashMap<&'static str, InkRuns>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(guard) = cache.read() {
        if let Some(&runs) = guard.get(name) {
            return runs;
        }
    }
    let grid = ink_icon_grid(name);
    let mut built = Vec::with_capacity(48);
    for y in 0..GRID {
        let mut x = 0;
        while x < GRID {
            let bucket = grid[y * GRID + x];
            let mut end = x + 1;
            while end < GRID && grid[y * GRID + end] == bucket {
                end += 1;
            }
            if bucket != 0 {
                built.push((x as u8, y as u8, (end - x) as u8, bucket));
            }
            x = end;
        }
    }
    let leaked: InkRuns = Box::leak(built.into_boxed_slice());
    if let Ok(mut guard) = cache.write() {
        return guard.entry(name).or_insert(leaked);
    }
    leaked
}

fn cached_color_runs(name: &'static str, night: bool) -> ColorRuns {
    static CACHE: OnceLock<RwLock<HashMap<(&'static str, bool), ColorRuns>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let key = (name, night);
    if let Ok(guard) = cache.read() {
        if let Some(&runs) = guard.get(&key) {
            return runs;
        }
    }
    let rows = icon_grid(name);
    let mut built = Vec::with_capacity(64);
    for (y, row) in rows.iter().enumerate() {
        let bytes = row.as_bytes();
        let mut x = 0;
        while x < GRID {
            let ch = bytes[x] as char;
            let mut end = x + 1;
            while end < GRID && bytes[end] as char == ch {
                end += 1;
            }
            if ch != '.' {
                if let Some(c) = colour_of(ch, night) {
                    built.push((x as u8, y as u8, (end - x) as u8, c));
                }
            }
            x = end;
        }
    }
    let leaked: ColorRuns = Box::leak(built.into_boxed_slice());
    if let Ok(mut guard) = cache.write() {
        return guard.entry(key).or_insert(leaked);
    }
    leaked
}

/// Paints a crisp 16×16 weather icon quantized into the picture's inks (`ink_1..ink_3`).
/// Horizontal RLE runs are computed once per icon and reused across every frame with zero allocation.
pub fn ink_icon_element(
    name: &'static str,
    icon_px: f32,
    ink1: Rgb,
    ink2: Rgb,
    ink3: Rgb,
    opacity: f32,
) -> impl IntoElement {
    let runs = cached_ink_runs(name);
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
            for &(x, y, len, bucket) in runs {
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
/// Uses statically cached horizontal RLE runs with zero per-frame allocation.
pub fn color_icon_element(name: &'static str, night: bool, icon_px: f32) -> impl IntoElement {
    let runs = cached_color_runs(name, night);
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, _, window, _| {
            let step = (b.size.width / GRID as f32).min(b.size.height / GRID as f32);
            let ox = b.origin.x.as_f32();
            let oy = b.origin.y.as_f32();
            let s = step.as_f32();
            for &(x, y, len, c) in runs {
                let x0 = ox + x as f32 * s;
                let y0 = oy + y as f32 * s;
                let x1 = ox + (x + len) as f32 * s;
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

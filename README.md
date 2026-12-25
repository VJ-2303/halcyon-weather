# Atmos Weather (Rust + GPUI)

Native Linux desktop port of [atmos-weather-app](https://github.com/samsaraserenade/atmos-weather-app) (`v1.14.0`) built with Rust and `gpui-kit` (`gpui-fast`, Wayland + X11).

## Workspace Layout

- `crates/atmos-core` — WMO weather codes, Open-Meteo forecast/geocoding client (`ureq` + `rustls`), settings, units, XDG JSON persistence, retry scheduler, and optional GeoClue2 (`--features geoclue`).
- `crates/atmos-print` — Pure-Rust 4-ink pixel world renderer, OKLab palette transitions, wave-front painter, analytical 2-step anti-moiré resampler, springs, lightning, word formatters, and all 17 `16×16` pixel-art weather icons. (`publish = false` under the chatcn License.)
- `crates/atmos-app` — Native Wayland/X11 GPUI desktop application (`38 px` Atmos titlebar or `--native-decorations`), responsive day strip, Places popover, context menu, and `--print [place]` CLI mode.
- `assets/` — App icon, menu/close SVGs, and `LICENSE-chatcn`.
- `packaging/` — `atmos-weather.desktop` and Arch `PKGBUILD`.

## Run

```bash
# Debug build (already compiled if you ran cargo build)
./target/debug/atmos-app
./target/debug/atmos-app --native-decorations   # tiling WMs (Hyprland / Omarchy)
./target/debug/atmos-app --print London         # one-shot CLI forecast

# Gentle release build (low CPU, stripped binary)
nice -n 15 cargo build --release -p atmos-app -j 2
./target/release/atmos-app --native-decorations
```

## Controls

- **Timeline slider** (bottom): click or drag to scrub hours, or use the **‹ ›** buttons. Dragging the scene horizontally and mouse-wheel scrolling still work. (No keyboard shortcuts — typing only works inside the Places search field.)
- **Toolbar** (top): **Places** button (search field + clickable list), **Refresh**, **°C/°F** and **12h/24h** toggles, and **Now**.
- **Click a day** in the bottom strip to jump to `14:00` (click again or click today to return to now).
- **Now** button or double-clicking the scene returns to live weather (also auto-returns after 60 s idle).
- **Right-click** still opens the same menu as a shortcut.

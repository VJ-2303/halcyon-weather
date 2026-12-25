# Atmos Weather (Rust + GPUI)

Native desktop weather app for **Linux (Wayland/X11), Windows, and macOS**, built with Rust and `gpui-kit` (`gpui-fast`). Forecasts come from Open-Meteo and are rendered as an animated pixel-art world. Based on [atmos-weather-app](https://github.com/samsaraserenade/atmos-weather-app) `v1.14.0`.

## Workspace Layout

- `crates/atmos-core` — WMO weather codes, Open-Meteo forecast/geocoding client (`ureq` + `rustls`, 12 s timeout, 2 MiB response cap), settings, units, per-platform JSON persistence, retry scheduler, and optional GeoClue2 on Linux (`--features geoclue`).
- `crates/atmos-print` — Pure-Rust 4-ink pixel world renderer, OKLab palette transitions, wave-front painter, analytical 2-step anti-moiré resampler, springs, lightning, word formatters, and all 17 `16×16` pixel-art weather icons. (`publish = false` under the chatcn License.)
- `crates/atmos-app` — GPUI desktop application: full-window artwork, floating gear button opening a Settings page (places, units, refresh, about), responsive day strip, Places search popover, and `--print [place]` CLI mode.
- `assets/` — App icon, menu/gear/close SVGs, and `LICENSE-chatcn`.
- `packaging/` — `atmos-weather.desktop` and Arch `PKGBUILD` (Linux).

## Build & Run

```bash
cargo build -p atmos-app            # or: cargo build --release -p atmos-app
./target/release/atmos-app          # Windows: .\target\release\atmos-app.exe
./target/release/atmos-app --print London   # one-shot CLI forecast
```

Linux system dependencies (for `gpui-fast`): `wayland`, `libxkbcommon`, `fontconfig`, `freetype2`, `vulkan-icd-loader` (see `packaging/PKGBUILD`). The window uses native (server) decorations — e.g. Omarchy/Hyprland on Linux; `--native-decorations` is accepted for compatibility.

## Release (all platforms)

Pushing a `v*` tag builds release binaries for Linux, Windows, and macOS via GitHub Actions (`.github/workflows/release.yml`) and attaches them to a GitHub Release. Every push/PR also runs tests + clippy (`-D warnings`) on all three OSes.

## Data locations

| Platform | Settings | Cached forecasts |
|---|---|---|
| Linux | `$XDG_CONFIG_HOME/atmos-weather/state.json` | `$XDG_CACHE_HOME/atmos-weather/forecasts.json` |
| Windows | `%APPDATA%\atmos-weather\state.json` | `%LOCALAPPDATA%\atmos-weather\forecasts.json` |
| macOS | `~/Library/Application Support/atmos-weather/state.json` | `~/Library/Caches/atmos-weather/forecasts.json` |

## Controls

- **Drag** the scene horizontally or use the **mouse wheel** to scrub hours (seamless across midnight). (No keyboard shortcuts — typing only works inside the Places search field.)
- **Gear icon** (bottom-right, the only chrome): opens the **Settings page** — places (switch/add/remove, search field + clickable list), temperature/clock units, Refresh, and about/links. Use **Back** to return. The artwork fills the whole window.
- **Click a day** in the bottom strip to jump to `14:00` (click again or click today to return to live weather).
- **Double-clicking** the scene returns to live weather (also auto-returns after 60 s idle).

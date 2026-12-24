# Atmos Weather (Rust + GPUI)

Native Linux desktop port of [atmos-weather-app](https://github.com/samsaraserenade/atmos-weather-app) (`v1.14.0`) built with Rust and `gpui-kit` (`gpui-fast`, Wayland + X11).

## Workspace Layout

- `crates/atmos-core` — WMO weather codes, Open-Meteo forecast/geocoding client (`ureq` + `rustls`), settings, units, XDG JSON persistence, retry scheduler, and optional GeoClue2 (`--features geoclue`).
- `crates/atmos-print` — Pure-Rust 4-ink pixel world renderer, OKLab palette transitions, wave-front painter, analytical 2-step anti-moiré resampler, springs, lightning, word formatters, and all 17 `16×16` pixel-art weather icons. (`publish = false` under the chatcn License.)
- `crates/atmos-parity` — Self-contained 0-byte-diff parity suite comparing `atmos-print` against 43 frozen binary fixtures in `crates/atmos-parity/fixtures/`.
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

- **Drag horizontally**, **scroll**, or press **← → ↑ ↓ / PgUp / PgDn / Home / End** to scrub hours (seamless across midnight).
- **Click a day** in the bottom strip to jump to `14:00` (click again or click today to return to now).
- **Double-click**, press **Esc**, or wait 60 seconds to return to live weather.
- **Right-click** for places, °C/°F, 12h/24h clock, Refresh, and attribution links.

## Tests

```bash
nice -n 15 cargo test -p atmos-core -p atmos-print -p atmos-parity -j 2
```

To regenerate the frozen parity fixtures from an upstream `atmos-weather-app` v1.14.0 checkout:

```bash
ATMOS_REF=/path/to/atmos-weather-app node crates/atmos-parity/capture/dump_js.mjs
```

## License & Attribution

- Application/core/UI code: **GPL-3.0** ([LICENSE](LICENSE)).
- Pixel art scene (`crates/atmos-print`): **© 2026 Aaditya Chowdhury**, under the [chatcn License](assets/LICENSE-chatcn) (not open source; usable/modifiable inside this app, not for redistribution as a standalone component).
- Forecasts & geocoding: [Open-Meteo](https://open-meteo.com/) (CC BY 4.0).

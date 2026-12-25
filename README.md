# Halcyon Weather (Rust + GPUI)

Halcyon Weather is a native desktop weather app for **Linux (Wayland/X11) and Windows**, built with Rust and `gpui-kit` (`gpui-fast`). Forecasts come from Open-Meteo and are rendered as an animated pixel-art world.

## Workspace Layout

- `crates/halcyon-core` — WMO weather codes, Open-Meteo forecast/geocoding client (`ureq` + `rustls`, 12 s timeout, 2 MiB response cap), settings, units, per-platform JSON persistence, retry scheduler, and optional GeoClue2 on Linux (`--features geoclue`).
- `crates/halcyon-print` — Pure-Rust 4-ink pixel world renderer, OKLab palette transitions, wave-front painter, analytical 2-step anti-moiré resampler, springs, lightning, word formatters, and all 17 `16×16` pixel-art weather icons. (`publish = false` under the chatcn License.)
- `crates/halcyon-app` — GPUI desktop application: full-window artwork, floating gear button opening a Settings page (places, units, refresh, about), responsive day strip, Places search popover, and `--print [place]` CLI mode.
- `assets/` — App icon, menu/gear/close SVGs, and `LICENSE-chatcn`.
- `packaging/` — `halcyon-weather.desktop` and Arch `PKGBUILD` (Linux).

## Build & Run

```bash
cargo build -p halcyon-app            # or: cargo build --release -p halcyon-app
./target/release/halcyon-app          # Windows: .\target\release\halcyon-app.exe
./target/release/halcyon-app --print London   # one-shot CLI forecast
```

Linux system dependencies (for `gpui-fast`): `wayland`, `libxkbcommon`, `fontconfig`, `freetype2`, `vulkan-icd-loader` (see `packaging/PKGBUILD`). The window uses native (server) decorations — e.g. Omarchy/Hyprland on Linux; `--native-decorations` is accepted for compatibility.

## Install

**Linux** (per-user, no sudo — installs binary, desktop entry, icon, and licenses under `~/.local`):

```bash
HALCYON_REPO=owner/repo ./scripts/install.sh        # latest GitHub release
./scripts/install.sh ./target/release/halcyon-app  # or a locally built binary
./scripts/install.sh --uninstall
```

**Windows** (per-user — installs to `%LOCALAPPDATA%\Programs\HalcyonWeather` with a Start Menu shortcut):

```powershell
$env:HALCYON_REPO = "owner/repo"; .\scripts\install.ps1
.\scripts\install.ps1 -BinaryPath .\target\release\halcyon-app.exe
.\scripts\install.ps1 -Uninstall
```

## Release (Linux + Windows)

Pushing a `v*` tag builds release binaries for Linux and Windows via GitHub Actions (`.github/workflows/release.yml`) and attaches them — with license files and `SHA256SUMS` — to a GitHub Release. Every push/PR also runs tests + clippy (`-D warnings`) on both OSes.

## Data locations

| Platform | Settings | Cached forecasts |
|---|---|---|
| Linux | `$XDG_CONFIG_HOME/halcyon-weather/state.json` | `$XDG_CACHE_HOME/halcyon-weather/forecasts.json` |
| Windows | `%APPDATA%\halcyon-weather\state.json` | `%LOCALAPPDATA%\halcyon-weather\forecasts.json` |

## Controls

- **Drag** the scene horizontally or use the **mouse wheel** to scrub hours (seamless across midnight). (No keyboard shortcuts — typing only works inside the Places search field.)
- **Gear icon** (bottom-right, the only chrome): opens the **Settings page** — places (switch/add/remove, search field + clickable list), temperature/clock units, Refresh, and about/links. Use **Back** to return. The artwork fills the whole window.
- **Click a day** in the bottom strip to jump to `14:00` (click again or click today to return to live weather).
- **Double-clicking** the scene returns to live weather (also auto-returns after 60 s idle).

## Credits

- **Pixel-art “Pixel Weather” scene** — designed and built by **Aaditya Chowdhury** ([@AadiChowdhury7](https://x.com/AadiChowdhury7)), from [chatcn](https://chatcn.dev/docs/components/pixel-weather), used in this app under the [chatcn License](https://chatcn.dev/docs/license) (see `assets/LICENSE-chatcn`). The scene code is **not** open source and is not part of this project's GPL license; it is used inside this app only and may not be passed on as a component of its own.
- **Weather data** — [Open-Meteo](https://open-meteo.com/) (forecast + geocoding APIs).
- **GUI** — [GPUI](https://github.com/zed-industries/zed) via [gpui-kit](https://gpui-kit.com).

Halcyon Weather itself is released under GPL-3.0-only (see `LICENSE`), except for the chatcn scene code in `crates/halcyon-print`, which remains under its own license above.

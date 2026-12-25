# Halcyon Weather

**Your weather, as a small living pixel-art world.**

Halcyon Weather is a native desktop weather app for **Linux** and **Windows**. Instead of a dashboard of numbers, it renders your forecast as an animated printed scene — sunrise over the lake, rain on the water, lightning over the hills — that changes with the real weather where you are.

![Halcyon Weather — sunny morning over the lake in Los Angeles](docs/screenshots/losangeles.webp)

## Features

- 🌦️ **Weather as a world** — the scene paints current conditions live: sun and moon arcs, drifting clouds, rain, snow, fog, storms with lightning, and birds by day.
- 🕐 **Scrub through time** — drag the scene or scroll to travel forward and backward through the hours; click any day in the strip to jump to its afternoon.
- 📍 **Your places** — save multiple cities, switch between them, and search for new ones by name.
- ⚙️ **Clean settings** — one gear button, nothing else in the way: units (°C/°F, 12/24-hour clock), places, refresh, and about.
- 🪶 **Lightweight & native** — a single optimized binary (Rust + GPUI), small window by default, works beautifully on tiling window managers like Hyprland/Omarchy.
- 💻 **Also a CLI** — `halcyon-app --print London` prints a one-line forecast anywhere.

## Gallery

Every place and hour paints a different scene — live weather, all day and all night:

| Sunny morning — Los Angeles | Partly cloudy afternoon — New York |
|---|---|
| ![Sunny morning in Los Angeles](docs/screenshots/losangeles.webp) | ![Partly cloudy afternoon in New York](docs/screenshots/newyork.webp) |
| **Light rain at night — Singapore** | **A clear, starry night — Dubai** |
| ![Light rain at night in Singapore](docs/screenshots/singapore.webp) | ![Clear night in Dubai](docs/screenshots/dubai.webp) |

*A cloudy midnight in Saravanampatti:*

![Cloudy midnight in Saravanampatti](docs/screenshots/saravanampatti.webp)

## Install

### Linux

Per-user install (no sudo) — binary, desktop entry, icon, and licenses under `~/.local`:

```bash
curl -fsSL https://github.com/VJ-2303/halcyon-weather/releases/latest/download/install.sh | bash
```

…or from a checkout / with a locally built binary:

```bash
./scripts/install.sh                                # latest GitHub release
./scripts/install.sh ./target/release/halcyon-app  # local binary
./scripts/install.sh --uninstall
```

Arch Linux users can also build with `packaging/PKGBUILD`.

### Windows

One command in PowerShell (per-user, no admin — installs to `%LOCALAPPDATA%\Programs\HalcyonWeather` with a Start Menu shortcut):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://github.com/VJ-2303/halcyon-weather/releases/latest/download/install.ps1 | iex"
```

Or from a checkout: `.\scripts\install.ps1` (add `-BinaryPath .\target\release\halcyon-app.exe` for a local build, `-Uninstall` to remove).

Or just download `halcyon-weather` / `halcyon-weather.exe` (plus the license files) from the [latest release](https://github.com/VJ-2303/halcyon-weather/releases/latest) and run it directly.

## Usage

- **Drag** the scene horizontally, or use the **mouse wheel**, to scrub hours — seamlessly across midnight. Double-click to return to live weather (it also returns automatically after 60 seconds idle).
- **Click a day** in the bottom strip to jump to that day at 14:00; click it again (or today) to go back to now.
- **Gear button** (bottom-right): opens Settings — manage places, choose °C/°F and 12/24-hour clock, refresh the forecast.
- **CLI:** `halcyon-app --print [place]` prints a one-line forecast; `--settings` opens the app directly on the Settings page.

Settings and cached forecasts are stored per-platform under an `halcyon-weather` folder (`~/.config` + `~/.cache` on Linux, `%APPDATA%` + `%LOCALAPPDATA%` on Windows).

## Credits

- **Pixel-art “Pixel Weather” scene** — designed and built by **Aaditya Chowdhury** ([@AadiChowdhury7](https://x.com/AadiChowdhury7)), from [chatcn](https://chatcn.dev/docs/components/pixel-weather), used in this app under the [chatcn License](https://chatcn.dev/docs/license) (see `assets/LICENSE-chatcn`). The scene code is **not** open source and is not part of this project's GPL license; it is used inside this app only and may not be passed on as a component of its own.
- **Weather data** — [Open-Meteo](https://open-meteo.com/) (forecast + geocoding APIs).
- **GUI** — [GPUI](https://github.com/zed-industries/zed) via [gpui-kit](https://gpui-kit.com).

## License

Halcyon Weather is released under **GPL-3.0-only** (see `LICENSE`), except for the chatcn pixel-art scene code in `crates/halcyon-print`, which remains under the chatcn License described above.

---

<details>
<summary><b>For developers — building from source</b></summary>

```bash
cargo build -p halcyon-app                 # debug
cargo build --release -p halcyon-app       # optimized release binary
./target/release/halcyon-app --print London
```

Linux dependencies (for `gpui-fast`): `wayland`, `libxkbcommon`, `fontconfig`, `freetype2`, `vulkan-icd-loader` (see `packaging/PKGBUILD`).

Workspace:

- `crates/halcyon-core` — weather codes, Open-Meteo client (12 s timeout, 2 MiB cap), settings, units, per-platform persistence, retry scheduler, optional GeoClue2 (`--features geoclue`, Linux).
- `crates/halcyon-print` — pixel-art scene renderer (palette transitions, painter, anti-moiré resampler, springs, lightning, icons). `publish = false` under the chatcn License.
- `crates/halcyon-app` — the GPUI desktop application.

Releases: pushing a `v*` tag builds Linux + Windows binaries via GitHub Actions (`.github/workflows/release.yml`) and publishes them with checksums and license files. Every push/PR runs clippy (`-D warnings`) and tests on both OSes.

</details>

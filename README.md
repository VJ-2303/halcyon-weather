<div align="center">

<img src="assets/icon.svg" alt="Halcyon Weather" width="56" height="56" />

# Halcyon Weather

**Your weather, as a small living pixel-art world.**

A lightweight native desktop weather app for Linux and Windows.<br/>
Live sun and moon arcs, drifting clouds, rain, snow, fog, and storms painted directly from real forecasts.

[Download v1.0.0](https://github.com/VJ-2303/halcyon-weather/releases/latest) · [Gallery](#gallery) · [Install](#install) · [Usage](#usage)

<br/>

![Halcyon Weather — Sunny morning over the lake in Los Angeles](docs/screenshots/losangeles.webp)

</div>

## Install

### Linux

Installs the binary, desktop entry, icon, and license files under `~/.local` (no `sudo` required):

```bash
curl -sL https://github.com/VJ-2303/halcyon-weather/raw/master/get.sh | bash
```

Arch Linux:

```bash
cd packaging && makepkg -si
```

### Windows

Installs to `%LOCALAPPDATA%\Programs\HalcyonWeather` and adds a Start Menu shortcut (no admin required):

```powershell
irm https://github.com/VJ-2303/halcyon-weather/raw/master/get.ps1 | iex
```

### Manual download

Grab `halcyon-weather` or `halcyon-weather.exe` (with `LICENSE` and `LICENSE-chatcn`) directly from the [latest release](https://github.com/VJ-2303/halcyon-weather/releases/latest).

### Uninstall

Run the installer script from a local checkout with `--uninstall` (Linux) or `-Uninstall` (Windows):

```bash
./scripts/install.sh --uninstall
```

```powershell
.\scripts\install.ps1 -Uninstall
```

## Gallery

Every city and hour renders a different scene driven by live weather data.

| Los Angeles · 11 am · Sunny | New York · 2 pm · Partly cloudy |
| --- | --- |
| ![Sunny morning in Los Angeles](docs/screenshots/losangeles.webp) | ![Partly cloudy afternoon in New York](docs/screenshots/newyork.webp) |
| Singapore · 03:00 · Light rain | Dubai · 23:00 · Clear night |
| ![Light rain at night in Singapore](docs/screenshots/singapore.webp) | ![Clear starry night in Dubai](docs/screenshots/dubai.webp) |

![Cloudy midnight in Saravanampatti](docs/screenshots/saravanampatti.webp)

## Usage

| Action | Result |
| --- | --- |
| **Drag or scroll** the scene | Scrub forward and backward through the hours, seamlessly across midnight. |
| **Double-click** the scene | Return to live weather (also resets automatically after 60 seconds idle). |
| **Click a day** along the bottom strip | Jump to 14:00 on that day; click again (or today) to return to now. |
| **Gear button** (bottom-right) | Open Settings to manage places, switch `°C`/`°F`, toggle 12/24-hour time, and refresh. |

### CLI

```bash
halcyon-weather --print London     # Print a one-line forecast
halcyon-weather --settings         # Open directly to Settings
```

Settings and cached forecasts live under `halcyon-weather` in `~/.config` and `~/.cache` on Linux, and `%APPDATA%` and `%LOCALAPPDATA%` on Windows.

## Credits

- **Pixel-art weather scene** — "Pixel weather" from [chatcn](https://chatcn.dev/docs/components/pixel-weather), designed and built by **Aaditya Chowdhury** ([@AadiChowdhury7](https://x.com/AadiChowdhury7)), used under the [chatcn License](https://chatcn.dev/docs/license) (see [`assets/LICENSE-chatcn`](assets/LICENSE-chatcn)). It is **not** open source and may not be redistributed as a standalone component.
- **Weather data** — [Open-Meteo](https://open-meteo.com/) forecast and geocoding APIs.
- **Desktop UI** — [GPUI](https://github.com/zed-industries/zed) via [gpui-kit](https://gpui-kit.com).

## License

Released under **GPL-3.0-only** ([`LICENSE`](LICENSE)), excluding the chatcn pixel-art scene code in `crates/halcyon-print`, which remains under the chatcn License above.

<details>
<summary><strong>Build from source</strong></summary>

<br/>

Linux build dependencies: `wayland`, `libxkbcommon`, `libxkbcommon-x11`, `libxcb`, `fontconfig`, `freetype2`, `vulkan-icd-loader`.

```bash
cargo build --release --locked -p halcyon-app
./target/release/halcyon-app --print London
```

To install your local build:

```bash
./scripts/install.sh ./target/release/halcyon-app                     # Linux
.\scripts\install.ps1 -BinaryPath .\target\release\halcyon-app.exe    # Windows
```

Workspace layout:

- `crates/halcyon-core` — Weather codes, Open-Meteo client (12 s timeout, 2 MiB cap), settings, units, persistence, retry scheduler, optional `--features geoclue`.
- `crates/halcyon-print` — Pixel-art scene renderer (`publish = false`, chatcn License).
- `crates/halcyon-app` — Native GPUI desktop application and CLI.

</details>

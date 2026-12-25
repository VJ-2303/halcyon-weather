# Changelog

## [1.0.0] — 2026-12-26

First release (Linux + Windows).

### Changed
- Mouse-first standard layout: floating gear button opens a dedicated Settings page (places, units, refresh, about); removed the context menu, toolbar strip, timeline bar, and custom titlebar.
- Native (server) window decorations by default (Omarchy/Hyprland style on Linux).
- Removed the `halcyon-parity` crate and its frozen JS fixtures — the port is complete.
- Settings page polish; removed the art-credit banner from About.
- First stable release: version 1.0.0.

### Fixed
- Crash/freeze when removing all saved places: stale scene frame is now cleared, the popover never renders an empty scrollable list, and the selection index is clamped.
- Places popup from Settings anchored at the top-left corner — now opens at the click.
- Eliminated panic paths (`expect`/`unwrap`) in palette parsing, scene image buffer creation, and day/pick selection.
- Cross-platform data directories: Windows (`%APPDATA%`/`%LOCALAPPDATA%`), macOS (`~/Library/...`), Linux (XDG). No more CWD fallback writes.

### Production hardening
- Open-Meteo responses capped at 2 MiB (12 s timeout already in place).
- Workspace lints enabled (`unsafe_code`, clippy `all`); clippy clean with `-D warnings`.
- GitHub Actions CI/release workflow: clippy + tests + release binaries on Linux and Windows; `v*` tags publish a GitHub Release with checksums and license files.
- Per-user install scripts for Linux (`scripts/install.sh`) and Windows (`scripts/install.ps1`), with uninstall support.
- Credits section in the README (chatcn pixel art by Aaditya Chowdhury, original app, Open-Meteo data).

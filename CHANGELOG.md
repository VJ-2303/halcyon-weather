# Changelog

## [1.14.1] — Unreleased

### Changed
- Mouse-first standard layout: floating gear button opens a dedicated Settings page (places, units, refresh, about); removed the context menu, toolbar strip, timeline bar, and custom titlebar.
- Native (server) window decorations by default (Omarchy/Hyprland style on Linux).
- Removed the `atmos-parity` crate and its frozen JS fixtures — the port is complete.
- Settings page polish; removed the art-credit banner from About.
- Bumped workspace version to 1.14.1.

### Fixed
- Crash/freeze when removing all saved places: stale scene frame is now cleared, the popover never renders an empty scrollable list, and the selection index is clamped.
- Places popup from Settings anchored at the top-left corner — now opens at the click.
- Eliminated panic paths (`expect`/`unwrap`) in palette parsing, scene image buffer creation, and day/pick selection.
- Cross-platform data directories: Windows (`%APPDATA%`/`%LOCALAPPDATA%`), macOS (`~/Library/...`), Linux (XDG). No more CWD fallback writes.

### Production hardening
- Open-Meteo responses capped at 2 MiB (12 s timeout already in place).
- Workspace lints enabled (`unsafe_code`, clippy `all`); clippy clean with `-D warnings`.
- GitHub Actions CI/release workflow: clippy + tests + release binaries on Linux, Windows, and macOS; `v*` tags publish a GitHub Release.

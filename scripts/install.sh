#!/usr/bin/env bash
# Halcyon Weather — Linux installer (no sudo; installs under ~/.local).
#
# Usage:
#   ./scripts/install.sh [path-to-binary]     # install a local binary
#   ./scripts/install.sh                    # download latest GitHub release
#   ./scripts/install.sh --uninstall
set -euo pipefail

APP_NAME="halcyon-weather"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
LICENSE_DIR="$DATA_HOME/licenses/$APP_NAME"
# BASH_SOURCE is unset when piped via `curl | bash` — fall back to $0/CWD.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

uninstall() {
    rm -f "$BIN_DIR/$APP_NAME" \
          "$APP_DIR/$APP_NAME.desktop" \
          "$ICON_DIR/$APP_NAME.svg" \
          "$LICENSE_DIR/LICENSE" "$LICENSE_DIR/LICENSE-chatcn"
    rmdir "$LICENSE_DIR" 2>/dev/null || true
    echo "Halcyon Weather removed."
}

if [[ "${1:-}" == "--uninstall" ]]; then
    uninstall
    exit 0
fi

TMP_DIR=""
cleanup() { if [[ -n "${TMP_DIR:-}" ]]; then rm -rf "$TMP_DIR"; fi; }
trap cleanup EXIT

# --- Locate or download the binary -----------------------------------------
BIN_SRC=""
if [[ -n "${1:-}" ]]; then
    BIN_SRC="$1"
elif [[ -x "$REPO_ROOT/target/release/halcyon-app" ]]; then
    BIN_SRC="$REPO_ROOT/target/release/halcyon-app"
elif [[ -x "$REPO_ROOT/halcyon-weather" ]]; then
    BIN_SRC="$REPO_ROOT/halcyon-weather"
else
    REPO="${HALCYON_REPO:-VJ-2303/halcyon-weather}"
    if [[ -z "$REPO" ]]; then
        echo "error: no local binary found and HALCYON_REPO is not set." >&2
        echo "usage: HALCYON_REPO=owner/repo $0   (or pass a path to a built binary)" >&2
        exit 1
    fi
    TMP_DIR="$(mktemp -d)"
    echo "Downloading latest $APP_NAME from github.com/$REPO ..."
    curl -fsSL -o "$TMP_DIR/$APP_NAME" \
        "https://github.com/$REPO/releases/latest/download/$APP_NAME"
    BIN_SRC="$TMP_DIR/$APP_NAME"
    # License files and icon (best effort — the binary is the important part).
    for f in LICENSE LICENSE-chatcn icon.svg; do
        curl -fsSL -o "$TMP_DIR/$f" \
            "https://github.com/$REPO/releases/latest/download/$f" 2>/dev/null || true
    done
fi

# --- Install ----------------------------------------------------------------
mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$LICENSE_DIR"
install -m 0755 "$BIN_SRC" "$BIN_DIR/$APP_NAME"

# License notices always ship with the app (GPL + chatcn print license).
for f in LICENSE LICENSE-chatcn; do
    if [[ -f "$REPO_ROOT/$f" ]]; then
        install -m 0644 "$REPO_ROOT/$f" "$LICENSE_DIR/$f"
    elif [[ -f "$REPO_ROOT/assets/$f" ]]; then
        install -m 0644 "$REPO_ROOT/assets/$f" "$LICENSE_DIR/$f"
    elif [[ -n "$TMP_DIR" && -f "$TMP_DIR/$f" ]]; then
        install -m 0644 "$TMP_DIR/$f" "$LICENSE_DIR/$f"
    fi
done

# Icon (from a repo checkout or downloaded release asset).
if [[ -f "$REPO_ROOT/assets/icon.svg" ]]; then
    install -m 0644 "$REPO_ROOT/assets/icon.svg" "$ICON_DIR/$APP_NAME.svg"
elif [[ -n "$TMP_DIR" && -f "$TMP_DIR/icon.svg" ]]; then
    install -m 0644 "$TMP_DIR/icon.svg" "$ICON_DIR/$APP_NAME.svg"
fi

# Desktop entry pointing at the installed binary.
cat > "$APP_DIR/$APP_NAME.desktop" <<EOF
[Desktop Entry]
Name=Halcyon Weather
GenericName=Weather Forecast
Comment=Your weather as a small printed world
Exec=$BIN_DIR/$APP_NAME
Icon=$APP_NAME
Terminal=false
Type=Application
Categories=Utility;
Keywords=weather;forecast;halcyon;
StartupWMClass=$APP_NAME
EOF

command -v update-desktop-database >/dev/null 2>&1 && \
    update-desktop-database "$APP_DIR" 2>/dev/null || true

echo "Installed: $BIN_DIR/$APP_NAME"
echo "Launch:    $APP_NAME   (make sure $BIN_DIR is on your PATH)"

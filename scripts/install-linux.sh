#!/bin/sh
# Linux: installs the last build for this user only (no sudo): the binary in ~/.local/bin, an icon and a menu entry.
# Build first with `bun run tauri build --no-bundle` (or a full `bun run tauri build`). A plain `cargo build` leaves the
# page out of the binary and the window then shows "Could not connect to localhost".
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/src-tauri/target/release/rume"
[ -x "$BIN" ] || { echo "no build at $BIN; run: bun run tauri build --no-bundle" >&2; exit 1; }
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin" "$DATA/applications" "$DATA/icons/hicolor/512x512/apps" "$DATA/icons/hicolor/128x128/apps"
pkill -x rume 2>/dev/null && sleep 1 || true
install -m 755 "$BIN" "$HOME/.local/bin/rume"
install -m 644 "$ROOT/src-tauri/icons/icon.png" "$DATA/icons/hicolor/512x512/apps/rume.png"
install -m 644 "$ROOT/src-tauri/icons/128x128.png" "$DATA/icons/hicolor/128x128/apps/rume.png"
sed -e 's/{{name}}/Rume Terminal/' -e "s|{{exec}}|$HOME/.local/bin/rume|" -e 's/{{icon}}/rume/' \
  "$ROOT/src-tauri/linux/rume.desktop" > "$DATA/applications/rume.desktop"
update-desktop-database "$DATA/applications" 2>/dev/null || true
gtk-update-icon-cache -q "$DATA/icons/hicolor" 2>/dev/null || true
echo "installed: ~/.local/bin/rume and Rume Terminal in the app menu"
echo "remove with: rm ~/.local/bin/rume $DATA/applications/rume.desktop $DATA/icons/hicolor/*/apps/rume.png"

#!/usr/bin/env bash
# Installs the patched OpenDeck: fetches the sources if needed, applies the patch,
# builds, installs to /usr/bin and adds a KDE menu entry. Autostart is left to the
# OpenDeck settings menu ("start at login").
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${TMPDIR:-/tmp}/OpenDeck-2.14.3"
BIN="$SRC/src-tauri/target/release/opendeck"

if [ ! -d "$SRC" ]; then
	git clone --depth 1 --branch v2.14.3 https://github.com/nekename/OpenDeck "$SRC"
	(cd "$SRC" && git apply "$HERE/patches/opendeck.patch")
fi

if [ ! -f "$BIN" ]; then
	(cd "$SRC" && npm install && npm run build && cd src-tauri && cargo build --release --features custom-protocol)
fi

sudo cp "$BIN" /usr/bin/opendeck
sudo chmod 755 /usr/bin/opendeck

# Keep the icon outside the project so the menu entry survives a project deletion.
mkdir -p "$HOME/.local/share/icons"
cp "$SRC/src-tauri/icons/icon.png" "$HOME/.local/share/icons/opendeck-stardeck.png"

# The file is named opendeck.desktop so the Wayland app_id matches it and the
# window switcher picks the icon up.
mkdir -p "$HOME/.local/share/applications"
rm -f "$HOME/.local/share/applications/opendeck-stardeck.desktop"
cat >"$HOME/.local/share/applications/opendeck.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=OpenDeck
Comment=OpenDeck with the StarDeck switchProfile patch
Exec=/usr/bin/opendeck
Icon=$HOME/.local/share/icons/opendeck-stardeck.png
Terminal=false
Categories=Utility;
EOF
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "patched OpenDeck installed at /usr/bin/opendeck; menu entry installed"
echo "autostart left to the OpenDeck settings menu"
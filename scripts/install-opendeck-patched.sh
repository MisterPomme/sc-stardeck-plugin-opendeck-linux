#!/usr/bin/env bash
# Installs the patched OpenDeck (switchProfile gate + single-entry autostart) as a
# self-contained binary: no project directory needed at runtime. Autostart is left
# to the OpenDeck settings menu ("start at login").
set -euo pipefail

SRC=/home/olivier/Projets/OpenDeck-2.14.3
BIN="$SRC/src-tauri/target/release/opendeck"

if [ ! -f "$BIN" ]; then
	(cd "$SRC" && npm install && npm run build && cd src-tauri && cargo build --release --features custom-protocol)
fi

sudo cp "$BIN" /usr/bin/opendeck
sudo chmod 755 /usr/bin/opendeck

# Drop the old wrapper if present: the binary embeds its frontend now.
rm -f "$HOME/.local/bin/opendeck-patched"

# Keep the icon outside the project so the menu entry survives a project deletion.
mkdir -p "$HOME/.local/share/icons"
cp "$SRC/src-tauri/icons/icon.png" "$HOME/.local/share/icons/opendeck-stardeck.png"

mkdir -p "$HOME/.local/share/applications"
cat >"$HOME/.local/share/applications/opendeck-stardeck.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=OpenDeck (StarDeck patched)
Comment=OpenDeck with the StarDeck switchProfile patch
Exec=/usr/bin/opendeck
Icon=$HOME/.local/share/icons/opendeck-stardeck.png
Terminal=false
Categories=Utility;
EOF
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "patched OpenDeck installed at /usr/bin/opendeck; menu entry installed"
echo "autostart left to the OpenDeck settings menu"
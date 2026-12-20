#!/usr/bin/env bash
# Installs the patched OpenDeck (switchProfile gate + autostart wrapper) without touching
# autostart; enable "start at login" from the OpenDeck settings menu to test it.
set -euo pipefail

SRC=/home/olivier/Projets/OpenDeck-2.14.3
BIN="$SRC/src-tauri/target/release/opendeck"

if [ ! -f "$BIN" ]; then
	(cd "$SRC" && npm install && npm run build && cd src-tauri && cargo build --release)
fi

sudo cp "$BIN" /usr/bin/opendeck
sudo chmod 755 /usr/bin/opendeck

mkdir -p "$HOME/.local/bin"
cat >"$HOME/.local/bin/opendeck-patched" <<'EOF'
#!/usr/bin/env bash
set -u
SRC=/home/olivier/Projets/OpenDeck-2.14.3
if ! curl -s -o /dev/null http://localhost:5173/; then
	(cd "$SRC" && nohup npm run dev >/tmp/opendeck-vite.log 2>&1 &)
	sleep 3
fi
exec "$SRC/src-tauri/target/release/opendeck" "$@"
EOF
chmod +x "$HOME/.local/bin/opendeck-patched"

mkdir -p "$HOME/.local/share/applications"
cat >"$HOME/.local/share/applications/opendeck-stardeck.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=OpenDeck (StarDeck patched)
Comment=OpenDeck with the StarDeck switchProfile patch
Exec=$HOME/.local/bin/opendeck-patched
Icon=$SRC/src-tauri/icons/icon.png
Terminal=false
Categories=Utility;
EOF
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "patched OpenDeck installed at /usr/bin/opendeck; wrapper at ~/.local/bin/opendeck-patched; menu entry installed"
echo "autostart left to the OpenDeck settings menu"
#!/usr/bin/env bash
# Installs the patched OpenDeck: fetches the sources if needed, applies the patch,
# builds, installs to /usr/bin and adds a KDE menu entry. Autostart is left to the
# OpenDeck settings menu ("start at login").
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${TMPDIR:-/tmp}/OpenDeck-2.14.3"
BIN="$SRC/src-tauri/target/release/opendeck"
PATCH_DIR="$HERE/patches/opendeck"

if [ ! -d "$SRC" ]; then
	git clone --depth 1 --branch v2.14.3 https://github.com/nekename/OpenDeck "$SRC"
fi

# One patch per change; pick which to apply by name, by menu, or take all.
PATCHES=( "$PATCH_DIR"/*.patch )
apply_one() {
	if git -C "$SRC" apply "$1" 2>/dev/null; then
		echo "applied $(basename "$1")"
	else
		echo "skipped $(basename "$1") (already applied or not applicable)"
	fi
}
if [ "$#" -gt 0 ]; then
	for name in "$@"; do
		apply_one "$PATCH_DIR/$name.patch"
	done
elif [ -t 0 ]; then
	patch_desc() {
		case "$1" in
		01-switch-profile) echo "REQUIRED — let the StarDeck plugin send switchProfile (Profile Switch buttons, auto seat switching)";;
		02-window-resize) echo "optional — property-inspector panel grows with the window; root height pinned in px";;
		03-key-text-fit) echo "optional — long key labels shrink then wrap to fit the tile";;
		04-autostart-entry) echo "optional — one OpenDeck.desktop autostart entry instead of duplicated ones";;
		05-section-state) echo "optional — action list remembers which sections were left open";;
		06-build-commands) echo "optional — build.rs tolerates missing deno; frontend built with npm run build";;
		07-exit-flush) echo "optional — close paths flush and process::exit, skipping the ~10s webview teardown";;
		*) echo "";;
		esac
	}
	echo "OpenDeck patches:"
	for i in "${!PATCHES[@]}"; do
		name="$(basename "${PATCHES[$i]}" .patch)"
		echo "  $((i + 1))) $name"
		echo "        $(patch_desc "$name")"
	done
	read -r -p "Numbers to apply, space-separated like '1 3 4 7' (Enter = all): " sel
	if [ -z "$sel" ]; then
		for p in "${PATCHES[@]}"; do apply_one "$p"; done
	else
		for n in $sel; do apply_one "${PATCHES[$((n - 1))]}"; done
	fi
else
	for p in "${PATCHES[@]}"; do apply_one "$p"; done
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
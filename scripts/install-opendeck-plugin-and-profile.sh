#!/usr/bin/env bash
# Installs the StarDeck plugin into OpenDeck on Linux: bundle + native binary, converted
# profiles, a default profile, and (optionally) a rebuilt OpenDeck with the patch applied.
#
# Usage:
#   scripts/install-opendeck-plugin-and-profile.sh [--device ID] [--deck mk2] [--no-patch] [--opendeck-src DIR] [--list]
#
#   --device ID      OpenDeck id of the device (e.g. sd-A7FZA6151ICFT7). Inferred if only one.
#   --deck NAME      deck whose profiles to install (mk2 by default).
#   --no-patch       do not patch/rebuild OpenDeck.
#   --opendeck-src   OpenDeck source tree to apply patches/opendeck.patch to.
#   --list           list the OpenDeck devices and exit.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
BUNDLE="com.cloudimperiumgames.stardeck.sdPlugin"
CONFIG="${HOME}/.config/opendeck"
DEVICE=""
DECK="mk2"
PATCH=1
SRC=""

while [ $# -gt 0 ]; do
	case "$1" in
	--device) DEVICE="$2"; shift 2 ;;
	--deck) DECK="$2"; shift 2 ;;
	--no-patch) PATCH=0; shift ;;
	--opendeck-src) SRC="$2"; shift 2 ;;
	--list) LIST=1; shift ;;
	*) echo "unknown option: $1" >&2; exit 1 ;;
	esac
done

# List the OpenDeck devices known to this machine (sd-* dirs under profiles/).
if [ "${LIST:-0}" -eq 1 ]; then
	echo "OpenDeck devices in $CONFIG/profiles:"
	find "$CONFIG/profiles" -maxdepth 1 -name 'sd-*' -type d 2>/dev/null |
		while read -r d; do echo "  $(basename "$d")"; done
	exit 0
fi

# Infer the device when there is only one, otherwise ask which to use.
if [ -z "$DEVICE" ]; then
	ids="$(find "$CONFIG/profiles" -maxdepth 1 -name 'sd-*' -type d 2>/dev/null | wc -l)"
	if [ "$ids" -eq 1 ]; then
		DEVICE="$(basename "$(find "$CONFIG/profiles" -maxdepth 1 -name 'sd-*' -type d | head -1)")"
	elif [ "$ids" -eq 0 ]; then
		echo "no device in $CONFIG/profiles; plug a deck in or pass --device" >&2
		exit 1
	else
		echo "Which Stream Deck should get the profiles?"
		find "$CONFIG/profiles" -maxdepth 1 -name 'sd-*' -type d 2>/dev/null |
			while read -r d; do
				id="$(basename "$d")"
				n="$(find "$d" -maxdepth 1 -name '*.json' 2>/dev/null | wc -l)"
				sel="$(sed -n 's/.*"selected_profile"[": ]*\([^"]*\).*/\1/p' "$CONFIG/profiles/$id.json" 2>/dev/null)"
				printf '  %s  (%s profiles, selected: %s)\n' "$id" "$n" "${sel:-none}"
			done
		printf "choice (id): "
		read -r DEVICE
	fi
fi

echo "==> plugin into $CONFIG/plugins/$BUNDLE"
DEST="$CONFIG/plugins/$BUNDLE"
mkdir -p "$DEST"
cp -a "$REPO/$BUNDLE/." "$DEST/"

echo "==> native binary"
# The release bundles the built binary inside the plugin bundle; fall back to a build.
BIN="$REPO/$BUNDLE/sc-streamdeck"
if [ ! -f "$BIN" ]; then
	if [ -f "$REPO/target/release/sc-streamdeck" ]; then
		BIN="$REPO/target/release/sc-streamdeck"
	else
		(cd "$REPO" && cargo build --release -p sc-streamdeck)
		BIN="$REPO/target/release/sc-streamdeck"
	fi
fi
pkill -x opendeck || true
sleep 1
cp "$BIN" "$DEST/sc-streamdeck"
chmod 755 "$DEST/sc-streamdeck"

echo "==> $DECK profiles into $CONFIG/profiles/$DEVICE"
PROF="$CONFIG/profiles/$DEVICE"
mkdir -p "$PROF"
cp "$REPO/opendeck-profiles/$DECK/"*.json "$PROF/"
printf '{\n  "selected_profile": "StarDeck_%s_Flight"\n}\n' "$DECK" >"$CONFIG/profiles/$DEVICE.json"

if [ "$PATCH" -eq 1 ]; then
	if [ -n "$SRC" ]; then
		echo "==> OpenDeck patch in $SRC"
		git -C "$SRC" apply "$REPO/patches/opendeck.patch" ||
			echo "(patch already applied?)"
		(cd "$SRC/src-tauri" && cargo build --release --features custom-protocol)
		sudo cp "$SRC/src-tauri/target/release/opendeck" /usr/bin/opendeck
		sudo chmod 755 /usr/bin/opendeck
	else
		echo "==> OpenDeck patch skipped (no --opendeck-src)"
	fi
fi

echo "==> restarting OpenDeck"
pkill -x opendeck || true
sleep 1
nohup /usr/bin/opendeck >/dev/null 2>&1 &
echo "installed: device=$DEVICE deck=$DECK"
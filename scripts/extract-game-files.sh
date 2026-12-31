#!/usr/bin/env bash
# Extract the two game files the Keymap action needs from Data.p4k:
#   - Data\Libs\Config\defaultProfile.xml   → controls/mappings/defaultProfile_LIVE.xml
#   - Data\Localization\english\global.ini  → controls/mappings/global.ini (translations)
#
# unp4k decrypts and decodes the p4k entries, unforge.cli converts the CryXML
# binary of defaultProfile.xml to text; both come from the dolkensp/unp4k
# releases and are cached in $SC_TOOLS_DIR (default ~/.cache/sc-stardeck-tools).
#
# Usage: ./extract-game-files.sh [MAPPINGS_DIR] [GAME_ROOT]
# GAME_ROOT is the StarCitizen LIVE or PTU folder; when neither argument is
# given and the script runs on a terminal it is asked for, so the channel is
# never guessed. Default: the game's controls/mappings folder.
set -euo pipefail

TOOLS="${SC_TOOLS_DIR:-$HOME/.cache/sc-stardeck-tools}"
VERSION="v5.0.5"
UNP4K_URL="https://github.com/dolkensp/unp4k/releases/download/$VERSION/unp4k-linux-x64-$VERSION.zip"
UNFORGE_URL="https://github.com/dolkensp/unp4k/releases/download/$VERSION/unforge-linux-x64-$VERSION.zip"
PROFILE_ENTRY='Data\Libs\Config\defaultProfile.xml'
LOCALIZATION_ENTRY='Data\Localization\english\global.ini'

GAME_ROOT="${2:-${SC_GAME_ROOT:-}}"
MAPPINGS="${1:-}"
if [ -z "$MAPPINGS" ] && [ -z "$GAME_ROOT" ] && [ -t 0 ]; then
    read -r -p "Game directory (StarCitizen LIVE or PTU folder): " GAME_ROOT
fi
if [ -n "$GAME_ROOT" ]; then
    MAPPINGS="$GAME_ROOT/user/client/0/controls/mappings"
elif [ -z "$MAPPINGS" ]; then
    MAPPINGS="$HOME/Games/star-citizen/drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/controls/mappings"
fi
[ -d "$MAPPINGS" ] || { echo "extract-game-files: mappings folder not found: $MAPPINGS" >&2; exit 1; }

P4K=""
if [ -n "$GAME_ROOT" ] && [ -f "$GAME_ROOT/Data.p4k" ]; then
    P4K="$GAME_ROOT/Data.p4k"
else
    for base in "$HOME/Games/star-citizen/drive_c" "$HOME/.wine"; do
        for channel in LIVE PTU; do
            candidate="$base/Program Files/Roberts Space Industries/StarCitizen/$channel/Data.p4k"
            [ -f "$candidate" ] && P4K="$candidate" && break 2
        done
    done
fi
[ -n "$P4K" ] || { echo "extract-game-files: Data.p4k not found" >&2; exit 1; }

if [ ! -x "$TOOLS/unp4k" ] || [ ! -x "$TOOLS/unforge.cli" ]; then
    mkdir -p "$TOOLS"
    curl -fsSL "$UNP4K_URL" -o "$TOOLS/unp4k.zip"
    curl -fsSL "$UNFORGE_URL" -o "$TOOLS/unforge.zip"
    unzip -o -q "$TOOLS/unp4k.zip" -d "$TOOLS/unp4k-dir"
    unzip -o -q "$TOOLS/unforge.zip" -d "$TOOLS/unforge-dir"
    mv "$TOOLS/unp4k-dir/unp4k" "$TOOLS/unp4k"
    mv "$TOOLS/unforge-dir/unforge.cli" "$TOOLS/unforge.cli"
    rm -rf "$TOOLS/unp4k-dir" "$TOOLS/unforge-dir" "$TOOLS/unp4k.zip" "$TOOLS/unforge.zip"
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# unp4k takes one entry per call.
(cd "$WORK" && "$TOOLS/unp4k" "$P4K" "$PROFILE_ENTRY" >/dev/null)
(cd "$WORK" && "$TOOLS/unp4k" "$P4K" "$LOCALIZATION_ENTRY" >/dev/null)
"$TOOLS/unforge.cli" "$WORK/Data/Libs/Config/defaultProfile.xml" >/dev/null
case "$GAME_ROOT" in
    *PTU*) CHANNEL=PTU ;;
    *) CHANNEL=LIVE ;;
esac
mv "$WORK/Data/Libs/Config/defaultProfile.xml" "$MAPPINGS/defaultProfile_$CHANNEL.xml"
mv "$WORK/Data/Localization/english/global.ini" "$MAPPINGS/global.ini"

echo "extract-game-files: wrote $MAPPINGS/defaultProfile_LIVE.xml ($(wc -c <"$MAPPINGS/defaultProfile_LIVE.xml") bytes) and $MAPPINGS/global.ini ($(wc -c <"$MAPPINGS/global.ini") bytes) from $P4K"
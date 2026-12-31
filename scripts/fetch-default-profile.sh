#!/usr/bin/env bash
# Fetch Star Citizen's default keybinding profile (defaultProfile.xml).
#
# Preferred path: extract it from the game's Data.p4k with unp4k (decrypts and
# decodes zstd entries) and convert the CryXML binary to text with unforge;
# both binaries come from the dolkensp/unp4k releases and are cached in
# $SC_TOOLS_DIR (default ~/.cache/sc-stardeck-tools). The English translations
# (global.ini) are extracted beside the output so the Keymap list can show
# real action and section names.
# Fallback: download the community copy (sc-mapper, extracted from LIVE
# 4.10.2) when the archive or the tools are unavailable.
#
# Usage: ./fetch-default-profile.sh [OUTPUT.xml] [GAME_ROOT]
# GAME_ROOT is the StarCitizen LIVE or PTU folder; when omitted and the script
# runs on a terminal it is asked for, so the channel is never guessed.
# Default output: the game's controls/mappings folder (defaultProfile_LIVE.xml
# or defaultProfile_PTU.xml), otherwise defaultProfile.xml here.
set -euo pipefail

TOOLS="${SC_TOOLS_DIR:-$HOME/.cache/sc-stardeck-tools}"
UNP4K_VERSION="v5.0.5"
UNFORGE_VERSION="$UNP4K_VERSION"
UNP4K_URL="https://github.com/dolkensp/unp4k/releases/download/$UNP4K_VERSION/unp4k-linux-x64-$UNP4K_VERSION.zip"
UNFORGE_URL="https://github.com/dolkensp/unp4k/releases/download/$UNP4K_VERSION/unforge-linux-x64-$UNFORGE_VERSION.zip"
COMMUNITY_URL="https://raw.githubusercontent.com/hamlet2k/sc-mapper/main/data/game/defaultProfile.xml"
ENTRY='Data\Libs\Config\defaultProfile.xml'
LOCALIZATION='Data\Localization\english\global.ini'

GAME_ROOT="${2:-${SC_GAME_ROOT:-}}"
if [ -z "$GAME_ROOT" ] && [ -t 0 ]; then
    read -r -p "Game directory (StarCitizen LIVE or PTU folder): " GAME_ROOT
fi
case "$GAME_ROOT" in
    *PTU*) CHANNEL=PTU ;;
    *) CHANNEL=LIVE ;;
esac

OUT="${1:-}"
if [ -z "$OUT" ]; then
    if [ -n "$GAME_ROOT" ]; then
        MAPPINGS="$GAME_ROOT/user/client/0/controls/mappings"
    else
        MAPPINGS="$HOME/Games/star-citizen/drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/controls/mappings"
    fi
    if [ -d "$MAPPINGS" ]; then
        OUT="$MAPPINGS/defaultProfile_$CHANNEL.xml"
    else
        OUT="defaultProfile.xml"
    fi
fi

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

fetch_tools() {
    mkdir -p "$TOOLS"
    if [ ! -x "$TOOLS/unp4k" ] || [ ! -x "$TOOLS/unforge.cli" ]; then
        curl -fsSL "$UNP4K_URL" -o "$TOOLS/unp4k.zip"
        curl -fsSL "$UNFORGE_URL" -o "$TOOLS/unforge.zip"
        unzip -o -q "$TOOLS/unp4k.zip" -d "$TOOLS/unp4k-dir"
        unzip -o -q "$TOOLS/unforge.zip" -d "$TOOLS/unforge-dir"
        mv "$TOOLS/unp4k-dir/unp4k" "$TOOLS/unp4k"
        mv "$TOOLS/unforge-dir/unforge.cli" "$TOOLS/unforge.cli"
        rm -rf "$TOOLS/unp4k-dir" "$TOOLS/unforge-dir" "$TOOLS/unp4k.zip" "$TOOLS/unforge.zip"
    fi
}

if [ -n "$P4K" ]; then
    fetch_tools
    WORK="$(mktemp -d)"
    (cd "$WORK" && "$TOOLS/unp4k" "$P4K" "$ENTRY" >/dev/null)
    "$TOOLS/unforge.cli" "$WORK/Data/Libs/Config/defaultProfile.xml" >/dev/null
    mv "$WORK/Data/Libs/Config/defaultProfile.xml" "$OUT"
    (cd "$WORK" && "$TOOLS/unp4k" "$P4K" "$LOCALIZATION" >/dev/null)
    mv "$WORK/Data/Localization/english/global.ini" "$(dirname "$OUT")/global.ini"
    rm -rf "$WORK"
else
    curl -fsSL "$COMMUNITY_URL" -o "$OUT"
fi

if ! head -c 64 "$OUT" | grep -q "<profile"; then
    echo "fetch-default-profile: unexpected content in $OUT" >&2
    exit 1
fi

echo "fetch-default-profile: wrote $OUT ($(wc -c <"$OUT") bytes) from ${P4K:-community copy}"

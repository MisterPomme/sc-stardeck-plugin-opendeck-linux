# StarDeck — OpenDeck / Linux fork

StarDeck is a Stream Deck plugin for Star Citizen, forked from
[cig-oss/sc-stardeck-plugin](https://github.com/cig-oss/sc-stardeck-plugin) and adapted to run
natively on **OpenDeck on Linux**. Its keys show live values from the running game — speed,
altitude, fuel, shields, CrimeStat — and a key press sends an action back to the game. On decks with
dials, the dials show flight instruments, ship, navigation and missions.

This fork targets OpenDeck only: it builds a native Linux binary, converts the Elgato pages into
OpenDeck profiles, and switches profiles with OpenDeck's `switchProfile` event. There is no Windows
or Wine path here.

StarDeck connects only to the game on your own PC. It uses no server and no account, and sends no
data off your PC. It is one small native Rust process that drives every attached deck, each with its
own profile.

## Requirements

- Linux with OpenDeck 2.x.
- A Star Citizen build that includes the telemetry service.

The telemetry service is off by default. To turn it on, add to `user.cfg` in your game folder:

```
server.game.telemetry.enabled = 1
server.game.telemetry.trigger.actions.enabled = 1
```

The second line lets key presses send actions. StarDeck also needs the telemetry passphrase; by
default it reads it from your game profile, or you can paste it under **Global Plugin Settings**.
With the game read on, the passphrase found in the game profile is filled into that field as it is
read, and **Game directory** (with a Browse… button) points the lookup at your `LIVE` folder or its
parent when the automatic install locations miss. Under wine the game root is taken from the
running process's command line, so the detected path is the game's `LIVE` folder, not the wine
loader; the field is refreshed whenever the game is found.

## What the keys do

| Action | What it shows or does |
|---|---|
| Trigger Action | Sends one game action, such as landing gear or lights. |
| State Toggle | Shows whether a ship system is on or off, and switches it. |
| Gauge | Shows one telemetry value as a number, bar, ring, graph or tape. |
| Annunciator | Shows one of the ship's warning lamps. |
| Boost | Shows boost output while it spools and the reserve while it runs. |
| Flight Instrument | Shows heading, speed, altitude, radar altitude, vertical speed or atmosphere. |
| Master Mode, Operator Mode, Quantum Drive | Show the ship's modes and the quantum drive, and change them. |
| Ship Status | Shows shields, hull, fuel or quantum fuel, with low and critical warnings. |
| Pilot | Shows your CrimeStat and your name. |
| Mission | Shows the tracked contract: objectives done and time left. |
| Navigation | Shows where you are, from the planet down to the place. |
| Profile Navigation | Switches to another OpenDeck profile (a page or a folder). |
| Game | Shows the connection and the game state, or the frame rate. |

Keys show the state of the game: **OFFLINE** (game not running or unreachable), **STALE** (no fresh
data for 5s), and a red tint while your character is dead.

Only the profile of the MK2 version has been tested, I do not have any others.

## The Keymap action

The Keymap button fires one game keyboard shortcut. Everything it shows comes
from the game's own files, read at runtime:

- **Action list**: the keymap file picked in *Global Plugin Settings → Keymaps*
  (one `layout_*_exported.xml` per profile in `<game>/user/client/0/controls/mappings/`),
  grouped by section, labelled `name (SHORTCUT)`. Actions without a translation
  and blocks with a broken header are hidden.
- **Names and sections**: `global.ini` (English localization) extracted beside
  the keymap; a key whose action the translations do not name gets no title.
- **Factory fallback**: `defaultProfile_LIVE.xml` (or `…_PTU.xml`) in the same
  folder supplies bindings the chosen file does not mention.
- **Press**: sends the shortcut stored with the action; a key whose action has
  no shortcut in the current file shows the red ERROR band.
- **Wine caveat**: shortcuts carrying Right Alt (`ralt`) or AltGr do not fire
  under wine: neither XTest nor the plugin's virtual keyboard exposes a
  synthetic Right Alt the game's Right Alt binding accepts. For now, rebind
  those keyboard shortcuts in game, or check whether a Trigger Action button
  can replace them.

### Getting those files out of the game

The game ships them inside `Data.p4k` (ZIP64, AES, zstd). Two scripts in
`scripts/` do the work, caching the tools in `~/.cache/sc-stardeck-tools`:

- `scripts/extract-game-files.sh [MAPPINGS_DIR] [GAME_ROOT]` — extracts
  `defaultProfile.xml` and `global.ini` into the mappings folder.
- `scripts/fetch-default-profile.sh [OUTPUT.xml] [GAME_ROOT]` — same profile
  extraction with a community-copy fallback.

Both ask for the game directory (the StarCitizen **LIVE** or **PTU** folder)
when it is not given on a terminal, so the channel is never guessed; the
output file is named after the channel (`defaultProfile_LIVE.xml` /
`defaultProfile_PTU.xml`). `unp4k` decrypts and decodes the entry,
`unforge.cli` converts the CryXML binary to text.

## Profiles and automatic page switching

OpenDeck ignores Elgato's pages, so this fork turns each deck page and each folder into its own
OpenDeck profile, named `StarDeck_<deck>_<page>`. The plugin follows what your character is doing:

- pilot seat → the deck's Flight page profile;
- crew seat → Ship; gunner → WEP (or Ship where there is no WEP);
- on foot / EVA → On Foot;
- mining / salvage / scanning → Mining / Salvage / Scanning.

Page tabs and folder keys are `page-nav` keys that name the OpenDeck profile they switch to
(`nav_profile`); the press sends `switchProfile`, and the tab lights while its profile shows.
OpenDeck only honours `switchProfile` from a few plugins; see the patch below.

## The release

The release zip (e.g. `StarDeck-opendeck-1.1.3.zip`) contains, unzipped:

- `com.cloudimperiumgames.stardeck.sdPlugin/` — the plugin to install in OpenDeck, native binary
  included (the final state, no build needed);
- `opendeck-profiles/` — the profiles to import;
- `patches/opendeck/` — one patch per OpenDeck change (see below);
- `scripts/install-opendeck-plugin-and-profile.sh` — installs plugin and profiles;
- `scripts/install-opendeck-patched.sh` — fetches the OpenDeck sources into a tmp directory,
  asks which patches to apply (menu, or names as arguments), builds and installs the
  patched OpenDeck.

## Install

Everything at once:

```bash
scripts/install-opendeck-plugin-and-profile.sh [--device sd-XXXX] [--deck mk2] [--opendeck-src DIR]
```

Or by hand, see `docs/INSTALL-opendeck.md`. In short: copy the bundle and the native binary into
`~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin/`, copy the converted profiles
into `~/.config/opendeck/profiles/<device>/`, pick a default profile, and (for automatic switching)
apply the chosen patches from `patches/opendeck/` to an OpenDeck build.

Generate the profiles with:

```bash
cargo xtask open-deck                    # writes opendeck-profiles/<deck>/<id>.json
```

## The OpenDeck patches

`patches/opendeck/` holds one patch per change, each applying clean on a `v2.14.3`
tree. `install-opendeck-patched.sh` asks which to apply (or takes the names as
arguments); with no terminal it applies all. Only `01` is required by the
plugin; the rest are optional comfort.

- `01-switch-profile` — **required by the plugin**. OpenDeck accepts `switchProfile` only from two bundled
  plugins; this adds the plugin's uuid to that allow-list, so the Profile Switch
  buttons and the automatic seat switching drive the deck's pages.
- `02-window-resize` — the property-inspector panel grows and shrinks with the
  window instead of being clipped, while the Stream Deck view keeps its initial
  size; the root height is pinned in pixels on resize so nothing jumps.
- `03-key-text-fit` — long key labels shrink the font, then wrap, to fit the tile.
- `04-autostart-entry` — the autolaunch handling writes one `OpenDeck.desktop`
  (`Exec=… --hide`) instead of duplicating entries.
- `05-section-state` — the action list remembers which sections were left open.
- `06-build-commands` — `build.rs` no longer panics when `deno` is absent and
  `tauri.conf.json` builds the frontend with `npm run build`.
- `07-exit-flush` — closing the window or tray-quit no longer aborts or drags:
  the close paths flush profiles and `process::exit` instead of waiting on the
  ~10s webview teardown (and the aptabase flush that aborted on it).

Build it from a clean tree (source: `nekename/OpenDeck` at `v2.14.3`):

```bash
git clone --depth 1 --branch v2.14.3 https://github.com/nekename/OpenDeck OpenDeck-2.14.3
cd OpenDeck-2.14.3
git apply /path/to/sc-stardeck-plugin/patches/opendeck/01-switch-profile.patch   # …one per change
npm install && npm run build
cd src-tauri && cargo build --release --features custom-protocol
sudo cp target/release/opendeck /usr/bin/opendeck && sudo chmod 755 /usr/bin/opendeck
```

The `custom-protocol` feature embeds the built frontend into the binary, so the installed
binary is self-contained. Without it the window shows "Could not connect to localhost".
Without the patch, manual page tabs still work; only automatic seat switching stays
inactive. See `docs/INSTALL-opendeck.md`.

## Build from source

- Rust 1.95 or later, `protoc` (`sudo apt install protobuf-compiler`), a C compiler and Clang/LLD
  for the key art.
- First build: `cargo xtask generate`, then the art steps (`placeholder-art`, `brand-art`,
  `ann-art`, `asset-art`), then `cargo xtask generate` again.
- Native Linux binary: `cargo build --release -p sc-streamdeck` (or `cargo xtask package --linux`).
- Tests and `deckview` run without hardware: `cargo test --workspace`, `./deckview.sh`.

## Debugging

- **Log:** OpenDeck writes the plugin log to `~/.local/share/opendeck/logs/`. Start OpenDeck with
  `SC_STREAMDECK_LOG=debug` for more.
- **No hardware:** `./deckview.sh` shows a live deck in your browser.
- **Record telemetry:** `cargo run -p sc-streamdeck --bin capture -- --out frames.bin --seconds 30`.

## Privacy and license

Telemetry stays on your PC; StarDeck sends nothing to any server. It is a fork of
cig-oss/sc-stardeck-plugin and keeps its Star Citizen Developer licence; see [LICENSE](LICENSE),
[NOTICE](NOTICE) and [TRADEMARKS.md](TRADEMARKS.md). Forks must use a different name.

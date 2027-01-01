# Manual installation under OpenDeck (Linux)

This is a fork of [cig-oss/sc-stardeck-plugin](https://github.com/cig-oss/sc-stardeck-plugin)
adapted for OpenDeck on Linux. Everything `scripts/install-opendeck-plugin-and-profile.sh` does, step by step, for
documentation or debugging.

## 0. The installer

```bash
scripts/install-opendeck-plugin-and-profile.sh [--device sd-XXXX] [--deck mk2] [--opendeck-src DIR] [--list]
```

`--list` prints the OpenDeck devices on this machine. With several devices and no `--device`, the
installer lists them (id, profile count, selected profile) and asks which one to use.

## 1. The plugin

The bundle must live in `~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin/`:

```bash
mkdir -p ~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin
cp -a com.cloudimperiumgames.stardeck.sdPlugin/. ~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin/
```

It must contain: `manifest.json`, `manifest.linux.json`, `imgs/`, `layouts/`, `propertyinspector/`,
`assistant/`, and the native binary.

## 2. The native binary

OpenDeck runs `CodePathLin` from `manifest.linux.json` (`sc-streamdeck`). The release bundles the
built binary inside the plugin bundle, so installing the bundle is enough; build and place it by
hand only when developing:

```bash
cargo build --release -p sc-streamdeck
cp target/release/sc-streamdeck ~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin/sc-streamdeck
chmod 755 ~/.config/opendeck/plugins/com.cloudimperiumgames.stardeck.sdPlugin/sc-streamdeck
```

## 3. The profiles

OpenDeck does not read Elgato `.streamDeckProfile` archives; each page/folder is a JSON profile in
`~/.config/opendeck/profiles/<device>/`. Generate them, then copy your deck's:

```bash
cargo xtask open-deck                      # writes opendeck-profiles/<deck>/<id>.json
mkdir -p ~/.config/opendeck/profiles/sd-XXXXXX
cp opendeck-profiles/mk2/*.json ~/.config/opendeck/profiles/sd-XXXXXX/
```

`<device>` is the hardware id (an `sd-…` dir under `profiles/`). The default profile is chosen in
`~/.config/opendeck/profiles/<device>.json`:

```json
{ "selected_profile": "StarDeck_mk2_Flight" }
```

The profiles carry no absolute paths: every image is a relative `plugins/<bundle>/…` path, so the
same files work on any PC and any deck. The page/folder tabs use `imgs/key/status.png` as their
image.

## 4. The OpenDeck patches

OpenDeck's inbound router only honours `switchProfile` (and `deviceBrightness`) from two bundled
plugins; for any other plugin it drops the event. That is why, unpatched, automatic seat switching
never changes the profile. The patches in `patches/opendeck/` cover this and the other OpenDeck
changes; the full list with a one-line description per patch is in the README ("The OpenDeck
patches"). Only `01-switch-profile` is required by the plugin; `02`–`07` are optional comfort
(window resize, key text fit, single autostart entry, section state, build commands, instant
close). `scripts/install-opendeck-patched.sh` lists them with a menu and applies the ones you
pick (or all when run without a terminal). Apply the ones you want to an OpenDeck source tree and
rebuild:

Full step, from a clean tree (the source used here is `nekename/OpenDeck` at tag `v2.14.3`):

```bash
git clone --depth 1 --branch v2.14.3 https://github.com/nekename/OpenDeck OpenDeck-2.14.3
cd OpenDeck-2.14.3
git apply /path/to/sc-stardeck-plugin/patches/opendeck/01-switch-profile.patch   # allow-list
git apply /path/to/sc-stardeck-plugin/patches/opendeck/06-build-commands.patch   # build.rs fix
npm install && npm run build        # the frontend the webview loads
cd src-tauri && cargo build --release --features custom-protocol
sudo cp target/release/opendeck /usr/bin/opendeck && sudo chmod 755 /usr/bin/opendeck
```

The `custom-protocol` feature embeds the built frontend into the binary, so the installed
binary is self-contained. Without it the window shows "Could not connect to localhost".

Without a rebuild, manual page tabs (the starterpack `switchprofile` action) still work; only
automatic seat switching stays inactive.

## 5. Restart

```bash
pkill -x opendeck; nohup /usr/bin/opendeck >/dev/null 2>&1 &
```

The plugin log is in `~/.local/share/opendeck/logs/` (set `SC_STREAMDECK_LOG=debug` to see switches).
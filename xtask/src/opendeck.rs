//! Converts the deck profiles into OpenDeck-native profile JSON, one file per page and folder.
//!
//! OpenDeck stores a profile as `~/.config/opendeck/profiles/<device>/<id>.json` holding a
//! `DiskProfile` (`keys`, `sliders`, `infobars`), and it ignores Elgato's pages and bundled
//! `.streamDeckProfile` archives. So every deck page and every folder becomes its own OpenDeck
//! profile, named `StarDeck_<deck>_<page>`, and the plugin switches between them with OpenDeck's
//! `switchProfile` event. Folder keys and folder back keys become `page-nav` keys that name the
//! target profile in `nav_profile`.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context as _, Result};
use serde_json::{json, Map, Value};

use crate::catalog::Catalog;
use crate::decks::{self, Deck, Dial, Folder, Key, KeyKind};
use crate::manifest::{self};
use crate::presets::{self, Kind, Preset};
use crate::{action_icons, plugin_dir};

/// The plugin folder OpenDeck names the plugin by, and the prefix every image path carries.
pub const PLUGIN_DIR: &str = "com.cloudimperiumgames.stardeck.sdPlugin";

/// OpenDeck only honours `switchProfile` from a few plugins; the starter pack's action is one,
/// so page and folder keys switch profiles through it on Linux.
pub const SWITCHER: &str = "com.amansprojects.starterpack.sdPlugin";

/// Where `cargo xtask open-deck` writes when no `--out` is given; tracked by git so the
/// converted profiles ship with the fork.
pub const OUT_DIR: &str = "opendeck-profiles";

/// The OpenDeck profile id for a deck's page or folder. Shared with `sc-streamdeck`'s switch path.
#[must_use]
pub fn profile_id(deck_id: &str, page: &str) -> String {
    format!("StarDeck_{deck_id}_{}", page.replace(' ', ""))
}

pub fn run(out: Option<PathBuf>, install: Option<String>, config: Option<PathBuf>) -> Result<()> {
    let root = crate::root();
    let catalog = Catalog::load(&root)?;
    let presets = presets::load(&root, &catalog)?;
    let decks = decks::load(&root)?;

    let out = out.unwrap_or_else(|| root.join(OUT_DIR));
    let mut written = 0;
    for deck in &decks {
        let profiles = build(deck, &catalog, &presets)
            .with_context(|| format!("converting `{}`", deck.name))?;
        let dir = out.join(&deck.device.id);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        for (id, profile) in profiles {
            let path = dir.join(format!("{id}.json"));
            std::fs::write(&path, format!("{profile:#}\n"))
                .with_context(|| format!("writing {}", path.display()))?;
            written += 1;
        }
    }
    println!("wrote {written} OpenDeck profiles to {}", out.display());

    if let Some(device) = install {
        let config = config.unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").expect("HOME is set")).join(".config/opendeck")
        });
        let installed = install_profiles(&config, &device, &out)?;
        println!("installed {installed} profiles into {}", config.display());
    }
    Ok(())
}

/// Copies every generated profile for every deck into one device's OpenDeck profile folder.
fn install_profiles(config: &Path, device: &str, out: &Path) -> Result<usize> {
    let dest = config.join("profiles").join(device);
    std::fs::create_dir_all(&dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut count = 0;
    for deck in std::fs::read_dir(out).with_context(|| format!("reading {}", out.display()))? {
        let deck = deck?;
        if !deck.path().is_dir() {
            continue;
        }
        for profile in std::fs::read_dir(deck.path())? {
            let profile = profile?;
            if profile.path().extension().is_some_and(|ext| ext == "json") {
                std::fs::copy(profile.path(), dest.join(profile.file_name()))
                    .with_context(|| format!("copying {}", profile.path().display()))?;
                count += 1;
            }
        }
    }
    Ok(count)
}

/// One OpenDeck profile per deck page and per folder, keyed by its profile id.
fn build(deck: &Deck, catalog: &Catalog, presets: &[Preset]) -> Result<Vec<(String, Value)>> {
    let mut out = Vec::new();
    for (index, page) in deck.pages.iter().enumerate() {
        let id = profile_id(&deck.device.id, &page.name);
        let profile = page_profile(deck, &page.key, &page.dial, index, catalog, presets)
            .with_context(|| format!("page `{}`", page.name))?;
        out.push((id, profile));
    }
    for folder in &deck.folders {
        let id = profile_id(&deck.device.id, &folder.name);
        let parent = deck
            .page_index(&folder.parent)
            .with_context(|| format!("its parent `{}`", folder.parent))?;
        let profile = folder_profile(deck, folder, parent, catalog, presets)
            .with_context(|| format!("folder `{}`", folder.name))?;
        out.push((id, profile));
    }
    Ok(out)
}

fn page_profile(
    deck: &Deck,
    keys: &[Key],
    dials: &[Dial],
    index: usize,
    catalog: &Catalog,
    presets: &[Preset],
) -> Result<Value> {
    let mut profile = empty_profile(deck);
    fill_keys(&mut profile, deck, keys, index, catalog)?;
    fill_dials(&mut profile, deck, dials, index, presets)?;
    Ok(profile)
}

fn folder_profile(
    deck: &Deck,
    folder: &Folder,
    parent: usize,
    catalog: &Catalog,
    presets: &[Preset],
) -> Result<Value> {
    let mut profile = empty_profile(deck);
    // The back key sits where Elgato puts it, at the origin, and returns to the parent page.
    let back = nav_key(
        &profile_id(&deck.device.id, &folder.parent),
        "BACK",
        None,
        (0, 0),
        deck.device.columns,
    );
    place(&mut profile, deck.device.columns, (0, 0), back)?;
    fill_keys(&mut profile, deck, &folder.key, parent, catalog)?;
    fill_dials(&mut profile, deck, &folder.dial, parent, presets)?;
    Ok(profile)
}

fn empty_profile(deck: &Deck) -> Value {
    let slots = usize::try_from(deck.device.keys).expect("keys fit a usize");
    json!({
        "keys": vec![Value::Null; slots],
        "sliders": vec![Value::Null; usize::try_from(deck.device.encoders).expect("encoders fit")],
        "infobars": [],
    })
}

fn fill_keys(
    profile: &mut Value,
    deck: &Deck,
    keys: &[Key],
    index: usize,
    catalog: &Catalog,
) -> Result<usize> {
    let mut placed = 0;
    for key in keys {
        let at = decks::parse_position(&key.at)?;
        let entry = key_action(deck, index, at, key, catalog)?;
        place(profile, deck.device.columns, at, entry)?;
        placed += 1;
    }
    Ok(placed)
}

fn fill_dials(
    profile: &mut Value,
    deck: &Deck,
    dials: &[Dial],
    index: usize,
    presets: &[Preset],
) -> Result<()> {
    for dial in dials {
        let (column, row) = deck.dial_position(dial.at)?;
        let at = (column, row);
        let id = dial_action(dial, presets)?;
        let mut settings = Map::new();
        settings.insert("see_through".to_owned(), json!(true));
        merge(&mut settings, &dial.settings)?;
        place_settings(&mut settings, index, &deck.name);
        let slot = usize::try_from(at.0).expect("position fits");
        let context = format!("Encoder.{slot}.0");
        let entry = instance(&action_json(&id)?, &context, Value::Object(settings), &id);
        set_slider(profile, slot, entry);
    }
    Ok(())
}

/// The action a key becomes, deriving its settings the same way the Elgato bundle does.
fn key_action(
    deck: &Deck,
    index: usize,
    at: (u32, u32),
    key: &Key,
    catalog: &Catalog,
) -> Result<Value> {
    let (id, mut settings) = if let Some(kind) = key.kind {
        match kind {
            KeyKind::Folder => {
                let target = key
                    .target
                    .as_deref()
                    .with_context(|| format!("the folder key at {}", key.at))?;
                let id = profile_id(&deck.device.id, target);
                let label = deck
                    .folders
                    .iter()
                    .find(|folder| folder.name == target)
                    .map_or_else(|| target.to_owned(), |folder| folder.label.clone());
                return Ok(nav_key(&id, &label, None, at, deck.device.columns));
            }
            KeyKind::Page => {
                let target = key
                    .target
                    .as_deref()
                    .with_context(|| format!("the page key at {}", key.at))?;
                let id = profile_id(&deck.device.id, target);
                // The tab shows the page it jumps to, matching the hand-edited live profiles.
                let target_index = deck
                    .page_index(target)
                    .with_context(|| format!("the page key at {} names `{target}`", key.at))?;
                let label = deck.pages[target_index].label.clone();
                return Ok(nav_key(&id, &label, None, at, deck.device.columns));
            }
            KeyKind::Trigger => {
                let action = key
                    .game_action
                    .as_deref()
                    .with_context(|| format!("the trigger at {}", key.at))?;
                let mut settings = Map::new();
                settings.insert("action_name".to_owned(), json!(action));
                settings.insert("icon_style".to_owned(), json!("glyph"));
                if let Some(role) = trigger_role(deck, index, action, catalog) {
                    settings.insert("icon_role".to_owned(), json!(role));
                }
                ("trigger", settings)
            }
            KeyKind::StateToggle | KeyKind::Gauge | KeyKind::Annunciator => {
                let field = key
                    .field
                    .as_deref()
                    .with_context(|| format!("the {} at {}", id_of(kind), key.at))?;
                let mut settings = Map::new();
                settings.insert("field_id".to_owned(), json!(field));
                (kind.action().expect("a shorthand names its action"), settings)
            }
            KeyKind::Status => ("status", Map::new()),
        }
    } else {
        let action = key
            .action
            .as_deref()
            .with_context(|| format!("the key at {} names no `action`", key.at))?;
        (action, Map::new())
    };
    settings.insert("see_through".to_owned(), json!(true));
    merge(&mut settings, &key.settings)?;
    place_settings(&mut settings, index, &deck.name);
    let slot = slot_of(deck, at)?;
    let context = format!("Keypad.{slot}.0");
    Ok(instance(&action_json(id)?, &context, Value::Object(settings), &id))
}

/// A key that switches to a named OpenDeck profile, used for page tabs, folder keys and back.
/// OpenDeck only accepts `switchProfile` from a few plugins, so this uses the starter pack's.
fn nav_key(profile: &str, label: &str, also: Option<&str>, at: (u32, u32), columns: u32) -> Value {
    let mut settings = Map::new();
    settings.insert("profile".to_owned(), json!(profile));
    settings.insert("nav_label".to_owned(), json!(label));
    if let Some(also) = also {
        settings.insert("nav_also".to_owned(), json!(also));
    }
    #[allow(clippy::cast_possible_wrap)] // a deck slot fits a u32
    let slot = usize::try_from(at.1).expect("row fits") * usize::try_from(columns).expect("cols fit")
        + usize::try_from(at.0).expect("col fits");
    let context = format!("Keypad.{slot}.0");
    instance(
        &switcher_action_json(label).expect("the switcher action builds"),
        &context,
        Value::Object(settings),
        "switchprofile",
    )
}

/// The starter pack's `switchprofile` action, embedded so the profile is self-contained.
/// The state carries the same overrides the live MK.2 profiles use: a custom label, a user
/// image and a heavy stroke, so generated tabs look like the hand-edited ones.
fn switcher_action_json(label: &str) -> Result<Value> {
    Ok(json!({
        "name": "Switch Profile",
        "uuid": "com.amansprojects.starterpack.switchprofile",
        "plugin": SWITCHER,
        "tooltip": "Switch the selected profile",
        "icon": format!("plugins/{PLUGIN_DIR}/imgs/key/status.png"),
        "disable_automatic_states": false,
        "visible_in_action_list": true,
        "supported_in_multi_actions": true,
        "property_inspector": format!("plugins/{SWITCHER}/propertyInspector/switchProfile.html"),
        "controllers": ["Keypad"],
        "encoder": null,
        "states": [{
            "image": format!("plugins/{PLUGIN_DIR}/imgs/key/status.png"),
            "image_override": null,
            "image_scale": 100,
            "background_colour": "#000000",
            "name": "",
            "text": "",
            "text_override": label,
            "show": true,
            "colour": "#FFFFFF",
            "stroke_colour": "#000000",
            "alignment": "middle",
            "family": "Liberation Sans",
            "style": "Regular",
            "size": 16,
            "stroke_size": 10,
            "underline": false,
        }],
    }))
}

fn dial_action(dial: &Dial, presets: &[Preset]) -> Result<String> {
    if let Some(action) = &dial.dial {
        if !manifest::is_dial(action)? {
            bail!("dial {} names `{action}`, which is a key", dial.at);
        }
        return Ok(action.clone());
    }
    let cited = dial
        .preset
        .as_ref()
        .with_context(|| format!("dial {} names no `dial` and no `preset`", dial.at))?;
    let preset = presets
        .iter()
        .find(|preset| &preset.id == cited)
        .with_context(|| format!("dial {} cites preset `{cited}`", dial.at))?;
    match preset.kind {
        Kind::Instruments => Ok("encoder-instruments".to_owned()),
    }
}

fn trigger_role(deck: &Deck, index: usize, action: &str, catalog: &Catalog) -> Option<&'static str> {
    let category = catalog
        .actions
        .iter()
        .find(|candidate| candidate.name == action)
        .map(|candidate| candidate.category.as_str());
    let page = deck.pages.get(index).map(|page| page.name.as_str());
    let danger = catalog.assets.iter().any(|asset| asset.action == action && asset.danger);
    if danger {
        return Some("danger");
    }
    page.zip(category).and_then(|(p, c)| mode_role(p, c))
}

fn id_of(kind: KeyKind) -> &'static str {
    kind.action().unwrap_or("key")
}

fn mode_role(page: &str, category: &str) -> Option<&'static str> {
    let own = match page {
        "Scanning" => &["spaceship_scanning", "spaceship_radar"][..],
        "Mining" => &["spaceship_mining"],
        "Salvage" => &["spaceship_salvage"],
        _ => return None,
    };
    own.contains(&category).then_some("mode")
}

fn place_settings(settings: &mut Map<String, Value>, index: usize, profile: &str) {
    settings.insert("sd_page".to_owned(), json!(index));
    settings.insert("sd_profile".to_owned(), json!(profile));
}

fn slot_of(deck: &Deck, at: (u32, u32)) -> Result<usize> {
    let columns = deck.device.columns;
    Ok(usize::try_from(at.1)? * usize::try_from(columns)? + usize::try_from(at.0)?)
}

fn place(profile: &mut Value, columns: u32, at: (u32, u32), entry: Value) -> Result<()> {
    let slot = usize::try_from(at.1)? * usize::try_from(columns)? + usize::try_from(at.0)?;
    profile["keys"][slot] = entry;
    Ok(())
}

fn set_slider(profile: &mut Value, slot: usize, entry: Value) {
    if let Some(sliders) = profile["sliders"].as_array_mut() {
        if slot < sliders.len() {
            sliders[slot] = entry;
        }
    }
}

fn merge(settings: &mut Map<String, Value>, extra: &toml::Table) -> Result<()> {
    for (name, value) in extra {
        settings.insert(name.to_owned(), serde_json::to_value(value)?);
    }
    Ok(())
}

/// An OpenDeck `Action` object, embedded in every instance so the profile is self-contained.
fn action_json(id: &str) -> Result<Value> {
    let states = manifest::action_states(id)?;
    let show_title = manifest::action_show_title(id)?;
    let encoder = manifest::action_encoder(id)?;
    Ok(json!({
        "name": manifest::action_name_of(id)?,
        "uuid": manifest::action_uuid(id),
        "plugin": PLUGIN_DIR,
        "tooltip": manifest::action_tooltip(id)?,
        "icon": resolve_icon(&action_icons::icon_path(id)),
        "disable_automatic_states": states.len() > 1,
        "visible_in_action_list": true,
        "supported_in_multi_actions": manifest::action_multi(id)?,
        "property_inspector": format!("plugins/{PLUGIN_DIR}/propertyinspector/pi.html"),
        "controllers": [manifest::action_controller(id)?],
        "encoder": encoder.map(encoder_json),
        "states": states.iter().enumerate().map(|(index, name)| state_json(id, index, name, show_title)).collect::<Vec<_>>(),
    }))
}

fn encoder_json(encoder: &manifest::EncoderDecl) -> Value {
    json!({
        "icon": resolve_icon(&format!("imgs/key/{}", encoder.layout)),
        "stack_color": encoder.stack_color,
        "trigger_description": {
            "push": encoder.push,
            "rotate": encoder.rotate,
            "touch": encoder.touch,
            "long_touch": encoder.long_touch,
        },
        "background": "",
        "layout": encoder.layout,
    })
}

fn state_json(id: &str, index: usize, name: &str, show_title: bool) -> Value {
    json!({
        "image": resolve_icon(&format!("imgs/key/{id}-{index}")),
        "image_override": null,
        "image_scale": 100,
        "background_colour": "#000000",
        "name": name,
        "text": "",
        "text_override": null,
        "show": show_title,
        "colour": "#FFFFFF",
        "stroke_colour": "#000000",
        "alignment": "middle",
        "family": "Liberation Sans",
        "style": "Regular",
        "size": 16,
        "stroke_size": 3,
        "underline": false,
    })
}

fn instance(action: &Value, context: &str, settings: Value, _id: &str) -> Value {
    let states = action["states"].clone();
    json!({
        "action": action.clone(),
        "context": context,
        "states": states,
        "current_state": 0,
        "settings": settings,
        "children": null,
    })
}

/// Resolves an extension-less plugin image path the way OpenDeck's `convert_icon` does.
fn resolve_icon(path: &str) -> String {
    let bundle = plugin_dir();
    let extension = if bundle.join(format!("{path}.svg")).is_file() {
        ".svg"
    } else if bundle.join(format!("{path}@2x.png")).is_file() {
        "@2x.png"
    } else {
        ".png"
    };
    format!("plugins/{PLUGIN_DIR}/{path}{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_id_is_deterministic_and_space_free() {
        assert_eq!(profile_id("mk2", "Ship Weapons"), "StarDeck_mk2_ShipWeapons");
        assert_eq!(profile_id("plus-xl", "On Foot"), "StarDeck_plus-xl_OnFoot");
    }

    #[test]
    fn an_action_object_carries_the_plugin_folder_and_resolved_icons() {
        let action = action_json("state-toggle").expect("builds");
        assert_eq!(action["plugin"], PLUGIN_DIR);
        assert_eq!(action["uuid"], "com.cloudimperiumgames.stardeck.state-toggle");
        assert!(action["icon"].as_str().unwrap().starts_with("plugins/"));
        assert!(action["icon"].as_str().unwrap().ends_with("@2x.png"));
        assert_eq!(action["states"].as_array().unwrap().len(), 5);
    }
}
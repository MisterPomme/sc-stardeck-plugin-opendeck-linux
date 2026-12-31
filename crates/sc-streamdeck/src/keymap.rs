//! Reads a Star Citizen keymap file and lists its keyboard bindings for the Keymap action.
//! Two layouts occur, in the game's LIVE or PTU folder:
//! `user/client/<slot>/controls/mappings/*.xml` (the usual ones: each `<action>` carries a
//! `keyboard="ralt+y"` attribute) and `user/client/<slot>/Profiles/default/actionmaps.xml`
//! (each binding is a `<rebind input="kb1_…"/>`). Only keyboard bindings are listed; joystick
//! and mouse ones have no shortcut the plugin could press.

use serde_json::{json, Value};
use std::collections::HashMap;

/// One keyboard binding: which map and action it belongs to, the raw game input and the
/// shortcut text the plugin's `press_keys` field understands.
pub fn read(path: &str) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    // The factory profile and its translations sit next to each other: when a global.ini
    // ships beside the keymap, UILabel/Category keys are resolved to their English text.
    let labels = labels(std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(".")));
    // Blocks whose header mislabels them (empty/typo'd UILabel, missing or mismatched
    // UICategory) never show in the game's Keybindings menu; hide their actions too.
    let broken = broken_maps(&text);
    let mut map = String::new();
    let mut action = String::new();
    // The enclosing block's UILabel is the real category name in the game's menu; the
    // per-action Category attribute is only a fallback.
    let mut map_label = String::new();
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("<actionmap ").or_else(|| line.strip_prefix("<actiongroup ")) {
            map = attr(rest, "name").or_else(|| attr(rest, "action")).unwrap_or_default().to_owned();
            map_label = attr(rest, "UILabel").unwrap_or_default().trim_start_matches('@').to_owned();
        } else if let Some(rest) = line.strip_prefix("<action ") {
            action = attr(rest, "name").unwrap_or_default().to_owned();
            let category = attr(rest, "Category").unwrap_or_default();
            let label_key = attr(rest, "UILabel").unwrap_or_default().trim_start_matches('@');
            // The mappings layout binds keys right on the action line.
            if let Some(keyboard) = attr(rest, "keyboard") {
                if let Some(shortcut) = keyboard_shortcut(keyboard) {
                    // Without a translation for its UILabel the control stays hidden:
                    // the list only shows actions the game itself can name.
                    if labels.get(label_key).is_some() && !broken.contains(map.as_str()) {
                        entries.push(entry(
                            &map,
                            &action,
                            keyboard,
                            shortcut,
                            &labels,
                            &map_label,
                            category,
                            label_key,
                        ));
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("<rebind ") {
            if let Some(input) = attr(rest, "input") {
                if let Some(shortcut) = keyboard_shortcut(input) {
                    if !broken.contains(map.as_str()) {
                        entries.push(entry(&map, &action, input, shortcut, &labels, &map_label, "", ""));
                    }
                }
            }
        }
    }
    entries
}

/// Names of the `<actionmap>`/`<actiongroup>` blocks whose header mislabels them.
///
/// A block counts as a game block when its header carries a version or any label attribute,
/// or when one of its actions carries `activationMode`: generated
/// helper files (bare `<actionmap name="…">` with keyboard-only actions) stay visible.
/// A game block is broken when the header has the `UILable` typo, an empty or missing
/// `UILabel`, an empty or missing `UICategory`, a `UICategory` equal to its `UILabel`, or
/// a `UICategory` pointing at a description key (`…Desc`).
fn broken_maps(text: &str) -> std::collections::HashSet<String> {
    let mut broken = std::collections::HashSet::new();
    let mut cur: Option<(String, bool, bool)> = None;
    let mut flush = |cur: Option<(String, bool, bool)>, broken: &mut std::collections::HashSet<String>| {
        if let Some((name, bad, game)) = cur {
            if bad && game {
                broken.insert(name);
            }
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("<actionmap ").or_else(|| line.strip_prefix("<actiongroup ")) {
            flush(cur.take(), &mut broken);
            let name = attr(rest, "name").or_else(|| attr(rest, "action")).unwrap_or_default().to_owned();
            let label = attr(rest, "UILabel").unwrap_or_default();
            let typo = rest.contains("UILable=\"");
            let category = attr(rest, "UICategory").unwrap_or_default();
            let game = attr(rest, "version").is_some()
                || rest.contains("UILabel=\"")
                || typo
                || rest.contains("UICategory=\"");
            // A UICategory pointing at a description key (…Desc) is odd but the block
            // still names itself: keep it visible rather than hiding whole groups.
            let bad = typo || label.is_empty() || category.is_empty() || category == label;
            cur = Some((name, bad, game));
        } else if let Some(rest) = line.strip_prefix("<action ") {
            if let Some((_, _, game)) = cur.as_mut() {
                if rest.contains("activationMode=\"") {
                    *game = true;
                }
            }
        } else if line.starts_with("</actionmap>") || line.starts_with("</actiongroup>") {
            flush(cur.take(), &mut broken);
        }
    }
    flush(cur, &mut broken);
    broken
}

/// `key,P=Text` lines of a global.ini beside the keymap file, empty when absent.
fn labels(dir: &std::path::Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(text) = std::fs::read_to_string(dir.join("global.ini")) else {
        return map;
    };
    for line in text.lines() {
        if let Some((key, rest)) = line.split_once(',') {
            if let Some(text) = rest.strip_prefix("P=") {
                map.insert(key.to_owned(), text.to_owned());
            }
        } else if let Some((key, text)) = line.split_once('=') {
            map.insert(key.to_owned(), text.to_owned());
        }
    }
    map
}

#[allow(clippy::too_many_arguments)]
fn entry(
    map: &str,
    action: &str,
    input: &str,
    shortcut: String,
    labels: &HashMap<String, String>,
    map_label: &str,
    category: &str,
    label_key: &str,
) -> Value {
    let label = labels.get(label_key).map(String::as_str).unwrap_or(action);
    // The block's UILabel is the category shown in the game's menu; the per-action
    // Category attribute only fills in when the block carries no label of its own.
    let section = match labels.get(map_label) {
        Some(text) => text.clone(),
        None if !category.is_empty() => match labels.get(&format!("PIT_AC{category}")) {
            Some(text) => text.clone(),
            None => category.to_owned(),
        },
        None => map.to_owned(),
    };
    json!({
        "map": map,
        "action": action,
        "input": input,
        "shortcut": shortcut,
        "label": label,
        // True when global.ini actually named the action: the button title and the
        // inspector's Label prefill only ever use a translated name.
        "translated": labels.get(label_key).is_some(),
        "section": section,
    })
}

fn attr<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    let start = rest.find(&format!("{name}=\""))? + name.len() + 2;
    let end = start + rest[start..].find('"')?;
    Some(&rest[start..end])
}

/// `kb1_lshift+g` or `ralt+y` → `Shift+G` / `RAlt+Y`; anything with no pressable key → `None`.
fn keyboard_shortcut(input: &str) -> Option<String> {
    let body = input.strip_prefix("kb1_").unwrap_or(input);
    let tokens: Vec<&str> = body
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    let mut parts: Vec<String> = Vec::new();
    let mut key_name: Option<String> = None;
    for token in tokens {
        match modifier(token) {
            Some(name) if !parts.iter().any(|held| held == name) => parts.push(name.to_owned()),
            Some(_) => {}
            None => {
                // The last non-modifier token is the key; earlier ones are unknown, so drop them.
                key_name = key(token);
            }
        }
    }
    let key_name = key_name?;
    parts.push(key_name);
    Some(parts.join("+"))
}

fn modifier(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "shift" | "lshift" | "rshift" => "Shift",
        "ctrl" | "lctrl" | "rctrl" => "Ctrl",
        "alt" => "Alt",
        "lalt" => "LAlt",
        "ralt" => "RAlt",
        _ => return None,
    })
}

fn key(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    if lower.chars().count() == 1 {
        return Some(lower.to_uppercase());
    }
    Some(match lower.as_str() {
        "apostrophe" => "'".to_owned(),
        "comma" => ",".to_owned(),
        "period" => ".".to_owned(),
        "backslash" => "\\".to_owned(),
        "equals" => "=".to_owned(),
        "minus" => "-".to_owned(),
        "grave" => "`".to_owned(),
        "lbracket" => "[".to_owned(),
        "rbracket" => "]".to_owned(),
        "delete" | "del" => "Delete".to_owned(),
        "insert" | "ins" => "Insert".to_owned(),
        "home" => "Home".to_owned(),
        "end" => "End".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        "up" => "Up".to_owned(),
        "down" => "Down".to_owned(),
        "left" => "Left".to_owned(),
        "right" => "Right".to_owned(),
        "space" => "Space".to_owned(),
        "tab" => "Tab".to_owned(),
        "enter" => "Enter".to_owned(),
        "esc" | "escape" => "Esc".to_owned(),
        "backspace" => "Backspace".to_owned(),
        "semicolon" => ";".to_owned(),
        "slash" => "/".to_owned(),
        "pgup" => "PageUp".to_owned(),
        "pgdn" => "PageDown".to_owned(),
        "np_enter" => "Enter".to_owned(),
        "np_add" => "Num+".to_owned(),
        "np_subtract" => "Num-".to_owned(),
        "np_multiply" => "Num*".to_owned(),
        "np_divide" => "Num/".to_owned(),
        "np_period" => "Num.".to_owned(),
        other
            if other.len() == 4
                && other.starts_with("np_")
                && other[3..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            format!("Num{}", &other[3..])
        }
        other
            if other.len() > 1
                && other.starts_with('f')
                && other[1..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            other.to_uppercase()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_keyboard_bindings() {
        assert_eq!(keyboard_shortcut("kb1_lshift+g").as_deref(), Some("Shift+G"));
        assert_eq!(keyboard_shortcut("kb1_lctrl+alt+f5").as_deref(), Some("Ctrl+Alt+F5"));
        assert_eq!(keyboard_shortcut("kb1_f5").as_deref(), Some("F5"));
        assert_eq!(keyboard_shortcut("kb1_apostrophe").as_deref(), Some("'"));
        assert_eq!(keyboard_shortcut("kb1_0").as_deref(), Some("0"));
        assert_eq!(keyboard_shortcut("js2_button6"), None);
        assert_eq!(keyboard_shortcut("kb1_banana+g").as_deref(), Some("G"));
    }

    #[test]
    fn reads_a_map_file() {
        let dir = std::env::temp_dir().join("sc-keymap-test.xml");
        std::fs::write(
            &dir,
            "<ActionMaps>\n \
             <ActionProfiles>\n  \
             <actionmap name=\"seat_general\">\n   \
             <action name=\"v_eject\">\n    \
             <rebind input=\"kb1_e\"/>\n   \
             </action>\n   \
             <action name=\"v_lights\">\n    \
             <rebind input=\"js2_ \"/>\n   \
             </action>\n  \
             </actionmap>\n \
             </ActionProfiles>\n \
             </ActionMaps>\n",
        )
        .unwrap();
        let entries = read(dir.to_str().unwrap());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["map"], "seat_general");
        assert_eq!(entries[0]["action"], "v_eject");
        assert_eq!(entries[0]["shortcut"], "E");
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn resolves_labels_and_sections_from_global_ini() {
        let dir = std::env::temp_dir();
        let xml = dir.join("sc-keymap-lbl.xml");
        std::fs::write(
            &xml,
            "<profile version=\"1\">\n \
             <actiongroup action=\"vehicle\">\n  \
             <action name=\"v_vtol_on\" keyboard=\"k\" Category=\"FlightSystems\" UILabel=\"@ui_v_ifcs_vtol_on\" />\n  \
             </actiongroup>\n \
             </profile>\n",
        )
        .unwrap();
        std::fs::write(dir.join("global.ini"), "ui_v_ifcs_vtol_on,P=Enable VTOL\nPIT_ACFlightSystems=Flight Systems\n").unwrap();
        let entries = read(xml.to_str().unwrap());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["map"], "vehicle");
        assert_eq!(entries[0]["label"], "Enable VTOL");
        assert_eq!(entries[0]["section"], "Flight Systems");
        std::fs::remove_file(xml).unwrap();
        std::fs::remove_file(dir.join("global.ini")).unwrap();
    }

    #[test]
    fn section_follows_block_label_over_action_category() {
        let dir = std::env::temp_dir().join("sc-keymap-sec");
        std::fs::create_dir_all(&dir).unwrap();
        let xml = dir.join("sc-keymap-sec.xml");
        std::fs::write(
            &xml,
            "<profile version=\"1\">\n \
             <actionmap name=\"seat_general\" version=\"1\" UILabel=\"@ui_CGSeatGeneral\" UICategory=\"@ui_CCSeatGeneral\">\n  \
             <action name=\"v_eject\" keyboard=\"ralt+y\" Category=\"PlayerActions\" UILabel=\"@e\" />\n  \
             </actionmap>\n \
             </profile>\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("global.ini"),
            "ui_CGSeatGeneral=Vehicles - Seats and Operator Modes\ne,P=Eject\n",
        )
        .unwrap();
        let entries = read(xml.to_str().unwrap());
        assert_eq!(entries[0]["section"], "Vehicles - Seats and Operator Modes");
        std::fs::remove_file(xml).unwrap();
        std::fs::remove_file(dir.join("global.ini")).unwrap();
    }

    #[test]
    fn hides_blocks_with_broken_headers() {
        let dir = std::env::temp_dir().join("sc-keymap-broken");
        std::fs::create_dir_all(&dir).unwrap();
        let xml = dir.join("sc-keymap-broken.xml");
        std::fs::write(
            &xml,
            "<ActionMaps>\n \
             <actionmap name=\"hacking\" version=\"1\" UILable=\"\" UICategory=\"\">\n  \
             <action name=\"h_abort\" keyboard=\"escape\" />\n  \
             </actionmap>\n \
             <actionmap name=\"flycam\" version=\"2\">\n  \
             <action name=\"flycam_movey\" keyboard=\"y\" />\n  \
             </actionmap>\n \
             <actionmap name=\"mining\">\n  \
             <action name=\"min_t\" activationMode=\"press\" keyboard=\"lalt+z\" />\n  \
             </actionmap>\n \
             <actionmap name=\"General\">\n  \
             <action name=\"Eject\" keyboard=\"ralt+y\" UILabel=\"@e\" />\n  \
             </actionmap>\n \
             </ActionMaps>\n",
        )
        .unwrap();
        std::fs::write(dir.join("global.ini"), "e,P=Eject\n").unwrap();
        let entries = read(xml.to_str().unwrap());
        let names: Vec<&str> = entries.iter().filter_map(|e| e["action"].as_str()).collect();
        assert_eq!(names, vec!["Eject"]);
        std::fs::remove_file(xml).unwrap();
        std::fs::remove_file(dir.join("global.ini")).unwrap();
    }

    #[test]
    fn reads_a_mappings_file() {
        let dir = std::env::temp_dir().join("sc-keymap-mappings");
        std::fs::create_dir_all(&dir).unwrap();
        let xml = dir.join("sc-keymap-mappings-test.xml");
        std::fs::write(
            &xml,
            "<profile version=\"1\">\n \
             <actionmap name=\"seat_general\">\n  \
             <action name=\"v_eject\" keyboard=\"ralt+y\" UILabel=\"@e1\" />\n  \
             <action name=\"v_eject2\" keyboard=\"u+lshift\" UILabel=\"@e2\" />\n  \
             <action name=\"v_lights\" keyboard=\" \" />\n  \
             <action name=\"v_mouse\" keyboard=\"mouse3\" />\n \
             </actionmap>\n \
             </profile>\n",
        )
        .unwrap();
        std::fs::write(dir.join("global.ini"), "e1,P=Eject\n").unwrap();
        let entries = read(xml.to_str().unwrap());
        // Only the translated action shows: e2 has no entry in global.ini.
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["shortcut"], "RAlt+Y");
        std::fs::remove_file(xml).unwrap();
        std::fs::remove_file(dir.join("global.ini")).unwrap();
    }
}
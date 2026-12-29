//! Finds the telemetry passphrase the game saved in its player profile.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use sc_telemetry_client::Passphrase;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::game_process::GAME_EXES;

/// Channel roots of a default release install, tried when no game is running.
pub const DEFAULT_ROOTS: &[&str] = &[
    r"C:\Program Files\Roberts Space Industries\StarCitizen\LIVE",
    r"C:\Program Files\Roberts Space Industries\StarCitizen\PTU",
    r"C:\Program Files\Roberts Space Industries\StarCitizen\EPTU",
];

const PASSPHRASE_ATTRIBUTE: &str = "GameTelemetryPassphrase";

/// What one profile file says about the passphrase.
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    Found(Passphrase),
    Missing,
    Invalid,
}

/// A passphrase read from a profile, and where it came from.
#[derive(Debug, Clone)]
pub struct Found {
    pub passphrase: Passphrase,
    pub channel: String,
    pub file: PathBuf,
    pub modified: Option<SystemTime>,
}

/// Why no passphrase was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    NoGame,
    NoProfile,
    NoPassphrase,
    Invalid,
}

/// The channel folder (`LIVE`, `PTU`) that holds the exe's `Bin64` folder.
#[must_use]
pub fn channel_root(exe: &Path) -> Option<PathBuf> {
    exe.parent()?.parent().map(Path::to_path_buf)
}

/// The root's folder name, such as `LIVE`.
#[must_use]
pub fn channel_name(root: &Path) -> String {
    root.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Every client's default profile under the root, newest modified first.
#[must_use]
pub fn profile_files(root: &Path) -> Vec<PathBuf> {
    let Some(clients) = child(root, "USER").and_then(|user| child(&user, "Client")) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(clients) else {
        return Vec::new();
    };
    let mut files: Vec<(Option<SystemTime>, PathBuf)> = entries
        .flatten()
        .filter_map(|client| {
            let profile = child(&client.path(), "Profiles")?;
            let file = child(&child(&profile, "default")?, "attributes.xml")?;
            file.is_file().then(|| (modified(&file), file))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    files.into_iter().map(|(_, file)| file).collect()
}

fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
        })
        .map(|entry| entry.path())
}

/// Reads the passphrase row out of a profile's XML; malformed XML reads as missing.
#[must_use]
pub fn passphrase_in(xml: &str) -> Lookup {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag) | Event::Empty(tag)) if tag.name().as_ref() == "Attr" => {
                if let Some(lookup) = passphrase_row(&tag) {
                    return lookup;
                }
            }
            Ok(Event::Eof) | Err(_) => return Lookup::Missing,
            Ok(_) => {}
        }
    }
}

fn passphrase_row(tag: &BytesStart<'_>) -> Option<Lookup> {
    let name = tag.try_get_attribute("name").ok()??;
    if name.value.as_ref() != PASSPHRASE_ATTRIBUTE {
        return None;
    }
    let Ok(Some(value)) = tag.try_get_attribute("value") else {
        return Some(Lookup::Missing);
    };
    let Ok(value) = value.normalized_value(XmlVersion::Implicit1_0) else {
        return Some(Lookup::Invalid);
    };
    Some(match Passphrase::parse(&value) {
        Ok(Some(passphrase)) => Lookup::Found(passphrase),
        Ok(None) => Lookup::Missing,
        Err(_) => Lookup::Invalid,
    })
}

/// When the file was last modified, if the system says.
#[must_use]
pub fn modified(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|meta| meta.modified()).ok()
}

/// The channel root a running game's cmdline stands for: wine keeps the Windows path in argv,
/// e.g. `Z:\home\…\StarCitizen\LIVE\Bin64/StarCitizen.exe`, so the root is two folders up.
#[cfg(not(windows))]
fn root_from_cmdline(pid: u32) -> Option<PathBuf> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        for arg in raw.split(|byte| *byte == 0) {
        let Ok(arg) = std::str::from_utf8(arg) else {
            continue;
        };
        let lower = arg.to_ascii_lowercase();
        let hit = GAME_EXES.iter().any(|exe| {
            let exe = exe.to_ascii_lowercase();
            lower.ends_with(&format!("\\{exe}")) || lower.ends_with(&format!("/{exe}"))
        });
                if !hit {
            continue;
        }
        let without_exe = arg.rsplit_once(['\\', '/'])?.0;
        let without_bin = without_exe.rsplit_once(['\\', '/'])?.0;
        let mut root = without_bin.replace('\\', "/");
        if root.len() > 2 && root.as_bytes()[1] == b':' {
            root.remove(0);
            root.remove(0);
        }
        return Some(PathBuf::from(root));
    }
    None
}

/// The channel root of a running game: its cmdline when wine hides the exe, else the exe's.
#[must_use]
pub fn running_root() -> Option<PathBuf> {
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let game = system
        .processes()
        .values()
        .filter(|process| {
            let name = process.name().to_string_lossy();
            GAME_EXES.iter().any(|exe| exe.eq_ignore_ascii_case(&name))
        })
        .max_by_key(|process| process.start_time());
    let Some(game) = game else {
                return None;
    };
    #[cfg(not(windows))]
    {
        let from_cmd = root_from_cmdline(game.pid().as_u32());
        if let Some(root) = from_cmd {
            return Some(root);
        }
    }
    // Wine hides the game behind its own loader; a lib path is not a game root, so give up.
    #[cfg(windows)]
    {
        game.exe().map(Path::to_path_buf).and_then(|exe| channel_root(&exe))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// The exe of the most recently started game process, if one runs and its path is readable.
#[must_use]
pub fn running_exe() -> Option<PathBuf> {
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
        .processes()
        .values()
        .filter(|process| {
            let name = process.name().to_string_lossy();
            GAME_EXES.iter().any(|exe| exe.eq_ignore_ascii_case(&name))
        })
        .max_by_key(|process| process.start_time())
        .and_then(|process| process.exe())
        .map(Path::to_path_buf)
}

/// Searches each root's profiles in turn; the first valid passphrase wins.
pub fn lookup_in(roots: &[PathBuf]) -> Result<Found, Miss> {
    let mut saw_profile = false;
    let mut saw_invalid = false;
    for root in roots {
        for file in profile_files(root) {
            let Ok(xml) = fs::read_to_string(&file) else {
                continue;
            };
            saw_profile = true;
            match passphrase_in(&xml) {
                Lookup::Found(passphrase) => {
                    return Ok(Found {
                        passphrase,
                        channel: channel_name(root),
                        modified: modified(&file),
                        file,
                    });
                }
                Lookup::Invalid => saw_invalid = true,
                Lookup::Missing => {}
            }
        }
    }
    Err(match (saw_profile, saw_invalid) {
        (false, _) => Miss::NoProfile,
        (true, true) => Miss::Invalid,
        (true, false) => Miss::NoPassphrase,
    })
}

/// The channel root a browsed directory stands for: LIVE/PTU/EPTU itself, a folder holding
/// `USER`, or a parent whose LIVE/PTU/EPTU child exists.
#[must_use]
pub fn resolve_root(dir: &std::path::Path) -> Option<PathBuf> {
    let name = dir.file_name().map(|name| name.to_string_lossy().into_owned());
    if matches!(name.as_deref(), Some("LIVE" | "PTU" | "EPTU")) || dir.join("USER").is_dir() {
        return Some(dir.to_path_buf());
    }
    ["LIVE", "PTU", "EPTU"]
        .iter()
        .map(|channel| dir.join(channel))
        .find(|root| root.is_dir())
}

/// Roots to try when the game is not running: the Windows defaults, plus on Linux the usual
/// Wine/Proton/Lutris locations and an explicit `STAR_CITIZEN_ROOT` override.
fn candidate_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = DEFAULT_ROOTS.iter().map(PathBuf::from).collect();
    #[cfg(not(windows))]
    {
        if let Some(root) = std::env::var_os("STAR_CITIZEN_ROOT") {
            roots.push(PathBuf::from(root));
        }
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            let rsi = Path::new("drive_c")
                .join("Program Files")
                .join("Roberts Space Industries")
                .join("StarCitizen");
            let steam = Path::new("steamapps").join("common").join("StarCitizen");
            let bases = [
                home.join(".wine").join(&rsi),
                home.join("Games").join("star-citizen").join(&rsi),
                home.join(".local").join("share").join("Steam").join(&steam),
                home.join(".steam").join("steam").join(&steam),
            ];
            for base in bases {
                for channel in ["LIVE", "PTU", "EPTU"] {
                    let root = base.join(channel);
                    if root.is_dir() {
                        roots.push(root);
                    }
                }
            }
        }
    }
    roots
}

/// The running game's channel root, else the default installs that exist.
#[must_use]
pub fn roots() -> Vec<PathBuf> {
    match running_root() {
        Some(root) => vec![root],
        None => candidate_roots()
            .into_iter()
            .filter(|root| root.is_dir())
            .collect(),
    }
}

/// The newest profile file under any of the roots.
#[must_use]
pub fn newest_profile(roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .flat_map(|root| profile_files(root))
        .max_by_key(|file| modified(file))
}

/// Searches the running game's profiles, else those of a default install.
pub fn lookup() -> Result<Found, Miss> {
    let roots = roots();
    if roots.is_empty() {
        return Err(Miss::NoGame);
    }
    lookup_in(&roots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_running_game_is_found() {
        let roots = roots();
        println!("roots: {roots:?}");
        if let Some(root) = roots.first() {
            println!("lookup: {:?}", lookup_in(&roots[..1]));
        }
    }

    const FAKE: &str = "pilot-vanguard-missile";

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "sc-streamdeck-game-install-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("temp dir is writable");
            Self(dir)
        }

        fn profile(&self, client_parts: &[&str], xml: &str, age_secs: u64) -> PathBuf {
            let dir = client_parts
                .iter()
                .fold(self.0.clone(), |dir, part| dir.join(part));
            fs::create_dir_all(&dir).expect("profile dir is writable");
            let file = dir.join("attributes.xml");
            fs::write(&file, xml).expect("profile is writable");
            let when = SystemTime::now() - Duration::from_secs(age_secs);
            fs::File::options()
                .write(true)
                .open(&file)
                .and_then(|handle| handle.set_modified(when))
                .expect("mtime is settable");
            file
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn attributes(rows: &str) -> String {
        format!("<Attributes Version=\"35\">\n {rows}\n</Attributes>\n")
    }

    fn fake() -> Passphrase {
        Passphrase::parse(FAKE)
            .expect("fake is valid")
            .expect("fake is not empty")
    }

    #[test]
    fn the_root_is_two_levels_above_the_exe() {
        let install = Path::new("Program Files")
            .join("Roberts Space Industries")
            .join("StarCitizen");
        for channel in ["LIVE", "PTU"] {
            let exe = install.join(channel).join("Bin64").join("StarCitizen.exe");
            assert_eq!(channel_root(&exe), Some(install.join(channel)));
        }
        let tree = Path::new("dev").join("Game");
        let dev = tree.join("Bin64").join("StarCitizenDev.exe");
        assert_eq!(channel_root(&dev), Some(tree));
    }

    #[test]
    fn the_channel_is_the_root_folder_name() {
        let root = Path::new("StarCitizen").join("LIVE");
        assert_eq!(channel_name(&root), "LIVE");
    }

    #[test]
    fn profile_files_match_any_case_and_put_the_newest_first() {
        let scratch = Scratch::new("case");
        let row = attributes("<Attr name=\"Other\" value=\"1\"/>");
        let old = scratch.profile(&["USER", "Client", "0", "Profiles", "default"], &row, 600);
        let new = scratch.profile(&["USER", "Client", "1", "profiles", "Default"], &row, 10);
        scratch.profile(&["USER", "Client", "2", "Profiles", "other"], &row, 0);
        assert_eq!(profile_files(&scratch.0), vec![new, old]);

        let dev = Scratch::new("dev-case");
        let only = dev.profile(&["user", "client", "0", "Profiles", "default"], &row, 0);
        assert_eq!(profile_files(&dev.0), vec![only]);
    }

    #[test]
    fn the_attribute_is_read_and_unescaped() {
        let xml = attributes(
            "<Attr name=\"Other\" value=\"x\"/>\n <Attr name=\"GameTelemetryPassphrase\" value=\"pilot&amp;vanguard\"/>",
        );
        let expected = Passphrase::parse("pilot&vanguard")
            .expect("valid")
            .expect("not empty");
        assert_eq!(passphrase_in(&xml), Lookup::Found(expected));
    }

    #[test]
    fn a_missing_attribute_is_missing() {
        let xml = attributes("<Attr name=\"Other\" value=\"x\"/>");
        assert_eq!(passphrase_in(&xml), Lookup::Missing);
    }

    #[test]
    fn an_empty_value_is_missing() {
        let xml = attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"  \"/>");
        assert_eq!(passphrase_in(&xml), Lookup::Missing);
    }

    #[test]
    fn a_non_ascii_value_is_invalid() {
        let xml = attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"pilot-é\"/>");
        assert_eq!(passphrase_in(&xml), Lookup::Invalid);
    }

    #[test]
    fn malformed_xml_is_missing() {
        assert_eq!(
            passphrase_in("<Attributes><Attr name=\"Game"),
            Lookup::Missing
        );
        assert_eq!(passphrase_in("</Attr><<"), Lookup::Missing);
    }

    #[test]
    fn a_profile_without_the_row_falls_through_to_the_next() {
        let scratch = Scratch::new("fall-through");
        let root = scratch.0.join("LIVE");
        let without = attributes("<Attr name=\"Other\" value=\"x\"/>");
        let with = attributes(&format!(
            "<Attr name=\"GameTelemetryPassphrase\" value=\"{FAKE}\"/>"
        ));
        let older = scratch.profile(
            &["LIVE", "USER", "Client", "0", "Profiles", "default"],
            &with,
            600,
        );
        scratch.profile(
            &["LIVE", "USER", "Client", "1", "Profiles", "default"],
            &without,
            10,
        );

        let found = lookup_in(&[scratch.0.join("missing"), root]).expect("a passphrase is found");
        assert!(found.passphrase == fake());
        assert_eq!(found.channel, "LIVE");
        assert_eq!(found.file, older);
        assert!(found.modified.is_some());
    }

    #[test]
    fn only_rows_without_a_value_is_no_passphrase() {
        let scratch = Scratch::new("no-passphrase");
        let without = attributes("<Attr name=\"Other\" value=\"x\"/>");
        scratch.profile(&["USER", "Client", "0", "Profiles", "default"], &without, 0);
        assert_eq!(
            lookup_in(std::slice::from_ref(&scratch.0)).map(|found| found.file),
            Err(Miss::NoPassphrase)
        );
    }

    #[test]
    fn only_invalid_values_is_invalid() {
        let scratch = Scratch::new("invalid");
        let bad = attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"pilot-é\"/>");
        scratch.profile(&["USER", "Client", "0", "Profiles", "default"], &bad, 0);
        assert_eq!(
            lookup_in(std::slice::from_ref(&scratch.0)).map(|found| found.file),
            Err(Miss::Invalid)
        );
    }

    #[test]
    fn no_profile_files_is_no_profile() {
        let scratch = Scratch::new("no-profile");
        fs::create_dir_all(scratch.0.join("USER").join("Client").join("0"))
            .expect("dir is writable");
        assert_eq!(
            lookup_in(&[scratch.0.clone(), scratch.0.join("missing")]).map(|found| found.file),
            Err(Miss::NoProfile)
        );
    }

    #[test]
    fn the_passphrase_never_appears_in_debug_output() {
        let found = Found {
            passphrase: fake(),
            channel: "LIVE".to_owned(),
            file: PathBuf::from("attributes.xml"),
            modified: None,
        };
        let shown = format!("{found:?} {:?}", Lookup::Found(fake()));
        assert!(!shown.contains(FAKE), "Debug output leaks the passphrase");
    }
}

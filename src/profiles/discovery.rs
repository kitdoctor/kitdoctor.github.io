// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Search only known, shallow locations after the user opens Import.
use super::{clone_hero, display_name, phase_shift, stage_tour, yarg, Profile, Source};
use serde_json::Value;
use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 4 * 1024 * 1024;
const READ_ERROR: &str = "Couldn’t open this profile. Choose a readable local file.";
fn read(path: &Path) -> Result<String, &'static str> {
    if !path.is_file() {
        return Err(READ_ERROR);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|_| READ_ERROR)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("This file exceeds the 4 MB profile limit.");
    }
    if let Some(bytes) = bytes.strip_prefix(&[255, 254]) {
        let (words, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(READ_ERROR);
        }
        return String::from_utf16(
            &words
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect::<Vec<_>>(),
        )
        .map_err(|_| READ_ERROR);
    }
    String::from_utf8(bytes).map_err(|_| "Expected a UTF-8 or UTF-16 text profile.")
}

pub fn load(source: Source, path: &Path) -> Result<Vec<Profile>, &'static str> {
    // Both files appear in the same picker. The assignments always live in bindings.json.
    let sibling;
    let path = if source == Source::Yarg
        && path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("profiles.json"))
    {
        sibling = path.with_file_name("bindings.json");
        sibling.as_path()
    } else {
        path
    };
    let text = read(path)?;
    let text = text.trim_start_matches('\u{feff}');
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let json = || {
        serde_json::from_str::<Value>(text)
            .map_err(|_| "This isn’t valid JSON. Choose a game bindings file.")
    };
    let mut profiles = match source {
        Source::CloneHero => vec![clone_hero(text, &filename)],
        Source::Yarg => {
            let data = json()?;
            let mut names = Value::Null;
            if data["Profiles"].is_object() && filename.eq_ignore_ascii_case("bindings.json") {
                // Display names are optional. Do not persist names, hashes, or file paths.
                names = read(&path.with_file_name("profiles.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
                    .unwrap_or_default();
            }
            yarg(&data, &names)
        }
        Source::PhaseShift => phase_shift(text)?,
        Source::StageTour => stage_tour(&json()?),
    };
    profiles.retain(|p| !p.notes.is_empty());
    if profiles.is_empty() {
        return Err(match source {
            Source::Yarg=>"No MIDI drum bindings found. Choose bindings.json with a 4- or 5-lane MIDI kit.",
            Source::CloneHero=>"No MIDI drum mappings found. Choose a profile inside MIDI Profiles, not profiles.ini.",
            Source::PhaseShift=>"No supported MIDI drum devices found in this file.",
            Source::StageTour=>"No supported MIDI drum mappings found. Native saves can contain just the scheme name. Try the preset or a mapper export.",
        });
    }
    Ok(profiles)
}

fn locations(source: Source, home: &Path) -> Vec<PathBuf> {
    let cfg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let mut roots = Vec::new();
    match source {
        Source::Yarg => {
            let mut parents = vec![
                home.join("AppData/LocalLow/YARC/YARG"),
                cfg.join("unity3d/YARC/YARG"),
                home.join("Library/Application Support/YARC/YARG"),
                home.join("Library/Application Support/unity.YARC.YARG"),
                home.join("Library/Application Support/com.yarg.yarg"),
                home.join("Library/Application Support/com.YARC.YARG"),
            ];
            // Unity has used different bundle identifiers on macOS.
            if cfg!(target_os = "macos") {
                parents.extend(dirs(&home.join("Library/Application Support")).filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with(".yarg"))
                }));
            }
            for root in parents {
                for branch in ["release", "nightly", "stable", "test", ""] {
                    roots.push(root.join(branch).join("profiles/bindings.json"));
                }
            }
        }
        Source::CloneHero => {
            let mut data = vec![
                home.join("Documents/Clone Hero"),
                home.join("OneDrive/Documents/Clone Hero"),
                home.join(".clonehero"),
                home.join("Library/Application Support/com.srylain.CloneHero"),
                home.join("AppData/LocalLow/srylain Inc_/Clone Hero"),
                cfg.join("unity3d/srylain Inc_/Clone Hero"),
            ];
            for var in ["OneDrive", "OneDriveCommercial", "OneDriveConsumer"] {
                if let Some(path) = env::var_os(var) {
                    data.push(PathBuf::from(path).join("Documents/Clone Hero"));
                }
            }
            for root in program_dirs(home) {
                data.push(root.join("Clone Hero/PlayerData"));
            }
            roots.extend(data.into_iter().map(|p| p.join("MIDI Profiles")));
        }
        Source::StageTour => {
            let appdata = env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData/Roaming"));
            roots.push(appdata.join("StageTourDrumMapper/profiles"));
            let scheme = "BepInEx/config/StageTourRebinding/Schemes.json";
            for game in steam_dirs(home) {
                roots.push(game.join("Stage Tour").join(scheme));
            }
            for manager in ["r2modmanPlus-local", "Thunderstore Mod Manager/DataFolder"] {
                for folder in ["StageTour", "STAGE TOUR"] {
                    roots.extend(
                        dirs(&appdata.join(manager).join(folder).join("profiles"))
                            .take(32)
                            .map(|p| p.join(scheme)),
                    );
                }
            }
        }
        Source::PhaseShift => {
            for root in steam_dirs(home).into_iter().chain(program_dirs(home)) {
                for name in ["Phase Shift", "PhaseShift"] {
                    roots.push(root.join(name).join("settings/midi_profiles.ini"));
                }
            }
        }
    }
    roots
}

fn program_dirs(home: &Path) -> Vec<PathBuf> {
    let mut roots = vec![home.to_path_buf(), home.join("Games")];
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(path) = env::var_os(key) {
            roots.push(PathBuf::from(path));
        }
    }
    roots
}
fn steam_dirs(home: &Path) -> Vec<PathBuf> {
    let mut roots = vec![
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
        home.join("Library/Application Support/Steam"),
    ];
    for dir in program_dirs(home) {
        roots.push(dir.join("Steam"));
    }
    // Steam keeps secondary local libraries in the main install's manifest.
    let mut libraries = BTreeSet::new();
    for root in roots {
        if let Ok(vdf) = read(&root.join("steamapps/libraryfolders.vdf")) {
            libraries.extend(steam_libraries(&vdf).take(32));
        }
        libraries.insert(root);
    }
    libraries
        .into_iter()
        .map(|p| p.join("steamapps/common"))
        .collect()
}

pub(super) fn steam_libraries(vdf: &str) -> impl Iterator<Item = PathBuf> + '_ {
    vdf.lines().filter_map(|line| {
        let fields: Vec<_> = line.split('"').collect();
        if fields.len() != 5
            || !fields[0].trim().is_empty()
            || fields[1] != "path"
            || !fields[2].trim().is_empty()
            || !fields[4].trim().is_empty()
        {
            return None;
        }
        let raw = fields[3].replace(r"\\", r"\");
        if raw.starts_with(r"\\") || raw.starts_with("//") {
            return None;
        }
        let path = PathBuf::from(raw);
        path.is_absolute().then_some(path)
    })
}
fn dirs(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
}

pub fn discover(source: Source) -> Vec<Profile> {
    let Some(home) = env::home_dir() else {
        return vec![];
    };
    scan(source, locations(source, &home))
}

pub(super) fn scan(source: Source, roots: Vec<PathBuf>) -> Vec<Profile> {
    let mut files = BTreeSet::new();
    let mut profiles = Vec::new();
    for root in roots {
        if root.is_dir() && matches!(source, Source::CloneHero | Source::StageTour) {
            for entry in fs::read_dir(&root)
                .into_iter()
                .flatten()
                .flatten()
                .take(128)
            {
                let path = entry.path();
                if !entry.file_type().is_ok_and(|t| t.is_file())
                    || entry.file_name().to_string_lossy().starts_with('.')
                {
                    continue;
                }
                let ext = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                // Clone Hero uses device names as filenames, including periods.
                if source == Source::CloneHero || ext == "json" {
                    files.insert(path.canonicalize().unwrap_or(path));
                }
            }
        } else if root.is_file() {
            files.insert(root.canonicalize().unwrap_or(root));
        }
    }
    for path in files.into_iter().take(128) {
        let Ok(mut items) = load(source, &path) else {
            continue;
        };
        if let Some(dir) = path
            .ancestors()
            .nth(2)
            .and_then(Path::file_name)
            .filter(|_| source == Source::Yarg)
        {
            let branch = display_name(&dir.to_string_lossy());
            for item in &mut items {
                item.title = format!("{} · {branch}", item.title);
            }
        }
        profiles.extend(items);
    }
    profiles.sort_by_key(|p| {
        (
            source == Source::Yarg && !p.title.ends_with(" · release"),
            p.title.clone(),
        )
    });
    let mut seen = std::collections::BTreeMap::new();
    for p in &mut profiles {
        let index = seen.entry(p.title.clone()).or_insert(0);
        *index += 1;
        if *index > 1 {
            p.title.push_str(&format!(" ({index})"));
        }
    }
    profiles
}

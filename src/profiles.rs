// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Read-only translation from game-specific drum controls into KitDoctor notes.
//! A profile describes a single layout on one device, never a union of kits.
use crate::model::{Lane, NoteSetup, Settings};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod discovery;
pub use discovery::{discover, load};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Yarg,
    CloneHero,
    PhaseShift,
    StageTour,
}

impl Source {
    pub const ALL: [Self; 4] = [
        Self::Yarg,
        Self::CloneHero,
        Self::PhaseShift,
        Self::StageTour,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Yarg => "YARG",
            Self::CloneHero => "Clone Hero",
            Self::PhaseShift => "Phase Shift",
            Self::StageTour => "Stage Tour",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Yarg => "Choose bindings.json or profiles.json from YARG’s profiles folder.",
            Self::CloneHero => {
                "Choose a file inside Clone Hero’s MIDI Profiles folder. It may have no extension."
            }
            Self::PhaseShift => {
                "Choose settings/midi_profiles.ini from the Phase Shift game folder."
            }
            Self::StageTour => {
                "Choose a StageTourDrumMapper profile or a StageTourRebinding Schemes.json file."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub lane: Lane,
    pub threshold: Option<u8>,
}

#[derive(Debug)]
pub struct Profile {
    pub source: Source,
    pub title: String,
    pub notes: BTreeMap<u8, Binding>,
    pub conflicts: BTreeSet<u8>,
    pub preset: bool,
    pub skipped: usize,
}

fn display_name(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(48)
        .collect()
}

impl Profile {
    fn new(source: Source, title: String) -> Self {
        Self {
            source,
            title,
            notes: BTreeMap::new(),
            conflicts: BTreeSet::new(),
            preset: false,
            skipped: 0,
        }
    }

    // KitDoctor indexes by note, so conflicting channels must not silently
    // overwrite each other. A third duplicate cannot undo a conflict.
    fn add(&mut self, note: Option<u8>, lane: Lane, threshold: Option<u8>) {
        let Some(note) = note.filter(|n| *n < 128) else {
            self.skipped += 1;
            return;
        };
        if self.conflicts.contains(&note) {
            return;
        }
        let binding = Binding { lane, threshold };
        if self
            .notes
            .insert(note, binding)
            .is_some_and(|old| old != binding)
        {
            self.notes.remove(&note);
            self.conflicts.insert(note);
        }
    }

    pub fn apply(&self, settings: &mut Settings, use_thresholds: bool) -> Undo {
        let mut undo = Undo {
            confirmed: settings.bindings_confirmed,
            previous_notes: settings.notes.clone(),
            changes: BTreeMap::new(),
        };
        for (&note, &binding) in &self.notes {
            let setup = settings.notes.entry(note).or_default();
            setup.lane = Some(binding.lane);
            if use_thresholds && binding.threshold.is_some() {
                setup.vel_threshold = binding.threshold;
            }
            undo.changes.insert(note, setup.clone());
        }
        settings.bindings_confirmed = false;
        undo
    }
}

pub struct Undo {
    confirmed: bool,
    previous_notes: BTreeMap<u8, NoteSetup>,
    changes: BTreeMap<u8, NoteSetup>,
}

impl Undo {
    pub fn restore(self, settings: &mut Settings) {
        for (note, imported) in self.changes {
            // Don't discard a subsequent manual edit or a new note from live MIDI.
            if settings.notes.get(&note) != Some(&imported) {
                continue;
            }
            if let Some(old) = self.previous_notes.get(&note) {
                settings.notes.insert(note, old.clone());
            } else {
                settings.notes.remove(&note);
            }
        }
        settings.bindings_confirmed = self.confirmed && settings.notes == self.previous_notes;
    }
}

fn number(v: &Value) -> Option<u8> {
    v.as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| *n <= 127)
}

fn midi_note(control: &str) -> Option<u8> {
    let (device, key) = control.trim_start_matches('/').split_once('/')?;
    if !device.eq_ignore_ascii_case("<MidiDevice>") {
        return None;
    }
    let digits = key.strip_prefix("note")?;
    if digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u8>().ok().filter(|n| *n < 128)
}

fn yarg_lane(mode: &str, key: &str) -> Option<Lane> {
    use Lane::*;
    let key = match mode {
        "FourLaneDrums" => key.strip_prefix("FourDrums."),
        "FiveLaneDrums" => key.strip_prefix("FiveDrums."),
        _ => return None,
    }
    .or_else(|| (key == "Drums.Kick").then_some("Kick"))?;
    Some(match key {
        "Kick" => Kick,
        "RedPad" => Red,
        "YellowPad" => YellowTom,
        "BluePad" => BlueTom,
        "GreenPad" => GreenTom,
        "YellowCymbal" => YellowCym,
        "BlueCymbal" => BlueCym,
        "GreenCymbal" => GreenCym,
        "OrangeCymbal" => Orange,
        _ => return None,
    })
}

fn press_point(value: &Value) -> Option<u8> {
    let normalized = value
        .as_f64()
        .or_else(|| value.as_str()?.replace(',', ".").parse().ok())?;
    (0.0..=1.0)
        .contains(&normalized)
        .then(|| (normalized * 127.).round() as u8)
}

fn yarg(data: &Value, names: &Value) -> Vec<Profile> {
    let mut result = Vec::new();
    let Some(players) = data["Profiles"].as_object() else {
        return result;
    };
    let names: BTreeMap<_, _> = names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some((
                p["Id"].as_str()?.to_ascii_lowercase(),
                display_name(p["Name"].as_str()?),
            ))
        })
        .collect();
    for (index, (id, player)) in players.iter().enumerate() {
        let name = names
            .get(&id.to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Player {}", index + 1));
        for (mode, label) in [("FourLaneDrums", "4-lane"), ("FiveLaneDrums", "5-lane")] {
            let Some(bindings) = player["ModeMappings"][mode]["Bindings"].as_object() else {
                continue;
            };
            let mut devices = BTreeMap::new();
            for (key, mapping) in bindings {
                let Some(lane) = yarg_lane(mode, key) else {
                    continue;
                };
                for control in mapping["Controls"].as_array().into_iter().flatten() {
                    let Some(note) = control["ControlPath"].as_str().and_then(midi_note) else {
                        continue;
                    };
                    let device = control["DeviceIndex"]
                        .as_u64()
                        .map(|n| n.to_string())
                        .or_else(|| control["Device"]["Hash"].as_str().map(String::from))
                        .unwrap_or_default();
                    let p = devices
                        .entry(device)
                        .or_insert_with(|| Profile::new(Source::Yarg, format!("{name} · {label}")));
                    let point = &control["Parameters"]["PressPoint"];
                    // Minis MIDI buttons default to 1/127. YARG omits PressPoint
                    // from bindings.json when the control uses this default.
                    let threshold = if point.is_null() {
                        Some(1)
                    } else {
                        press_point(point)
                    };
                    if threshold.is_none() {
                        p.skipped += 1;
                        continue;
                    }
                    p.add(Some(note), lane, threshold);
                }
            }
            let multiple = devices.len() > 1;
            for (i, mut p) in devices.into_values().enumerate() {
                if multiple {
                    p.title.push_str(&format!(" · MIDI {}", i + 1));
                }
                result.push(p);
            }
        }
    }
    result
}

// Clone Hero writes small extensionless block-style YAML files. Only consume the
// named Mappings sequences. Never let a menu entry inherit a previous lane.
fn clone_hero(text: &str, filename: &str) -> Profile {
    use Lane::*;
    let mut p = Profile::new(Source::CloneHero, display_name(filename));
    let mut mappings = false;
    let mut lane = None;
    let mut pending = None;
    let flush = |p: &mut Profile, pending: &mut Option<(Option<u8>, Lane, Option<u8>)>| {
        if let Some((note, lane, velocity)) = pending.take() {
            p.add(note, lane, velocity);
        }
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !raw.starts_with(char::is_whitespace) {
            flush(&mut p, &mut pending);
            mappings = line == "Mappings:";
            lane = None;
            if let Some(device) = line.strip_prefix("DeviceName:") {
                let device = display_name(device.trim().trim_matches(['\'', '"']));
                if !device.is_empty() {
                    p.title = device;
                }
            }
            continue;
        }
        if !mappings {
            continue;
        }
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let val = val.trim();
        match key {
            "- NoteNumber" => {
                flush(&mut p, &mut pending);
                if let Some(l) = lane {
                    pending = Some((val.parse().ok(), l, None));
                }
            }
            "Velocity" => {
                if let Some((note, _, velocity)) = &mut pending {
                    *velocity = val.parse::<u8>().ok().filter(|v| *v <= 127);
                    if velocity.is_none() {
                        *note = None;
                    }
                }
            }
            "OverHitThreshold" => {}
            _ if val.is_empty() || val == "[]" => {
                flush(&mut p, &mut pending);
                lane = match key.trim_matches(['\'', '"']) {
                    "Red Pad" => Some(Red),
                    "Yellow Pad" => Some(YellowTom),
                    "Blue Pad" => Some(BlueTom),
                    "Green Pad" => Some(GreenTom),
                    "Kick Pad" | "Kick" => Some(Kick),
                    "Yellow Cymbal" => Some(YellowCym),
                    "Blue Cymbal" => Some(BlueCym),
                    "Green Cymbal" => Some(GreenCym),
                    "Orange Cymbal" | "Orange Pad" => Some(Orange),
                    _ => None,
                };
            }
            _ => {}
        }
    }
    flush(&mut p, &mut pending);
    p
}

fn phase_shift(input: &str) -> Result<Vec<Profile>, &'static str> {
    // Despite the .ini suffix, Phase Shift stores consecutive DEVICE XML blocks.
    use quick_xml::events::Event;
    use Lane::*;
    let mut reader = quick_xml::Reader::from_str(input);
    let mut result = Vec::new();
    let mut current = None;
    let mut drums = false;
    let mut buttons = false;
    let invalid = "Couldn’t read the Phase Shift device list.";
    loop {
        match reader.read_event().map_err(|_| invalid)? {
            Event::Start(e) if e.name().as_ref() == b"DEVICE" => {
                if current.is_some() {
                    return Err(invalid);
                }
                current = Some(Profile::new(
                    Source::PhaseShift,
                    format!("Drum kit {}", result.len() + 1),
                ));
                drums = false;
            }
            Event::Start(e) if current.is_some() => {
                let p = current.as_mut().unwrap();
                match e.name().as_ref() {
                    b"NAME" | b"TYPE" => {
                        let text = reader.read_text(e.name()).map_err(|_| invalid)?;
                        let value = text.decode().map_err(|_| invalid)?;
                        if e.name().as_ref() == b"TYPE" {
                            drums = matches!(value.trim(), "0" | "5");
                        } else if !value.trim().is_empty() {
                            p.title = display_name(
                                &quick_xml::escape::unescape(&value).map_err(|_| invalid)?,
                            );
                        }
                    }
                    b"BUTTONS" => buttons = true,
                    key if buttons => {
                        let lane = match key {
                            b"RED" | b"RIM" => Red,
                            b"BASS" => Kick,
                            b"YELLOW_TOM" => YellowTom,
                            b"BLUE_TOM" => BlueTom,
                            b"GREEN_TOM" => GreenTom,
                            b"YELLOW" | b"YELLOW_C" | b"YELLOW_O" | b"YELLOW_S" => YellowCym,
                            b"BLUE" => BlueCym,
                            b"GREEN" => GreenCym,
                            b"ORANGE" => Orange,
                            _ => continue,
                        };
                        // MIDI note, channel and note-off value. Note-off is not a velocity gate.
                        let text = reader.read_text(e.name()).map_err(|_| invalid)?;
                        let value = text.decode().map_err(|_| invalid)?;
                        let note = value.split(',').next().and_then(|n| n.trim().parse().ok());
                        p.add(note, lane, None);
                    }
                    _ => {}
                }
            }
            Event::End(e) if e.name().as_ref() == b"BUTTONS" => buttons = false,
            Event::End(e) if e.name().as_ref() == b"DEVICE" => {
                if let Some(p) = current.take() {
                    if drums {
                        result.push(p);
                    }
                }
                buttons = false;
            }
            Event::DocType(_) => return Err(invalid),
            Event::Eof => break,
            _ => {}
        }
    }
    if current.is_some() {
        return Err(invalid);
    }
    Ok(result)
}

pub fn stage_preset() -> Profile {
    use Lane::*;
    let mut p = Profile::new(
        Source::StageTour,
        "Steam & Xbox PC · Standard MIDI preset".into(),
    );
    p.preset = true;
    for (n, lane) in [
        (36, Kick),
        (38, Red),
        (42, YellowCym),
        (48, YellowTom),
        (45, BlueTom),
        (41, GreenTom),
        (51, BlueCym),
        (49, GreenCym),
    ] {
        p.add(Some(n), lane, None);
    }
    p
}

fn stage_tour(data: &Value) -> Vec<Profile> {
    use Lane::*;
    let mut result = Vec::new();
    if let Some(pads) = data["Pads"].as_array() {
        let name = display_name(data["Name"].as_str().unwrap_or("Kit"));
        let mut profile = Profile::new(Source::StageTour, format!("{name} · DrumMapper"));
        for pad in pads {
            let lane = match pad["Id"].as_str().unwrap_or_default() {
                "Kick" => Kick,
                "Snare" => Red,
                "HiHat" => YellowCym,
                "Tom1" => YellowTom,
                "Tom2" => BlueTom,
                "FloorTom" => GreenTom,
                "Ride" => BlueCym,
                "Crash" => GreenCym,
                _ => continue,
            };
            for input in pad["Mappings"].as_array().into_iter().flatten() {
                let threshold = number(&input["Threshold"]);
                if !input["Threshold"].is_null() && threshold.is_none() {
                    profile.skipped += 1;
                    continue;
                }
                profile.add(number(&input["InputNote"]), lane, threshold);
            }
        }
        result.push(profile);
    }
    for scheme in data.as_array().into_iter().flatten() {
        let Some(actions) = scheme["Actions"].as_object() else {
            continue;
        };
        let name = display_name(scheme["Name"].as_str().unwrap_or("Kit"));
        let mut profile = Profile::new(Source::StageTour, format!("{name} · Rebinding"));
        for (key, strokes) in actions {
            let Some((group, action)) = key.split_once('/') else {
                continue;
            };
            if !group.eq_ignore_ascii_case("drums") {
                continue;
            }
            let lane = match action.to_ascii_lowercase().as_str() {
                "kick" | "kick1" | "kick2" | "bass" | "kickdrum" => Kick,
                "red" | "redpad" | "reddrum" | "snare" => Red,
                "yellow" | "yellowpad" | "yellowdrum" | "yellowtom" => YellowTom,
                "blue" | "bluepad" | "bluedrum" | "bluetom" => BlueTom,
                "green" | "greenpad" | "greendrum" | "greentom" => GreenTom,
                "yellowcymbal" => YellowCym,
                "bluecymbal" => BlueCym,
                "greencymbal" => GreenCym,
                _ => continue,
            };
            for stroke in strokes.as_array().into_iter().flatten() {
                if let Some(note) = stroke["Path"].as_str().and_then(midi_note) {
                    profile.add(Some(note), lane, None);
                }
            }
        }
        result.push(profile);
    }
    result
}

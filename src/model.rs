// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Core data types: recorded MIDI events, drum hits, lanes, and user settings.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum EvKind {
    NoteOn,
    NoteOff,
    /// Control change (hi-hat pedal position is usually CC 4)
    Cc,
    /// Polyphonic aftertouch (cymbal chokes)
    PolyAt,
    Other,
}

/// One raw MIDI message as captured.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MidiEv {
    /// Milliseconds since Record was pressed.
    pub t_ms: f64,
    pub kind: EvKind,
    pub ch: u8,
    pub d1: u8,
    pub d2: u8,
}

impl MidiEv {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_bytes(t_ms: f64, msg: &[u8]) -> Option<MidiEv> {
        let status = *msg.first()?;
        if !(0x80..0xF0).contains(&status) {
            return None; // running status / system messages (clock, active sensing) are ignored
        }
        let ch = status & 0x0F;
        let d1 = msg.get(1).copied().unwrap_or(0);
        let d2 = msg.get(2).copied().unwrap_or(0);
        let kind = match status & 0xF0 {
            0x90 if d2 > 0 => EvKind::NoteOn,
            0x90 | 0x80 => EvKind::NoteOff,
            0xA0 => EvKind::PolyAt,
            0xB0 => EvKind::Cc,
            _ => EvKind::Other,
        };
        Some(MidiEv {
            t_ms,
            kind,
            ch,
            d1,
            d2,
        })
    }
}

/// A drum hit = a Note On with velocity > 0.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Hit {
    pub t_ms: f64,
    pub note: u8,
    pub vel: u8,
    pub ch: u8,
}

/// Game lanes. Pro Drums distinguishes cymbal vs tom on yellow/blue/green.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lane {
    Kick,
    Red,
    YellowCym,
    YellowTom,
    BlueCym,
    BlueTom,
    GreenCym,
    GreenTom,
    Orange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Color {
    Kick,
    Red,
    Yellow,
    Blue,
    Orange,
    Green,
}

impl Lane {
    pub const ALL: [Lane; 9] = [
        Lane::Kick,
        Lane::Red,
        Lane::YellowCym,
        Lane::YellowTom,
        Lane::BlueCym,
        Lane::BlueTom,
        Lane::GreenCym,
        Lane::GreenTom,
        Lane::Orange,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Lane::Kick => "Kick",
            Lane::Red => "Red (snare)",
            Lane::YellowCym => "Yellow cymbal",
            Lane::YellowTom => "Yellow tom",
            Lane::BlueCym => "Blue cymbal",
            Lane::BlueTom => "Blue tom",
            Lane::GreenCym => "Green cymbal",
            Lane::GreenTom => "Green tom",
            Lane::Orange => "Orange (5-lane)",
        }
    }
    pub fn color(self) -> Color {
        match self {
            Lane::Kick => Color::Kick,
            Lane::Red => Color::Red,
            Lane::YellowCym | Lane::YellowTom => Color::Yellow,
            Lane::BlueCym | Lane::BlueTom => Color::Blue,
            Lane::GreenCym | Lane::GreenTom => Color::Green,
            Lane::Orange => Color::Orange,
        }
    }
    pub fn is_cymbal(self) -> bool {
        matches!(
            self,
            Lane::YellowCym | Lane::BlueCym | Lane::GreenCym | Lane::Orange
        )
    }
}

impl Color {
    pub fn name(self) -> &'static str {
        match self {
            Color::Kick => "Kick",
            Color::Red => "Red",
            Color::Yellow => "Yellow",
            Color::Blue => "Blue",
            Color::Orange => "Orange",
            Color::Green => "Green",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Brand {
    Generic,
    Roland,
    Alesis,
    Yamaha,
    Simmons,
}

impl Brand {
    pub const ALL: [Brand; 5] = [
        Brand::Generic,
        Brand::Roland,
        Brand::Alesis,
        Brand::Yamaha,
        Brand::Simmons,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Brand::Generic => "Other / not sure",
            Brand::Roland => "Roland (TD series)",
            Brand::Alesis => "Alesis (Nitro, Surge, Strike...)",
            Brand::Yamaha => "Yamaha (DTX)",
            Brand::Simmons => "Simmons / Donner / Millenium",
        }
    }
}

/// What the user told us about one MIDI note.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct NoteSetup {
    /// None = not bound in the game.
    pub lane: Option<Lane>,
    /// Per-note override of the game's velocity threshold.
    pub vel_threshold: Option<u8>,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Game {
    #[default]
    Custom,
    CloneHero,
    Yarg,
    StageTour,
}

impl Game {
    pub const ALL: [Game; 4] = [Self::Custom, Self::CloneHero, Self::Yarg, Self::StageTour];
    pub fn name(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::CloneHero => "Clone Hero",
            Self::Yarg => "YARG",
            Self::StageTour => "Stage Tour",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Custom => "Adjust both limits for your game or practice mode.",
            Self::CloneHero => {
                "Estimate only. Precision mode and closely spaced notes can narrow the window."
            }
            Self::Yarg => "Based on the default YARG drum preset. Check your engine settings.",
            Self::StageTour => {
                "Judgements mode estimate. Turn off Pro drums for four pads and kick."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitWindow {
    pub early: f64,
    pub late: f64,
}

impl HitWindow {
    pub fn limit(self, delta: f64) -> f64 {
        if delta < 0. {
            self.early
        } else {
            self.late
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub dark_mode: bool,
    pub reduce_motion: bool,
    pub brand: Brand,
    /// Velocity below this is ignored by the game (Clone Hero MIDI config). 0 = off.
    pub game_vel_threshold: u8,
    /// Same note re-firing faster than this = double trigger.
    pub retrigger_ms: f64,
    /// Two zones of the same pad within this = one hit sent twice.
    pub zone_double_ms: f64,
    /// A weak hit on another pad within this after a strong hit = crosstalk candidate.
    pub crosstalk_ms: f64,
    /// Crosstalk victim must be at most this fraction of the source velocity.
    pub crosstalk_ratio: f64,
    pub game: Game,
    pub windows: BTreeMap<Game, HitWindow>,
    /// Retain the symmetric window from older preferences for Custom.
    pub hit_window_ms: f64,
    pub song_speed_pct: f64,
    pub pro_drums: bool,
    pub double_kick: bool,
    /// User confirmed the lane bindings below match the game.
    pub bindings_confirmed: bool,
    pub notes: BTreeMap<u8, NoteSetup>,
    pub midi_in: String,
    pub midi_thru: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dark_mode: true,
            reduce_motion: false,
            brand: Brand::Generic,
            game_vel_threshold: 0,
            retrigger_ms: 35.0,
            zone_double_ms: 15.0,
            crosstalk_ms: 25.0,
            crosstalk_ratio: 0.45,
            game: Game::Custom,
            windows: BTreeMap::new(),
            hit_window_ms: 80.0,
            song_speed_pct: 100.0,
            pro_drums: true,
            double_kick: false,
            bindings_confirmed: false,
            notes: BTreeMap::new(),
            midi_in: String::new(),
            midi_thru: String::new(),
        }
    }
}

impl Settings {
    pub fn window(&self) -> HitWindow {
        let base = match self.game {
            Game::Custom => self.hit_window_ms,
            Game::CloneHero | Game::Yarg | Game::StageTour => 70.,
        };
        let w = self.windows.get(&self.game).copied().unwrap_or(HitWindow {
            early: base,
            late: base,
        });
        HitWindow {
            early: w.early.clamp(10., 250.),
            late: w.late.clamp(10., 250.),
        }
    }
    /// Lane for a note: the user's choice if they set one, otherwise our best guess.
    pub fn lane_of(&self, note: u8) -> Option<Lane> {
        match self.notes.get(&note) {
            Some(n) => n.lane,
            None => crate::drummap::info(note).default_lane,
        }
    }
    pub fn threshold_of(&self, note: u8) -> u8 {
        self.notes
            .get(&note)
            .and_then(|n| n.vel_threshold)
            .unwrap_or(self.game_vel_threshold)
    }
    pub fn label_of(&self, note: u8) -> String {
        match self.notes.get(&note) {
            Some(n) if !n.label.trim().is_empty() => format!("{} ({})", n.label.trim(), note),
            _ => format!("{} ({})", crate::drummap::info(note).name, note),
        }
    }
    /// Make sure every note we've seen has an explicit entry (seeded from the guess).
    pub fn ensure_note(&mut self, note: u8) -> bool {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.notes.entry(note) {
            slot.insert(NoteSetup {
                lane: crate::drummap::info(note).default_lane,
                ..Default::default()
            });
            return true;
        }
        false
    }

    pub fn observe_note(&mut self, note: u8) {
        if self.ensure_note(note) {
            self.bindings_confirmed = false;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Recording {
    pub device: String,
    pub created_unix: u64,
    /// Duration through Stop, including silence after a missed final note.
    #[serde(default)]
    pub elapsed_ms: f64,
    pub events: Vec<MidiEv>,
}

impl Recording {
    pub fn hits(&self) -> Vec<Hit> {
        let mut h: Vec<Hit> = self
            .events
            .iter()
            .filter(|e| e.kind == EvKind::NoteOn)
            .map(|e| Hit {
                t_ms: e.t_ms,
                note: e.d1,
                vel: e.d2,
                ch: e.ch,
            })
            .collect();
        h.sort_by(|a, b| a.t_ms.total_cmp(&b.t_ms));
        h
    }
    pub fn duration_ms(&self) -> f64 {
        self.elapsed_ms
            .max(self.events.last().map(|e| e.t_ms).unwrap_or(0.0))
    }
}

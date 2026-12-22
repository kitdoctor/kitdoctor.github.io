// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Names for drum MIDI notes. Based on General MIDI plus the extra zone notes
//! that Roland-style modules send (rim/edge/bell). Most Alesis, Yamaha and
//! Simmons modules use the same core numbers; anything else shows as "Note N".

use crate::model::Lane;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Pad {
    Kick,
    Snare,
    HiHat,
    HiHatPedal,
    Tom1,
    Tom2,
    Tom3,
    Tom4,
    Crash1,
    Crash2,
    Ride,
    Unknown,
}

impl Pad {
    pub fn name(self) -> &'static str {
        match self {
            Pad::Kick => "Kick",
            Pad::Snare => "Snare",
            Pad::HiHat => "Hi-hat",
            Pad::HiHatPedal => "Hi-hat pedal",
            Pad::Tom1 => "Tom 1",
            Pad::Tom2 => "Tom 2",
            Pad::Tom3 => "Floor tom",
            Pad::Tom4 => "Floor tom 2",
            Pad::Crash1 => "Crash 1",
            Pad::Crash2 => "Crash 2",
            Pad::Ride => "Ride",
            Pad::Unknown => "Unknown pad",
        }
    }
    pub fn is_cymbal(self) -> bool {
        matches!(self, Pad::HiHat | Pad::Crash1 | Pad::Crash2 | Pad::Ride)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NoteInfo {
    pub name: &'static str,
    pub pad: Pad,
    #[allow(dead_code)]
    pub zone: &'static str,
    pub default_lane: Option<Lane>,
}

pub fn info(note: u8) -> NoteInfo {
    use Lane::*;
    let (name, pad, zone, lane) = match note {
        35 => ("Kick (alt)", Pad::Kick, "head", Some(Kick)),
        36 => ("Kick", Pad::Kick, "head", Some(Kick)),
        37 => ("Snare cross-stick", Pad::Snare, "cross-stick", Some(Red)),
        38 => ("Snare head", Pad::Snare, "head", Some(Red)),
        40 => ("Snare rim", Pad::Snare, "rim", Some(Red)),
        39 => ("Snare (alt / clap)", Pad::Snare, "alt", Some(Red)),
        48 => ("Tom 1 head", Pad::Tom1, "head", Some(YellowTom)),
        50 => ("Tom 1 rim", Pad::Tom1, "rim", Some(YellowTom)),
        45 => ("Tom 2 head", Pad::Tom2, "head", Some(BlueTom)),
        47 => ("Tom 2 rim", Pad::Tom2, "rim", Some(BlueTom)),
        43 => ("Floor tom head", Pad::Tom3, "head", Some(GreenTom)),
        58 => ("Floor tom rim", Pad::Tom3, "rim", Some(GreenTom)),
        41 => ("Floor tom 2 head", Pad::Tom4, "head", Some(GreenTom)),
        42 => (
            "Hi-hat closed (bow)",
            Pad::HiHat,
            "closed bow",
            Some(YellowCym),
        ),
        22 => (
            "Hi-hat closed (edge)",
            Pad::HiHat,
            "closed edge",
            Some(YellowCym),
        ),
        46 => ("Hi-hat open (bow)", Pad::HiHat, "open bow", Some(YellowCym)),
        26 => (
            "Hi-hat open (edge)",
            Pad::HiHat,
            "open edge",
            Some(YellowCym),
        ),
        44 => ("Hi-hat pedal chick", Pad::HiHatPedal, "pedal", None),
        49 => ("Crash 1 (bow)", Pad::Crash1, "bow", Some(GreenCym)),
        55 => ("Crash 1 (edge)", Pad::Crash1, "edge", Some(GreenCym)),
        57 => ("Crash 2 (bow)", Pad::Crash2, "bow", Some(GreenCym)),
        52 => ("Crash 2 (edge)", Pad::Crash2, "edge", Some(GreenCym)),
        51 => ("Ride (bow)", Pad::Ride, "bow", Some(BlueCym)),
        59 => ("Ride (edge)", Pad::Ride, "edge", Some(BlueCym)),
        53 => ("Ride (bell)", Pad::Ride, "bell", Some(BlueCym)),
        _ => ("Unknown note", Pad::Unknown, "", None),
    };
    NoteInfo {
        name,
        pad,
        zone,
        default_lane: lane,
    }
}

/// Group key used to decide "same physical pad". Unknown notes are their own pad.
pub fn pad_key(note: u8) -> (Pad, u8) {
    let p = info(note).pad;
    if p == Pad::Unknown {
        (p, note)
    } else {
        (p, 0)
    }
}

pub fn pad_name(note: u8) -> String {
    let i = info(note);
    if i.pad == Pad::Unknown {
        format!("Pad sending note {note}")
    } else {
        i.pad.name().to_string()
    }
}

/// Brand-specific names for the module settings we recommend changing.
pub struct Terms {
    pub sensitivity: &'static str,
    pub threshold: &'static str,
    pub retrigger: &'static str,
    pub mask: Option<&'static str>,
    pub crosstalk: &'static str,
    pub rim: &'static str,
    pub curve: &'static str,
    pub soft_curve: &'static str,
}

pub fn terms(b: crate::model::Brand) -> Terms {
    use crate::model::Brand::*;
    match b {
        Roland => Terms {
            sensitivity: "Sensitivity",
            threshold: "Threshold",
            retrigger: "Retrig Cancel",
            mask: Some("Mask Time"),
            crosstalk: "Xtalk Cancel",
            rim: "Rim Gain / Rim Sens",
            curve: "Curve",
            soft_curve: "LOG1/LOG2 or LOUD1",
        },
        Alesis => Terms {
            sensitivity: "Sensitivity (Sens)",
            threshold: "Threshold",
            retrigger: "Retrigger (Rtrg)",
            mask: None,
            crosstalk: "Crosstalk (Xtalk)",
            rim: "Rim Sensitivity",
            curve: "Curve",
            soft_curve: "a 'loud'/log-style curve",
        },
        Yamaha => Terms {
            sensitivity: "Gain / Input Gain",
            threshold: "Min Level",
            retrigger: "Self Rejection / Rejection Time",
            mask: None,
            crosstalk: "Rejection (crosstalk rejection from other pads)",
            rim: "Rim Gain",
            curve: "Velocity Curve",
            soft_curve: "a 'loud'/log-style curve",
        },
        Simmons | Generic => Terms {
            sensitivity: "Sensitivity",
            threshold: "Threshold",
            retrigger: "Retrigger / Mask time / Scan time",
            mask: None,
            crosstalk: "Crosstalk (Xtalk)",
            rim: "Rim/edge sensitivity",
            curve: "Velocity curve",
            soft_curve: "a 'loud'/log-style curve that lifts soft hits",
        },
    }
}

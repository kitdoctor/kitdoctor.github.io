// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Load drum charts (Clone Hero notes.chart / Rock Band-style notes.mid) and
//! compare a recording against them.

use crate::analysis::{Analysis, Flag};
use crate::model::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Expert,
    Hard,
    Medium,
    Easy,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Expert,
        Difficulty::Hard,
        Difficulty::Medium,
        Difficulty::Easy,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Expert => "Expert",
            Difficulty::Hard => "Hard",
            Difficulty::Medium => "Medium",
            Difficulty::Easy => "Easy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gem {
    pub t_ms: f64,
    pub lane: Lane,
    pub double_kick: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Chart {
    pub title: String,
    pub gems: Vec<Gem>,
    pub five_lane: bool,
}

// ---------------------------------------------------------------- tempo map

// Precompute elapsed time at tempo boundaries. Random tick lookups need one binary search.
struct TempoMap(Vec<(u64, f64, f64)>);
impl TempoMap {
    fn new(res: f64, mut changes: Vec<(u64, f64)>) -> Result<Self, String> {
        if !res.is_finite() || res <= 0. {
            return Err("Invalid chart resolution".into());
        }
        changes.sort_by_key(|v| v.0);
        let mut segments = vec![(0, 0., 500. / res)];
        for (tick, tempo) in changes {
            let &(prev, elapsed, rate) = segments.last().unwrap();
            segments.push((
                tick,
                elapsed + (tick - prev) as f64 * rate,
                tempo / (res * 1000.),
            ));
        }
        Ok(Self(segments))
    }
    fn ms(&self, tick: u64) -> f64 {
        let i = self.0.partition_point(|v| v.0 <= tick);
        let (prev, elapsed, rate) = self.0[i - 1];
        elapsed + (tick - prev) as f64 * rate
    }
}

// ---------------------------------------------------------------- .chart

pub fn parse_dot_chart(text: &str, diff: Difficulty) -> Result<Chart, String> {
    let mut section = String::new();
    let mut res = 192.0;
    let mut tempos: Vec<(u64, f64)> = Vec::new();
    let mut raw: Vec<(u64, u32)> = Vec::new();
    let mut title = String::new();
    let want = format!("{}Drums", diff.name());
    for line in text.lines() {
        let l = line.trim().trim_start_matches('\u{feff}');
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].to_string();
            continue;
        }
        let Some((k, v)) = l.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match section.as_str() {
            "Song" => {
                if k == "Resolution" {
                    res = v.parse().map_err(|_| "bad Resolution")?;
                } else if k == "Name" {
                    title = v.trim_matches('"').to_string();
                }
            }
            "SyncTrack" => {
                let mut p = v.split_whitespace();
                if p.next() == Some("B") {
                    let mbpm: f64 = p.next().and_then(|x| x.parse().ok()).ok_or("bad tempo")?;
                    if mbpm > 0.0 {
                        tempos.push((k.parse().map_err(|_| "bad tick")?, 60_000_000_000.0 / mbpm));
                    }
                }
            }
            s if s == want => {
                let mut p = v.split_whitespace();
                if p.next() == Some("N") {
                    let n: u32 = p.next().and_then(|x| x.parse().ok()).ok_or("bad note")?;
                    raw.push((k.parse().map_err(|_| "bad tick")?, n));
                }
            }
            _ => {}
        }
    }
    if raw.is_empty() {
        return Err(format!("No [{want}] section found in this chart."));
    }
    let tm = TempoMap::new(res, tempos)?;
    let five_lane = raw.iter().any(|&(_, n)| n == 5);
    let mut cym_at: HashMap<(u64, u32), bool> = HashMap::new();
    for &(t, n) in &raw {
        if (66..=68).contains(&n) {
            cym_at.insert((t, n - 64), true); // 66->2 yellow, 67->3 blue, 68->4 green
        }
    }
    let mut gems = Vec::new();
    for &(t, n) in &raw {
        let (lane, dk) = match (n, five_lane) {
            (0, _) => (Lane::Kick, false),
            (32, _) => (Lane::Kick, true),
            (1, _) => (Lane::Red, false),
            (2, false) => (
                if cym_at.contains_key(&(t, 2)) {
                    Lane::YellowCym
                } else {
                    Lane::YellowTom
                },
                false,
            ),
            (3, false) => (
                if cym_at.contains_key(&(t, 3)) {
                    Lane::BlueCym
                } else {
                    Lane::BlueTom
                },
                false,
            ),
            (4, false) => (
                if cym_at.contains_key(&(t, 4)) {
                    Lane::GreenCym
                } else {
                    Lane::GreenTom
                },
                false,
            ),
            (2, true) => (Lane::YellowCym, false),
            (3, true) => (Lane::BlueTom, false),
            (4, true) => (Lane::Orange, false),
            (5, true) => (Lane::GreenTom, false),
            _ => continue,
        };
        gems.push(Gem {
            t_ms: tm.ms(t),
            lane,
            double_kick: dk,
        });
    }
    gems.sort_by(|a, b| a.t_ms.total_cmp(&b.t_ms));
    Ok(Chart {
        title,
        gems,
        five_lane,
    })
}

// ---------------------------------------------------------------- .mid

#[cfg(not(target_arch = "wasm32"))]
pub fn parse_mid(bytes: &[u8], diff: Difficulty) -> Result<Chart, String> {
    use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
    let smf = Smf::parse(bytes).map_err(|e| format!("Couldn't read MIDI file: {e}"))?;
    let res = match smf.header.timing {
        Timing::Metrical(t) => t.as_int() as f64,
        _ => return Err("SMPTE-timed MIDI files aren't supported".into()),
    };
    let mut tempos = Vec::new();
    let mut drum_track = None;
    for (ti, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for ev in track {
            tick += ev.delta.as_int() as u64;
            match ev.kind {
                TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                    tempos.push((tick, t.as_int() as f64))
                }
                TrackEventKind::Meta(MetaMessage::TrackName(n)) => {
                    let name = String::from_utf8_lossy(n).trim().to_uppercase();
                    if name == "PART DRUMS" && drum_track.is_none() {
                        drum_track = Some(ti);
                    }
                }
                _ => {}
            }
        }
    }
    let ti = drum_track.ok_or("No 'PART DRUMS' track in this MIDI file.")?;
    let tm = TempoMap::new(res, tempos)?;
    let base: u8 = match diff {
        Difficulty::Expert => 96,
        Difficulty::Hard => 84,
        Difficulty::Medium => 72,
        Difficulty::Easy => 60,
    };
    // collect gems and tom-marker ranges
    let mut tick = 0u64;
    let mut notes: Vec<(u64, u8)> = Vec::new();
    let mut tom_open: HashMap<u8, u64> = HashMap::new();
    let mut tom_ranges: [Vec<(u64, u64)>; 3] = Default::default();
    for ev in &smf.tracks[ti] {
        tick += ev.delta.as_int() as u64;
        if let TrackEventKind::Midi { message, .. } = ev.kind {
            let (key, on) = match message {
                MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int() > 0),
                MidiMessage::NoteOff { key, .. } => (key.as_int(), false),
                _ => continue,
            };
            if (110..=112).contains(&key) {
                if on {
                    tom_open.insert(key, tick);
                } else if let Some(st) = tom_open.remove(&key) {
                    tom_ranges[(key - 110) as usize].push((st, tick));
                }
            } else if on {
                notes.push((tick, key));
            }
        }
    }
    let is_tom = |marker: u8, t: u64| {
        let ranges = &tom_ranges[(marker - 110) as usize];
        let i = ranges.partition_point(|r| r.1 <= t);
        ranges.get(i).is_some_and(|r| r.0 <= t)
    };
    let mut gems = Vec::new();
    for (t, key) in notes {
        let lane = if key == 95 && diff == Difficulty::Expert {
            gems.push(Gem {
                t_ms: tm.ms(t),
                lane: Lane::Kick,
                double_kick: true,
            });
            continue;
        } else if key == base {
            Lane::Kick
        } else if key == base + 1 {
            Lane::Red
        } else if key == base + 2 {
            if is_tom(110, t) {
                Lane::YellowTom
            } else {
                Lane::YellowCym
            }
        } else if key == base + 3 {
            if is_tom(111, t) {
                Lane::BlueTom
            } else {
                Lane::BlueCym
            }
        } else if key == base + 4 {
            if is_tom(112, t) {
                Lane::GreenTom
            } else {
                Lane::GreenCym
            }
        } else {
            continue;
        };
        gems.push(Gem {
            t_ms: tm.ms(t),
            lane,
            double_kick: false,
        });
    }
    if gems.is_empty() {
        return Err(format!("No {} drum notes in this MIDI file.", diff.name()));
    }
    gems.sort_by(|a, b| a.t_ms.total_cmp(&b.t_ms));
    Ok(Chart {
        title: String::new(),
        gems,
        five_lane: false,
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load(path: &std::path::Path, diff: Difficulty) -> Result<Chart, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut chart = if ext == "mid" || ext == "midi" {
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        parse_mid(&b, diff)?
    } else {
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        parse_dot_chart(&String::from_utf8_lossy(&b), diff)?
    };
    if chart.title.is_empty() {
        // song.ini sits next to the chart in Clone Hero song folders
        if let Some(dir) = path.parent() {
            if let Ok(ini) = std::fs::read_to_string(dir.join("song.ini")) {
                for l in ini.lines() {
                    if let Some((k, v)) = l.split_once('=') {
                        if k.trim().eq_ignore_ascii_case("name") {
                            chart.title = v.trim().to_string();
                        }
                    }
                }
            }
            if chart.title.is_empty() {
                chart.title = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
            }
        }
    }
    Ok(chart)
}

// ---------------------------------------------------------------- compare

#[derive(Clone, Debug, PartialEq)]
pub enum MissReason {
    /// Hit a zone that isn't bound in game.
    Unbound {
        note: u8,
    },
    /// Hit the right lane, but under the game's velocity threshold.
    TooSoft {
        note: u8,
        vel: u8,
    },
    /// Hit something else in the window (could be you, could be a mis-mapped pad).
    OtherLane {
        note: u8,
    },
    Timing {
        delta_ms: f64,
    },
    /// No eligible stroke nearby.
    NothingTriggered,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExtraReason {
    DoubleTrigger,
    ZoneDouble,
    Crosstalk,
    Extra,
}

#[derive(Clone, Debug, Default)]
pub struct Compare {
    pub offset_ms: f64,
    pub excluded_hits: usize,
    #[cfg(not(target_arch = "wasm32"))]
    pub manual: bool,
    pub timing_ms: Vec<Option<f64>>,
    /// Index into the in-range analysis and the most likely playing error.
    pub mistakes: Vec<(usize, Mistake)>,
    pub gems_considered: usize,
    pub hit: usize,
    pub misses: Vec<(Gem, MissReason)>,
    /// (index into analysis.hits, reason)
    pub extras: Vec<(usize, ExtraReason)>,
    pub mean_err_ms: f64,
    pub sd_err_ms: f64,
    /// Gem times shifted into recording time (for drawing).
    pub gem_times: Vec<(f64, Lane, bool)>,
    pub span_ms: (f64, f64),
}

fn lane_match(a: Lane, b: Lane, pro: bool) -> bool {
    if pro {
        a == b
    } else {
        a.color() == b.color()
    }
}

mod scoring;
pub use scoring::{compare, Mistake};

impl Compare {
    pub fn mistake_at(&self, hit: usize) -> Option<Mistake> {
        self.mistakes
            .binary_search_by_key(&hit, |m| m.0)
            .ok()
            .map(|i| self.mistakes[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "timing check for local release builds"]
    fn long_song_timing() {
        let mut chart = Chart::default();
        let mut rec = Recording::default();
        for i in 0..5000u32 {
            let (lane, note) = [
                (Lane::Kick, 36),
                (Lane::Red, 38),
                (Lane::YellowCym, 42),
                (Lane::YellowCym, 42),
                (Lane::BlueCym, 51),
            ][(i % 5) as usize];
            let t_ms = 125. * i as f64;
            chart.gems.push(Gem {
                lane,
                t_ms,
                double_kick: false,
            });
            rec.events.push(MidiEv {
                t_ms: 2300. + t_ms + (i % 17) as f64 - 8.,
                kind: EvKind::NoteOn,
                ch: 9,
                d1: note,
                d2: 94,
            });
        }
        let s = Settings::default();
        let mut times = Vec::new();
        for _ in 0..7 {
            let start = std::time::Instant::now();
            let (_, c) = compare(&chart, &rec, &s, None).unwrap();
            times.push(start.elapsed());
            assert_eq!(c.hit, 5000);
        }
        times.sort();
        eprintln!("5000 hits + chart, median of 7: {:?}", times[3]);
    }

    const CHART: &str = r#"[Song]
{
  Name = "Test Song"
  Resolution = 192
}
[SyncTrack]
{
  0 = TS 4
  0 = B 120000
  768 = B 240000
}
[ExpertDrums]
{
  0 = N 0 0
  0 = N 2 0
  0 = N 66 0
  192 = N 1 0
  384 = N 2 0
  576 = N 1 0
  768 = N 0 0
  864 = N 1 0
  960 = N 3 0
}
"#;

    #[test]
    fn chart_tempo_and_cymbals() {
        let c = parse_dot_chart(CHART, Difficulty::Expert).unwrap();
        assert_eq!(c.gems.len(), 8);
        assert_eq!(c.title, "Test Song");
        // tick 768 @120bpm = 2000ms; tick 864 = 2000 + 96 ticks @240bpm = 2125ms
        let at = |t: f64| c.gems.iter().filter(|g| (g.t_ms - t).abs() < 0.5).count();
        assert_eq!(at(2000.0), 1);
        assert_eq!(at(2125.0), 1);
        assert!(c
            .gems
            .iter()
            .any(|g| g.t_ms == 0.0 && g.lane == Lane::YellowCym));
        assert!(c
            .gems
            .iter()
            .any(|g| (g.t_ms - 1000.0).abs() < 0.5 && g.lane == Lane::YellowTom));
    }

    #[test]
    fn compare_finds_offset_and_reasons() {
        // repeating 1-bar groove, 16 bars at 120bpm
        let mut chart_txt = String::from(
            "[Song]\n{\n Resolution = 192\n}\n[SyncTrack]\n{\n 0 = B 120000\n}\n[ExpertDrums]\n{\n",
        );
        for bar in 0..16u64 {
            for beat in 0..8u64 {
                let t = bar * 768 + beat * 96;
                chart_txt += &format!(" {t} = N 2 0\n {t} = N 66 0\n");
                if beat % 4 == 0 {
                    chart_txt += &format!(" {t} = N 0 0\n");
                }
                if beat % 4 == 2 {
                    chart_txt += &format!(" {t} = N 1 0\n");
                }
            }
        }
        chart_txt += "}\n";
        let chart = parse_dot_chart(&chart_txt, Difficulty::Expert).unwrap();
        let off = 3210.0;
        let mut ev = Vec::new();
        let mut k = 0;
        for g in &chart.gems {
            k += 1;
            let t = g.t_ms + off + ((k % 7) as f64 - 3.0);
            let note = match g.lane {
                Lane::Kick => 36,
                Lane::Red => 38,
                _ => 42,
            };
            if k == 20 {
                // played the open hi-hat edge, which we'll mark unbound
                ev.push(MidiEv {
                    t_ms: t,
                    kind: EvKind::NoteOn,
                    ch: 9,
                    d1: 26,
                    d2: 80,
                });
                continue;
            }
            if k == 40 {
                continue; // nothing triggered
            }
            let vel = if k == 60 { 15 } else { 90 };
            ev.push(MidiEv {
                t_ms: t,
                kind: EvKind::NoteOn,
                ch: 9,
                d1: note,
                d2: vel,
            });
            if k == 80 {
                ev.push(MidiEv {
                    t_ms: t + 20.0,
                    kind: EvKind::NoteOn,
                    ch: 9,
                    d1: note,
                    d2: 30,
                });
            }
        }
        ev.sort_by(|a, b| a.t_ms.total_cmp(&b.t_ms));
        let rec = Recording {
            device: "t".into(),
            created_unix: 0,
            elapsed_ms: 0.,
            events: ev,
        };
        let mut s = Settings {
            game_vel_threshold: 20,
            ..Default::default()
        };
        s.notes.insert(
            26,
            NoteSetup {
                lane: None,
                ..Default::default()
            },
        );
        let (_, c) = compare(&chart, &rec, &s, None).unwrap();
        assert!((c.offset_ms - off).abs() < 5.0, "offset {}", c.offset_ms);
        assert_eq!(c.misses.len(), 3, "{:?}", c.misses);
        assert!(c
            .misses
            .iter()
            .any(|m| matches!(m.1, MissReason::Unbound { note: 26 })));
        assert!(c
            .misses
            .iter()
            .any(|m| matches!(m.1, MissReason::NothingTriggered)));
        assert!(c
            .misses
            .iter()
            .any(|m| matches!(m.1, MissReason::TooSoft { vel: 15, .. })));
        assert_eq!(c.extras.len(), 1);
        assert_eq!(c.extras[0].1, ExtraReason::DoubleTrigger);
    }

    #[test]
    fn mid_parse_with_tom_markers() {
        use midly::num::{u15, u24, u28, u4, u7};
        use midly::{
            Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
        };
        let ev = |d: u32, k: TrackEventKind<'static>| TrackEvent {
            delta: u28::new(d),
            kind: k,
        };
        let on = |key: u8| TrackEventKind::Midi {
            channel: u4::new(0),
            message: MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(100),
            },
        };
        let off = |key: u8| TrackEventKind::Midi {
            channel: u4::new(0),
            message: MidiMessage::NoteOff {
                key: u7::new(key),
                vel: u7::new(0),
            },
        };
        let t0 = vec![
            ev(
                0,
                TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))),
            ),
            ev(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ];
        let t1 = vec![
            ev(
                0,
                TrackEventKind::Meta(MetaMessage::TrackName(b"PART DRUMS")),
            ),
            ev(0, on(96)),
            ev(0, on(98)),
            ev(10, off(96)),
            ev(0, off(98)),
            ev(470, on(110)),
            ev(0, on(98)),
            ev(10, off(98)),
            ev(10, off(110)),
            ev(460, on(97)),
            ev(0, on(95)),
            ev(10, off(97)),
            ev(0, off(95)),
            ev(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ];
        let smf = Smf {
            header: Header::new(Format::Parallel, Timing::Metrical(u15::new(480))),
            tracks: vec![t0, t1],
        };
        let mut buf = Vec::new();
        smf.write(&mut buf).unwrap();
        let c = parse_mid(&buf, Difficulty::Expert).unwrap();
        let lanes: Vec<(i64, Lane, bool)> = c
            .gems
            .iter()
            .map(|g| (g.t_ms.round() as i64, g.lane, g.double_kick))
            .collect();
        assert!(lanes.contains(&(0, Lane::Kick, false)));
        assert!(lanes.contains(&(0, Lane::YellowCym, false)));
        assert!(lanes.contains(&(500, Lane::YellowTom, false)));
        assert!(lanes.contains(&(1000, Lane::Red, false)));
        assert!(lanes.contains(&(1000, Lane::Kick, true)));
    }
}

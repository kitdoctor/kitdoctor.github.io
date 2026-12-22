// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Plain-text report (for saving, or pasting into an AI chat) and CSV export.

use crate::analysis::{Analysis, Flag};
use crate::chart::{Chart, Compare, ExtraReason, MissReason};
use crate::drummap;
use crate::model::*;
use std::fmt::Write;

pub fn text_report(
    rec: &Recording,
    a: &Analysis,
    s: &Settings,
    song: Option<(&Chart, &Compare)>,
    include_raw: bool,
) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "KitDoctor e-drum trigger report");
    let _ = writeln!(o, "================================");
    let _ = writeln!(o, "Context: electronic drum kit connected over MIDI.");
    let _ = writeln!(o, "Goal: find out why note streaks break (dropped notes, double triggers, crosstalk, unbound zones) and which module/game settings to change.");
    let _ = writeln!(o);
    let _ = writeln!(o, "MIDI device: {}", rec.device);
    let _ = writeln!(o, "Module brand (user-selected): {}", s.brand.name());
    let _ = writeln!(
        o,
        "Analyzed length: {:.1} s, hits: {}",
        a.duration_ms / 1000.0,
        a.hits.len()
    );
    let _ = writeln!(
        o,
        "Game velocity threshold: {}",
        if s.game_vel_threshold == 0 {
            "not set".to_string()
        } else {
            s.game_vel_threshold.to_string()
        }
    );
    let _ = writeln!(
        o,
        "Detection windows: double trigger < {} ms, zone double < {} ms, crosstalk < {} ms at <= {:.0}% of source velocity",
        s.retrigger_ms,
        s.zone_double_ms,
        s.crosstalk_ms,
        s.crosstalk_ratio * 100.0
    );
    let _ = writeln!(
        o,
        "Bindings confirmed by user as matching the game: {}",
        if s.bindings_confirmed {
            "yes"
        } else {
            "no (lanes are guesses)"
        }
    );
    let _ = writeln!(o);

    let _ = writeln!(o, "FINDINGS");
    let _ = writeln!(o, "--------");
    for (i, f) in a.findings.iter().enumerate() {
        let _ = writeln!(o, "{}. [{}] {}", i + 1, f.severity.label(), f.title);
        let _ = writeln!(o, "   {}", f.detail);
        for fx in &f.fixes {
            let _ = writeln!(o, "   - Fix: {}", fx);
        }
    }
    let _ = writeln!(o);

    let _ = writeln!(
        o,
        "PER-NOTE STATS (velocities exclude flagged doubles/crosstalk)"
    );
    let _ = writeln!(o, "note | name | lane in game | hits | clean | min | p10 | median | p90 | max | @127 | doubles | zone dbl | crosstalk | below thr");
    for st in &a.stats {
        let i = drummap::info(st.note);
        let _ = writeln!(
            o,
            "{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {}",
            st.note,
            s.notes
                .get(&st.note)
                .map(|n| n.label.clone())
                .filter(|l| !l.is_empty())
                .unwrap_or(i.name.to_string()),
            s.lane_of(st.note).map(|l| l.name()).unwrap_or("NOT BOUND"),
            st.count,
            st.clean,
            st.min,
            st.p10,
            st.median,
            st.p90,
            st.max,
            st.at_max,
            st.retriggers,
            st.zone_doubles,
            st.crosstalk,
            st.below_thr
        );
    }
    let _ = writeln!(o);

    if let Some((chart, c)) = song {
        let _ = writeln!(o, "SONG CHECK: {}", chart.title);
        let _ = writeln!(
            o,
            "Chart notes in played span: {}, hit: {} ({:.1}%), missed: {}, extra hits: {}",
            c.gems_considered,
            c.hit,
            100.0 * c.hit as f64 / c.gems_considered.max(1) as f64,
            c.misses.len(),
            c.extras.len()
        );
        let w = s.window();
        let _ = writeln!(
            o,
            "{} · Estimated window {:.0} ms early / {:.0} ms late relative to the aligned chart.",
            s.game.name(),
            w.early,
            w.late
        );
        let _ = writeln!(o, "Auto-aligned offset: {:.0} ms. Timing: mean {:+.1} ms, spread (sd) {:.1} ms. Song speed {}%.", c.offset_ms, c.mean_err_ms, c.sd_err_ms, s.song_speed_pct);
        let _ = writeln!(
            o,
            "{} song range {:.3} to {:.3} s · {} hits excluded",
            if c.manual { "Manual" } else { "Automatic" },
            c.span_ms.0 / 1000.,
            c.span_ms.1 / 1000.,
            c.excluded_hits
        );
        let _ = writeln!(
            o,
            "Possible mistakes: {} (included in misses and extras, not additional hits)",
            c.mistakes.len()
        );
        for &(i, m) in &c.mistakes {
            let h = a.hits[i];
            let _ = writeln!(
                o,
                "  {:.3}s  Possible mistake · {} · {}",
                h.t_ms / 1000.,
                s.label_of(h.note),
                m.describe(w)
            );
        }
        let (mut ub, mut soft, mut other, mut none, mut timing) = (0, 0, 0, 0, 0);
        for (_, r) in &c.misses {
            match r {
                MissReason::Unbound { .. } => ub += 1,
                MissReason::TooSoft { .. } => soft += 1,
                MissReason::OtherLane { .. } => other += 1,
                MissReason::Timing { .. } => timing += 1,
                MissReason::NothingTriggered => none += 1,
            }
        }
        let _ = writeln!(o, "Miss causes: hit an unbound zone {ub}, too soft for game threshold {soft}, different pad/lane in window {other}, outside timing window {timing}, no matching stroke {none}");
        let (mut d, mut z, mut x, mut e) = (0, 0, 0, 0);
        for (_, r) in &c.extras {
            match r {
                ExtraReason::DoubleTrigger => d += 1,
                ExtraReason::ZoneDouble => z += 1,
                ExtraReason::Crosstalk => x += 1,
                ExtraReason::Extra => e += 1,
            }
        }
        let _ = writeln!(o, "Extra hit causes: double trigger {d}, zone double {z}, crosstalk {x}, other/extra strokes {e}");
        let _ = writeln!(o);
    }

    if include_raw {
        let _ = writeln!(o, "RAW HITS (CSV: time_ms,note,velocity,flags)");
        o.push_str(&hits_csv(a, song.map(|v| v.1)));
    }
    o
}

pub fn hits_csv(a: &Analysis, song: Option<&Compare>) -> String {
    let mut o = String::from("time_ms,note,name,velocity,channel,flags,chart_delta_ms\n");
    for (idx, (h, f)) in a.hits.iter().zip(&a.flags).enumerate() {
        let mut flags: Vec<String> = f
            .iter()
            .map(|x| match x {
                Flag::Retrigger { dt, .. } => format!("double({:.0}ms)", dt),
                Flag::ZoneDouble { dt, of } => {
                    format!("zone_double_of_{}({:.0}ms)", a.hits[*of].note, dt)
                }
                Flag::Crosstalk { from, dt } => {
                    format!("crosstalk_from_{}({:.0}ms)", a.hits[*from].note, dt)
                }
                Flag::BelowThreshold { thr } => format!("below_thr_{}", thr),
                Flag::Unbound => "unbound".into(),
            })
            .collect();
        if let Some(mistake) = song.and_then(|c| c.mistake_at(idx)) {
            flags.push(match mistake {
                crate::chart::Mistake::Timing { delta_ms } => {
                    format!("possible_mistake_timing({delta_ms:+.1}ms)")
                }
                crate::chart::Mistake::WrongLane { expected } => {
                    format!("possible_mistake_wrong_lane(expected_{expected:?})")
                }
                crate::chart::Mistake::Extra { nearest_ms } => {
                    format!("possible_mistake_extra({nearest_ms:+.0}ms)")
                }
            });
        }
        let delta = song
            .and_then(|c| c.timing_ms[idx])
            .map(|v| format!("{v:.1}"))
            .unwrap_or_default();
        let _ = writeln!(
            o,
            "{:.1},{},{},{},{},{},{delta}",
            h.t_ms,
            h.note,
            drummap::info(h.note).name,
            h.vel,
            h.ch + 1,
            flags.join(" ")
        );
    }
    o
}

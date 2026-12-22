// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Turns a list of hits into flags (per hit) and findings (plain-English problems + fixes).

use crate::drummap::{self, pad_key, pad_name, Pad};
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Flag {
    /// Same note fired again too quickly (pad bounce / vibration / too hot).
    Retrigger { of: usize, dt: f64 },
    /// Another zone of the same pad fired from the same strike.
    ZoneDouble { of: usize, dt: f64 },
    /// Weak hit right after a strong hit on another pad.
    Crosstalk { from: usize, dt: f64 },
    /// Velocity under the game's threshold: game ignores it.
    BelowThreshold { thr: u8 },
    /// Note not bound to any lane in the game.
    Unbound,
}

impl Flag {
    pub fn is_noise(&self) -> bool {
        matches!(
            self,
            Flag::Retrigger { .. } | Flag::ZoneDouble { .. } | Flag::Crosstalk { .. }
        )
    }
    #[allow(dead_code)]
    pub fn short(&self) -> &'static str {
        match self {
            Flag::Retrigger { .. } => "double trigger",
            Flag::ZoneDouble { .. } => "zone double",
            Flag::Crosstalk { .. } => "crosstalk",
            Flag::BelowThreshold { .. } => "below game threshold",
            Flag::Unbound => "unbound note",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    High,
    Medium,
    Low,
    Info,
    Good,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::High => "LIKELY CAUSE",
            Severity::Medium => "PROBLEM",
            Severity::Low => "MINOR",
            Severity::Info => "INFO",
            Severity::Good => "OK",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    pub fixes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NoteStats {
    pub note: u8,
    pub count: usize,
    /// Hits not flagged as double/zone/crosstalk.
    pub clean: usize,
    pub min: u8,
    pub max: u8,
    pub median: u8,
    pub p10: u8,
    pub p90: u8,
    pub at_max: usize,
    pub retriggers: usize,
    pub zone_doubles: usize,
    pub crosstalk: usize,
    pub below_thr: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Analysis {
    pub hits: Vec<Hit>,
    pub flags: Vec<Vec<Flag>>,
    pub stats: Vec<NoteStats>,
    pub findings: Vec<Finding>,
    /// (note, time) where a steady pattern skipped a beat.
    pub suspected_drops: Vec<(u8, f64)>,
    pub aftertouch: usize,
    #[allow(dead_code)]
    pub cc_count: usize,
    pub channels: Vec<u8>,
    pub duration_ms: f64,
}

pub fn percentile(sorted: &[u8], p: f64) -> u8 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn median_f(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// Detect per-hit problems. Pure function, easy to test.
pub fn flag_hits(hits: &[Hit], s: &Settings) -> Vec<Vec<Flag>> {
    let n = hits.len();
    let mut flags: Vec<Vec<Flag>> = vec![Vec::new(); n];
    let maxw = s.retrigger_ms.max(s.zone_double_ms).max(s.crosstalk_ms);
    let has = |f: &Vec<Flag>, pred: fn(&Flag) -> bool| f.iter().any(pred);

    // Each note's "normal strong hit" level, to tell crosstalk ghosts from real soft notes.
    let mut vels: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for h in hits {
        vels.entry(h.note).or_default().push(h.vel);
    }
    let p90: BTreeMap<u8, (usize, u8)> = vels
        .into_iter()
        .map(|(n, mut v)| {
            v.sort();
            (n, (v.len(), percentile(&v, 0.9)))
        })
        .collect();
    // A hit that sits in an even rhythm on its own pad is a played note, not crosstalk.
    let in_pattern = |i: usize| -> bool {
        let key = pad_key(hits[i].note);
        let same = |h: &Hit| pad_key(h.note) == key;
        let t = hits[i].t_ms;
        let mut prevs = hits[..i]
            .iter()
            .rev()
            .filter(|h| same(h) && t - h.t_ms > 5.0);
        let p1 = prevs.next().map(|h| h.t_ms);
        let p2 = p1
            .and_then(|p1| {
                hits[..i]
                    .iter()
                    .rev()
                    .find(|h| same(h) && p1 - h.t_ms > 5.0)
            })
            .map(|h| h.t_ms);
        let n1 = hits[i + 1..]
            .iter()
            .find(|h| same(h) && h.t_ms - t > 5.0)
            .map(|h| h.t_ms);
        match (p2, p1, n1) {
            (Some(p2), Some(p1), Some(n1)) => {
                let iv = [p1 - p2, t - p1, n1 - t];
                let m = iv.iter().cloned().fold(0.0, f64::max);
                iv.iter()
                    .all(|x| (70.0..=600.0).contains(x) && (x - m).abs() <= 0.2 * m)
            }
            _ => false,
        }
    };
    let ghostly = |i: usize| -> bool {
        match p90.get(&hits[i].note) {
            Some(&(n, top)) if n >= 4 => (hits[i].vel as f64) <= 0.5 * top as f64,
            _ => true,
        }
    };

    for i in 0..n {
        let hi = hits[i];
        let mut j = i;
        while j > 0 {
            j -= 1;
            let hj = hits[j];
            let dt = hi.t_ms - hj.t_ms;
            if dt > maxw {
                break;
            }
            if hj.note == hi.note {
                if dt < s.retrigger_ms && !has(&flags[i], |f| matches!(f, Flag::Retrigger { .. })) {
                    flags[i].push(Flag::Retrigger { of: j, dt });
                }
            } else if pad_key(hj.note) == pad_key(hi.note) {
                if dt < s.zone_double_ms {
                    let zone = |f: &Flag| matches!(f, Flag::ZoneDouble { .. });
                    if !has(&flags[i], zone) && !has(&flags[j], zone) {
                        // the weaker one is the "extra"; tie -> the later one
                        let (victim, other) = if hj.vel < hi.vel { (j, i) } else { (i, j) };
                        flags[victim].push(Flag::ZoneDouble { of: other, dt });
                    }
                }
            } else if dt < s.crosstalk_ms {
                let r = s.crosstalk_ratio;
                let (victim, src) = if (hi.vel as f64) <= r * hj.vel as f64 {
                    (i, j)
                } else if dt <= 6.0 && (hj.vel as f64) <= r * hi.vel as f64 {
                    // victim can sneak in a few ms before the real hit is reported
                    (j, i)
                } else {
                    continue;
                };
                if hits[src].vel >= 25
                    && ghostly(victim)
                    && !in_pattern(victim)
                    && !has(&flags[victim], |f| matches!(f, Flag::Crosstalk { .. }))
                {
                    flags[victim].push(Flag::Crosstalk { from: src, dt });
                }
            }
        }
    }

    for (i, h) in hits.iter().enumerate() {
        if s.lane_of(h.note).is_none() {
            flags[i].push(Flag::Unbound);
        }
        let thr = s.threshold_of(h.note);
        if thr > 0 && h.vel < thr {
            flags[i].push(Flag::BelowThreshold { thr });
        }
    }
    flags
}

/// Steady-pattern gap finder: a gap of ~2x the surrounding (regular) interval.
pub fn find_gaps(hits: &[Hit], flags: &[Vec<Flag>]) -> Vec<(u8, f64)> {
    let mut by_pad: BTreeMap<(Pad, u8), Vec<f64>> = BTreeMap::new();
    for (i, h) in hits.iter().enumerate() {
        if flags[i].iter().any(|f| f.is_noise()) || drummap::info(h.note).pad == Pad::HiHatPedal {
            continue;
        }
        by_pad.entry(pad_key(h.note)).or_default().push(h.t_ms);
    }
    let mut out = Vec::new();
    for ((_, _), times) in by_pad {
        if times.len() < 10 {
            continue;
        }
        let ioi: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
        for k in 4..ioi.len().saturating_sub(4) {
            let mut around: Vec<f64> = ioi[k - 4..k]
                .iter()
                .chain(ioi[k + 1..k + 5].iter())
                .copied()
                .collect();
            let m = median_f(&mut around);
            if !(70.0..=500.0).contains(&m) {
                continue;
            }
            let steady = around.iter().all(|x| (x - m).abs() <= 0.15 * m);
            let r = ioi[k] / m;
            if steady && (1.8..=2.2).contains(&r) {
                let note = hits
                    .iter()
                    .find(|h| (h.t_ms - times[k]).abs() < 0.001)
                    .map(|h| h.note)
                    .unwrap_or(0);
                out.push((note, times[k] + m));
            }
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

pub fn analyze(rec: &Recording, s: &Settings) -> Analysis {
    let hits = rec.hits();
    let flags = flag_hits(&hits, s);
    let suspected_drops = find_gaps(&hits, &flags);
    let mut a = Analysis {
        aftertouch: rec
            .events
            .iter()
            .filter(|e| e.kind == EvKind::PolyAt)
            .count(),
        cc_count: rec.events.iter().filter(|e| e.kind == EvKind::Cc).count(),
        duration_ms: rec.duration_ms(),
        ..Default::default()
    };
    let mut chans: Vec<u8> = hits.iter().map(|h| h.ch).collect();
    chans.sort();
    chans.dedup();
    a.channels = chans;

    // ---- per-note stats
    let mut notes: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (i, h) in hits.iter().enumerate() {
        notes.entry(h.note).or_default().push(i);
    }
    for (&note, idxs) in &notes {
        let mut st = NoteStats {
            note,
            count: idxs.len(),
            ..Default::default()
        };
        let mut clean_vels: Vec<u8> = Vec::new();
        let mut all_vels: Vec<u8> = Vec::new();
        for &i in idxs {
            let f = &flags[i];
            all_vels.push(hits[i].vel);
            if hits[i].vel >= 127 {
                st.at_max += 1;
            }
            let mut noise = false;
            for fl in f {
                match fl {
                    Flag::Retrigger { .. } => {
                        st.retriggers += 1;
                        noise = true
                    }
                    Flag::ZoneDouble { .. } => {
                        st.zone_doubles += 1;
                        noise = true
                    }
                    Flag::Crosstalk { .. } => {
                        st.crosstalk += 1;
                        noise = true
                    }
                    _ => {}
                }
            }
            if !noise {
                clean_vels.push(hits[i].vel);
                if f.iter().any(|x| matches!(x, Flag::BelowThreshold { .. })) {
                    st.below_thr += 1;
                }
            }
        }
        st.clean = clean_vels.len();
        let v = if clean_vels.is_empty() {
            &mut all_vels
        } else {
            &mut clean_vels
        };
        v.sort();
        st.min = v[0];
        st.max = *v.last().unwrap();
        st.median = percentile(v, 0.5);
        st.p10 = percentile(v, 0.1);
        st.p90 = percentile(v, 0.9);
        a.stats.push(st);
    }

    a.hits = hits;
    a.flags = flags;
    a.suspected_drops = suspected_drops;
    a.findings = build_findings(&a, s);
    a
}

fn pct(n: usize, d: usize) -> f64 {
    if d == 0 {
        0.0
    } else {
        100.0 * n as f64 / d as f64
    }
}

fn round_up_5(x: f64) -> u32 {
    ((x / 5.0).ceil() * 5.0) as u32
}

/// Max velocity among the noise hits on a note (what a threshold must sit above).
fn noise_max(a: &Analysis, note: u8) -> Option<u8> {
    a.hits
        .iter()
        .zip(&a.flags)
        .filter(|(h, f)| h.note == note && f.iter().any(|x| x.is_noise()))
        .map(|(h, _)| h.vel)
        .max()
}

fn threshold_tip(a: &Analysis, s: &Settings, st: &NoteStats) -> Option<String> {
    let nm = noise_max(a, st.note)?;
    if st.clean >= 5 && nm < st.p10 {
        let kept = a
            .hits
            .iter()
            .zip(&a.flags)
            .filter(|(h, f)| h.note == st.note && !f.iter().any(|x| x.is_noise()) && h.vel > nm)
            .count();
        Some(format!(
            "Quick game-side fix: set the velocity threshold for {} to {} in your game’s MIDI bindings if supported. That filters the suspected false hits here (max velocity {}) and keeps {:.0}% of your real hits.",
            s.label_of(st.note),
            nm as u16 + 1,
            nm,
            pct(kept, st.clean)
        ))
    } else {
        None
    }
}

fn build_findings(a: &Analysis, s: &Settings) -> Vec<Finding> {
    let t = drummap::terms(s.brand);
    let mut out: Vec<Finding> = Vec::new();
    let stat = |note: u8| a.stats.iter().find(|x| x.note == note);

    if a.hits.is_empty() {
        out.push(Finding {
            severity: Severity::Info,
            title: "No drum hits recorded".into(),
            detail: "Pick your kit in the MIDI input list, press Connect, then Record and play."
                .into(),
            fixes: vec![],
        });
        return out;
    }

    // ---------- 1. Zones and bindings
    let mut pads: BTreeMap<(Pad, u8), Vec<&NoteStats>> = BTreeMap::new();
    for st in &a.stats {
        pads.entry(pad_key(st.note)).or_default().push(st);
    }
    for ((pad, _), sts) in &pads {
        if *pad == Pad::HiHatPedal {
            continue;
        }
        let total: usize = sts.iter().map(|x| x.count).sum();
        let list = sts
            .iter()
            .map(|x| format!("{} x{}", s.label_of(x.note), x.count))
            .collect::<Vec<_>>()
            .join(", ");
        if s.bindings_confirmed {
            let unbound: Vec<&&NoteStats> =
                sts.iter().filter(|x| s.lane_of(x.note).is_none()).collect();
            if !unbound.is_empty() {
                let n: usize = unbound.iter().map(|x| x.count).sum();
                out.push(Finding {
                    severity: Severity::High,
                    title: format!("{}: {} hits on a zone the game ignores", pad_name(sts[0].note), n),
                    detail: format!(
                        "Your bindings leave {} unmapped. These strokes account for {:.0}% of hits on this pad and may go uncounted.",
                        unbound.iter().map(|x| s.label_of(x.note)).collect::<Vec<_>>().join(", "),
                        pct(n, total)
                    ),
                    fixes: vec!["In your game’s drum bindings, map these notes to the same lane as the pad's other zones. Hit the zone itself while the game is listening so it captures the right note.".into()],
                });
            }
            let mut colors: Vec<Color> = sts
                .iter()
                .filter_map(|x| s.lane_of(x.note))
                .map(|l| l.color())
                .collect();
            colors.sort();
            colors.dedup();
            if colors.len() > 1 {
                out.push(Finding {
                    severity: Severity::Low,
                    title: format!("{}: zones are bound to different colors", pad_name(sts[0].note)),
                    detail: format!(
                        "{} sends {}, which you've bound to {}. Fine if that's on purpose; otherwise hitting the edge vs the bow lands on a different lane.",
                        pad_name(sts[0].note),
                        list,
                        colors.iter().map(|c| c.name()).collect::<Vec<_>>().join(" and ")
                    ),
                    fixes: vec!["Bind every zone of one physical pad to the same lane unless you want the split.".into()],
                });
            }
        } else if sts.len() > 1 || *pad == Pad::Unknown {
            out.push(Finding {
                severity: Severity::Medium,
                title: format!("{} sends {} different note(s): check they're all bound", pad_name(sts[0].note), sts.len()),
                detail: format!(
                    "This recording saw: {}. Multi-zone pads (bow/edge/bell, head/rim, open/closed hi-hat) send a different note per zone. If the game only has one of them bound, hits on the other zone are silently dropped, which is exactly the 'I hit it and it didn't count' feeling.",
                    list
                ),
                fixes: vec![
                    "Open Bindings, match each note to your game and confirm the lanes. Results update automatically.".into(),
                    "In game, bind every one of these notes to the same lane.".into(),
                ],
            });
        }
    }

    // Hi-hat pedal bound?
    if let Some(st) = stat(44) {
        if let Some(l) = s.lane_of(44) {
            out.push(Finding {
                severity: Severity::High,
                title: format!("Hi-hat pedal chick is bound to {}", l.name()),
                detail: format!(
                    "Note 44 fired {} times from your hi-hat foot. If it's really bound in game, every foot chick counts as a hit: overhits and broken streaks while you keep time with your foot.",
                    st.count
                ),
                fixes: vec!["Unbind note 44 in the game (or set it to 'not bound' here if it isn't actually bound).".into()],
            });
        }
    }

    // ---------- 2. Double triggers
    for st in &a.stats {
        if st.retriggers == 0 {
            continue;
        }
        let r = st.retriggers;
        let mut dts = Vec::new();
        let mut ratios = Vec::new();
        let mut reached_game = 0;
        for (i, (h, f)) in a.hits.iter().zip(&a.flags).enumerate() {
            if h.note != st.note {
                continue;
            }
            for fl in f {
                if let Flag::Retrigger { of, dt } = fl {
                    dts.push(*dt);
                    ratios.push(h.vel as f64 / a.hits[*of].vel.max(1) as f64);
                    let thr = s.threshold_of(h.note);
                    if s.lane_of(h.note).is_some() && h.vel >= thr {
                        reached_game += 1;
                    }
                }
            }
            let _ = i;
        }
        let max_dt = dts.iter().cloned().fold(0.0, f64::max);
        let med_dt = median_f(&mut dts.clone());
        let med_ratio = median_f(&mut ratios);
        let share = pct(r, st.count);
        let sev = if reached_game == 0 {
            Severity::Low
        } else if r >= 3 || share >= 3.0 {
            Severity::High
        } else {
            Severity::Medium
        };
        let cause = if med_ratio < 0.5 {
            "The second hit is much weaker than the first, which is the classic signature of the pad still vibrating (or the stick bouncing) after the strike and the module reading it as a new hit."
        } else {
            "The second hit is nearly as strong as the first. That usually means the pad is set too hot, or the stick is genuinely bouncing (common with loose mesh heads and a relaxed grip on rubber pads)."
        };
        let mut fixes = vec![match t.mask {
            Some(mask) => format!(
                "Raise {} on this pad a couple of steps, and/or set {} to about {} ms (the doubles here are {:.0}-{:.0} ms apart; real strokes faster than ~40 ms are rare).",
                t.retrigger,
                mask,
                round_up_5(max_dt + 5.0).max(20),
                dts.iter().cloned().fold(f64::MAX, f64::min),
                max_dt
            ),
            None => format!(
                "Raise {} on this pad a couple of steps (the doubles here are {:.0}-{:.0} ms apart, median {:.0} ms). Re-test after each change.",
                t.retrigger,
                dts.iter().cloned().fold(f64::MAX, f64::min),
                max_dt,
                med_dt
            ),
        }];
        fixes.push(format!(
            "If that isn't enough, lower {} on this pad by 1-2 steps.",
            t.sensitivity
        ));
        if drummap::info(st.note).pad.is_cymbal() {
            fixes.push("Cymbal: make sure it isn't swinging back into its stopper/arm, and snug the wing nut so it settles faster.".into());
        } else if drummap::info(st.note).pad == Pad::Kick {
            fixes.push("Kick: check the beater isn't buried/bouncing on the pad, and that the tower doesn't wobble.".into());
        } else {
            fixes.push(
                "Mesh head: tighten the head a little; a loose head bounces and retriggers.".into(),
            );
        }
        if let Some(tip) = threshold_tip(a, s, st) {
            fixes.push(tip);
        }
        out.push(Finding {
            severity: sev,
            title: format!("Double triggering on {}", s.label_of(st.note)),
            detail: format!(
                "{} of {} hits ({:.1}%) were followed by a second trigger on the same note only {:.0} ms later (median). {} {}",
                r,
                st.count,
                share,
                med_dt,
                cause,
                if reached_game < r {
                    format!("{} of these extra triggers were loud enough and bound, so the game saw them as real hits (overhits).", reached_game)
                } else {
                    "All of them would reach the game as extra hits (overhits).".to_string()
                }
            ),
            fixes,
        });
    }

    // ---------- 3. Zone doubles (one strike -> two zone notes)
    let mut zd: BTreeMap<(u8, u8), Vec<f64>> = BTreeMap::new();
    for (h, f) in a.hits.iter().zip(&a.flags) {
        for fl in f {
            if let Flag::ZoneDouble { of, dt } = fl {
                zd.entry((a.hits[*of].note, h.note)).or_default().push(*dt);
            }
        }
    }
    for ((main, extra), dts) in &zd {
        let pad_total: usize = a
            .stats
            .iter()
            .filter(|x| pad_key(x.note) == pad_key(*main))
            .map(|x| x.count)
            .sum();
        let n = dts.len();
        let same_lane = s.lane_of(*main).is_some()
            && s.lane_of(*main).map(|l| l.color()) == s.lane_of(*extra).map(|l| l.color());
        let is_hh = drummap::info(*main).pad == Pad::HiHat;
        out.push(Finding {
            severity: if n >= 3 || pct(n, pad_total) >= 3.0 { Severity::High } else { Severity::Medium },
            title: format!("One strike on {} sends two zones", pad_name(*main)),
            detail: format!(
                "{} times, a hit on {} also fired {} within {:.0} ms. {}",
                n,
                s.label_of(*main),
                s.label_of(*extra),
                dts.iter().cloned().fold(0.0, f64::max),
                if same_lane {
                    "Both are bound to the same lane, so the game likely sees two hits for one strike (overhit)."
                } else {
                    "If both notes are bound, the game sees two hits for one strike."
                }
            ),
            fixes: if is_hh {
                vec![
                    "Hi-hat: an open and closed note together usually means the pedal is sitting right at the open/closed point. Recalibrate the hi-hat controller (offset / pedal calibration in the module) and check the clutch/sensor gap.".into(),
                    format!("Also check {} for the hi-hat edge.", t.rim),
                ]
            } else {
                vec![
                    format!("Lower {} on {} so a bow/head hit doesn't also trip the edge/rim zone.", t.rim, pad_name(*main)),
                    "Some modules have a 'rim adjust' or 'zone detect' setting for 2/3-zone cymbals; nudge it away from the side that's misfiring.".into(),
                ]
            },
        });
    }

    // ---------- 4. Crosstalk
    type CrosstalkStats = (usize, Vec<f64>, Vec<u8>);
    let mut ct: BTreeMap<(u8, u8), CrosstalkStats> = BTreeMap::new();
    for (h, f) in a.hits.iter().zip(&a.flags) {
        for fl in f {
            if let Flag::Crosstalk { from, dt } = fl {
                let e = ct.entry((a.hits[*from].note, h.note)).or_default();
                e.0 += 1;
                e.1.push(*dt);
                e.2.push(h.vel);
            }
        }
    }
    for ((src, victim), (n, dts, vels)) in &ct {
        if *n < 2 {
            continue;
        }
        let vst = stat(*victim).cloned().unwrap_or_default();
        let maxv = *vels.iter().max().unwrap_or(&0);
        let mut fixes = vec![format!(
            "Raise {} on {} (the pad picking up the false hits) a step or two.",
            t.crosstalk,
            pad_name(*victim)
        )];
        if drummap::info(*src).pad == Pad::Kick {
            fixes.push("Kick vibration travels through the floor and rack. Put the kick tower on a rug/isolation pad and make sure it isn't touching the rack.".into());
        } else {
            fixes.push(format!(
                "Make sure {} and {} aren't touching and aren't on the same arm/clamp if you can avoid it. Tighten loose clamps.",
                pad_name(*src),
                pad_name(*victim)
            ));
        }
        if vst.clean > 0 && maxv < vst.p10 {
            fixes.push(format!(
                "Or raise {} on {} (or its game velocity threshold) to about {}. The false hits peak at {}, your real hits on it are usually {}+.",
                t.threshold,
                pad_name(*victim),
                maxv as u16 + 1,
                maxv,
                vst.p10
            ));
        }
        out.push(Finding {
            severity: if *n >= 4 { Severity::High } else { Severity::Medium },
            title: format!("Crosstalk: hitting {} triggers {}", pad_name(*src), pad_name(*victim)),
            detail: format!(
                "{} weak ghost hits on {} landed {:.0} ms (median) after a real hit on {}. Ghost velocities {}-{}. They can count as extra hits if they clear the game’s velocity threshold.",
                n,
                s.label_of(*victim),
                median_f(&mut dts.clone()),
                s.label_of(*src),
                vels.iter().min().unwrap_or(&0),
                maxv
            ),
            fixes,
        });
    }

    // ---------- 5. Below the game's threshold (dropped by the game)
    for st in &a.stats {
        if st.below_thr == 0 || s.lane_of(st.note).is_none() {
            continue;
        }
        let thr = s.threshold_of(st.note);
        let nm = noise_max(a, st.note);
        let suggestion = match nm {
            Some(nm) if nm as u16 + 1 < thr as u16 && nm < st.min => format!(
                "Lower the game velocity threshold for this note to {} (just above the loudest false hit, {}).",
                nm as u16 + 1,
                nm
            ),
            Some(_) => "False hits and your soft real hits overlap in velocity here, so fix the pad at the module rather than with the game threshold.".to_string(),
            None => format!("Lower the game velocity threshold for this note to about {}.", st.min.saturating_sub(3).max(1)),
        };
        out.push(Finding {
            severity: if st.below_thr >= 3 || pct(st.below_thr, st.clean) >= 5.0 { Severity::High } else { Severity::Medium },
            title: format!("Dropped by the game: soft hits on {}", s.label_of(st.note)),
            detail: format!(
                "{} of {} real hits ({:.0}%) came in under the game's velocity threshold of {}. The game throws these away, so they count as misses even though you hit the pad. Softest hit {}, typical {}.",
                st.below_thr,
                st.clean,
                pct(st.below_thr, st.clean),
                thr,
                st.min,
                st.median
            ),
            fixes: vec![
                suggestion,
                format!("Or raise {} on this pad 1-2 steps so normal hits read louder.", t.sensitivity),
                format!("Or switch {} to {}.", t.curve, t.soft_curve),
                format!("Also check {} isn't set so high that light hits never register at all.", t.threshold),
            ],
        });
    }

    // ---------- 6. Hot / weak pads
    let kit_median = {
        let mut v: Vec<u8> = a
            .stats
            .iter()
            .filter(|x| x.count >= 8 && x.note != 44)
            .map(|x| x.median)
            .collect();
        v.sort();
        percentile(&v, 0.5)
    };
    for st in &a.stats {
        if st.count < 8 || st.note == 44 {
            continue;
        }
        let maxed = pct(st.at_max, st.count);
        if maxed >= 25.0 || st.median >= 118 {
            out.push(Finding {
                severity: Severity::Medium,
                title: format!("{} is maxing out", s.label_of(st.note)),
                detail: format!(
                    "{:.0}% of hits hit velocity 127 (median {}). A pad this hot loses dynamics and tends to double trigger and cause crosstalk.",
                    maxed, st.median
                ),
                fixes: vec![format!("Lower {} on this pad until normal hits sit around 80-110.", t.sensitivity)],
            });
        } else if st.median < 40 && kit_median >= 60 && st.below_thr == 0 {
            out.push(Finding {
                severity: Severity::Low,
                title: format!("{} reads soft compared to the rest of the kit", s.label_of(st.note)),
                detail: format!(
                    "Median velocity {} vs {} for the kit overall. If you feel like you're hitting it normally, soft hits on this pad are at risk of being dropped.",
                    st.median, kit_median
                ),
                fixes: vec![format!("Raise {} on this pad, or check the trigger cable/jack and head tension.", t.sensitivity)],
            });
        }
    }

    // ---------- 7. Suspected drops in steady patterns
    if !a.suspected_drops.is_empty() {
        let mut by: BTreeMap<u8, usize> = BTreeMap::new();
        for (n, _) in &a.suspected_drops {
            *by.entry(*n).or_default() += 1;
        }
        out.push(Finding {
            severity: if a.suspected_drops.len() >= 3 { Severity::Medium } else { Severity::Low },
            title: format!("{} possible missing hit(s) in steady patterns", a.suspected_drops.len()),
            detail: format!(
                "In parts where you were playing an even rhythm, there's a gap of exactly two beats where one hit is expected: {}. Either that stroke was soft enough that the module didn't trigger it, or it was a deliberate rest. Load the song's chart in Song Check to know for sure.",
                by.iter().map(|(n, c)| format!("{} x{}", s.label_of(*n), c)).collect::<Vec<_>>().join(", ")
            ),
            fixes: vec![
                format!("If those were real strokes, lower {} on that pad (it's ignoring light hits) or raise {}.", t.threshold, t.sensitivity),
                "Do a pad test: Record, play ~40 even strokes on one pad from very soft to hard, Stop. Gaps there mean the pad's threshold is too high.".into(),
            ],
        });
    }

    // ---------- 8. Info
    if a.aftertouch > 0 {
        out.push(Finding {
            severity: Severity::Info,
            title: format!("{} cymbal choke (aftertouch) messages", a.aftertouch),
            detail: "Your cymbals send choke messages when you grab them. Games ignore these; not a problem.".into(),
            fixes: vec![],
        });
    }
    if a.channels.len() > 1 {
        out.push(Finding {
            severity: Severity::Low,
            title: "Kit is sending on more than one MIDI channel".into(),
            detail: format!(
                "Notes arrived on channels {}. Most games accept any channel, but if bindings act strange, set the module to send everything on channel 10.",
                a.channels.iter().map(|c| (c + 1).to_string()).collect::<Vec<_>>().join(", ")
            ),
            fixes: vec![],
        });
    }
    if s.game_vel_threshold == 0 && !s.notes.values().any(|n| n.vel_threshold.is_some()) {
        out.push(Finding {
            severity: Severity::Info,
            title: "Game velocity threshold not set here".into(),
            detail: "Enter your game’s velocity threshold in Settings to flag hits that may be too soft to register.".into(),
            fixes: vec![],
        });
    }

    out.sort_by_key(|f| f.severity);
    if !out.iter().any(|f| f.severity <= Severity::Medium) {
        out.insert(
            0,
            Finding {
                severity: Severity::Good,
                title: "No trigger problems found in this recording".into(),
                detail: format!(
                    "{} hits, no double triggers, crosstalk or dropped-by-threshold hits detected. If your streak still breaks, record while playing the song and use Song Check to compare against the chart.",
                    a.hits.len()
                ),
                fixes: vec![],
            },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(hits: &[(f64, u8, u8)]) -> Recording {
        Recording {
            device: "test".into(),
            created_unix: 0,
            elapsed_ms: 0.,
            events: hits
                .iter()
                .map(|&(t, n, v)| MidiEv {
                    t_ms: t,
                    kind: EvKind::NoteOn,
                    ch: 9,
                    d1: n,
                    d2: v,
                })
                .collect(),
        }
    }

    #[test]
    fn detects_retrigger() {
        let mut h = vec![];
        for i in 0..20 {
            let t = i as f64 * 250.0;
            h.push((t, 38, 90));
            if i % 4 == 0 {
                h.push((t + 18.0, 38, 22));
            }
        }
        let a = analyze(&rec(&h), &Settings::default());
        let st = a.stats.iter().find(|x| x.note == 38).unwrap();
        assert_eq!(st.retriggers, 5);
        assert!(a
            .findings
            .iter()
            .any(|f| f.title.contains("Double triggering") && f.severity == Severity::High));
    }

    #[test]
    fn detects_crosstalk_and_threshold_tip() {
        let mut h = vec![];
        for i in 0..30 {
            let t = i as f64 * 300.0;
            h.push((t, 36, 110));
            if i % 3 == 0 {
                h.push((t + 9.0, 45, 12));
            }
            h.push((t + 150.0, 45, 70 + (i % 10) as u8));
        }
        let a = analyze(&rec(&h), &Settings::default());
        let f = a
            .findings
            .iter()
            .find(|f| f.title.contains("Crosstalk"))
            .expect("crosstalk finding");
        assert!(f.title.contains("Kick") && f.title.contains("Tom 2"));
        assert!(f.fixes.iter().any(|x| x.contains("13")));
    }

    #[test]
    fn soft_hihat_with_kick_is_not_crosstalk() {
        let mut h = vec![];
        for i in 0..64 {
            let t = i as f64 * 200.0;
            h.push((t + 2.0, 42, if i % 2 == 0 { 38 } else { 60 }));
            if i % 4 == 0 {
                h.push((t, 36, 110));
            }
        }
        let a = analyze(&rec(&h), &Settings::default());
        assert!(
            !a.findings.iter().any(|f| f.title.contains("Crosstalk")),
            "{:#?}",
            a.findings
        );
    }

    #[test]
    fn zone_double_and_unconfirmed_bindings() {
        let mut h = vec![];
        for i in 0..20 {
            let t = i as f64 * 400.0;
            h.push((t, 49, 100));
            if i % 5 == 0 {
                h.push((t + 3.0, 55, 40));
            }
        }
        let a = analyze(&rec(&h), &Settings::default());
        assert!(a.findings.iter().any(|f| f.title.contains("two zones")));
        assert!(a
            .findings
            .iter()
            .any(|f| f.title.contains("check they're all bound")));
    }

    #[test]
    fn unbound_zone_when_confirmed() {
        let mut s = Settings {
            bindings_confirmed: true,
            ..Default::default()
        };
        s.ensure_note(51);
        s.notes.insert(
            59,
            NoteSetup {
                lane: None,
                vel_threshold: None,
                label: String::new(),
            },
        );
        let h: Vec<(f64, u8, u8)> = (0..12)
            .map(|i| (i as f64 * 300.0, if i % 3 == 0 { 59 } else { 51 }, 80))
            .collect();
        let a = analyze(&rec(&h), &s);
        let f = a
            .findings
            .iter()
            .find(|f| f.title.contains("ignores"))
            .expect("unbound finding");
        assert_eq!(f.severity, Severity::High);
        assert!(f.title.contains("4 hits"));
    }

    #[test]
    fn below_threshold() {
        let s = Settings {
            game_vel_threshold: 30,
            ..Default::default()
        };
        let h: Vec<(f64, u8, u8)> = (0..20)
            .map(|i| (i as f64 * 200.0, 42, if i % 4 == 0 { 20 } else { 70 }))
            .collect();
        let a = analyze(&rec(&h), &s);
        assert!(a
            .findings
            .iter()
            .any(|f| f.title.contains("Dropped by the game") && f.severity == Severity::High));
    }

    #[test]
    fn gap_detection() {
        let mut h = vec![];
        for i in 0..32 {
            if i == 16 {
                continue;
            }
            h.push((i as f64 * 150.0, 42, 80));
        }
        let a = analyze(&rec(&h), &Settings::default());
        assert_eq!(a.suspected_drops.len(), 1);
        assert!((a.suspected_drops[0].1 - 2400.0).abs() < 1.0);
    }

    #[test]
    fn clean_kit_is_ok() {
        let mut h = vec![];
        for i in 0..40 {
            let t = i as f64 * 200.0;
            h.push((t, 42, 80));
            if i % 2 == 0 {
                h.push((t, 36, 100));
            } else {
                h.push((t + 1.0, 38, 95));
            }
        }
        let s = Settings {
            game_vel_threshold: 10,
            ..Default::default()
        };
        let a = analyze(&rec(&h), &s);
        assert_eq!(a.findings[0].severity, Severity::Good, "{:#?}", a.findings);
    }
}

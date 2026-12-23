// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Align the performance, then score only its playable drum section.
//! Timestamps stay in recording time so results always point back to the original take.
use super::*;
use crate::analysis::analyze;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mistake {
    WrongLane { expected: Lane },
    Timing { delta_ms: f64 },
    Extra { nearest_ms: f64 },
}

impl Mistake {
    pub fn describe(self, window: HitWindow) -> String {
        match self {
            Self::WrongLane { expected } => format!("wrong lane, expected {}", expected.name()),
            Self::Timing { delta_ms } => format!(
                "{:.1} ms {} · {:.1} ms outside window",
                delta_ms.abs(),
                if delta_ms < 0. { "early" } else { "late" },
                delta_ms.abs() - window.limit(delta_ms)
            ),
            Self::Extra { nearest_ms } if nearest_ms.abs() > window.limit(nearest_ms) => format!(
                "extra stroke {:.0} ms {} the closest chart note",
                nearest_ms.abs(),
                if nearest_ms < 0. { "before" } else { "after" }
            ),
            Self::Extra { .. } => "extra stroke near a chart note".into(),
        }
    }
}

fn playable(h: &Hit, s: &Settings) -> Option<Lane> {
    (h.vel >= s.threshold_of(h.note))
        .then(|| s.lane_of(h.note))
        .flatten()
}

// Vote for a time shift using at most 480 evenly distributed hits. A compact
// time histogram avoids a hash lookup per pair. Refine with local matches
// against the chart's actual tempo map (including speed and tempo changes).
fn align(gems: &[Gem], hits: &[Hit], s: &Settings) -> Result<f64, String> {
    let game: Vec<_> = hits
        .iter()
        .filter_map(|h| Some((h.t_ms, playable(h, s)?)))
        .collect();
    if game.len() < 5 {
        return Err("Include at least five bound hits above the velocity threshold. Widen the range or check Bindings.".into());
    }
    let mut by_color = HashMap::<Color, Vec<f64>>::new();
    for g in gems {
        by_color.entry(g.lane.color()).or_default().push(g.t_ms);
    }
    let lo = game[0].0 - gems.last().unwrap().t_ms;
    let hi = game.last().unwrap().0 - gems[0].t_ms;
    if !lo.is_finite() || !hi.is_finite() || !(hi - lo).is_finite() {
        return Err("Invalid time in the chart or recording.".into());
    }
    let bin = 10.0_f64.max((hi - lo) / 2_000_000.);
    let mut votes = vec![0u32; ((hi - lo) / bin).ceil() as usize + 3];
    let samples = game.len().min(480);
    for j in 0..samples {
        let (time, lane) = game[j * (game.len() - 1) / (samples - 1)];
        if let Some(notes) = by_color.get(&lane.color()) {
            for &note in notes {
                let i = ((time - note - lo) / bin).round() as usize + 1;
                votes[i] += 1;
            }
        }
    }
    let mut best = (0, 0);
    let mut offset = 0.;
    for (i, v) in votes.windows(3).enumerate() {
        let score = (v[0] + v[1] + v[2], v[1]);
        let candidate = lo + i as f64 * bin;
        if score > best || (score == best && candidate.abs() < f64::abs(offset)) {
            best = score;
            offset = candidate;
        }
    }
    if best.0 < 3 {
        return Err(
            "Too few matching notes to align. Check the chart, speed, range and bindings.".into(),
        );
    }
    let mut diffs = Vec::with_capacity(game.len());
    for &(time, lane) in &game {
        let target = time - offset;
        let first = gems.partition_point(|g| g.t_ms < target - 40.);
        if let Some(g) = gems[first..]
            .iter()
            .take_while(|g| g.t_ms <= target + 40.)
            .filter(|g| lane_match(g.lane, lane, s.pro_drums))
            .min_by(|a, b| (a.t_ms - target).abs().total_cmp(&(b.t_ms - target).abs()))
        {
            diffs.push(time - g.t_ms);
        }
    }
    if diffs.len() >= 3 {
        let middle = diffs.len() / 2;
        offset = *diffs.select_nth_unstable_by(middle, f64::total_cmp).1;
    }
    Ok(offset)
}

/// Each lane is independent, including the lanes played together in chords.
/// The best path maximizes matches, then prefers clean triggers and lower
/// total timing error. A Fenwick tree stores the best path ending before
/// any given hit. This avoids a full notes × strokes comparison.
#[derive(Clone, Copy, Default)]
struct Path {
    count: usize,
    noise: usize,
    error: f64,
    last: Option<usize>,
}

impl Path {
    fn include(&mut self, other: Self) {
        if other.count > self.count
            || (other.count == self.count && (other.noise, other.error) < (self.noise, self.error))
        {
            *self = other;
        }
    }
}
fn prefix(tree: &[Path], mut end: usize) -> Path {
    let mut best = Path::default();
    while end > 0 {
        best.include(tree[end]);
        end &= end - 1;
    }
    best
}

pub fn compare(
    chart: &Chart,
    rec: &Recording,
    s: &Settings,
    cut: Option<(f64, f64)>,
) -> Result<(Analysis, Compare), String> {
    let scale = 100. / s.song_speed_pct.clamp(10., 400.);
    let gems: Vec<_> = chart
        .gems
        .iter()
        .filter(|g| s.double_kick || !g.double_kick)
        .map(|g| Gem {
            t_ms: g.t_ms * scale,
            ..*g
        })
        .collect();
    if gems.is_empty() {
        return Err("No playable notes on this difficulty.".into());
    }
    let win = s.window();
    let hits = rec.hits();
    let duration = rec.duration_ms().max(hits.last().map_or(0., |h| h.t_ms));
    let (from, to) = cut.unwrap_or((0., duration));
    if !from.is_finite() || !to.is_finite() || from >= to {
        return Err("Start must be earlier than end.".into());
    }
    let first = hits.partition_point(|h| h.t_ms < from);
    let last = hits.partition_point(|h| h.t_ms <= to);
    let offset = align(&gems, &hits[first..last], s)?;
    let span = cut.unwrap_or_else(|| {
        (
            (gems[0].t_ms + offset - win.early).max(0.),
            (gems.last().unwrap().t_ms + offset + win.late).min(duration),
        )
    });
    let inside = |ms: f64| ms >= span.0 && ms <= span.1;
    // Include boundary notes struck slightly early or late in a recording
    // ending on a NoteOn. An explicit cut is always a hard boundary.
    let judge =
        |ms: f64| inside(ms) || (cut.is_none() && ms >= -win.late && ms <= duration + win.early);
    if span.0 > span.1 || !gems.iter().any(|g| judge(g.t_ms + offset)) {
        return Err("No chart notes in this range. Adjust the start and end.".into());
    }
    let clipped = Recording {
        events: rec
            .events
            .iter()
            .filter(|e| inside(e.t_ms))
            .cloned()
            .collect(),
        ..Default::default()
    };
    let mut an = analyze(&clipped, s);
    an.duration_ms = span.1 - span.0;
    let mut c = Compare {
        offset_ms: offset,
        span_ms: span,
        excluded_hits: hits.len() - an.hits.len(),
        #[cfg(not(target_arch = "wasm32"))]
        manual: cut.is_some(),
        timing_ms: vec![None; an.hits.len()],
        gem_times: gems
            .iter()
            .map(|g| (g.t_ms + offset, g.lane, false))
            .collect(),
        ..Default::default()
    };
    let mut used = vec![false; an.hits.len()];
    let bounds = |t: f64| {
        let first = an.hits.partition_point(|h| h.t_ms < t - win.early);
        let last = an.hits.partition_point(|h| h.t_ms <= t + win.late);
        first..last
    };
    let noisy = |i: usize| an.flags[i].iter().any(Flag::is_noise);

    // Assign exact lane matches before explaining any misses. This keeps a
    // correctly played chord or adjacent fast hit from becoming a wrong note.
    let mut chains = Vec::with_capacity(an.hits.len());
    let mut lanes = BTreeMap::<Lane, Vec<Path>>::new();
    for (gi, &(t, lane, _)) in c.gem_times.iter().enumerate() {
        if !judge(t) {
            continue;
        }
        c.gems_considered += 1;
        let key = if s.pro_drums {
            lane
        } else {
            match lane {
                Lane::YellowCym => Lane::YellowTom,
                Lane::BlueCym => Lane::BlueTom,
                Lane::GreenCym => Lane::GreenTom,
                other => other,
            }
        };
        let tree = lanes
            .entry(key)
            .or_insert_with(|| vec![Path::default(); an.hits.len() + 1]);
        // Descending order prevents two hits from extending the same note.
        for i in bounds(t).rev() {
            let h = &an.hits[i];
            if !playable(h, s).is_some_and(|l| lane_match(l, lane, s.pro_drums)) {
                continue;
            }
            let prev = prefix(tree, i);
            let current = Path {
                count: prev.count + 1,
                noise: prev.noise + usize::from(noisy(i)),
                error: prev.error + (h.t_ms - t).abs(),
                last: Some(chains.len()),
            };
            chains.push((gi, i, prev.last));
            let mut p = i + 1;
            while p < tree.len() {
                tree[p].include(current);
                p += p.isolate_lowest_one();
            }
        }
    }
    let mut errs = Vec::new();
    for tree in lanes.values() {
        let mut node = prefix(tree, an.hits.len()).last;
        while let Some(idx) = node {
            let (gi, i, previous) = chains[idx];
            used[i] = true;
            let gem = &mut c.gem_times[gi];
            gem.2 = true;
            let delta = an.hits[i].t_ms - gem.0;
            c.timing_ms[i] = Some(delta);
            errs.push(delta);
            node = previous;
        }
    }
    c.hit = errs.len();
    for (gi, &(t, lane, matched)) in c.gem_times.iter().enumerate() {
        if matched || !judge(t) {
            continue;
        }
        let closest = bounds(t)
            .filter(|&i| !used[i])
            .filter_map(|i| {
                let h = &an.hits[i];
                let (priority, reason) = match s.lane_of(h.note) {
                    Some(l)
                        if lane_match(l, lane, s.pro_drums) && h.vel < s.threshold_of(h.note) =>
                    {
                        (
                            0,
                            MissReason::TooSoft {
                                note: h.note,
                                vel: h.vel,
                            },
                        )
                    }
                    None if h.note != 44 => (1, MissReason::Unbound { note: h.note }),
                    Some(l)
                        if !lane_match(l, lane, s.pro_drums)
                            && h.vel >= s.threshold_of(h.note)
                            && !noisy(i) =>
                    {
                        (2, MissReason::OtherLane { note: h.note })
                    }
                    _ => return None,
                };
                Some((priority, (h.t_ms - t).abs(), i, reason))
            })
            .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let reason = if let Some((_, _, i, reason)) = closest {
            used[i] = true;
            if matches!(reason, MissReason::OtherLane { .. }) {
                c.mistakes.push((i, Mistake::WrongLane { expected: lane }));
            }
            reason
        } else {
            MissReason::NothingTriggered
        };
        c.misses.push((gems[gi], reason));
    }
    // Once all in-window evidence is accounted for, look just beyond each
    // edge. Assign each clean stroke to at most one miss, closest first.
    let mut nearby = Vec::new();
    for (mi, (g, reason)) in c.misses.iter().enumerate() {
        if !matches!(reason, MissReason::NothingTriggered) {
            continue;
        }
        let t = g.t_ms + offset;
        let first = an
            .hits
            .partition_point(|h| h.t_ms < t - win.early - win.early.min(100.));
        let last = an
            .hits
            .partition_point(|h| h.t_ms <= t + win.late + win.late.min(100.));
        for i in first..last {
            let h = &an.hits[i];
            let delta = h.t_ms - t;
            if !used[i]
                && !noisy(i)
                && delta.abs() > win.limit(delta)
                && playable(h, s).is_some_and(|lane| lane_match(lane, g.lane, s.pro_drums))
            {
                nearby.push((delta, mi, i));
            }
        }
    }
    nearby.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    for (delta_ms, mi, i) in nearby {
        if used[i] || !matches!(c.misses[mi].1, MissReason::NothingTriggered) {
            continue;
        }
        used[i] = true;
        c.misses[mi].1 = MissReason::Timing { delta_ms };
        c.mistakes.push((i, Mistake::Timing { delta_ms }));
        c.timing_ms[i] = Some(delta_ms);
    }
    for (i, h) in an.hits.iter().enumerate() {
        if used[i] || playable(h, s).is_none() {
            continue;
        }
        let f = &an.flags[i];
        let reason = if f.iter().any(|x| matches!(x, Flag::Retrigger { .. })) {
            ExtraReason::DoubleTrigger
        } else if f.iter().any(|x| matches!(x, Flag::ZoneDouble { .. })) {
            ExtraReason::ZoneDouble
        } else if f.iter().any(|x| matches!(x, Flag::Crosstalk { .. })) {
            ExtraReason::Crosstalk
        } else {
            let next = c.gem_times.partition_point(|g| g.0 < h.t_ms);
            let nearest_ms = c.gem_times[next.saturating_sub(1)..(next + 1).min(c.gem_times.len())]
                .iter()
                .filter(|g| judge(g.0))
                .map(|g| h.t_ms - g.0)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(0.);
            c.mistakes.push((i, Mistake::Extra { nearest_ms }));
            ExtraReason::Extra
        };
        c.extras.push((i, reason));
    }
    c.mistakes.sort_unstable_by_key(|m| m.0);
    if c.hit > 0 {
        c.mean_err_ms = errs.iter().sum::<f64>() / c.hit as f64;
        c.sd_err_ms = (errs
            .iter()
            .map(|e| (e - c.mean_err_ms).powi(2))
            .sum::<f64>()
            / c.hit as f64)
            .sqrt();
    }
    Ok((an, c))
}

#[cfg(test)]
mod tests;

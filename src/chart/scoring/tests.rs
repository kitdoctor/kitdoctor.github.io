// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

fn hit(t_ms: f64, note: u8) -> MidiEv {
    MidiEv {
        t_ms,
        kind: EvKind::NoteOn,
        ch: 9,
        d1: note,
        d2: 95,
    }
}
fn performance() -> (Chart, Recording) {
    let mut chart = Chart::default();
    let mut rec = Recording::default();
    for i in 0..20 {
        let t_ms = i as f64 * 500. + (i % 3) as f64 * 30.;
        chart.gems.push(Gem {
            t_ms,
            lane: Lane::Red,
            double_kick: false,
        });
        rec.events.push(hit(t_ms + 3000., 38));
    }
    rec.elapsed_ms = 14000.;
    (chart, rec)
}
#[test]
fn menu_and_outro_taps_excluded_and_manual_cut_is_non_destructive() {
    let (ch, mut rec) = performance();
    rec.events.insert(0, hit(870., 38));
    rec.events.insert(1, hit(1110., 36));
    rec.events.push(hit(13800., 38));
    let raw = rec.events.clone();
    let settings = Settings::default();
    let (a, c) = compare(&ch, &rec, &settings, None).unwrap();
    assert_eq!((c.hit, c.excluded_hits, a.hits.len()), (20, 3, 20));
    assert!(c.extras.is_empty() && c.mistakes.is_empty());
    assert_eq!(c.span_ms, (2920., 12610.));
    let (a, c) = compare(&ch, &rec, &settings, Some((3300., 12200.))).unwrap();
    assert!(c.manual);
    assert_eq!((c.gems_considered, c.hit, c.excluded_hits), (18, 18, 5));
    assert_eq!(a.hits.first().unwrap().t_ms, 3530.);
    assert_eq!(a.duration_ms, 8900.);
    assert_eq!(rec.events, raw);
    assert!(compare(&ch, &rec, &settings, Some((7000., 6600.))).is_err());
    assert!(compare(&ch, &rec, &settings, Some((0., 1200.))).is_err());
}
#[test]
fn timing_edges_are_inclusive_asymmetric_and_explainable() {
    let (ch, mut rec) = performance();
    let mut s = Settings {
        game: Game::Yarg,
        ..Default::default()
    };
    rec.events[2].t_ms -= 70.;
    rec.events[4].t_ms += 70.;
    rec.events[6].t_ms -= 90.;
    rec.events[8].t_ms += 105.;
    let (a, c) = compare(&ch, &rec, &s, None).unwrap();
    assert_eq!(
        (c.hit, c.misses.len(), c.mistakes.len(), c.extras.len()),
        (18, 2, 2, 0)
    );
    assert_eq!(c.timing_ms[2], Some(-70.));
    assert_eq!(c.timing_ms[4], Some(70.));
    assert_eq!(c.misses[0].1, MissReason::Timing { delta_ms: -90. });
    assert!(c.mistakes[1]
        .1
        .describe(s.window())
        .contains("35.0 ms outside"));
    let text = crate::report::text_report(&rec, &a, &s, Some((&ch, &c)), true);
    assert!(text.contains("90.0 ms early"));
    assert!(text.contains("possible_mistake_timing(+105.0ms)"));
    s.windows.insert(
        Game::Yarg,
        HitWindow {
            early: 90.,
            late: 70.,
        },
    );
    let (_, c) = compare(&ch, &rec, &s, None).unwrap();
    assert_eq!(c.hit, 19);
    assert_eq!(c.misses[0].1, MissReason::Timing { delta_ms: 105. });
}
#[test]
fn missing_strokes_and_retriggers_are_not_playing_mistakes() {
    let (ch, mut rec) = performance();
    rec.events.pop(); // silence through Stop must count
    rec.events[4].d1 = 36;
    let t = rec.events[8].t_ms;
    rec.events.insert(9, hit(t + 18., 38));
    rec.events.insert(10, hit(t + 185., 38));
    let (_, c) = compare(&ch, &rec, &Settings::default(), None).unwrap();
    assert_eq!(c.misses.len(), 2);
    assert_eq!(c.misses[1].1, MissReason::NothingTriggered);
    assert_eq!(c.extras[0].1, ExtraReason::DoubleTrigger);
    assert_eq!(c.mistakes.len(), 2);
    assert_eq!(
        c.mistakes[0].1,
        Mistake::WrongLane {
            expected: Lane::Red
        }
    );
    assert_eq!(c.mistakes[1].1, Mistake::Extra { nearest_ms: 185. });
}
#[test]
fn legacy_and_game_settings_round_trip_independently() {
    let mut s: Settings = serde_json::from_str(r#"{"hit_window_ms":94}"#).unwrap();
    assert_eq!(s.window().early, 94.);
    s.game = Game::StageTour;
    s.windows.insert(
        s.game,
        HitWindow {
            early: 50.,
            late: 83.,
        },
    );
    let mut s: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(s.window().late, 83.);
    s.game = Game::Yarg;
    assert_eq!(
        s.window(),
        HitWindow {
            early: 70.,
            late: 70.
        }
    );
    s.game = Game::Custom;
    assert_eq!(s.window().early, 94.);
}
#[test]
fn close_notes_do_not_steal_each_others_strokes() {
    let (mut ch, mut rec) = performance();
    ch.gems[6].t_ms = ch.gems[5].t_ms + 110.;
    let t = rec.events[5].t_ms;
    rec.events[5].t_ms = t + 67.;
    rec.events[6].t_ms = t + 169.;
    let (_, c) = compare(&ch, &rec, &Settings::default(), None).unwrap();
    assert_eq!(c.hit, 20);
    assert_eq!(c.timing_ms[5], Some(67.));
}

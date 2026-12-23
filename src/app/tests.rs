// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

#[test]
fn demo_is_an_isolated_complete_session() {
    let real = Settings {
        brand: Brand::Yamaha,
        game_vel_threshold: 6,
        dark_mode: false,
        ..Default::default()
    };
    let mut demo = Session::demo(&real);
    demo.analyze();
    assert!(!demo.settings.dark_mode);
    assert_eq!(demo.settings.lane_of(55), None);
    assert_eq!(real.lane_of(55), Some(Lane::GreenCym));
    assert_eq!(real.game_vel_threshold, 6);
    let a = demo.analysis.as_ref().unwrap();
    assert_eq!(a.hits.len(), 549);
    assert!(a.flags.iter().flatten().any(|f| matches!(f, Flag::Unbound)));
    assert!(a
        .flags
        .iter()
        .flatten()
        .any(|f| matches!(f, Flag::BelowThreshold { .. })));
    let comp = demo.compare.as_ref().unwrap().as_ref().unwrap();
    assert!(comp.hit > 400 && !comp.misses.is_empty());
    assert_eq!(comp.excluded_hits, 3);
    assert!(comp
        .mistakes
        .iter()
        .any(|m| matches!(m.1, chart::Mistake::Timing { .. })));
    assert!(comp
        .mistakes
        .iter()
        .any(|m| matches!(m.1, chart::Mistake::WrongLane { .. })));
    assert!(comp
        .mistakes
        .iter()
        .any(|m| matches!(m.1, chart::Mistake::Extra { .. })));
    assert!(comp
        .misses
        .iter()
        .any(|m| matches!(m.1, MissReason::NothingTriggered)));
    demo.difficulty = Some(Difficulty::Easy);
    demo.load_chart(None);
    assert!(demo.chart_error.is_some() && demo.compare.is_none());
    demo.difficulty = Some(Difficulty::Expert);
    demo.load_chart(None);
    demo.analyze();
    assert!(matches!(demo.compare, Some(Ok(_))));
}

#[test]
fn previous_settings_and_new_notes() {
    let mut s:Settings=serde_json::from_str(r#"{"game_vel_threshold":42,"notes":{"38":{"lane":"Red","vel_threshold":null,"label":"Custom"}},"bindings_confirmed":true}"#).unwrap();
    assert!(s.dark_mode && !s.reduce_motion);
    s.observe_note(38);
    assert!(s.bindings_confirmed);
    assert_eq!(s.threshold_of(38), 42);
    assert_eq!(s.label_of(38), "Custom (38)");
    s.observe_note(40);
    assert!(!s.bindings_confirmed);
}

#[test]
fn bad_files_and_replacement_do_not_lose_a_take() {
    let mut s = Session::new(Settings::default());
    let r: Recording =
        serde_json::from_str(include_str!("../../demo/demo-recording.json")).unwrap();
    s.install(r, true);
    s.request_files(vec![PathBuf::from("missing.json")]);
    assert!(matches!(s.pending, Some(Pending::Open(_))));
    if let Some(Pending::Open(paths)) = s.pending.take() {
        s.load_files(paths);
    }
    assert!(s.unsaved && s.rec.is_some() && matches!(s.notice, Some((_, true, _))));
}

// Exercise real widget layout and pointer handling without opening a MIDI port or writing settings.
fn frame(
    ctx: &Context,
    s: &mut Session,
    size: Vec2,
    events: Vec<Event>,
) -> Vec<epaint::ClippedShape> {
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            s.shell(ui);
        },
    );
    out.textures_delta.clear();
    assert!(!out.shapes.is_empty());
    out.shapes
}

#[test]
fn demo_bindings_show_all_three_recorded_ride_zones() {
    let ctx = Context::default();
    ctx.set_fonts(fonts());
    style(&ctx, true, true);
    let mut demo = Session::demo(&Settings::default());
    demo.tab = Tab::Bindings;
    demo.binding_filter = "ride".into();
    let size = vec2(900., 600.);
    frame(&ctx, &mut demo, size, vec![]);
    let shapes = frame(&ctx, &mut demo, size, vec![]);
    for note in [51, 53, 59] {
        assert_eq!(demo.settings.notes[&note].lane, Some(Lane::BlueCym));
        let label = drummap::info(note).name;
        assert!(
            shapes.iter().any(|shape| {
                matches!(&shape.shape, Shape::Text(t) if t.galley.text() == label && shape.clip_rect.contains(t.pos))
            }),
            "Missing row for {label}"
        );
        assert!(demo
            .analysis
            .as_ref()
            .unwrap()
            .stats
            .iter()
            .any(|s| s.note == note && s.count > 0));
    }
}

#[test]
fn render_pages_in_both_themes_and_sizes() {
    let ctx = Context::default();
    ctx.set_fonts(fonts());
    let mut s = Session::demo(&Settings::default());
    s.analyze();
    s.update_monitor(&ctx);
    for dark in [true, false] {
        style(&ctx, dark, !dark);
        for size in [vec2(900., 600.), vec2(1220., 800.)] {
            for tab in [
                Tab::Live,
                Tab::Bindings,
                Tab::Song,
                Tab::Results,
                Tab::Settings,
                Tab::Help,
            ] {
                s.tab = tab;
                frame(&ctx, &mut s, size, vec![]);
                if tab == Tab::Results {
                    s.timeline.show = true;
                    frame(&ctx, &mut s, size, vec![]);
                    s.timeline.show = false;
                }
            }
        }
    }
}
#[test]
fn sidebar_and_theme_controls_respond_to_clicks() {
    let mut s = Session::default();
    let ctx = Context::default();
    ctx.set_fonts(fonts());
    style(&ctx, true, false);
    let size = vec2(1220., 720.);
    frame(&ctx, &mut s, size, vec![]);
    let click = |s: &mut Session, pos| {
        for pressed in [true, false] {
            frame(
                &ctx,
                s,
                size,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    },
                ],
            );
        }
    };
    click(&mut s, pos2(80., 208.));
    assert_eq!(s.tab, Tab::Bindings);
    click(&mut s, pos2(55., 680.));
    assert!(!s.settings.dark_mode);
    click(&mut s, pos2(85., 471.));
    assert!(s.toggle_demo);
}

#[test]
fn import_preview_cancel_apply_and_undo_work_in_both_themes() {
    for (dark, size) in [(true, vec2(1220., 720.)), (false, vec2(900., 600.))] {
        let ctx = Context::default();
        ctx.set_fonts(fonts());
        style(&ctx, dark, false);
        let mut s = Session::new(Settings::default());
        s.tab = Tab::Bindings;
        let before = s.settings.clone();
        let click = |s: &mut Session, label: &str| {
            // Target rendered text so the test also runs with Linux and macOS fonts.
            for _ in 0..2 {
                frame(&ctx, s, size, vec![]);
            }
            let pos = frame(&ctx, s, size, vec![])
                .iter()
                .find_map(|shape| {
                    if let Shape::Text(t) = &shape.shape {
                        if t.galley.text() == label {
                            let center = t.galley.mesh_bounds.center() + t.pos.to_vec2();
                            if shape.clip_rect.contains(center) {
                                return Some(center);
                            }
                        }
                    }
                    None
                })
                .unwrap_or_else(|| panic!("Missing visible control: {label}"));
            for pressed in [true, false] {
                frame(
                    &ctx,
                    s,
                    size,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ],
                );
            }
        };
        s.import = Some(import::example());
        click(&mut s, "Cancel");
        assert!(s.import.is_none() && s.undo_import.is_none());
        assert_eq!(s.settings, before);

        s.import = Some(import::example());
        if dark {
            click(&mut s, "Import velocity thresholds");
        }
        click(&mut s, "Apply bindings");
        assert!(s.import.is_none() && s.undo_import.is_some());
        assert_eq!(s.settings.lane_of(49), Some(Lane::BlueCym));
        assert_eq!(s.settings.threshold_of(49), if dark { 0 } else { 17 });
        click(&mut s, "Undo import");
        assert!(s.undo_import.is_none());
        assert_eq!(s.settings, before);
    }
}

// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Interactive kit schematic. Preview strikes never enter the MIDI or recording buffers.
use super::*;

// Representative note, center, radius and short label in a 560 x 302 design space.
const KIT: [(u8, f32, f32, f32, &str); 9] = [
    (36, 275., 246., 43., "Kick"),
    (38, 163., 225., 61., "Snare"),
    (42, 66., 145., 51., "Hi-hat"),
    (48, 220., 109., 49., "Tom 1"),
    (45, 335., 109., 49., "Tom 2"),
    (43, 397., 225., 59., "Floor"),
    (49, 128., 57., 49., "Crash 1"),
    (57, 428., 55., 48., "Crash 2"),
    (51, 500., 146., 54., "Ride"),
];

#[test]
fn demo_has_a_bound_chart_hit_for_every_pad_on_the_monitor() {
    let mut demo = Session::demo(&Settings::default());
    demo.analyze();
    let hits = &demo.analysis.as_ref().unwrap().hits;
    let comparison = demo.compare.as_ref().unwrap().as_ref().unwrap();
    for (note, _, _, _, name) in KIT {
        assert!(
            demo.settings.notes.contains_key(&note),
            "Missing binding for {name}"
        );
        assert!(
            hits.iter().enumerate().any(|(i, hit)| {
                hit.note == note
                    && comparison.timing_ms[i].is_some()
                    && comparison.mistake_at(i).is_none()
            }),
            "Missing chart match for {name}"
        );
    }
}

impl Session {
    pub(super) fn kit_and_meters(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let width = ui.available_width();
        let h = (ui.ctx().content_rect().height() - 401.)
            .clamp(301., 486.)
            .min(width * 0.52);
        let (all, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        let split = all.left() + (width * 0.635).min(width - 264.);
        let kit = all.with_max_x(split - 7.);
        let meters = all.with_min_x(split + 7.);
        let p = ui.painter().clone();
        for (r, icon, title) in [
            (kit, Icon::Drum, "Drum kit"),
            (meters, Icon::Meter, "Velocity"),
        ] {
            p.rect(r, 15, c.card, Stroke::new(1., c.rule), StrokeKind::Inside);
            let left = r.min + vec2(28., 28.);
            draw(&p, icon, left, 20., c.accent);
            p.text(
                left + vec2(19., 0.),
                Align2::LEFT_CENTER,
                title,
                bold(17.),
                c.ink,
            );
        }
        let offline = !self.connected() && self.playback.is_none();
        let count: usize = self.monitor.notes.values().map(|s| s.count).sum();
        let count_text = if offline {
            "Click a pad to preview".into()
        } else {
            format!("{count} hits")
        };
        p.text(
            kit.right_top() + vec2(-18., 28.),
            Align2::RIGHT_CENTER,
            count_text,
            FontId::proportional(13.),
            c.sub,
        );
        p.text(
            meters.right_top() + vec2(-18., 28.),
            Align2::RIGHT_CENTER,
            "0 – 127",
            bold(13.),
            c.sub,
        );
        let field = kit.shrink2(vec2(15., 13.)).with_min_y(kit.top() + 51.);
        let k = (field.width() / 560.).min(field.height() / 302.);
        let xy = |x: f32, y: f32| field.center() + vec2(x - 280., y - 151.) * k;
        // Low-contrast registration dots and a two-tone rack behind the heads.
        let dots = mix(c.card, c.sub, if c.dark { 0.18 } else { 0.23 });
        for i in 0..(field.width() / 18.) as i32 {
            for j in 0..(field.height() / 18.) as i32 {
                p.circle_filled(
                    field.min + vec2(9. + i as f32 * 18., 9. + j as f32 * 18.),
                    0.85,
                    dots,
                );
            }
        }
        for path in [
            &[
                (66., 145.),
                (128., 105.),
                (220., 77.),
                (335., 77.),
                (428., 105.),
                (500., 146.),
            ][..],
            &[(128., 57.), (128., 105.), (163., 225.)],
            &[(428., 55.), (428., 105.), (397., 225.)],
        ] {
            let points: Vec<_> = path.iter().map(|&(x, y)| xy(x, y)).collect();
            p.add(Shape::line(points.clone(), Stroke::new(11. * k, c.rule)));
            p.add(Shape::line(points, Stroke::new(4. * k, c.edge)));
        }
        let row_h = (h - 66.) / KIT.len() as f32;
        let reduce = self.settings.reduce_motion;
        for (idx, (n, x, y, r, name)) in KIT.iter().copied().enumerate() {
            let center = xy(x, y);
            let radius = r * k;
            let pad = drummap::info(n).pad;
            let matches = |note: u8| match drummap::info(note).pad {
                Pad::HiHatPedal => pad == Pad::HiHat,
                Pad::Tom4 => pad == Pad::Tom3,
                other => pad == other,
            };
            let state = self
                .monitor
                .notes
                .iter()
                .filter(|(&note, _)| matches(note))
                .max_by_key(|(_, s)| s.at);
            let hit = state
                .map(|(&note, s)| (note, s.at, s.velocity))
                .or_else(|| self.monitor.preview.filter(|&(note, _, _)| note == n));
            let actual = hit.map_or(n, |v| v.0);
            let lane = self.settings.lane_of(actual);
            let color = lane.map_or(c.sub, |l| c.lane(l.color()));
            let id = ui.make_persistent_id(("pad", n));
            let response = ui.interact(
                Rect::from_center_size(center, Vec2::splat(radius * 1.85)),
                id,
                if offline {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let tooltip = format!(
                "{}  ·  {}\n{}",
                self.settings.label_of(actual),
                lane.map_or("Unbound", Lane::name),
                if offline {
                    "Preview only. Click nearer the center for a stronger hit."
                } else {
                    "See MIDI activity for individual zones."
                }
            );
            let response = response.on_hover_text(tooltip);
            if offline {
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Preview {name}"))
                });
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if response.clicked() {
                    let strength = response
                        .interact_pointer_pos()
                        .map_or(0.85, |p| 1. - p.distance(center) / radius);
                    self.monitor.preview =
                        Some((n, Instant::now(), (strength.clamp(0.12, 1.) * 127.) as u8));
                    ui.ctx().request_repaint();
                }
            }
            let hover = ui
                .ctx()
                .animate_bool(id.with("hot"), response.hovered() || response.has_focus());
            let age = hit.map_or(99., |v| v.1.elapsed().as_secs_f32());
            let strength = hit.map_or(0, |v| v.2);
            let pulse = if reduce {
                if age < 0.18 {
                    0.4
                } else {
                    0.
                }
            } else {
                (1. - age / 0.36).max(0.).powi(2)
            };
            if age < 0.4 {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            let activity = (pulse + hover * 0.22).min(1.);
            let a = radius
                * (1.
                    + if reduce {
                        0.
                    } else {
                        0.035 * pulse + 0.014 * hover
                    });
            if activity > 0.001 {
                p.circle_filled(
                    center,
                    a + 6. * activity,
                    mix(c.card, color, activity * 0.24),
                );
            }
            let rim = mix(color, c.ink, 0.06);
            let head = mix(
                c.card,
                color,
                if c.dark { 0.10 } else { 0.07 } + 0.48 * activity,
            );
            p.circle_filled(center + vec2(0., 3.), a + 1., c.rule);
            p.circle(
                center,
                a,
                c.surface,
                Stroke::new(1.4, mix(c.edge, rim, 0.48)),
            );
            p.circle(
                center,
                a * 0.90,
                head,
                Stroke::new(2.6 + activity * 1.5, rim),
            );
            if pad.is_cymbal() {
                for factor in [0.44, 0.52, 0.60, 0.68, 0.76] {
                    p.circle_stroke(center, a * factor, Stroke::new(0.8, mix(head, rim, 0.22)));
                }
                let hub = center - vec2(0., a * 0.22);
                p.circle(hub, a * 0.19, head, Stroke::new(1.3, mix(head, rim, 0.66)));
                p.circle_filled(hub, a * 0.075, rim);
                let arc: Vec<_> = (0..=36)
                    .map(|i| center + Vec2::angled(0.69 + i as f32 * 0.049) * a * 0.89)
                    .collect();
                p.add(Shape::line(arc, Stroke::new(4.4, rim)));
                p.text(
                    center + vec2(0., a * 0.26),
                    Align2::CENTER_CENTER,
                    name,
                    bold((13.5 * k).clamp(11., 16.)),
                    c.ink,
                );
            } else {
                for i in 0..8 {
                    let v = Vec2::angled((i as f32 + 0.5) * std::f32::consts::FRAC_PI_4);
                    p.circle_filled(center + v * a * 0.95, 1.7 * k, mix(c.sub, rim, 0.45));
                }
                p.circle_stroke(center, a * 0.77, Stroke::new(1., mix(head, rim, 0.28)));
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    name,
                    bold((14. * k).clamp(11., 17.)),
                    c.ink,
                );
            }
            // Last velocity is held, the glow alone decays. Unmapped notes remain in the table.
            let pos = meters.min + vec2(22., 52. + (idx as f32 + 0.5) * row_h);
            p.circle_filled(pos, 4., color);
            p.text(
                pos + vec2(13., 0.),
                Align2::LEFT_CENTER,
                if pad == Pad::Tom3 { "Floor tom" } else { name },
                FontId::proportional(14.),
                c.ink,
            );
            let x0 = pos.x + 89.;
            let x1 = meters.right() - 58.;
            let level = if reduce {
                strength as f32
            } else {
                ui.ctx()
                    .animate_value_with_time(id.with("vel"), strength as f32, 0.085)
            };
            let slots = (((x1 - x0) / 7.).floor() as usize).clamp(10, 46);
            for j in 0..slots {
                let w = (x1 - x0) / slots as f32;
                let bar = Rect::from_center_size(
                    pos2(x0 + w * (j as f32 + 0.5), pos.y),
                    vec2(w - 1.8, 13.),
                );
                p.rect_filled(
                    bar,
                    2,
                    if j as f32 * 127. < level * slots as f32 {
                        mix(color, c.ink, pulse * 0.19)
                    } else {
                        mix(c.rule, c.edge, 0.23)
                    },
                );
            }
            let label = if strength == 0 {
                "—".into()
            } else {
                strength.to_string()
            };
            p.text(
                pos2(meters.right() - 18., pos.y),
                Align2::RIGHT_CENTER,
                label,
                bold(14.),
                if strength == 127 {
                    c.red
                } else if hit.is_some() {
                    c.ink
                } else {
                    c.sub
                },
            );
        }
    }
}

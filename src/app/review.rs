// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

mod range;
mod song;
mod timeline;

pub(super) struct Timeline {
    pub(super) show: bool,
    pub(super) start: f32,
    zoom: f32,
}
impl Default for Timeline {
    fn default() -> Self {
        Self {
            show: false,
            start: 0.,
            zoom: 100.,
        }
    }
}

fn metrics(ui: &mut Ui, items: [(&str, String, Color32); 4]) {
    let c = palette(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.), Sense::hover());
    let p = ui.painter();
    p.rect(r, 14, c.card, Stroke::new(1., c.rule), StrokeKind::Inside);
    for (i, (label, value, color)) in items.iter().enumerate() {
        let a = r.min + vec2(r.width() * i as f32 / 4., 0.);
        if i > 0 {
            p.vline(a.x, a.y + 17.0..=r.bottom() - 17., Stroke::new(1., c.rule));
        }
        p.text(
            a + vec2(19., 23.),
            Align2::LEFT_CENTER,
            label,
            bold(13.),
            c.sub,
        );
        p.text(
            a + vec2(18., 56.),
            Align2::LEFT_CENTER,
            value,
            heavy(25.),
            *color,
        );
    }
}

impl Session {
    pub(super) fn results_tab(&mut self, ui: &mut Ui) {
        let Some(an) = self.analysis.clone() else {
            self.empty(
                ui,
                Icon::Results,
                "No recording yet",
                "Record a few strokes or open a saved recording to see issues and suggested fixes.",
            );
            return;
        };
        let c = palette(ui);
        let noisy = an
            .flags
            .iter()
            .filter(|f| f.iter().any(Flag::is_noise))
            .count();
        let flagged = an.flags.iter().filter(|f| !f.is_empty()).count();
        metrics(
            ui,
            [
                ("Total hits", an.hits.len().to_string(), c.ink),
                ("Duration", clock(an.duration_ms / 1000.), c.ink),
                ("MIDI notes", an.stats.len().to_string(), c.ink),
                (
                    "Flagged hits",
                    flagged.to_string(),
                    if flagged == 0 { c.good } else { c.amber },
                ),
            ],
        );
        ui.horizontal(|ui| {
            segment(
                ui,
                &mut self.timeline.show,
                [(Icon::Flag, "Findings"), (Icon::Pulse, "Timeline")],
                221.,
            );
            if ui.available_width() > 610. {
                small(ui, format!("{noisy} possible doubles or crosstalk hits"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let res = action(ui, Icon::Export, "Export", Kind::Primary, true);
                    Popup::menu(&res)
                        .width(211.)
                        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            ui.set_min_width(205.);
                            small(ui, "Text report");
                            check(ui, &mut self.include_raw, "Include raw hits");
                            rule(ui);
                            for (icon, label) in [
                                (Icon::Copy, "Copy report"),
                                (Icon::Save, "Save report (.txt)"),
                                (Icon::Export, "Export hits (.csv)"),
                            ] {
                                if action(ui, icon, label, Kind::Neutral, true).clicked() {
                                    ui.close();
                                    self.export(ui.ctx(), &an, icon);
                                }
                            }
                        });
                }
                if action(ui, Icon::Song, "Song check", Kind::Neutral, true).clicked() {
                    self.tab = Tab::Song;
                }
            });
        });
        if let Some(Ok(comp)) = &self.compare {
            ui.horizontal_wrapped(|ui| {
                small(
                    ui,
                    format!(
                        "Song range   {:.2} – {:.2} s   ·   {} excluded hits",
                        comp.span_ms.0 / 1000.,
                        comp.span_ms.1 / 1000.,
                        comp.excluded_hits
                    ),
                );
                if !comp.mistakes.is_empty() {
                    ui.colored_label(
                        c.accent,
                        format!("{} possible mistakes", comp.mistakes.len()),
                    );
                }
                if ui.link("Review in Song check").clicked() {
                    self.tab = Tab::Song;
                }
            });
        } else if let Some(Err(_)) = &self.compare {
            ui.colored_label(
                c.amber,
                "Song alignment failed. Showing the full recording.",
            );
        }
        if self.timeline.show {
            self.draw_timeline(ui, &an);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            small(
                ui,
                format!(
                    "{}  ·  {} findings",
                    self.rec.as_ref().unwrap().device,
                    an.findings.len()
                ),
            );
            if !self.settings.bindings_confirmed && ui.link("Review bindings").clicked() {
                self.tab = Tab::Bindings;
            }
            if self.settings.game_vel_threshold == 0 && ui.link("Set velocity threshold").clicked()
            {
                self.tab = Tab::Settings;
            }
        });
        for (index, f) in an.findings.iter().enumerate() {
            let color = match f.severity {
                Severity::High => c.red,
                Severity::Medium | Severity::Low => c.amber,
                Severity::Info => c.accent,
                Severity::Good => c.good,
            };
            card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.;
                ui.horizontal(|ui| {
                    tag(ui, f.severity.label(), color);
                    ui.add(Label::new(RichText::new(&f.title).font(bold(16.))).wrap());
                });
                ui.label(RichText::new(&f.detail).color(c.sub));
                if !f.fixes.is_empty() {
                    CollapsingHeader::new(
                        RichText::new("Suggested fixes")
                            .color(c.accent)
                            .font(bold(14.)),
                    )
                    .id_salt(("fix", index, &f.title))
                    .default_open(index == 0 && f.severity <= Severity::Medium)
                    .show(ui, |ui| {
                        for fix in &f.fixes {
                            ui.label(format!("•  {fix}"));
                        }
                    });
                }
            });
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn export(&mut self, ctx: &Context, an: &Analysis, icon: Icon) {
        let csv = matches!(icon, Icon::Export);
        let text = if csv {
            report::hits_csv(an, self.compare.as_ref().and_then(|v| v.as_ref().ok()))
        } else {
            let song = self
                .chart
                .as_ref()
                .zip(self.compare.as_ref().and_then(|v| v.as_ref().ok()));
            report::text_report(
                self.rec.as_ref().unwrap(),
                an,
                &self.settings,
                song,
                self.include_raw,
            )
        };
        if matches!(icon, Icon::Copy) {
            ctx.copy_text(text);
            self.notify("Report copied to clipboard.", false);
        } else {
            let (file, ext) = if csv {
                ("kitdoctor-hits.csv", "csv")
            } else {
                ("kitdoctor-report.txt", "txt")
            };
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Report", &[ext])
                .set_file_name(file)
                .save_file()
            {
                match std::fs::write(&p, text) {
                    Ok(()) => self.notify(format!("Saved {}", p.display()), false),
                    Err(e) => self.notify(format!("Export failed. {e}"), true),
                }
            }
        }
    }
}

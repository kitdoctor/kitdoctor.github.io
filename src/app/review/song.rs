// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

impl Session {
    pub(in crate::app) fn song_tab(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let demo = self.playback.is_some();
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.;
            ui.horizontal_wrapped(|ui| {
                #[cfg(not(target_arch = "wasm32"))]
                if !demo
                    && action(
                        ui,
                        Icon::Open,
                        if self.chart.is_some() {
                            "Change chart"
                        } else {
                            "Load chart"
                        },
                        Kind::Primary,
                        true,
                    )
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Drum charts", &["chart", "mid", "midi"])
                        .pick_file()
                    {
                        self.load_chart(Some(p));
                    }
                }
                if let Some(ch) = &self.chart {
                    ui.label(RichText::new(&ch.title).font(bold(17.)))
                        .on_hover_text(
                            self.chart_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "Demo chart".into()),
                        );
                    if !demo && ui.small_button("Remove").clicked() {
                        self.chart = None;
                        self.compare_dirty = true;
                        self.cut = None;
                        self.editing_cut = None;
                        self.chart_path = None;
                        self.compare = None;
                    }
                } else if demo {
                    section(ui, Icon::Song, "Demo groove");
                } else {
                    ui.weak("Choose notes.chart or notes.mid from the song folder.");
                }
            });
            ui.horizontal_wrapped(|ui| {
                small(ui, "Difficulty");
                let mut diff = self.difficulty.unwrap_or(Difficulty::Expert);
                combo("difficulty", 106.)
                    .selected_text(diff.name())
                    .show_ui(ui, |ui| {
                        for d in Difficulty::ALL {
                            ui.selectable_value(&mut diff, d, d.name());
                        }
                    });
                if diff != self.difficulty.unwrap_or(Difficulty::Expert) {
                    self.difficulty = Some(diff);
                    if self.chart_path.is_some() || demo {
                        self.load_chart(self.chart_path.clone());
                    }
                }
                small(ui, "Speed");
                ui.add(
                    DragValue::new(&mut self.settings.song_speed_pct)
                        .range(10.0..=400.0)
                        .suffix("%"),
                );
                check(ui, &mut self.settings.pro_drums, "Pro drums")
                    .on_hover_text("Distinguish cymbals from toms");
                check(ui, &mut self.settings.double_kick, "Expert+ kick")
                    .on_hover_text("Include double kick notes");
            });
            ui.horizontal_wrapped(|ui| {
                small(ui, "Game");
                combo("game", 124.)
                    .selected_text(self.settings.game.name())
                    .show_ui(ui, |ui| {
                        for game in Game::ALL {
                            ui.selectable_value(&mut self.settings.game, game, game.name());
                        }
                    });
                let game = self.settings.game;
                let mut window = self.settings.window();
                for (side, ms) in [("Early", &mut window.early), ("Late", &mut window.late)] {
                    small(ui, side);
                    if ui
                        .add(
                            DragValue::new(ms)
                                .speed(1.)
                                .range(10.0..=250.0)
                                .fixed_decimals(0)
                                .suffix(" ms"),
                        )
                        .changed()
                    {
                        *ms = ms.round();
                    }
                }
                if window != self.settings.window() {
                    self.settings.windows.insert(game, window);
                }
                if self.settings.windows.contains_key(&game) && ui.link("Reset timing").clicked() {
                    self.settings.windows.remove(&game);
                }
            });
            small(ui, self.settings.game.hint());
            if let Some(e) = &self.chart_error {
                ui.colored_label(
                    c.red,
                    format!("{e} Check the difficulty or try a different chart."),
                );
            }
        });
        if self.rec.is_none() {
            self.empty(ui,Icon::Record,"Add your performance","Start recording before the song begins, or open a saved recording of the same song.");
            return;
        }
        if self.chart.is_none() {
            if self.chart_error.is_none() {
                ui.label(
                    "Load the matching chart to align your recording and review missed notes.",
                );
            }
            return;
        }
        self.song_range(ui);
        let Some(result) = &self.compare else { return };
        let comparison = match result {
            Ok(comp) => comp,
            Err(e) => {
                ui.colored_label(c.amber, e);
                return;
            }
        };
        let rate = 100. * comparison.hit as f64 / comparison.gems_considered.max(1) as f64;
        metrics(
            ui,
            [
                (
                    "Match rate",
                    format!("{rate:.1}%"),
                    if rate > 85. { c.good } else { c.amber },
                ),
                (
                    "Notes hit",
                    format!("{} / {}", comparison.hit, comparison.gems_considered),
                    c.ink,
                ),
                ("Missed", comparison.misses.len().to_string(), c.red),
                ("Extra hits", comparison.extras.len().to_string(), c.amber),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            small(
                ui,
                format!(
                    "Auto-aligned {:+.2} s   ·   Timing spread {:.0} ms   ·   Estimated results",
                    comparison.offset_ms / 1000.,
                    comparison.sd_err_ms
                ),
            );
            if ui.link("View timeline").clicked() {
                self.timeline.show = true;
                self.tab = Tab::Results;
            }
        });
        if comparison.gems_considered > 20 && rate < 40. {
            ui.colored_label(
                c.amber,
                "Low match rate. Check the song, speed, difficulty and lane bindings.",
            );
        }
        if comparison.sd_err_ms > 30. {
            ui.colored_label(
                c.amber,
                "Wide timing spread. Check MIDI latency and the hit window.",
            );
        }
        if self.chart.as_ref().is_some_and(|ch| ch.five_lane) {
            ui.colored_label(
                c.amber,
                "Five-lane chart. Check the orange lane in Bindings.",
            );
        }
        let mut misses = BTreeMap::new();
        for (_, reason) in &comparison.misses {
            *misses
                .entry(match reason {
                    MissReason::Unbound { .. } => "Unbound zone",
                    MissReason::TooSoft { .. } => "Below threshold",
                    MissReason::OtherLane { .. } => "Possible mistake · wrong lane",
                    MissReason::Timing { delta_ms } if *delta_ms < 0. => "Possible mistake · early",
                    MissReason::Timing { .. } => "Possible mistake · late",
                    MissReason::NothingTriggered => "No matching stroke",
                })
                .or_insert(0usize) += 1;
        }
        let mut extras = BTreeMap::new();
        for (_, reason) in &comparison.extras {
            *extras
                .entry(match reason {
                    ExtraReason::DoubleTrigger => "Double trigger",
                    ExtraReason::ZoneDouble => "Zone double",
                    ExtraReason::Crosstalk => "Crosstalk",
                    ExtraReason::Extra => "Possible mistake · extra stroke",
                })
                .or_insert(0usize) += 1;
        }
        ui.columns(2, |cols| {
            let rows = misses.len().max(extras.len()).max(1);
            for (ui, (title, counts)) in cols
                .iter_mut()
                .zip([("Missed notes", misses), ("Extra hits", extras)])
            {
                card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(24. + 44. * rows as f32);
                    ui.label(RichText::new(title).font(bold(16.)));
                    if counts.is_empty() {
                        ui.colored_label(c.good, "None detected");
                    }
                    for (name, n) in counts {
                        ui.horizontal(|ui| {
                            ui.weak(name);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(n.to_string()).font(bold(15.)));
                            });
                        });
                    }
                });
            }
        });
        if !comparison.mistakes.is_empty() {
            let an = self.analysis.as_ref().unwrap();
            card(ui).show(ui,|ui|{
                ui.set_width(ui.available_width());
                section(ui,Icon::Flag,&format!("Possible mistakes ({})",comparison.mistakes.len()));
                ui.weak("These strokes are included in the counts above. Check your lane bindings if the same pad keeps appearing.");
                ScrollArea::vertical().id_salt("mistakes").max_height(213.).show_rows(ui,32.,comparison.mistakes.len(),|ui,rows|{
                    for row in rows{
                        let (idx,mistake)=comparison.mistakes[row];
                        let h=an.hits[idx];
                        let seconds=h.t_ms/1000.;
                        ui.horizontal(|ui|{
                            if ui.link(format!("{seconds:.3} s")).clicked(){
                                self.timeline=Timeline{show:true,start:(seconds as f32-1.).max(0.),zoom:220.};
                                self.tab=Tab::Results;
                            }
                            let why=format!("{} · {}",self.settings.label_of(h.note),mistake.describe(self.settings.window()));
                            ui.add(Label::new(&why).truncate()).on_hover_text(why);
                        });
                    }
                });
            });
        }
        if comparison.misses.is_empty() {
            return;
        }
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, Icon::Clock, "Review missed notes");
            small(ui, "Select a timestamp to inspect the hit on the timeline.");
            ScrollArea::vertical()
                .id_salt("misses")
                .max_height(300.)
                .show_rows(ui, 32., comparison.misses.len(), |ui, rows| {
                    for i in rows {
                        let (g, r) = &comparison.misses[i];
                        let seconds = (g.t_ms + comparison.offset_ms) / 1000.;
                        let why = match r {
                            MissReason::Unbound { note } => {
                                format!("{} is unbound", self.settings.label_of(*note))
                            }
                            MissReason::TooSoft { note, vel } => format!(
                                "{} velocity {} is below {}",
                                self.settings.label_of(*note),
                                vel,
                                self.settings.threshold_of(*note)
                            ),
                            MissReason::OtherLane { note } => {
                                format!(
                                    "Possible mistake · {} fired instead",
                                    self.settings.label_of(*note)
                                )
                            }
                            MissReason::Timing { delta_ms } => chart::Mistake::Timing {
                                delta_ms: *delta_ms,
                            }
                            .describe(self.settings.window()),
                            MissReason::NothingTriggered => {
                                "No matching stroke · possible missing hit".into()
                            }
                        };
                        ui.horizontal(|ui| {
                            if ui.link(format!("{seconds:.3} s")).clicked() {
                                self.timeline = Timeline {
                                    show: true,
                                    start: (seconds as f32 - 1.).max(0.),
                                    zoom: 220.,
                                };
                                self.tab = Tab::Results;
                            }
                            ui.colored_label(c.lane(g.lane.color()), g.lane.name());
                            ui.add(Label::new(&why).truncate()).on_hover_text(why);
                        });
                    }
                });
        });
    }
}

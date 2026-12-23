// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

impl Session {
    pub(super) fn shell(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let compact = ui.available_width() < 1050.;
        let demo = self.playback.is_some();
        let sidebar = if compact { 184. } else { 216. };
        let pad = if compact { 16 } else { 26 };
        Panel::left("nav")
            .exact_size(sidebar)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(c.rail)
                    .inner_margin(Margin::symmetric(if compact { 10 } else { 16 }, 20)),
            )
            .show(ui, |ui| {
                let r = ui.max_rect();
                ui.painter().vline(
                    r.right() + if compact { 9. } else { 15. },
                    r.top() - 20.0..=r.bottom() + 20.,
                    Stroke::new(1., c.rule),
                );
                let (logo, _) = ui.allocate_exact_size(vec2(r.width(), 44.), Sense::hover());
                let center = logo.left_center() + vec2(23., 0.);
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_center_size(center, Vec2::splat(37.)),
                    11,
                    c.primary,
                );
                draw(p, Icon::Drum, center, 24., Color32::WHITE);
                p.text(
                    center + vec2(29., -1.),
                    Align2::LEFT_CENTER,
                    "KitDoctor",
                    heavy(23.),
                    c.ink,
                );
                ui.add_space(23.);
                ui.horizontal(|ui| {
                    ui.add_space(10.);
                    ui.label(
                        RichText::new("WORKSPACE")
                            .font(bold(11.))
                            .extra_letter_spacing(1.45)
                            .color(c.sub),
                    );
                });
                ui.add_space(3.);
                ui.spacing_mut().item_spacing.y = 5.;
                for t in [Tab::Live, Tab::Bindings, Tab::Results, Tab::Song] {
                    self.nav(ui, t);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let width = ui.available_width();
                    segment(
                        ui,
                        &mut self.settings.dark_mode,
                        [(Icon::Sun, "Light"), (Icon::Moon, "Dark")],
                        width,
                    );
                    ui.add_space(8.);
                    self.nav(ui, Tab::Help);
                    self.nav(ui, Tab::Settings);
                    ui.add_space(6.);
                    rule(ui);
                    ui.add_space(12.);
                    if !self.connected() && !demo {
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(width, if compact { 71. } else { 84. }),
                            Sense::click(),
                        );
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let label = "Try demo";
                        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
                        let t = ui
                            .ctx()
                            .animate_bool(resp.id.with("hot"), resp.hovered() || resp.has_focus());
                        let p = ui.painter();
                        p.rect(
                            rect,
                            12,
                            mix(c.tint(c.accent), c.accent, t * 0.08),
                            Stroke::new(1., mix(c.rule, c.accent, 0.28 + t * 0.4)),
                            StrokeKind::Inside,
                        );
                        let a = rect.left_center() + vec2(19., -12.);
                        draw(p, Icon::Play, a, 16., c.accent);
                        p.text(
                            a + vec2(15., 0.),
                            Align2::LEFT_CENTER,
                            label,
                            bold(15.),
                            c.accent,
                        );
                        draw(
                            p,
                            Icon::Next,
                            rect.right_center() + vec2(-18. + t * 2., -12.),
                            15.,
                            c.accent,
                        );
                        p.text(
                            rect.left_center() + vec2(12., 13.),
                            Align2::LEFT_CENTER,
                            "No kit required",
                            FontId::proportional(13.),
                            c.sub,
                        );
                        if resp.clicked() {
                            self.toggle_demo = true;
                        }
                    }
                });
            });
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(c.bg)
                    .inner_margin(Margin::symmetric(pad, 16)),
            )
            .show(ui, |ui| {
                self.header(ui);
                if matches!(self.tab, Tab::Results | Tab::Song | Tab::Bindings) {
                    self.analyze();
                }
                ui.add_space(10.);
                if let Some((text, error, time)) = &self.notice {
                    let age = time.elapsed();
                    let mut clear = !*error && age > Duration::from_secs(4);
                    if !*error {
                        ui.ctx()
                            .request_repaint_after(Duration::from_secs(4).saturating_sub(age));
                    }
                    if !clear {
                        let color = if *error { c.red } else { c.good };
                        Frame::new()
                            .fill(c.tint(color))
                            .corner_radius(10)
                            .inner_margin(10)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                                        clear = true;
                                    }
                                    ui.add(Label::new(RichText::new(text).color(color)).wrap());
                                });
                            });
                    }
                    if clear {
                        self.notice = None;
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                let importing = self.tab == Tab::Bindings && self.import.is_some();
                #[cfg(target_arch = "wasm32")]
                let importing = false;
                ScrollArea::vertical()
                    .id_salt(("page", self.tab, demo, self.timeline.show, importing))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 12.;
                        ui.push_id(self.tab, |ui| match self.tab {
                            Tab::Live => self.live_tab(ui),
                            Tab::Bindings => self.bindings_tab(ui),
                            Tab::Settings => self.settings_tab(ui),
                            Tab::Help => self.help_tab(ui),
                            Tab::Song => self.song_tab(ui),
                            Tab::Results => self.results_tab(ui),
                        });
                        ui.add_space(5.);
                    });
            });
        #[cfg(not(target_arch = "wasm32"))]
        if self.pending.is_some() {
            self.save_prompt(ui.ctx());
        }
    }
    fn nav(&mut self, ui: &mut Ui, tab: Tab) {
        let c = palette(ui);
        let (name, icon) = tab.label();
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
        let res = res.on_hover_cursor(CursorIcon::PointingHand);
        if res.clicked() {
            self.tab = tab;
        }
        let selected = self.tab == tab;
        res.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, name));
        let active = ui.ctx().animate_bool(res.id.with("current"), selected);
        let hover = ui
            .ctx()
            .animate_bool(res.id.with("hover"), res.hovered() || res.has_focus());
        let color = mix(mix(c.sub, c.ink, hover), c.accent, active);
        let p = ui.painter();
        p.rect_filled(
            r,
            10,
            mix(mix(c.rail, c.surface, hover), c.tint(c.accent), active),
        );
        draw(p, icon, r.left_center() + vec2(23., 0.), 19., color);
        p.text(
            r.left_center() + vec2(44., 0.),
            Align2::LEFT_CENTER,
            name,
            bold(15.),
            color,
        );
        if tab == Tab::Results && self.unsaved {
            p.circle_filled(r.right_center() - vec2(16., 0.), 4., c.amber);
        }
    }
    fn header(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let demo = self.playback.is_some();
        let narrow = ui.available_width() < 835.;

        ui.horizontal(|ui| {
            ui.set_height(47.);
            ui.label(RichText::new(self.tab.label().0).font(heavy(if narrow { 24. } else { 28. })));
            ui.add_space(3.);
            if let Some(t) = self.rec_started {
                tag(
                    ui,
                    &format!(
                        "{}   {} hits",
                        clock(t.elapsed().as_secs_f64()),
                        self.recorded_hits
                    ),
                    c.red,
                );
            } else if demo {
                tag(ui, "Demo", c.accent);
            } else if self.connected() {
                tag(ui, "Connected", c.good);
            } else {
                tag(ui, "Disconnected", c.sub);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if demo {
                    if action(ui, Icon::Close, "Exit demo", Kind::Neutral, true).clicked() {
                        self.toggle_demo = true;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    return;
                }
                #[cfg(not(target_arch = "wasm32"))]
                if self.rec_started.is_some() {
                    if action(ui, Icon::Stop, "Stop", Kind::Danger, true).clicked() {
                        self.stop();
                    }
                } else {
                    if action(ui, Icon::Record, "Record", Kind::Record, self.connected())
                        .on_hover_text(if !self.connected() {
                            "Connect a MIDI input on Live monitor first"
                        } else {
                            "Start a new recording"
                        })
                        .clicked()
                    {
                        if self.unsaved {
                            self.pending = Some(Pending::Record);
                        } else {
                            self.start();
                        }
                    }
                    if self.rec.is_some()
                        && action(
                            ui,
                            Icon::Save,
                            if narrow { "" } else { "Save recording" },
                            if self.unsaved {
                                Kind::Primary
                            } else {
                                Kind::Neutral
                            },
                            true,
                        )
                        .on_hover_text("Save recording as JSON")
                        .clicked()
                    {
                        self.save_recording();
                    }
                    if action(
                        ui,
                        Icon::Open,
                        if narrow { "Open" } else { "Open recording" },
                        Kind::Neutral,
                        true,
                    )
                    .on_hover_text("Open a KitDoctor JSON recording")
                    .clicked()
                    {
                        self.open();
                    }
                }
            });
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn save_prompt(&mut self, ctx: &Context) {
        let mut proceed = false;
        let mut cancel = false;
        let modal = Modal::new(Id::unique("replace")).show(ctx, |ui| {
            ui.set_width(402.);
            ui.heading("Save this recording?");
            ui.label("Your latest take is still in memory. Save a copy to keep it.");
            if let Some((msg, true, _)) = &self.notice {
                ui.colored_label(palette(ui).red, msg);
            }
            ui.add_space(10.);
            ui.horizontal(|ui| {
                if action(ui, Icon::Save, "Save", Kind::Primary, true).clicked() {
                    proceed = self.save_recording();
                }
                if action(ui, Icon::Trash, "Discard", Kind::Neutral, true).clicked() {
                    proceed = true;
                }
                cancel = ui.button("Cancel").clicked();
            });
        });
        if proceed {
            match self.pending.take() {
                Some(Pending::Open(paths)) => self.load_files(paths),
                Some(Pending::Record) => self.start(),
                Some(Pending::Close) => {
                    self.unsaved = false;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                None => {}
            }
        } else if cancel || modal.should_close() {
            self.pending = None;
        }
    }
    pub(super) fn empty(&mut self, ui: &mut Ui, icon: Icon, title: &str, guide: &str) {
        card(ui).inner_margin(30).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, icon, title);
            ui.label(RichText::new(guide).color(palette(ui).sub));
            ui.horizontal_wrapped(|ui| {
                if action(ui, Icon::Pulse, "Live monitor", Kind::Primary, true).clicked() {
                    self.tab = Tab::Live;
                }
                if !self.connected()
                    && action(ui, Icon::Play, "Try demo", Kind::Neutral, true).clicked()
                {
                    self.toggle_demo = true;
                }
            });
        });
    }
}

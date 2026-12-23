// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

impl Session {
    pub(super) fn bindings_tab(&mut self, ui: &mut Ui) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.import.is_some() {
            self.import_tab(ui);
            return;
        }
        let c = palette(ui);
        if self.settings.notes.is_empty() {
            card(ui).inner_margin(24).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section(ui, Icon::Bind, "Map your drum pads");
                ui.weak("Connect a kit and play each pad, or open a recording. KitDoctor suggests a lane for every note automatically.");
                ui.horizontal_wrapped(|ui| {
                    if action(ui, Icon::Pulse, "Live monitor", Kind::Primary, true).clicked() {
                        self.tab = Tab::Live;
                    }
                    if !self.connected() && action(ui, Icon::Play, "Try demo", Kind::Neutral, true).clicked() {
                        self.toggle_demo = true;
                    }
                });
                ui.add_space(6.);
                rule(ui);
                ui.add_space(4.);
                section(ui, Icon::Open, "Already mapped in a game?");
                ui.weak("Review your YARG, Clone Hero or Phase Shift bindings, or start with a Stage Tour layout.");
                #[cfg(not(target_arch = "wasm32"))]
                self.import_actions(ui);
            });
            return;
        }
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui|{
                section(ui,Icon::Bind,"Game lanes");
                tag(ui,if self.settings.bindings_confirmed{"Confirmed"}else{"Review needed"},if self.settings.bindings_confirmed{c.good}else{c.amber});
                #[cfg(not(target_arch = "wasm32"))]
                self.import_actions(ui);
            });
            if self.playback.is_some() {
                ui.weak(format!("This sample uses {} MIDI notes. Search for “ride” to see the bow, bell and edge.", self.settings.notes.len()));
            } else {
                ui.weak("Match each note to its lane in your game. Choose Unbound for unused zones. These changes only affect KitDoctor.");
            }
            ui.horizontal_wrapped(|ui|{
                ui.add(TextEdit::singleline(&mut self.binding_filter).hint_text("Find a pad or MIDI note").desired_width(185.));
                if !self.binding_filter.is_empty()&&ui.small_button("Clear").clicked(){self.binding_filter.clear();}
                check(ui,&mut self.settings.bindings_confirmed,"These lanes match my game");
                if self.analysis.is_some()&&ui.link("View results").clicked(){self.tab=Tab::Results;}
            });
        });
        let mut notes: Vec<_> = self.settings.notes.keys().copied().collect();
        notes.sort_by_key(|&n| (drummap::info(n).pad, n));
        let filter = self.binding_filter.trim().to_lowercase();
        notes.retain(|&n| {
            self.settings.label_of(n).to_lowercase().contains(&filter)
                || drummap::info(n).name.to_lowercase().contains(&filter)
        });
        let global = self.settings.game_vel_threshold;
        let mut remove = None;
        card(ui).inner_margin(14).show(ui,|ui|{
            ui.set_width(ui.available_width());
            let wide=ui.available_width()>815.;
            if notes.is_empty(){ui.weak("No matching notes. Try a different name or number.");return;}
            ScrollArea::horizontal().id_salt("note_table").show(ui,|ui|{
                Grid::new("notes").min_col_width(22.).spacing([if wide{15.}else{8.},9.]).show(ui,|ui|{
                    for header in ["Note","Pad / zone","Game lane","Your label","Threshold"]{small(ui,header);}
                    if wide{small(ui,"Hits");small(ui,"Median");}
                    ui.end_row();
                    for n in notes{
                        let ns=self.settings.notes.get_mut(&n).unwrap();
                        let (count,median)=self.analysis.as_ref().and_then(|a|a.stats.iter().find(|s|s.note==n)).map_or((0,0),|s|(s.count,s.median));
                        ui.monospace(n.to_string());
                        ui.label(drummap::info(n).name).on_hover_text(format!("{count} recorded hits · Median velocity {median}"));
                        let previous=ns.lane;
                        combo(("lane",n),if wide{165.}else{146.}).selected_text(match ns.lane{
                            Some(l)=>RichText::new(l.name()).color(c.lane(l.color())),
                            None=>RichText::new("Unbound").color(c.sub),
                        }).show_ui(ui,|ui|{
                            ui.selectable_value(&mut ns.lane,None,"Unbound");
                            for l in Lane::ALL{ui.selectable_value(&mut ns.lane,Some(l),RichText::new(l.name()).color(c.lane(l.color())));}
                        });
                        if ns.lane!=previous{self.settings.bindings_confirmed=false;}
                        ui.add_sized([if wide{154.}else{108.},32.],TextEdit::singleline(&mut ns.label).id_salt(("label",n)).hint_text("Label"));
                        ui.horizontal(|ui|{
                            let mut own=ns.vel_threshold.is_some();
                            if check(ui,&mut own,"").on_hover_text("Use a separate velocity threshold for this note").changed(){ns.vel_threshold=own.then_some(global);}
                            if let Some(v)=&mut ns.vel_threshold{ui.add(DragValue::new(v).range(0..=127));}
                            else{small(ui,format!("Auto ({global})"));}
                        });
                        if wide{ui.label(count.to_string());ui.label(if count==0{"—".into()}else{median.to_string()});}
                        if count==0&&ui.small_button("×").on_hover_text("Forget this note").clicked(){remove=Some(n);}
                        ui.end_row();
                    }
                });
            });
            rule(ui);
            ui.weak("Check a threshold to override the game setting for that note. Auto uses the value in Settings.");
            if self.confirm_reset{
                ui.horizontal_wrapped(|ui|{
                    ui.label("Replace all lanes with standard guesses?");
                    if action(ui,Icon::Reset,"Reset lanes",Kind::Danger,true).clicked(){
                        for (n,ns) in &mut self.settings.notes{ns.lane=drummap::info(*n).default_lane;}
                        self.settings.bindings_confirmed=false;
                        self.confirm_reset=false;
                    }
                    if ui.button("Cancel").clicked(){self.confirm_reset=false;}
                });
            }else if ui.button("Reset lanes to defaults…").clicked(){self.confirm_reset=true;}
        });
        if let Some(n) = remove {
            self.settings.notes.remove(&n);
            self.monitor.notes.remove(&n);
        }
    }
    pub(super) fn settings_tab(&mut self, ui: &mut Ui) {
        #[cfg(not(target_arch = "wasm32"))]
        let demo = self.playback.is_some();
        let s = &mut self.settings;
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, Icon::Drum, "Kit and game");
            setting(
                ui,
                "Drum module",
                "Use your brand’s terminology in suggested fixes.",
                |ui| {
                    combo("brand", 249.)
                        .selected_text(s.brand.name())
                        .show_ui(ui, |ui| {
                            for brand in Brand::ALL {
                                ui.selectable_value(&mut s.brand, brand, brand.name());
                            }
                        });
                },
            );
            rule(ui);
            setting(
                ui,
                "Game velocity threshold",
                "Match your in-game setting. Set to 0 to turn this check off.",
                |ui| {
                    ui.add(Slider::new(&mut s.game_vel_threshold, 0..=127));
                },
            );
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                section(ui, Icon::Tune, "Trigger detection");
                if ui
                    .button("Restore defaults")
                    .on_hover_text("Reset the four detection controls below")
                    .clicked()
                {
                    let d = Settings::default();
                    s.retrigger_ms = d.retrigger_ms;
                    s.zone_double_ms = d.zone_double_ms;
                    s.crosstalk_ms = d.crosstalk_ms;
                    s.crosstalk_ratio = d.crosstalk_ratio;
                }
            });
            for (name, desc, value, min, max) in [
                (
                    "Double trigger window",
                    "Two strikes on the same note.",
                    &mut s.retrigger_ms,
                    10.,
                    80.,
                ),
                (
                    "Zone double window",
                    "Two zones on one pad firing together.",
                    &mut s.zone_double_ms,
                    2.,
                    40.,
                ),
                (
                    "Crosstalk window",
                    "A second pad firing after a strong hit.",
                    &mut s.crosstalk_ms,
                    5.,
                    60.,
                ),
            ] {
                setting(ui, name, desc, |ui| {
                    ui.add(Slider::new(value, min..=max).integer().suffix(" ms"));
                });
            }
            setting(
                ui,
                "Crosstalk strength",
                "Maximum velocity relative to the stronger hit.",
                |ui| {
                    let mut pct = s.crosstalk_ratio * 100.;
                    if ui
                        .add(Slider::new(&mut pct, 10.0..=80.0).integer().suffix("%"))
                        .changed()
                    {
                        s.crosstalk_ratio = pct / 100.;
                    }
                },
            );
        });
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, Icon::Sun, "Appearance");
            ui.horizontal_wrapped(|ui| {
                segment(
                    ui,
                    &mut s.dark_mode,
                    [(Icon::Sun, "Light"), (Icon::Moon, "Dark")],
                    193.,
                );
                check(ui, &mut s.reduce_motion, "Reduce motion");
            });
        });
        #[cfg(not(target_arch = "wasm32"))]
        small(
            ui,
            if demo {
                "Demo kit settings are temporary. Appearance preferences are saved.".into()
            } else {
                format!("Changes save automatically to {}", config_path().display())
            },
        );
        #[cfg(target_arch = "wasm32")]
        small(ui, "Changes only last until you close the demo.");
    }
    pub(super) fn help_tab(&mut self, ui: &mut Ui) {
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            #[cfg(target_arch = "wasm32")]
            section(ui,Icon::Help,"Explore the sample recording");
            #[cfg(not(target_arch = "wasm32"))]
            section(ui,Icon::Help,"Your first kit check");
            for (num,title,body,tab) in [
                #[cfg(target_arch = "wasm32")]
                ("1","Watch the sample kit","Pause or replay the groove. Hover over a drum to check its lane and watch the velocity meters.",Tab::Live),
                #[cfg(not(target_arch = "wasm32"))]
                ("1","Connect your module","Select your MIDI input, then Connect. Hit every head, rim, bell and edge. Try the hi-hat open and closed.",Tab::Live),
                ("2","Check your lanes","Match the notes to your in-game lanes. Confirm them once every zone looks right.",Tab::Bindings),
                ("3","Match your game settings","Choose the module brand and set the velocity threshold used by the game.",Tab::Settings),
                #[cfg(target_arch = "wasm32")]
                ("4","Inspect flagged hits","Open the timeline to see what happened. Try a different hit window in Song check and compare the results.",Tab::Results),
                #[cfg(not(target_arch = "wasm32"))]
                ("4","Record a short test","Record soft and strong hits, a steady groove and a few fills. Press Stop to see suggested fixes. Change one thing at a time and retest.",Tab::Live),
            ]{
                rule(ui);
                ui.horizontal(|ui|{
                    ui.label(RichText::new(format!("{num}.  {title}")).font(bold(15.)));
                    if ui.link(tab.label().0).clicked(){self.tab=tab;}
                });
                ui.weak(body);
            }
        });
        card(ui).show(ui,|ui|{
            ui.set_width(ui.available_width());
            section(ui,Icon::Info,"Common questions");
            #[cfg(target_arch = "wasm32")]
            ui.weak("Download KitDoctor to connect your own kit, record, import files and export reports.");
            for (q,a) in [
                ("Why is my module missing?","Connect and power on the kit, then refresh the input list. Close any other program using the device and try again."),
                ("Can I reuse my game bindings?","Choose Bindings → Import bindings. Pick a game and a drum profile, or choose Browse for a custom install. Review the lanes and velocity thresholds before applying. Undo import restores the previous bindings during this session."),
                ("How do I record while playing?","If the game and KitDoctor can both open the module, use it directly. Otherwise use a virtual MIDI port such as loopMIDI on Windows, IAC Driver on Mac, or a virtual ALSA port on Linux. Choose the module for input and the virtual port for MIDI thru, then Connect. Select that virtual port in the game and rebind the notes."),
                ("How do I compare a song?","Record the song, then open Song check and choose the matching drum chart. Match the game, difficulty, speed and drum mode. Edit range lets you trim menu taps and loose hits without changing the recording."),
                ("How do I read the timing?","Early and Late set the allowed milliseconds on either side of an aligned note. Hover over a stroke in Timeline to see its timing. Auto-alignment absorbs steady delay, so results can differ from your game."),
                ("What counts as a possible mistake?","A nearby wrong lane, a stroke just outside the timing window or a clean extra hit. Check the bindings first. Missing MIDI can mean either a missed stroke or a failed trigger."),
                ("Can I use Stage Tour or another game?","Yes, if your computer sees your drums as a MIDI input. Four pads and a kick usually work with Pro drums off. Song check needs a matching .chart or drum MIDI file. KitDoctor cannot read a game’s song library."),
                ("What should I adjust first?","Check each zone’s binding. For doubles, try more retrigger cancellation. For crosstalk, check rack vibration and increase cancellation on the receiving pad. For missing light hits, compare your game threshold with your softest strikes."),
                ("How do I share a report?","In Results choose Export. Copy a report to paste into a chat or save a text file. You can omit raw hits from either. The CSV always includes individual hits."),
            ]{CollapsingHeader::new(RichText::new(q).font(bold(15.))).show(ui,|ui|{ui.label(a);});}
        });
        small(
            ui,
            format!(
                "KitDoctor {}  ·  © KitDoctor contributors  ·  GPLv3  ·  No warranty",
                env!("CARGO_PKG_VERSION")
            ),
        );
        small(ui, "Recordings stay on your computer. See LICENSE and NOTICE for terms. Original project and code at kitdoctor.github.io.");
    }
}
fn setting(ui: &mut Ui, name: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let w = ui.available_width() - 273.;
        ui.allocate_ui_with_layout(vec2(w, 43.), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 2.;
            ui.label(RichText::new(name).font(bold(15.)));
            ui.label(RichText::new(desc).size(13.5).weak());
        });
        ui.spacing_mut().slider_width = 163.;
        control(ui);
    });
}

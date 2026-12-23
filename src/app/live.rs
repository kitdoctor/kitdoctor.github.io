// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;

mod kit;

#[derive(Default)]
pub(super) struct Monitor {
    pub(super) notes: BTreeMap<u8, Strike>,
    recent: VecDeque<(Instant, MidiEv)>,
    messages: bool,
    preview: Option<(u8, Instant, u8)>,
}
pub(super) struct Strike {
    at: Instant,
    velocity: u8,
    count: usize,
    gap: Option<f64>,
}

pub(super) struct Playback {
    position: f64,
    start: Option<Instant>,
    next: usize,
}
impl Playback {
    pub(super) fn new(r: &Recording) -> Self {
        let mut p = Self {
            position: 0.,
            start: None,
            next: 0,
        };
        p.rewind(r);
        p
    }
    fn rewind(&mut self, r: &Recording) {
        self.position = r.events.first().map_or(0., |e| e.t_ms);
        self.start = Some(Instant::now());
        self.next = 0;
    }
    fn time(&self) -> f64 {
        self.position + self.start.map_or(0., |t| t.elapsed().as_secs_f64() * 1000.)
    }
    fn drain(&mut self, r: &Recording) -> Vec<(Instant, MidiEv)> {
        let now = Instant::now();
        let ms = self.time();
        let first = self.next;
        while self.next < r.events.len() && r.events[self.next].t_ms <= ms {
            self.next += 1;
        }
        if self.next == r.events.len() {
            self.position = r.duration_ms();
            self.start = None;
        }
        r.events[first..self.next]
            .iter()
            .map(|e| {
                (
                    now.checked_sub(Duration::from_secs_f64((ms - e.t_ms) / 1000.))
                        .unwrap_or(now),
                    e.clone(),
                )
            })
            .collect()
    }
}

impl Monitor {
    fn add(&mut self, time: Instant, e: MidiEv) {
        if e.kind == EvKind::NoteOn {
            let prev = self.notes.get(&e.d1);
            let count = prev.map_or(1, |p| p.count + 1);
            let gap = prev.map(|p| time.saturating_duration_since(p.at).as_secs_f64() * 1000.);
            self.notes.insert(
                e.d1,
                Strike {
                    at: time,
                    velocity: e.d2,
                    count,
                    gap,
                },
            );
        }
        if matches!(e.kind, EvKind::NoteOn | EvKind::Cc | EvKind::PolyAt) {
            self.recent.push_front((time, e));
            self.recent.truncate(100);
        }
    }
    fn clear(&mut self) {
        self.notes.clear();
        self.recent.clear();
        self.preview = None;
    }
}
impl Session {
    pub(super) fn update_monitor(&mut self, ctx: &Context) {
        let events = if let (Some(play), Some(rec)) = (&mut self.playback, &self.rec) {
            if play.start.is_some() {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            play.drain(rec)
        } else {
            #[cfg(target_arch = "wasm32")]
            return;
            #[cfg(not(target_arch = "wasm32"))]
            self.live_events(ctx)
        };
        self.process_events(events);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn live_events(&self, ctx: &Context) -> Vec<(Instant, MidiEv)> {
        if let Some(c) = &self.conn {
            debug_assert_eq!(c.is_recording(), self.rec_started.is_some());
            ctx.request_repaint_after(Duration::from_millis(if self.tab == Tab::Live {
                16
            } else {
                50
            }));
            c.shared
                .live
                .lock()
                .map(|mut q| q.drain(..).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    }
    fn process_events(&mut self, events: Vec<(Instant, MidiEv)>) {
        for (time, e) in events {
            if e.kind == EvKind::NoteOn {
                self.settings.observe_note(e.d1);
                if self.rec_started.is_some_and(|t| time >= t) {
                    self.recorded_hits += 1;
                }
            }
            self.monitor.add(time, e);
        }
    }
    pub(super) fn live_tab(&mut self, ui: &mut Ui) {
        if self.playback.is_some() {
            self.transport(ui);
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            self.routing(ui);
        }
        self.kit_and_meters(ui);
        self.activity(ui);
    }
    fn transport(&mut self, ui: &mut Ui) {
        let (Some(play), Some(rec)) = (&mut self.playback, &self.rec) else {
            return;
        };
        let c = palette(ui);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let end = play.next == rec.events.len();
                let playing = play.start.is_some();
                if action(
                    ui,
                    if playing { Icon::Pause } else { Icon::Play },
                    if playing {
                        "Pause"
                    } else if end {
                        "Replay"
                    } else {
                        "Resume"
                    },
                    Kind::Subtle,
                    true,
                )
                .clicked()
                {
                    if playing {
                        play.position = play.time();
                        play.start = None;
                    } else if end {
                        self.monitor.clear();
                        play.rewind(rec);
                    } else {
                        play.start = Some(Instant::now());
                    }
                }
                ui.label(RichText::new("TD-17 demo").font(bold(15.)));
                let w = (ui.available_width() - 284.).max(60.);
                let (r, _) = ui.allocate_exact_size(vec2(w, 6.), Sense::hover());
                ui.painter().rect_filled(r, 3, c.edge);
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        r.min,
                        vec2(
                            w * (play.time() / rec.duration_ms()).clamp(0., 1.) as f32,
                            6.,
                        ),
                    ),
                    3,
                    c.accent,
                );
                small(
                    ui,
                    format!(
                        "{}  /  {}",
                        clock(play.time() / 1000.),
                        clock(rec.duration_ms() / 1000.)
                    ),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, Icon::Results, "View results", Kind::Primary, true).clicked() {
                        self.tab = Tab::Results;
                    }
                });
            });
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn routing(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        let connected = self.conn.is_some();
        let scanning = self.port_scan.is_some();
        card(ui).inner_margin(Margin::symmetric(18,14)).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y=36.;
            ui.spacing_mut().item_spacing=vec2(12.,5.);
            let narrow=ui.available_width()<750.;
            let label=if self.settings.midi_thru.is_empty(){"MIDI thru · Off"}else{"MIDI thru · On"};
            ui.horizontal(|ui|{
                let width=(ui.available_width()-if narrow{368.}else{459.}).max(160.);
                small(ui,"MIDI input");
                ui.add_enabled_ui(!connected && !scanning && !self.in_ports.is_empty(),|ui|{
                    ui.set_width(width);
                    combo("input",width).selected_text(if scanning{"Looking for devices…"}else if self.settings.midi_in.is_empty(){"No devices found"}else{self.settings.midi_in.as_str()})
                        .show_ui(ui,|ui|{
                            for port in &self.in_ports{ui.selectable_value(&mut self.settings.midi_in,port.clone(),port);}
                        }).response.on_hover_text(&self.settings.midi_in);
                });
                if action(ui,Icon::Reset,"",Kind::Neutral,!connected && !scanning).on_hover_text("Refresh MIDI ports").clicked(){
                    self.port_scan=Some(midi_in::scan());
                }
                if connected {
                    if action(ui,Icon::LinkOff,"Disconnect",Kind::Neutral,self.rec_started.is_none()).on_hover_text("Disconnect the MIDI input after recording").clicked(){
                        self.conn=None;
                        self.monitor.clear();
                    }
                }else if action(ui,Icon::Connect,"Connect",Kind::Primary,!scanning && !self.settings.midi_in.is_empty()).on_hover_text("Connect to the selected input").clicked(){self.connect();}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    let res=action(ui,Icon::Tune,if narrow{"Thru"}else{label},if self.settings.midi_thru.is_empty(){Kind::Neutral}else{Kind::Subtle},!connected).on_hover_text(if connected{format!("MIDI thru output · {}. Disconnect to edit.",self.settings.midi_thru)}else{"Optional MIDI output for your game".into()});
                    if !connected{
                        Popup::menu(&res).width(268.).show(|ui|{
                            ui.set_width(252.);
                            ui.label(RichText::new("MIDI thru").font(bold(16.)));
                            ui.weak("Forward hits to a virtual port while you play. Choose that port as your game’s input.");
                            rule(ui);
                            ui.selectable_value(&mut self.settings.midi_thru,String::new(),"Off");
                            for port in &self.out_ports{ui.selectable_value(&mut self.settings.midi_thru,port.clone(),port);}
                        });
                    }
                });
            });
            if !scanning&&self.in_ports.is_empty(){ui.label(RichText::new("Power on your module, plug it in and refresh the MIDI ports. You can also try the demo.").color(c.sub));}
        });
    }
    fn activity(&mut self, ui: &mut Ui) {
        let active = self.connected() || self.playback.is_some();
        let c = palette(ui);
        let m = &mut self.monitor;
        card(ui)
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    section(ui, Icon::List, "MIDI activity");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if action(ui, Icon::Trash, "", Kind::Neutral, !m.recent.is_empty())
                            .on_hover_text("Clear live counts and messages. Recordings are kept.")
                            .clicked()
                        {
                            m.clear();
                        }
                        segment(
                            ui,
                            &mut m.messages,
                            [(Icon::Notes, "Notes"), (Icon::List, "Messages")],
                            204.,
                        );
                    });
                });
                rule(ui);
                if m.messages && !m.recent.is_empty() {
                    let mut prev = BTreeMap::new();
                    let lines: Vec<_> = m
                        .recent
                        .iter()
                        .rev()
                        .map(|(t, e)| {
                            let ago = format!("{:>5.1}s", t.elapsed().as_secs_f32());
                            let (msg, ink) = match e.kind {
                                EvKind::NoteOn => {
                                    let warn = prev
                                        .insert(e.d1, *t)
                                        .map(|p| {
                                            t.saturating_duration_since(p).as_secs_f64() * 1000.
                                        })
                                        .filter(|v| *v < self.settings.retrigger_ms);
                                    let suffix = warn.map_or(String::new(), |v| {
                                        format!("    Possible double ({v:.0} ms)")
                                    });
                                    (
                                        format!(
                                            "HIT    {:<26}  Velocity {:>3}{suffix}",
                                            self.settings.label_of(e.d1),
                                            e.d2
                                        ),
                                        if warn.is_some() { c.amber } else { c.ink },
                                    )
                                }
                                EvKind::Cc => (
                                    format!(
                                        "CC {:>3}   {}{}",
                                        e.d1,
                                        e.d2,
                                        if e.d1 == 4 {
                                            "    Hi-hat pedal position"
                                        } else {
                                            ""
                                        }
                                    ),
                                    c.sub,
                                ),
                                _ => (format!("AFTERTOUCH   Note {}   {}", e.d1, e.d2), c.sub),
                            };
                            (format!("{ago} ago    {msg}"), ink)
                        })
                        .collect();
                    ScrollArea::vertical()
                        .id_salt("log")
                        .max_height(255.)
                        .show(ui, |ui| {
                            for (text, col) in lines.iter().rev() {
                                ui.label(RichText::new(text).monospace().color(*col));
                            }
                        });
                } else if m.notes.is_empty() {
                    ui.add_space(4.);
                    ui.vertical_centered(|ui| {
                        let msg = if active {
                            "Hit a pad to see its note, lane and velocity."
                        } else {
                            "Connect your kit or try the demo to see incoming MIDI notes."
                        };
                        ui.label(RichText::new(msg).color(c.sub));
                    });
                    ui.add_space(6.);
                } else {
                    let mut notes: Vec<_> = m.notes.iter().collect();
                    notes.sort_by_key(|(&n, _)| (drummap::info(n).pad, n));
                    ScrollArea::horizontal()
                        .id_salt("live_table")
                        .show(ui, |ui| {
                            Grid::new("live_notes")
                                .num_columns(6)
                                .min_col_width(57.)
                                .spacing([15., 8.])
                                .show(ui, |ui| {
                                    for head in [
                                        "Note",
                                        "Pad / zone",
                                        "Lane in game",
                                        "Velocity",
                                        "Hits",
                                        "Previous gap",
                                    ] {
                                        small(ui, head);
                                    }
                                    ui.end_row();
                                    for (&n, s) in notes {
                                        ui.monospace(n.to_string());
                                        ui.label(self.settings.label_of(n));
                                        if let Some(l) = self.settings.lane_of(n) {
                                            ui.colored_label(c.lane(l.color()), l.name());
                                        } else {
                                            ui.colored_label(c.sub, "Unbound");
                                        }
                                        ui.colored_label(
                                            if s.velocity < self.settings.threshold_of(n) {
                                                c.red
                                            } else {
                                                c.ink
                                            },
                                            s.velocity.to_string(),
                                        );
                                        ui.label(s.count.to_string());
                                        match s.gap {
                                            Some(dt) if dt < self.settings.retrigger_ms => ui
                                                .colored_label(
                                                    c.amber,
                                                    format!("{dt:.0} ms · Double?"),
                                                ),
                                            Some(dt) if dt <= 5000. => {
                                                ui.label(format!("{dt:.0} ms"))
                                            }
                                            _ => ui.weak("—"),
                                        };
                                        ui.end_row();
                                    }
                                });
                        });
                }
            });
    }
}

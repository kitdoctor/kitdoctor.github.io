// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
use super::*;
use crate::profiles::{self, Profile, Source};
use std::thread::JoinHandle;

type Search = JoinHandle<Result<Vec<Profile>, &'static str>>;

pub(super) struct Picker {
    source: Source,
    auto_select: bool,
    profiles: Vec<Profile>,
    selected: usize,
    search: Option<Search>,
    error: Option<&'static str>,
    thresholds: bool,
}

impl Picker {
    fn scan(preferred: Option<Source>) -> Self {
        Self {
            source: preferred.unwrap_or(Source::Yarg),
            auto_select: preferred.is_none(),
            profiles: vec![],
            selected: 0,
            search: Some(std::thread::spawn(move || {
                let mut results: Vec<_> = Source::ALL
                    .into_iter()
                    .flat_map(profiles::discover)
                    .collect();
                results.push(profiles::stage_preset());
                Ok(results)
            })),
            error: None,
            thresholds: true,
        }
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(search) = &self.search else {
            return;
        };
        if !search.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(25));
            return;
        }
        match self
            .search
            .take()
            .unwrap()
            .join()
            .unwrap_or(Err("Couldn’t read the profile. Try another file."))
        {
            Ok(mut found) => {
                self.error = None;
                if self.profiles.is_empty() {
                    // Open the first discovered game unless Song check picked a game.
                    if let Some(p) = found.first().filter(|p| !p.preset && self.auto_select) {
                        self.source = p.source;
                    }
                } else {
                    // Keep discovered alternatives available when opening a custom file.
                    self.profiles.retain(|p| {
                        !found
                            .iter()
                            .any(|new| new.source == p.source && new.title == p.title)
                    });
                    found.append(&mut self.profiles);
                }
                self.profiles = found;
                self.select(self.source);
            }
            Err(msg) => self.error = Some(msg),
        }
    }

    fn select(&mut self, source: Source) {
        self.source = source;
        self.selected = self
            .profiles
            .iter()
            .position(|p| p.source == source)
            .unwrap_or(self.profiles.len());
        self.error = None;
    }

    fn browse(&mut self) {
        let source = self.source;
        let dialog = rfd::FileDialog::new().set_title(format!("Open {} bindings", source.name()));
        let dialog = match source {
            Source::Yarg | Source::StageTour => dialog.add_filter("JSON profiles", &["json"]),
            Source::PhaseShift => dialog.add_filter("Phase Shift profiles", &["ini", "xml"]),
            Source::CloneHero => dialog,
        };
        if let Some(path) = dialog.pick_file() {
            self.error = None;
            self.search = Some(std::thread::spawn(move || profiles::load(source, &path)));
        }
    }

    fn selector(&mut self, ui: &mut Ui) {
        let c = palette(ui);
        if self.search.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("Looking for drum profiles…");
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            for source in Source::ALL {
                let count = self
                    .profiles
                    .iter()
                    .filter(|p| p.source == source && !p.preset)
                    .count();
                let label = if count > 0 {
                    format!("{}  ·  {count}", source.name())
                } else {
                    source.name().into()
                };
                if ui
                    .selectable_label(self.source == source, label)
                    .on_hover_text(source.hint())
                    .clicked()
                    && self.source != source
                {
                    self.select(source);
                }
            }
        });
        if let Some(message) = self.error {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(c.amber, message);
                if ui.link("Dismiss").clicked() {
                    self.error = None;
                }
            });
        }
        if self.selected >= self.profiles.len() {
            if self.error.is_none() {
                ui.label(format!(
                    "No saved {} drum profiles found here.",
                    self.source.name()
                ));
            }
            ui.weak(self.source.hint());
            ui.horizontal_wrapped(|ui| {
                if action(ui, Icon::Open, "Browse files", Kind::Primary, true).clicked() {
                    self.browse();
                }
                if action(ui, Icon::Reset, "Scan again", Kind::Subtle, true).clicked() {
                    *self = Self::scan(Some(self.source));
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 157.).max(160.);
            let selected = &self.profiles[self.selected];
            combo(("profile", self.source.name()), width)
                .selected_text(&selected.title)
                .show_ui(ui, |ui| {
                    for (i, p) in self
                        .profiles
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.source == self.source)
                    {
                        if ui
                            .selectable_value(
                                &mut self.selected,
                                i,
                                format!("{}  ·  {} notes", p.title, p.notes.len()),
                            )
                            .clicked()
                        {
                            self.error = None;
                        }
                    }
                })
                .response
                .on_hover_text(&self.profiles[self.selected].title);
            if action(ui, Icon::Open, "Browse", Kind::Neutral, true)
                .on_hover_text(self.source.hint())
                .clicked()
            {
                self.browse();
            }
            if action(ui, Icon::Reset, "", Kind::Subtle, true)
                .on_hover_text("Rescan profile folders")
                .clicked()
            {
                *self = Self::scan(Some(self.source));
            }
        });
    }
}

impl Session {
    pub(super) fn import_actions(&mut self, ui: &mut Ui) {
        if self.playback.is_some() {
            return;
        }
        if action(ui, Icon::Open, "Import bindings", Kind::Neutral, true)
            .on_hover_text("Find game profiles or choose a file")
            .clicked()
        {
            self.confirm_reset = false;
            self.import = Some(Picker::scan(match self.settings.game {
                Game::CloneHero => Some(Source::CloneHero),
                Game::StageTour => Some(Source::StageTour),
                Game::Yarg => Some(Source::Yarg),
                _ => None,
            }));
        }
        if self.undo_import.is_some()
            && ui
                .link("Undo import")
                .on_hover_text("Restore the previous bindings for this session")
                .clicked()
        {
            self.undo_import.take().unwrap().restore(&mut self.settings);
            // Keep any notes that were first played after opening the profile.
            for &n in self.monitor.notes.keys() {
                self.settings.observe_note(n);
            }
            if let Some(rec) = &self.rec {
                for event in rec.events.iter().filter(|e| e.kind == EvKind::NoteOn) {
                    self.settings.observe_note(event.d1);
                }
            }
            self.notice = None;
            self.confirm_reset = false;
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn import_tab(&mut self, ui: &mut Ui) {
        let mut picker = self.import.take().unwrap();
        picker.poll(ui.ctx());
        let mut cancel = !Popup::is_any_open(ui.ctx())
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        let mut apply = false;
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section(ui, Icon::Open, "Import bindings");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if action(ui, Icon::Close, "Cancel", Kind::Subtle, true).clicked() {
                        cancel = true;
                    }
                });
            });
            picker.selector(ui);
        });
        if picker.search.is_none() && picker.error.is_none() {
            if let Some(profile) = picker.profiles.get(picker.selected) {
                apply = preview(ui, profile, &self.settings, &mut picker.thresholds);
            }
        }
        if cancel || apply {
            ui.ctx().request_repaint();
        }
        if cancel {
            return;
        }
        if apply {
            let p = &picker.profiles[picker.selected];
            self.undo_import = Some(p.apply(&mut self.settings, picker.thresholds));
            self.binding_filter.clear();
            self.notify(
                format!(
                    "Applied {} bindings for {} notes. Play your pads and confirm the lanes below.",
                    p.source.name(),
                    p.notes.len()
                ),
                false,
            );
        } else {
            self.import = Some(picker);
        }
    }
}

fn preview(ui: &mut Ui, profile: &Profile, settings: &Settings, thresholds: &mut bool) -> bool {
    let c = palette(ui);
    let mut rows: Vec<_> = profile.notes.iter().collect();
    rows.sort_by_key(|&(&n, _)| (drummap::info(n).pad, n));
    let changes = rows
        .iter()
        .filter(|(n, b)| settings.lane_of(**n) != Some(b.lane))
        .count();
    let mut apply = false;
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section(ui, Icon::Bind, "Preview");
            tag(ui, &format!("{} notes", rows.len()), c.accent);
            if changes > 0 {
                let label = if changes == 1 {
                    "lane change"
                } else {
                    "lane changes"
                };
                tag(ui, &format!("{changes} {label}"), c.amber);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                apply = action(ui, Icon::Check, "Apply bindings", Kind::Primary, true).clicked();
            });
        });
        if profile.preset {
            ui.weak(concat!(
                "Starting layout for Steam and Xbox PC. ",
                "Check your in-game controls, or browse for a mapper profile."
            ));
        }
        if rows.iter().any(|(_, b)| b.threshold.is_some()) {
            ui.horizontal_wrapped(|ui| {
                check(ui, thresholds, "Import velocity thresholds");
                if profile.source == Source::Yarg {
                    small(ui, "YARG uses 1 for MIDI notes with no saved override.");
                }
            });
        }
        ui.weak(concat!(
            "Only these notes change. ",
            "Your labels, timing settings and game files stay untouched."
        ));
        if !profile.conflicts.is_empty() {
            let notes = profile
                .conflicts
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            ui.colored_label(
                c.amber,
                format!("Skipped conflicting assignments for notes {notes}."),
            );
        }
        if profile.skipped > 0 {
            ui.colored_label(
                c.amber,
                format!("Skipped {} invalid entries.", profile.skipped),
            );
        }
        rule(ui);
        let gap = ((ui.available_width() - 535.) / 4.).clamp(10., 90.);
        Grid::new(("preview", profile.source.name(), &profile.title))
            .min_col_width(30.)
            .min_row_height(21.)
            .spacing(vec2(gap, 7.))
            .show(ui, |ui| {
                for h in [
                    "Note",
                    "Pad / zone",
                    "Current lane",
                    "Imported lane",
                    "Threshold",
                ] {
                    small(ui, h);
                }
                ui.end_row();
                for (&note, b) in rows {
                    ui.monospace(note.to_string());
                    ui.label(drummap::info(note).name);
                    let lane = settings.lane_of(note);
                    ui.weak(lane.map_or("Unbound", Lane::name));
                    let prefix = if lane == Some(b.lane) { "" } else { "→ " };
                    let name = format!("{prefix}{}", b.lane.name());
                    let color = c.lane(b.lane.color());
                    ui.label(RichText::new(name).color(color).font(bold(14.)));
                    let current = settings.threshold_of(note);
                    match b.threshold.filter(|_| *thresholds) {
                        Some(t) if current != t => ui.label(format!("{current} → {t}")),
                        Some(t) => ui.label(t.to_string()),
                        None => ui.weak(format!("{current} kept")),
                    };
                    ui.end_row();
                }
            });
    });
    apply
}

#[cfg(test)]
pub(super) fn example() -> Picker {
    let mut p = profiles::stage_preset();
    p.source = Source::CloneHero;
    p.preset = false;
    p.title = "Example drums".into();
    let crash = p.notes.get_mut(&49).unwrap();
    crash.threshold = Some(17);
    crash.lane = Lane::BlueCym;
    Picker {
        source: p.source,
        auto_select: false,
        profiles: vec![p, profiles::stage_preset()],
        selected: 0,
        search: None,
        error: None,
        thresholds: true,
    }
}

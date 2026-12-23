// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Application state and session lifecycle. The demo has its own recording, map and chart.
use crate::analysis::{analyze, Analysis, Flag, Severity};
use crate::chart::{self, Chart, Compare, Difficulty, ExtraReason, MissReason};
use crate::design::*;
use crate::drummap::{self, Pad};
#[cfg(not(target_arch = "wasm32"))]
use crate::midi_in::{self, Connection};
use crate::model::*;
#[cfg(not(target_arch = "wasm32"))]
use crate::report;
use eframe::egui::{self, *};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
use web_time::{Duration, Instant};

#[cfg(not(target_arch = "wasm32"))]
mod import;
mod live;
mod review;
mod setup;
mod shell;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod web;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
enum Tab {
    #[default]
    Live,
    Bindings,
    Results,
    Song,
    Settings,
    Help,
}
impl Tab {
    fn label(self) -> (&'static str, Icon) {
        match self {
            Self::Live => ("Live monitor", Icon::Pulse),
            Self::Bindings => ("Bindings", Icon::Tune),
            Self::Results => ("Results", Icon::Results),
            Self::Song => ("Song check", Icon::Song),
            Self::Settings => ("Settings", Icon::Settings),
            Self::Help => ("Help", Icon::Help),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct KitApp {
    real: Session,
    demo: Option<Session>,
    saved: Settings,
    smoke_test: bool,
}
#[derive(Default)]
struct Session {
    settings: Settings,
    analyzed_with: Option<Settings>,
    #[cfg(not(target_arch = "wasm32"))]
    port_scan: Option<midi_in::PortScan>,
    #[cfg(not(target_arch = "wasm32"))]
    in_ports: Vec<String>,
    #[cfg(not(target_arch = "wasm32"))]
    out_ports: Vec<String>,
    #[cfg(not(target_arch = "wasm32"))]
    conn: Option<Connection>,
    notice: Option<(String, bool, Instant)>,
    rec: Option<Recording>,
    unsaved: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<Pending>,
    analysis: Option<Arc<Analysis>>,
    chart: Option<Chart>,
    chart_path: Option<PathBuf>,
    chart_error: Option<String>,
    difficulty: Option<Difficulty>,
    compare: Option<Result<Compare, String>>,
    compare_dirty: bool,
    cut: Option<(f64, f64)>,
    editing_cut: Option<(f64, f64)>,
    tab: Tab,
    rec_started: Option<Instant>,
    recorded_hits: usize,
    monitor: live::Monitor,
    playback: Option<live::Playback>,
    timeline: review::Timeline,
    #[cfg(not(target_arch = "wasm32"))]
    include_raw: bool,
    binding_filter: String,
    #[cfg(not(target_arch = "wasm32"))]
    import: Option<import::Picker>,
    #[cfg(not(target_arch = "wasm32"))]
    undo_import: Option<crate::profiles::Undo>,
    confirm_reset: bool,
    toggle_demo: bool,
}
#[cfg(not(target_arch = "wasm32"))]
enum Pending {
    Record,
    Open(Vec<PathBuf>),
    Close,
}

#[cfg(not(target_arch = "wasm32"))]
fn config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root =
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    root.unwrap_or_else(|| PathBuf::from("."))
        .join("KitDoctor")
        .join("settings.json")
}
#[cfg(not(target_arch = "wasm32"))]
fn save_settings(settings: &Settings) -> std::io::Result<()> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(settings)?)
}
#[cfg(not(target_arch = "wasm32"))]
fn ext(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn clock(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

#[cfg(not(target_arch = "wasm32"))]
impl KitApp {
    pub fn new(cc: &eframe::CreationContext<'_>, ports: midi_in::PortScan) -> Self {
        let ctx = &cc.egui_ctx;
        let smoke_test = std::env::args_os().any(|arg| arg == "--smoke-test");
        let saved: Settings = if smoke_test {
            Settings::default()
        } else {
            std::fs::read(config_path())
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
                .unwrap_or_default()
        };
        style(ctx, saved.dark_mode, saved.reduce_motion);
        let mut real = Session::new(saved.clone());
        real.port_scan = Some(ports);
        let mut tab = None;
        let mut demo = None;
        let mut files = vec![];
        for arg in std::env::args_os().skip(1) {
            let text = arg.to_string_lossy();
            if let Some(name) = text.strip_prefix("--tab=") {
                tab = Some(match name {
                    "live" => Tab::Live,
                    "song" => Tab::Song,
                    "bindings" => Tab::Bindings,
                    "help" => Tab::Help,
                    "settings" => Tab::Settings,
                    _ => Tab::Results,
                });
            } else if text == "--demo" {
                demo = Some(Session::demo(&saved));
            } else if !text.starts_with("--") {
                files.push(PathBuf::from(arg));
            }
        }
        real.load_files(files);
        if let Some(t) = tab {
            demo.as_mut().unwrap_or(&mut real).tab = t;
        }
        if smoke_test {
            demo = Some(Session::demo(&saved));
        }
        Self {
            real,
            saved,
            demo,
            smoke_test,
        }
    }
}
impl Session {
    fn new(settings: Settings) -> Self {
        Self {
            settings,
            #[cfg(not(target_arch = "wasm32"))]
            include_raw: true,
            ..Default::default()
        }
    }
    fn demo(prefs: &Settings) -> Self {
        let mut s = Self::new(Settings {
            brand: Brand::Roland,
            game_vel_threshold: 35,
            dark_mode: prefs.dark_mode,
            reduce_motion: prefs.reduce_motion,
            ..Default::default()
        });
        let rec: Recording = serde_json::from_str(include_str!("../demo/demo-recording.json"))
            .expect("embedded recording");
        s.playback = Some(live::Playback::new(&rec));
        s.install(rec, false);
        s.settings.notes.entry(55).or_default().lane = None;
        s.settings.bindings_confirmed = true;
        s.load_chart(None);
        s.tab = Tab::Live;
        s
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Session {
    fn notify(&mut self, text: impl Into<String>, error: bool) {
        self.notice = Some((text.into(), error, Instant::now()));
    }
    fn poll_ports(&mut self, ctx: &Context) {
        let Some(scan) = &self.port_scan else { return };
        if !scan.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(24));
            return;
        }
        let Ok((inputs, outputs)) = self.port_scan.take().unwrap().join() else {
            self.notify("MIDI scan failed. Refresh to try again.", true);
            return;
        };
        self.in_ports = inputs;
        self.out_ports = outputs;
        if !self.in_ports.contains(&self.settings.midi_in) {
            self.settings.midi_in = self.in_ports.first().cloned().unwrap_or_default();
        }
        if !self.out_ports.contains(&self.settings.midi_thru) {
            self.settings.midi_thru.clear();
        }
    }
    fn connect(&mut self) {
        let thru =
            (!self.settings.midi_thru.is_empty()).then_some(self.settings.midi_thru.as_str());
        match midi_in::connect(&self.settings.midi_in, thru) {
            Ok(c) => {
                self.conn = Some(c);
                self.monitor = Default::default();
                self.notice = None;
            }
            Err(e) => self.notify(e, true),
        }
    }
    fn start(&mut self) {
        if let Some(c) = &self.conn {
            c.start_recording();
            self.rec_started = Some(Instant::now());
            self.recorded_hits = 0;
            self.notice = None;
            self.tab = Tab::Live;
        }
    }
    fn stop(&mut self) {
        let Some(c) = &self.conn else { return };
        let events = c.stop_recording();
        let elapsed_ms = self
            .rec_started
            .take()
            .map_or(0., |t| t.elapsed().as_secs_f64() * 1000.);
        if !events.iter().any(|e| e.kind == EvKind::NoteOn) {
            self.notify("No hits received. Check your MIDI input and try again. Your previous take is unchanged.",true);
            return;
        }
        self.install(
            Recording {
                events,
                elapsed_ms,
                device: c.port_name.clone(),
                created_unix: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            },
            true,
        );
    }
}
impl Session {
    fn connected(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.conn.is_some()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }
    fn install(&mut self, rec: Recording, unsaved: bool) {
        for ev in rec.events.iter().filter(|e| e.kind == EvKind::NoteOn) {
            self.settings.observe_note(ev.d1);
        }
        self.rec = Some(rec);
        self.cut = None;
        self.editing_cut = None;
        self.unsaved = unsaved;
        self.analyzed_with = None;
        self.analysis = None;
        self.compare = None;
        self.timeline = Default::default();
        self.tab = Tab::Results;
        self.notice = None;
    }
    fn analyze(&mut self) {
        let Some(rec) = &self.rec else { return };
        if !self.compare_dirty && self.analyzed_with.as_ref() == Some(&self.settings) {
            return;
        }
        self.compare_dirty = false;
        self.analyzed_with = Some(self.settings.clone());
        self.compare = None;
        if let Some(ch) = &self.chart {
            match chart::compare(ch, rec, &self.settings, self.cut) {
                Ok((analysis, comparison)) => {
                    self.timeline.start = (comparison.span_ms.0 / 1000.) as f32;
                    self.compare = Some(Ok(comparison));
                    self.analysis = Some(Arc::new(analysis));
                    return;
                }
                Err(e) => self.compare = Some(Err(e)),
            }
        }
        self.analysis = Some(Arc::new(analyze(rec, &self.settings)));
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Session {
    fn save_recording(&mut self) -> bool {
        let Some(rec) = &self.rec else { return false };
        let Some(p) = rfd::FileDialog::new()
            .add_filter("KitDoctor recording", &["json"])
            .set_file_name("kit-recording.json")
            .save_file()
        else {
            return false;
        };
        match serde_json::to_vec(rec)
            .map_err(|e| e.to_string())
            .and_then(|v| std::fs::write(&p, v).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                self.unsaved = false;
                self.notify(format!("Saved {}", p.display()), false);
                true
            }
            Err(e) => {
                self.notify(format!("Couldn't save the recording. {e}"), true);
                false
            }
        }
    }
    fn open(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("KitDoctor recording", &["json"])
            .pick_file()
        {
            self.request_files(vec![p]);
        }
    }
    fn request_files(&mut self, paths: Vec<PathBuf>) {
        if self.rec_started.is_some() {
            self.notify("Stop recording before opening a file.", true);
            return;
        }
        if self.playback.is_some() {
            self.notify("Exit the demo before opening your files.", true);
            return;
        }
        if self.unsaved && paths.iter().any(|p| ext(p) == "json") {
            self.pending = Some(Pending::Open(paths));
        } else {
            self.load_files(paths);
        }
    }
    fn load_files(&mut self, paths: Vec<PathBuf>) {
        let mut errors = Vec::new();
        for path in paths {
            match ext(&path).as_str() {
                "json" => match std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
                {
                    Ok(rec) => self.install(rec, false),
                    Err(e) => errors.push(format!("Couldn't open {}. {e}", path.display())),
                },
                "chart" | "mid" | "midi" => {
                    self.load_chart(Some(path));
                    self.tab = Tab::Song;
                }
                _ => errors.push(
                    "Choose a KitDoctor JSON recording or a .chart, .mid or .midi file.".into(),
                ),
            }
        }
        if !errors.is_empty() {
            self.notify(errors.join("\n"), true);
        }
    }
}
impl Session {
    fn load_chart(&mut self, path: Option<PathBuf>) {
        let diff = self.difficulty.unwrap_or(Difficulty::Expert);
        let parsed = match path.as_ref() {
            #[cfg(not(target_arch = "wasm32"))]
            Some(p) => chart::load(p, diff),
            _ => chart::parse_dot_chart(include_str!("../demo/notes.chart"), diff),
        };
        if self.chart_path != path {
            self.cut = None;
            self.editing_cut = None;
        }
        self.chart_path = path;
        self.chart_error = parsed.as_ref().err().cloned();
        self.chart = parsed.ok();
        self.compare = None;
        self.compare_dirty = true;
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl eframe::App for KitApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested())
            && (self.real.unsaved || self.real.rec_started.is_some())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.demo = None;
            if self.real.rec_started.is_some() {
                self.real.stop();
            }
            if self.real.unsaved {
                self.real.pending = Some(Pending::Close);
            }
        }
        self.real.poll_ports(&ctx);
        let s = self.demo.as_mut().unwrap_or(&mut self.real);
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() && s.pending.is_none() {
            s.request_files(dropped);
        }
        let before = (s.settings.dark_mode, s.settings.reduce_motion);
        s.update_monitor(&ctx);
        if self.smoke_test {
            let frame = ctx.cumulative_frame_nr();
            s.tab = match frame {
                0 => Tab::Live,
                1 => Tab::Bindings,
                2 => Tab::Results,
                _ => Tab::Song,
            };
            ctx.request_repaint();
        }
        s.shell(ui);
        if self.smoke_test {
            // The release executable must create its native window and present real
            // content. Merely reaching main, or leaving a black window, fails CI.
            if ctx.cumulative_frame_nr() == 6 {
                let check = s
                    .compare
                    .as_ref()
                    .expect("demo comparison")
                    .as_ref()
                    .expect("song alignment");
                assert_eq!(
                    (check.hit, check.excluded_hits, check.mistakes.len()),
                    (461, 3, 3)
                );
                let csv = report::hits_csv(s.analysis.as_ref().unwrap(), Some(check));
                assert!(csv.contains("possible_mistake_timing"));
                ctx.request_screenshot(|frame|{
                    assert!(frame.width()>=400 && frame.height()>=300);
                    let bright=frame.as_raw().as_chunks::<4>().0.iter().filter(|px|px[1]>155).count();
                    assert!(bright>500 && bright<frame.width()*frame.height()/2,"empty demo frame");
                    println!("KitDoctor demo passed: {}x{}, MIDI analysis, song alignment and CSV export",frame.width(),frame.height());
                    std::process::exit(0);
                });
            }
            return;
        }
        let (appearance, toggle) = s.finish_frame(&ctx, before);
        self.real.settings.dark_mode = appearance.0;
        self.real.settings.reduce_motion = appearance.1;
        if toggle {
            self.demo = if self.demo.is_some() {
                None
            } else {
                Some(Session::demo(&self.real.settings))
            };
            ctx.request_repaint();
        }
        if self.real.settings != self.saved {
            if let Err(e) = save_settings(&self.real.settings) {
                self.real
                    .notify(format!("Couldn't save settings. {e}"), true);
            }
            self.saved = self.real.settings.clone();
        }
    }
}

impl Session {
    fn finish_frame(&mut self, ctx: &Context, before: (bool, bool)) -> ((bool, bool), bool) {
        if self.rec.is_some()
            && matches!(self.tab, Tab::Results | Tab::Song | Tab::Bindings)
            && (self.compare_dirty || self.analyzed_with.as_ref() != Some(&self.settings))
        {
            ctx.request_repaint();
        }
        let appearance = (self.settings.dark_mode, self.settings.reduce_motion);
        if before != appearance {
            style(ctx, appearance.0, appearance.1);
            ctx.request_repaint();
        }
        let toggle = std::mem::take(&mut self.toggle_demo);
        if let Some(prev) = &mut self.analyzed_with {
            prev.dark_mode = appearance.0;
            prev.reduce_motion = appearance.1;
        }
        (appearance, toggle)
    }
}

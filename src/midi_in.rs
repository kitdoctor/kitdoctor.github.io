// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
//! Live MIDI capture with optional pass-through to another MIDI port.
//!
//! On Windows, a MIDI device can usually only be opened by one program at a
//! time. To record *while* playing the game, KitDoctor opens the kit and
//! forwards every message to a virtual port (e.g. loopMIDI) that the game uses.

use crate::model::MidiEv;
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct Shared {
    pub recording: AtomicBool,
    pub buf: Mutex<Vec<MidiEv>>,
    /// Recent events for the live view (always captured while connected).
    pub live: Mutex<VecDeque<(Instant, MidiEv)>>,
    pub timebase: Mutex<Option<TimeBase>>,
    pub thru: Mutex<Option<MidiOutputConnection>>,
}

/// Maps the driver's timestamps (precise relative spacing) onto "ms since Record".
#[derive(Clone, Copy)]
pub struct TimeBase {
    pub record_start: Instant,
    pub first_stamp_us: Option<u64>,
    pub first_stamp_offset_ms: f64,
}

pub struct Connection {
    _conn: MidiInputConnection<()>,
    pub shared: Arc<Shared>,
    pub port_name: String,
}

pub type PortScan = std::thread::JoinHandle<(Vec<String>, Vec<String>)>;

pub fn scan() -> PortScan {
    std::thread::spawn(|| (input_ports(), output_ports()))
}

fn input_ports() -> Vec<String> {
    let Ok(mi) = MidiInput::new("KitDoctor-list") else {
        return vec![];
    };
    mi.ports()
        .iter()
        .filter_map(|p| mi.port_name(p).ok())
        .collect()
}

fn output_ports() -> Vec<String> {
    let Ok(mo) = MidiOutput::new("KitDoctor-list") else {
        return vec![];
    };
    mo.ports()
        .iter()
        .filter_map(|p| mo.port_name(p).ok())
        .collect()
}

pub fn connect(port_name: &str, thru_name: Option<&str>) -> Result<Connection, String> {
    let mut mi = MidiInput::new("KitDoctor").map_err(|e| e.to_string())?;
    mi.ignore(Ignore::All); // skip sysex, clock, active sensing
    let port = mi
        .ports()
        .into_iter()
        .find(|p| mi.port_name(p).map(|n| n == port_name).unwrap_or(false))
        .ok_or_else(|| format!("MIDI input '{port_name}' not found"))?;

    let shared = Arc::new(Shared::default());
    if let Some(tn) = thru_name.filter(|n| !n.is_empty()) {
        let mo = MidiOutput::new("KitDoctor-thru").map_err(|e| e.to_string())?;
        let op = mo
            .ports()
            .into_iter()
            .find(|p| mo.port_name(p).map(|n| n == tn).unwrap_or(false))
            .ok_or_else(|| format!("MIDI output '{tn}' not found"))?;
        let oc = mo
            .connect(&op, "kitdoctor-thru")
            .map_err(|e| format!("Couldn't open thru port '{tn}': {e}"))?;
        *shared.thru.lock().unwrap() = Some(oc);
    }

    let sh = shared.clone();
    let conn = mi
        .connect(
            &port,
            "kitdoctor-in",
            move |stamp_us, msg, _| {
                let now = Instant::now();
                // forward first so the game gets it with minimum delay
                if let Ok(mut t) = sh.thru.lock() {
                    if let Some(out) = t.as_mut() {
                        let _ = out.send(msg);
                    }
                }
                let recording = sh.recording.load(Ordering::Acquire);
                let mut t_ms = 0.0;
                if let Ok(mut tb) = sh.timebase.lock() {
                    if let Some(tb) = tb.as_mut() {
                        match tb.first_stamp_us {
                            None => {
                                tb.first_stamp_us = Some(stamp_us);
                                tb.first_stamp_offset_ms = now.duration_since(tb.record_start).as_secs_f64() * 1000.0;
                                t_ms = tb.first_stamp_offset_ms;
                            }
                            Some(f) => {
                                t_ms = tb.first_stamp_offset_ms + (stamp_us.saturating_sub(f)) as f64 / 1000.0;
                            }
                        }
                    }
                }
                if let Some(ev) = MidiEv::from_bytes(t_ms, msg) {
                    if recording {
                        if let Ok(mut b) = sh.buf.lock() {
                            b.push(ev.clone());
                        }
                    }
                    if let Ok(mut l) = sh.live.lock() {
                        l.push_back((now, ev));
                        while l.len() > 400 {
                            l.pop_front();
                        }
                    }
                }
            },
            (),
        )
        .map_err(|e| {
            format!("Couldn't open '{port_name}': {e}. If the game is running and already using the kit, close it or use the MIDI thru option (see Help).")
        })?;
    Ok(Connection {
        _conn: conn,
        shared,
        port_name: port_name.to_string(),
    })
}

impl Connection {
    pub fn start_recording(&self) {
        self.shared.buf.lock().unwrap().clear();
        *self.shared.timebase.lock().unwrap() = Some(TimeBase {
            record_start: Instant::now(),
            first_stamp_us: None,
            first_stamp_offset_ms: 0.0,
        });
        self.shared.recording.store(true, Ordering::Release);
    }
    pub fn stop_recording(&self) -> Vec<MidiEv> {
        self.shared.recording.store(false, Ordering::Release);
        let mut v = std::mem::take(&mut *self.shared.buf.lock().unwrap());
        v.sort_by(|a, b| a.t_ms.total_cmp(&b.t_ms));
        v
    }
    pub fn is_recording(&self) -> bool {
        self.shared.recording.load(Ordering::Acquire)
    }
}

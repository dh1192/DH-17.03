//! Settings → Panel → Check the colours, run by the app (`/api/colour-check`): what panel `n`
//! runs, the range it gets its video in, and the A/B of that range on the panel
//! (colour_show.rs): its test picture in limited and in full range in turn for 30 s.
//!
//! The app's video is made by Libre Panel's engine alone ("native, boxes": the changed parts
//! of the frames, converted into YUV on the processor): no graphics card converts colours, so
//! there is no conversion of a card's to measure or to choose (Python's check of them and its
//! A/B of the card's conversion against the processor's went with the Python app).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use lp_devices::models::{find_model, PanelModel};
use lp_py::{Dict, Value};

use crate::background::BackgroundApp;

const DEFAULT_MODEL: &str = "turing-9.2-usb";
/// how often the A/B looks whether it is over
const TICK_S: f64 = 0.2;

/// What a panel's loop says of it: its model and the meter's numbers.
type Running = (String, Option<Dict>);

/// What is refused, and its status.
pub struct Refused {
    pub message: String,
    pub status: u16,
}

fn refused(message: impl Into<String>, status: u16) -> Refused {
    Refused {
        message: message.into(),
        status,
    }
}

/// in_use_of: the encoder from the counters' `encoder` ("native, boxes": the encoder, then
/// what it is fed); None for a text that says no encoder.
pub fn in_use_of(text: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = text.unwrap_or("").split(',').map(str::trim).collect();
    if parts.len() < 2 || parts[0].is_empty() || !["rgb0", "rgb24", "boxes"].contains(&parts[1]) {
        return None;
    }
    Some(parts[0].to_string())
}

fn text(t: &str) -> Value {
    Value::Str(t.to_string())
}

fn dict(pairs: Vec<(&str, Value)>) -> Value {
    Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// The A/B's state: the panel it was begun on and how it ended ("done", "stopped").
#[derive(Default)]
struct Kept {
    show_ended: String,
    show_panel: i64,
}

/// ColourCheck: the range's A/B for the app.
pub struct ColourCheck {
    config_file: std::path::PathBuf,
    controls: Weak<BackgroundApp>,
    kept: Arc<Mutex<Kept>>,
    show_stop: Mutex<Arc<AtomicBool>>,
    show_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    lock: Mutex<()>,
}

impl ColourCheck {
    pub fn new(config_file: std::path::PathBuf, controls: Weak<BackgroundApp>) -> ColourCheck {
        ColourCheck {
            config_file,
            controls,
            kept: Arc::default(),
            show_stop: Mutex::default(),
            show_thread: Mutex::default(),
            lock: Mutex::default(),
        }
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// _config: the settings of panel `number` (1 the first).
    fn config(&self, number: &Value) -> Result<(lp_config::Config, i64), Refused> {
        let config = lp_config::load_config(&self.config_file, lp_config::platform())
            .map_err(|why| refused(why.msg, 409))?;
        let Value::Int(n) = number else {
            return Err(refused("panel: expected a whole number", 400));
        };
        let count = 1 + config.panels.len() as i64;
        let n = match i64::try_from(n.clone()) {
            Ok(n) if (1..=count).contains(&n) => n,
            _ => return Err(refused(format!("panel {n}: there is no such panel"), 400)),
        };
        let config = if n == 1 {
            config
        } else {
            config
                .for_panel(n as usize - 2)
                .ok_or_else(|| refused(format!("panel {n}: there is no such panel"), 400))?
        };
        Ok((config, n))
    }

    /// _status: the model and the meter's numbers of panel `number` as it runs.
    fn status(&self, number: i64) -> Option<Running> {
        let app = self.controls.upgrade()?;
        let status = app.panel.status();
        let first = status.lock().ok()?;
        if number == 1 {
            return Some((first.model.clone(), first.stats.clone()));
        }
        let more = Arc::clone(first.more.get(&((number - 2) as usize))?);
        drop(first);
        let each = more.lock().ok()?;
        Some((each.model.clone(), each.stats.clone()))
    }

    /// Whether panel `number` gets its video in full range: as set, else as its model (as it
    /// runs, else as Settings name it, else the 9.2") is known to show video.
    fn full(&self, number: i64, config: &lp_config::Config) -> bool {
        let running = self.status(number).map(|s| s.0).unwrap_or_default();
        let model: Option<&PanelModel> = find_model(&running)
            .or_else(|| find_model(&config.device.model))
            .or_else(|| find_model(DEFAULT_MODEL));
        lp_devices::turzx::full_range(&config.device.video_range, model)
    }

    /// _running: the encoder panel `number` runs: its counters' while it streams video, else
    /// None.
    fn running(&self, number: i64) -> Option<String> {
        let stats = self.status(number)?.1?;
        if !stats.get("streaming").is_some_and(Value::truthy) {
            return None;
        }
        match stats.get("encoder") {
            Some(Value::Str(encoder)) => in_use_of(Some(encoder)),
            _ => None,
        }
    }

    /// start_range: panel `number`'s test picture in limited (A) and full range (B) in turn,
    /// on a panel that shows video (the running app only).
    pub fn start_range(&self, number: &Value) -> Result<(), Refused> {
        let _one = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if self.controls.upgrade().is_none() {
            return Err(refused(
                "showing it on the panel needs the running app",
                409,
            ));
        }
        let (_, n) = self.config(number)?;
        let mut thread = self.show_thread.lock().unwrap_or_else(|e| e.into_inner());
        if thread.as_ref().is_some_and(|t| !t.is_finished()) {
            return Err(refused("a panel shows the test picture already", 409));
        }
        if self.running(n).is_none() {
            return Err(refused(format!("panel {n} shows no video now"), 409));
        }
        {
            let mut kept = self.kept();
            kept.show_ended.clear();
            kept.show_panel = n;
        }
        if let Err(why) = crate::colour_show::begin(n, None, "range") {
            crate::colour_show::end();
            return Err(refused(
                format!("the test picture did not go to panel {n}: {why}"),
                409,
            ));
        }
        let stop = Arc::new(AtomicBool::new(false));
        *self.show_stop.lock().unwrap_or_else(|e| e.into_inner()) = Arc::clone(&stop);
        let kept = Arc::clone(&self.kept);
        *thread = Some(
            std::thread::Builder::new()
                .name("colour-show".into())
                .spawn(move || {
                    // until the A/B's time is over, or it is stopped
                    while crate::colour_show::state().is_some() && !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_secs_f64(TICK_S));
                    }
                    crate::colour_show::end();
                    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
                    kept.show_ended = if stop.load(Ordering::Relaxed) {
                        "stopped".into()
                    } else {
                        "done".into()
                    };
                })
                .map_err(|e| refused(e.to_string(), 409))?,
        );
        Ok(())
    }

    pub fn stop_show(&self) {
        let stop = self.show_stop.lock().unwrap_or_else(|e| e.into_inner());
        stop.store(true, Ordering::Relaxed);
    }

    /// close: the app ends: the panel shows its theme (and the marker goes).
    pub fn close(&self) {
        self.stop_show();
        let thread = self.show_thread.lock().ok().and_then(|mut t| t.take());
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    /// state: for panel `number`, what it runs (or would start), the range it gets its video
    /// in, and the A/B.
    pub fn state(&self, number: &Value) -> Result<Value, Refused> {
        let (config, n) = self.config(number)?;
        let running = self.running(n);
        // (what the video starts: Libre Panel's engine, where it is here)
        let picked = lp_devices::engine::find_engine().map(|_| "native".to_string());
        let in_use = match (&running, picked) {
            (Some(encoder), _) => dict(vec![
                ("encoder", text(encoder)),
                ("running", Value::Bool(true)),
            ]),
            (None, Some(encoder)) => dict(vec![
                ("encoder", text(&encoder)),
                ("running", Value::Bool(false)),
            ]),
            _ => Value::None,
        };
        let showing = crate::colour_show::state();
        let alive = (self.show_thread.lock().ok())
            .is_some_and(|t| t.as_ref().is_some_and(|t| !t.is_finished()));
        let kept = self.kept();
        let show = dict(vec![
            ("running", Value::Bool(alive)),
            (
                "panel",
                showing
                    .as_ref()
                    .map_or(Value::None, |s| Value::Int(s.panel.into())),
            ),
            ("of", Value::Int(kept.show_panel.into())),
            (
                "letter",
                showing.as_ref().map_or(Value::None, |s| text(s.letter)),
            ),
            (
                "value",
                showing.as_ref().map_or(Value::None, |s| text(s.value)),
            ),
            (
                "left_s",
                Value::Int(
                    showing
                        .as_ref()
                        .map_or(0, |s| s.left_s.round_ties_even() as i64)
                        .into(),
                ),
            ),
            ("seconds", Value::Float(crate::colour_show::SHOW_S)),
            ("switch_s", Value::Float(crate::colour_show::SWITCH_S)),
            ("ended", text(&kept.show_ended)),
        ]);
        Ok(dict(vec![
            ("panel", Value::Int(n.into())),
            ("app", Value::Bool(self.controls.upgrade().is_some())),
            ("video", Value::Bool(running.is_some())),
            ("in_use", in_use),
            ("range", text(&config.device.video_range)),
            ("full", Value::Bool(self.full(n, &config))),
            ("show", show),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoder_in_use_is_read_from_the_counters() {
        assert_eq!(in_use_of(Some("native, boxes")), Some("native".into()));
        assert_eq!(in_use_of(None), None);
        assert_eq!(in_use_of(Some("libx264")), None);
    }
}

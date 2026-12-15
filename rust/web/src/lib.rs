//! lp-web: Libre Panel's renderer for the website's live panel (site/live, docs/WEBSITE.md).
//!
//! The crates that draw a panel's frames (lp-theme, lp-render and what they stand on), as
//! they are, built for a browser: WebAssembly on WASI, whose files the page keeps in memory
//! (the app's own themes and fonts) and whose clock is the visitor's. A theme is found and
//! laid out for a panel as the app's main loop does it, a switch plays one of the app's
//! transitions, and a reading past its limit lights the alarm's edge. The readings are the
//! app's demo, told by the second (tools/web_panel.py takes them from the app), with the
//! load the visitor sets.
//!
//! One panel a program: the page runs it in a worker of its own.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use indexmap::IndexMap;
use lp_pixels::{Image, Mode};
use lp_py::datetime::DateTime;
use lp_py::{Dict, Value};
use lp_render::alarm::AlarmEdge;
use lp_render::snapshot::{Reading, Snapshot};
use lp_render::transitions::Transition;
use lp_render::{Options, Renderer};
use lp_theme::versions::{self, Places};

/// The temperature of the processor from which the alarm's edge shows, in °C.
const ALARM_FROM: f64 = 95.0;
/// How many numbers a history keeps where the demo told none.
const HISTORY: usize = 600;

/// What the load the visitor sets drives: a reading, its value with the PC idle and at full
/// load. The rest of the demo stays as the app tells it.
const DRIVEN: [(&str, f64, f64); 22] = [
    ("cpu.load", 3.0, 100.0),
    ("cpu.temp", 37.0, 98.0),
    ("cpu.power", 14.0, 148.0),
    ("cpu.freq", 1800.0, 5300.0),
    ("fan.cpu", 620.0, 2350.0),
    ("fan.1", 540.0, 1650.0),
    ("fan.2", 560.0, 1720.0),
    ("fan.3", 520.0, 1580.0),
    ("gpu.load", 2.0, 99.0),
    ("gpu.temp", 35.0, 87.0),
    ("gpu.power", 21.0, 318.0),
    ("gpu.freq", 900.0, 2700.0),
    ("gpu.fan", 0.0, 2500.0),
    ("gpu.mem.load", 14.0, 82.0),
    ("gpu.mem.used", 2.2, 13.1),
    ("mem.load", 31.0, 78.0),
    ("mem.used", 9.9, 25.0),
    ("mem.free", 22.1, 7.0),
    ("mem.temp", 38.0, 52.0),
    ("temp.cpu.package", 37.0, 98.0),
    ("temp.gpu.core", 35.0, 87.0),
    ("power.total", 62.0, 512.0),
];

/// The demo by the second: the readings that change, and each second's numbers for them.
#[derive(Default)]
struct Tape {
    keys: Vec<String>,
    rows: Vec<Vec<f64>>,
}

/// A switch under way: the frame the panel showed, and the transition from it.
struct Blend {
    transition: Transition,
    old: Image,
    began: f64,
}

struct Shown {
    renderer: Renderer,
    name: String,
}

struct Stage {
    env: lp_theme::Env,
    places: Places,
    snapshot: Snapshot,
    tape: Tape,
    /// the tape's second the readings are of
    second: Option<i64>,
    /// the load the visitor set (0 to 1); None: the demo's own
    load: Option<f64>,
    shown: Option<Shown>,
    blend: Option<Blend>,
    switches: u64,
    alarm: AlarmEdge,
    last: Option<Image>,
    rgba: Vec<u8>,
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
    static SAID: RefCell<String> = const { RefCell::new(String::new()) };
}

// -- the page's side ----------------------------------------------------------------------

/// A block of the program's memory for the page to write a text into.
#[no_mangle]
pub extern "C" fn lp_alloc(len: usize) -> *mut u8 {
    let mut block = Vec::<u8>::with_capacity(len.max(1));
    let ptr = block.as_mut_ptr();
    std::mem::forget(block);
    ptr
}

/// # Safety
/// `ptr` is a block lp_alloc gave for `len` bytes, not freed before.
#[no_mangle]
pub unsafe extern "C" fn lp_free(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
}

/// What the last call said: an answer in JSON, or why it failed.
#[no_mangle]
pub extern "C" fn lp_said() -> *const u8 {
    SAID.with(|said| said.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn lp_said_len() -> usize {
    SAID.with(|said| said.borrow().len())
}

fn say(text: String) {
    SAID.with(|said| *said.borrow_mut() = text);
}

fn answered(done: Result<String, String>) -> i32 {
    match done {
        Ok(text) => {
            say(text);
            0
        }
        Err(why) => {
            say(why);
            -1
        }
    }
}

/// # Safety
/// `ptr` and `len` name a text the page wrote into a block of lp_alloc.
unsafe fn given(ptr: *const u8, len: usize) -> Result<Dict, String> {
    let text = String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len));
    object(&text)
}

fn object(text: &str) -> Result<Dict, String> {
    match lp_py::json::loads(text) {
        Ok(Value::Dict(table)) => Ok(table),
        Ok(_) => Err("not an object".into()),
        Err(why) => Err(format!("{why:?}")),
    }
}

fn word(table: &Dict, key: &str) -> String {
    match table.get(key) {
        Some(Value::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(number) => Some(*number),
        Value::Int(number) => number.to_string().parse().ok(),
        _ => None,
    }
}

/// `text` as a string of JSON.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// -- the demo ------------------------------------------------------------------------------

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))
}

/// The readings of the demo in `language`, as tools/web_panel.py wrote them: a row each of
/// its key, value, unit, label and the reading it repeats.
fn readings(demo: &Path, language: &str) -> Result<IndexMap<String, Reading>, String> {
    let named = demo.join(format!("readings-{language}.json"));
    let file = if named.is_file() {
        named
    } else {
        demo.join("readings-en.json")
    };
    let Ok(Value::List(rows)) = lp_py::json::loads(&read(&file)?) else {
        return Err(format!("{}: no list", file.display()));
    };
    let mut found = IndexMap::new();
    for row in rows {
        let Value::List(row) = row else { continue };
        let text = |n: usize| match row.get(n) {
            Some(Value::Str(text)) => text.clone(),
            _ => String::new(),
        };
        let Some(value) = row.get(1) else { continue };
        let mut reading = Reading::of(value.clone());
        reading.unit = text(2);
        reading.label = text(3);
        reading.origin = text(4);
        found.insert(text(0), reading);
    }
    Ok(found)
}

fn histories(demo: &Path) -> Result<IndexMap<String, Vec<f64>>, String> {
    let table = object(&read(&demo.join("history.json"))?)?;
    Ok(table
        .iter()
        .filter_map(|(key, values)| match values {
            Value::List(values) => Some((key.clone(), values.iter().filter_map(number).collect())),
            _ => None,
        })
        .collect())
}

fn tape(demo: &Path) -> Result<Tape, String> {
    let table = object(&read(&demo.join("tape.json"))?)?;
    let (Some(Value::List(keys)), Some(Value::List(rows))) = (table.get("keys"), table.get("rows"))
    else {
        return Err("tape.json: no keys or no rows".into());
    };
    let keys: Vec<String> = keys
        .iter()
        .filter_map(|key| match key {
            Value::Str(key) => Some(key.clone()),
            _ => None,
        })
        .collect();
    let rows: Vec<Vec<f64>> = rows
        .iter()
        .filter_map(|row| match row {
            Value::List(row) => Some(row.iter().filter_map(number).collect::<Vec<f64>>()),
            _ => None,
        })
        .filter(|row: &Vec<f64>| row.len() == keys.len())
        .collect();
    if rows.is_empty() {
        return Err("tape.json: no second".into());
    }
    Ok(Tape { keys, rows })
}

/// The pictures the demo's services publish (what plays, its program, the game's logo): the
/// PNG files of demo/pictures, each named by its key.
fn pictures(demo: &Path) -> IndexMap<String, Image> {
    let mut found = IndexMap::new();
    let Ok(entries) = std::fs::read_dir(demo.join("pictures")) else {
        return found;
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    files.sort();
    for file in files {
        let Some(key) = file.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Ok(data) = std::fs::read(&file) else {
            continue;
        };
        if let Ok(picture) = lp_decode::open(&data, Mode::RGBA) {
            found.insert(key.to_string(), picture);
        }
    }
    found
}

/// A number between -1 and 1 that is the same for the same `key` and `second`: how a driven
/// reading wavers around its place.
fn waver(key: &str, second: i64) -> f64 {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15 ^ second as u64;
    for byte in key.bytes() {
        state = (state ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    state ^= state >> 29;
    state = state.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state ^= state >> 32;
    (state % 20_001) as f64 / 10_000.0 - 1.0
}

/// A core's load (cpu.core.3.load, cpu.pcore.1.load) at `load`: the cores share the work
/// unevenly, each around its own place.
fn core_load(key: &str, load: f64, second: i64) -> Option<f64> {
    let rest = key
        .strip_prefix("cpu.core.")
        .or_else(|| key.strip_prefix("cpu.pcore."))?;
    let core: i64 = rest.strip_suffix(".load")?.parse().ok()?;
    let share = 0.72 + 0.28 * (((core * 37 + 11) % 17) as f64 / 16.0);
    let value = 2.0 + load * 98.0 * share + 6.0 * waver(key, second) * (0.25 + load);
    Some(value.clamp(0.0, 100.0))
}

impl Stage {
    /// A number for the reading `key`, of the kind it is (a count stays a whole number).
    fn set(&mut self, key: &str, value: f64) {
        if let Some(reading) = self.snapshot.readings.get_mut(key) {
            match reading.value {
                Value::Float(_) => reading.value = Value::Float(value),
                Value::Int(_) => reading.value = Value::int(value.round() as i64),
                _ => {}
            }
        }
    }

    /// The readings of the tape's `second`, the load the visitor set over them.
    fn tell(&mut self, second: i64) {
        let row = second.rem_euclid(self.tape.rows.len() as i64) as usize;
        for n in 0..self.tape.keys.len() {
            let (key, value) = (self.tape.keys[n].clone(), self.tape.rows[row][n]);
            self.set(&key, value);
        }
        let Some(load) = self.load else { return };
        // (the fans and the heat follow the work a little late: eased in at the low end)
        let eased = load * load * (3.0 - 2.0 * load);
        for (key, idle, full) in DRIVEN {
            let way = if key.ends_with("load") { load } else { eased };
            let span = full - idle;
            let value = idle + span * way + span * 0.012 * waver(key, second);
            let (low, high) = (idle.min(full), idle.max(full));
            self.set(key, value.clamp(low, high));
        }
        let cores: Vec<(String, f64)> = (self.snapshot.readings.keys())
            .filter_map(|key| core_load(key, load, second).map(|value| (key.clone(), value)))
            .collect();
        for (key, value) in cores {
            self.set(&key, value);
        }
    }

    /// A second went by: its readings, each added to its history.
    fn tick(&mut self, second: i64) {
        self.tell(second);
        let history = Arc::make_mut(&mut self.snapshot.history);
        for (key, values) in history.iter_mut() {
            let Some(value) = self
                .snapshot
                .readings
                .get(key)
                .and_then(|r| number(&r.value))
            else {
                continue;
            };
            let room = values.len().max(HISTORY);
            values.push(value);
            if values.len() > room {
                values.remove(0);
            }
        }
        self.second = Some(second);
    }

    fn follow(&mut self, now: f64) {
        let second = now.floor() as i64;
        match self.second {
            Some(told) if told == second => {}
            // (a page that was away for long comes back to now, not through every second)
            Some(told) if second > told && second - told <= 5 => {
                for each in told + 1..=second {
                    self.tick(each);
                }
            }
            _ => self.tick(second),
        }
    }
}

// -- what the page asks --------------------------------------------------------------------

fn start(given: &Dict) -> Result<String, String> {
    let folder = |key: &str| PathBuf::from(word(given, key));
    let language = match word(given, "language") {
        code if code.is_empty() => "en".to_string(),
        code => code,
    };
    lp_i18n::set_language(lp_i18n::Language::load(&folder("locale"), &language)?);
    {
        let code = language.clone();
        lp_text::fallback::set_language(Box::new(move || code.clone()));
    }
    let demo = folder("demo");
    let snapshot = Snapshot {
        readings: readings(&demo, &language)?,
        history: Arc::new(histories(&demo)?),
        images: pictures(&demo),
        ..Snapshot::default()
    };
    let stage = Stage {
        env: lp_theme::Env {
            fonts_dir: folder("fonts"),
        },
        places: Places {
            user: PathBuf::from("/none"),
            plugins: Vec::new(),
            builtin: folder("themes"),
        },
        snapshot,
        tape: tape(&demo)?,
        second: None,
        load: None,
        shown: None,
        blend: None,
        switches: 0,
        alarm: AlarmEdge::new(),
        last: None,
        rgba: Vec::new(),
    };
    let told = format!(
        "{{\"readings\": {}, \"seconds\": {}}}",
        stage.snapshot.readings.len(),
        stage.tape.rows.len()
    );
    STAGE.with(|kept| *kept.borrow_mut() = Some(stage));
    Ok(told)
}

/// The theme `name` on the panel `model` mounted `orientation`, as the app's main loop makes
/// its renderer: the version made for the panel's frames where there is one, else the nearest
/// laid out on them.
fn renderer_of(stage: &Stage, name: &str, model: &str, orientation: &str) -> Result<Shown, String> {
    let panel = lp_devices::models::find_model(model);
    let size = panel.map(|panel| panel.size(orientation));
    let name = versions::theme_for(name, orientation, size, &stage.places);
    let folder = versions::find_theme(&name, &stage.places).map_err(|e| e.msg)?;
    let theme = lp_theme::load_theme(&folder, &stage.env).map_err(|e| e.msg)?;
    let theme = match panel {
        Some(panel) => lp_theme::adapt::laid_out(
            &theme,
            Some(panel.size(theme.orientation())),
            panel.id,
            &stage.places.builtin,
            &stage.env,
        )
        .map_err(|e| e.msg)?,
        None => theme,
    };
    let options = Options {
        preview: false,
        animate: true,
        dither: false,
    };
    let renderer = Renderer::new(theme, &stage.env, options).map_err(|e| e.0)?;
    Ok(Shown { renderer, name })
}

fn show(stage: &mut Stage, given: &Dict, now: f64) -> Result<String, String> {
    let (model, orientation) = (word(given, "model"), word(given, "orientation"));
    let orientation = if orientation.is_empty() {
        "landscape"
    } else {
        orientation.as_str()
    };
    let next = renderer_of(stage, &word(given, "theme"), &model, orientation)?;
    let size = (next.renderer.theme.width, next.renderer.theme.height);
    // the transition from what the panel shows, where it is of the same size
    stage.blend = None;
    let transition = word(given, "transition");
    if let (Some(old), Some(before)) = (stage.last.take(), stage.shown.as_ref()) {
        if (old.width() as i64, old.height() as i64) == size {
            if let Some(mut made) = Transition::new(&transition, &Dict::default(), &next.renderer) {
                made.set_before(before.renderer.parting().ok().flatten());
                stage.blend = Some(Blend {
                    transition: made,
                    old,
                    began: now,
                });
            }
        }
    }
    if let Some(mut before) = stage.shown.take() {
        before.renderer.close();
    }
    stage.switches += 1;
    let round = lp_devices::models::find_model(&model).is_some_and(|panel| panel.shape == "round");
    let told =
        format!(
        "{{\"theme\": {}, \"width\": {}, \"height\": {}, \"round\": {round}, \"transition\": {}}}",
        quoted(&next.name),
        size.0,
        size.1,
        quoted(stage.blend.as_ref().map_or("", |blend| blend.transition.name)),
    );
    stage.shown = Some(next);
    Ok(told)
}

fn on_stage<T>(with: impl FnOnce(&mut Stage) -> Result<T, String>) -> Result<T, String> {
    STAGE.with(|kept| match kept.borrow_mut().as_mut() {
        Some(stage) => with(stage),
        None => Err("not started".into()),
    })
}

/// The folders of the fonts, the themes, the language catalogs and the demo, and the
/// language: `{"fonts", "themes", "locale", "demo", "language"}`.
///
/// # Safety
/// `ptr` and `len` name a text in a block of lp_alloc.
#[no_mangle]
pub unsafe extern "C" fn lp_start(ptr: *const u8, len: usize) -> i32 {
    answered(given(ptr, len).and_then(|given| start(&given)))
}

/// A theme on a panel: `{"theme", "model", "orientation", "transition"}`; lp_said tells the
/// version shown and its frame's size. The panel keeps what it shows where this fails.
///
/// # Safety
/// `ptr` and `len` name a text in a block of lp_alloc.
#[no_mangle]
pub unsafe extern "C" fn lp_show(ptr: *const u8, len: usize, now: f64) -> i32 {
    answered(given(ptr, len).and_then(|given| on_stage(|stage| show(stage, &given, now))))
}

/// The load the visitor sets, 0 (idle) to 1 (all of it); below 0: the demo's own again.
#[no_mangle]
pub extern "C" fn lp_load(load: f64) -> i32 {
    answered(on_stage(|stage| {
        stage.load = (load >= 0.0).then(|| load.clamp(0.0, 1.0));
        if let Some(second) = stage.second {
            stage.tell(second); // (at once: the rings set off before the second is over)
        }
        Ok(String::new())
    }))
}

/// The processor's load as the panel shows it, 0 to 1 (the page's knob follows the demo with
/// it); below 0 where there is none.
#[no_mangle]
pub extern "C" fn lp_level() -> f64 {
    on_stage(|stage| {
        let load = stage.snapshot.readings.get("cpu.load");
        Ok(load.and_then(|reading| number(&reading.value)))
    })
    .ok()
    .flatten()
    .map_or(-1.0, |percent| (percent / 100.0).clamp(0.0, 1.0))
}

/// What went wrong while the theme on show drew, each once (a widget left out, a picture or a
/// font not read): a JSON list in lp_said. The page's worker asks after a theme's first
/// frames and tells the page, and the tests hold every theme the page offers to it.
#[no_mangle]
pub extern "C" fn lp_warnings() -> i32 {
    answered(on_stage(|stage| {
        let warnings = stage
            .shown
            .as_ref()
            .map(|shown| shown.renderer.warnings())
            .unwrap_or_default();
        let listed: Vec<String> = warnings.iter().map(|warning| quoted(warning)).collect();
        Ok(format!("[{}]", listed.join(", ")))
    }))
}

#[no_mangle]
pub extern "C" fn lp_width() -> usize {
    on_stage(|stage| {
        Ok(stage
            .shown
            .as_ref()
            .map_or(0, |s| s.renderer.theme.width as usize))
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn lp_height() -> usize {
    on_stage(|stage| {
        Ok(stage
            .shown
            .as_ref()
            .map_or(0, |s| s.renderer.theme.height as usize))
    })
    .unwrap_or(0)
}

/// The moment `local_ms` milliseconds after the first of 1970, as a clock on the wall shows
/// it where the visitor is.
fn moment(local_ms: f64) -> DateTime {
    let micros = (local_ms * 1000.0).round() as i64;
    DateTime::date(1970, 1, 1)
        .plus(micros)
        .unwrap_or_else(|| DateTime::date(1970, 1, 1))
}

fn frame(stage: &mut Stage, now: f64, local_ms: f64) -> Result<*const u8, String> {
    stage.follow(now);
    stage.snapshot.now = moment(local_ms);
    let degrees = stage
        .snapshot
        .readings
        .get("cpu.temp")
        .and_then(|r| number(&r.value));
    let hot = stage.load.is_some() && degrees.is_some_and(|degrees| degrees >= ALARM_FROM);
    stage.alarm.follow(hot, now);
    let Some(shown) = stage.shown.as_mut() else {
        return Err("no theme shown".into());
    };
    let (mut picture, _) = shown
        .renderer
        .render(stage.snapshot.clone(), now)
        .map_err(|e| e.0)?;
    if let Some(mut blend) = stage.blend.take() {
        let t = (now - blend.began) / blend.transition.duration;
        if (0.0..1.0).contains(&t) {
            let key = stage.switches;
            if let Ok(between) =
                blend
                    .transition
                    .frame(&blend.old, key, &picture, t, &shown.renderer)
            {
                // (the transition's frame is shown; the next starts from the theme's own)
                stage.last = Some(picture);
                picture = between;
                stage.blend = Some(blend);
            }
        }
    }
    if stage.blend.is_none() {
        stage.last = Some(picture.clone());
    }
    let crit = shown
        .renderer
        .theme
        .palette
        .get("crit")
        .and_then(Value::as_str);
    if let Ok(Some(edged)) = stage.alarm.draw(&picture, now, crit, false) {
        picture = edged;
    }
    let picture = if picture.mode() == Mode::RGB {
        picture
    } else {
        picture.convert(Mode::RGB).map_err(|e| e.to_string())?
    };
    let pixels = picture.as_bytes();
    stage.rgba.resize(pixels.len() / 3 * 4, 255);
    for (to, from) in stage.rgba.chunks_exact_mut(4).zip(pixels.chunks_exact(3)) {
        to[..3].copy_from_slice(from);
    }
    Ok(stage.rgba.as_ptr())
}

/// The frame at `now` (seconds of a clock that only goes on), the time on it `local_ms` (see
/// [`moment`]): its pixels as RGBA, lp_width by lp_height; null where it fails (lp_said: why).
#[no_mangle]
pub extern "C" fn lp_frame(now: f64, local_ms: f64) -> *const u8 {
    match on_stage(|stage| frame(stage, now, local_ms)) {
        Ok(pixels) => pixels,
        Err(why) => {
            say(why);
            std::ptr::null()
        }
    }
}

//! The editor's pictures (editor/drawings.py): Design's and Look's picture of a theme with a
//! test message on it, each module kind drawn for the library, the starting layouts of a
//! grid, a module's parts as plain widgets, and a theme adapted to another panel.

use std::path::Path;
use std::rc::Rc;

use indexmap::IndexMap;
use lp_config::Config;
use lp_py::{Dict, Value};
use lp_render::overlays::{Toast, ToastLayer};
use lp_render::{Renderer, Snapshot};
use lp_theme::{Env, Theme};
use num_bigint::BigInt;

/// how far into its life a preview shows a test message: drawn in full
const NOTICE_AGE_S: f64 = 1.2;

/// What a drawing came to where it is no picture: said to the page (400: a mistake of the
/// theme's or of the request's), or the app failing: answered with a 500 and why, logged.
pub enum Refused {
    Said(String),
    Failed(String),
}

type Answer<T> = Result<T, Refused>;

/// Whatever the theme's code refuses or fails at is about the theme it was given: said as it
/// is, whatever its kind (a ThemeError, or what Python raised on the way: a font that is a
/// number), as the author's mistake.
fn theme_error(e: lp_theme::Error) -> Refused {
    Refused::Said(e.msg)
}

/// A request whose body is no JSON object (`payload.get` of it): the request's mistake.
pub(crate) fn no_table(payload: &Value) -> Refused {
    Refused::Said(format!(
        "the request: expected a table, got {}",
        lp_theme::model::what(payload)
    ))
}

/// What the renderer says of a drawing it did not make.
trait Why {
    fn why(self) -> String;
}

impl Why for lp_render::Failed {
    fn why(self) -> String {
        self.0
    }
}

impl Why for lp_render::NoFrame {
    fn why(self) -> String {
        self.0
    }
}

/// A drawing the renderer did not make, with its reason (the page shows it).
fn undrawn(e: impl Why) -> Refused {
    Refused::Failed(format!("not drawn: {}", e.why()))
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// _png: a frame as Pillow saves a PNG.
fn png(frame: &lp_pixels::Image) -> Answer<Vec<u8>> {
    let rgb = frame
        .convert(lp_pixels::Mode::RGB)
        .map_err(|e| Refused::Failed(e.to_string()))?;
    lp_devices::png::encode_with(&rgb, lp_devices::png::Compression::new(6))
        .map_err(Refused::Failed)
}

/// The demo's readings at `t` (now where None), with its pictures.
fn demo(t: Option<f64>, fonts: &Path) -> Answer<Snapshot> {
    let t = t.unwrap_or_else(crate::clock::now);
    let utc = lp_py::zones::Zone::utc();
    let zone = lp_py::zones::local().unwrap_or(&utc);
    let mut snapshot =
        lp_services::demo::demo_snapshot(t, lp_services::demo::HISTORY_SAMPLES, zone)
            .map_err(Refused::Failed)?;
    snapshot.images = demo_pictures(fonts)?;
    Ok(snapshot)
}

pub(crate) fn demo_pictures(fonts: &Path) -> Answer<IndexMap<String, lp_pixels::Image>> {
    static MADE: std::sync::OnceLock<Result<IndexMap<String, lp_pixels::Image>, String>> =
        std::sync::OnceLock::new();
    MADE.get_or_init(|| lp_services::demo::pictures(fonts))
        .clone()
        .map_err(Refused::Failed)
}

/// The person's choice of the switches of `theme`, as config.toml has them.
fn switches(theme: &Theme, config: &Config) -> IndexMap<String, bool> {
    let chosen: Dict = config
        .switches
        .iter()
        .map(|(name, switches)| {
            let table = switches
                .iter()
                .map(|(k, on)| (k.clone(), Value::Bool(*on)))
                .collect();
            (name.clone(), Value::Dict(table))
        })
        .collect();
    lp_theme::versions::switches_for(theme, &chosen)
        .into_iter()
        .filter_map(|(name, on)| match on {
            Value::Bool(on) => Some((name, on)),
            _ => None,
        })
        .collect()
}

fn fan_choices(config: &Config) -> lp_render::fan::Choices {
    let hardware = &config.hardware;
    lp_render::fan::Choices {
        look: hardware.fan_look.clone(),
        paint: hardware.fan_paint.clone(),
        looks: hardware.fan_looks.clone().into_iter().collect(),
        paints: hardware.fan_paints.clone().into_iter().collect(),
    }
}

fn said(text: &str) -> String {
    lp_i18n::t(text)
}

/// control.probes: a test message of each kind, as the services make theirs: the name the page
/// gives it and the toast.
pub fn probes(look: &str) -> IndexMap<&'static str, (String, Toast)> {
    let test = said("Test message");
    let probe = |kind: &str,
                 name: String,
                 text: String,
                 label: String,
                 rank: i64,
                 seconds: Option<f64>,
                 icon: Option<&str>,
                 level: &str,
                 more: Dict| {
        let mut payload = Dict::default();
        payload.insert(
            "label".into(),
            Value::Str(if label.is_empty() {
                name.clone()
            } else {
                label
            }),
        );
        payload.extend(more);
        let toast = Toast {
            text,
            icon: icon.map(str::to_string),
            level: level.into(),
            seconds,
            kind: kind.into(),
            rank,
            payload,
            service: "editor".into(),
            key: String::new(),
        };
        (name, toast)
    };
    let progress = |p: f64| -> Dict {
        let mut d = Dict::default();
        d.insert("progress".into(), Value::Float(p));
        d
    };
    let mut volume = progress(0.42);
    if !look.is_empty() {
        volume.insert("look".into(), Value::Str(look.into()));
    }
    let (now, _) = moment_now();
    let time = format!("{:02}:{:02}", now.hour, now.minute);
    let panel_text = lp_i18n::t_format("Panel restarted {time}", &[("time", Value::Str(time))])
        .unwrap_or_else(|why| why.msg);
    let mut out = IndexMap::new();
    out.insert(
        "volume",
        probe(
            "volume",
            said("Volume"),
            "42".into(),
            String::new(),
            0,
            None,
            None,
            "info",
            volume,
        ),
    );
    out.insert(
        "music",
        probe(
            "music",
            said("Music"),
            test.clone(),
            said("Now playing"),
            1,
            Some(5.0),
            Some("music"),
            "info",
            progress(0.4),
        ),
    );
    out.insert(
        "warning",
        probe(
            "warning",
            said("Warning"),
            test.clone(),
            String::new(),
            2,
            Some(5.0),
            Some("temperature"),
            "warning",
            progress(0.9),
        ),
    );
    out.insert(
        "panel",
        probe(
            "panel",
            said("Panel"),
            panel_text,
            String::new(),
            2,
            Some(8.0),
            None,
            "info",
            Dict::default(),
        ),
    );
    out.insert(
        "device",
        probe(
            "device",
            said("Device"),
            test.clone(),
            String::new(),
            1,
            Some(4.0),
            Some("usb"),
            "info",
            Dict::default(),
        ),
    );
    out.insert(
        "game",
        probe(
            "game",
            said("Game"),
            test,
            said("Game mode"),
            1,
            Some(3.0),
            Some("gamepad"),
            "info",
            Dict::default(),
        ),
    );
    out
}

fn moment_now() -> (lp_py::datetime::DateTime, bool) {
    let since = crate::clock::now();
    let utc = lp_py::zones::Zone::utc();
    let zone = lp_py::zones::local().unwrap_or(&utc);
    lp_py::zones::fromtimestamp(zone, since)
        .unwrap_or((lp_py::datetime::DateTime::date(1970, 1, 1), false))
}

/// with_notice: `frame` with the test message of `kind` drawn on it in the theme's toast style,
/// a moment after it began; None for an unknown kind.
fn with_notice(
    renderer: &Renderer,
    frame: lp_pixels::Image,
    kind: &str,
    look: &str,
) -> Answer<Option<lp_pixels::Image>> {
    let Some((_name, toast)) = probes(look).swap_remove(kind) else {
        return Ok(None);
    };
    let mut layer = ToastLayer::new(renderer);
    layer.add([Rc::new(toast)]);
    layer.advance(0.0, false);
    let drawn = layer.draw(&frame, NOTICE_AGE_S, false, renderer);
    Ok(Some(drawn.unwrap_or(frame)))
}

fn int_value(n: i64) -> Value {
    Value::int(n)
}

pub fn grid_settings(theme: &Theme) -> lp_theme::grid::Settings {
    let int = |g: &Dict, k: &str| match g.get(k) {
        Some(Value::Int(n)) => i64::try_from(n).unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(*b),
        _ => 0,
    };
    theme
        .grid
        .as_ref()
        .map_or(lp_theme::grid::Settings::default(), |g| {
            lp_theme::grid::Settings {
                columns: int(g, "columns"),
                rows: int(g, "rows"),
                gap: int(g, "gap"),
                margin: int(g, "margin"),
            }
        })
}

/// Grid.to_dict.
fn grid_dict(grid: &lp_theme::grid::Grid) -> Value {
    let mut d = Dict::default();
    d.insert("x".into(), int_value(grid.x));
    d.insert("y".into(), int_value(grid.y));
    d.insert("cell_w".into(), Value::Float(grid.cell_w));
    d.insert("cell_h".into(), Value::Float(grid.cell_h));
    d.insert("gap".into(), int_value(grid.gap));
    d.insert("columns".into(), int_value(grid.columns));
    d.insert("rows".into(), int_value(grid.rows));
    Value::Dict(d)
}

fn boxes_value(boxes: &IndexMap<String, [i64; 4]>) -> Value {
    Value::Dict(
        boxes
            .iter()
            .map(|(k, b)| {
                (
                    k.clone(),
                    Value::List(b.iter().map(|n| int_value(*n)).collect()),
                )
            })
            .collect(),
    )
}

/// Every text of a theme's JSON.
fn texts<'a>(raw: &'a Value, found: &mut Vec<&'a str>) {
    match raw {
        Value::Str(text) => found.push(text),
        Value::List(items) => items.iter().for_each(|item| texts(item, found)),
        Value::Dict(d) => d.values().for_each(|item| texts(item, found)),
        _ => {}
    }
}

/// In sample mode only, overlay the real sensors the demo has no sample of.
fn lay_over(snapshot: &mut Snapshot, raw: &Value, live: &Snapshot) {
    let history = std::sync::Arc::make_mut(&mut snapshot.history);
    let long = |values: &&Vec<f64>| values.len() > 1;
    let mut found = Vec::new();
    texts(raw, &mut found);
    for key in lp_render::unsampled(found, &snapshot.readings, &live.readings) {
        if let Some(values) = live.history.get(&key).filter(long) {
            history.insert(key.clone(), values.clone());
        }
        if let Some(reading) = live.readings.get(&key) {
            snapshot.readings.insert(key, reading.clone());
        }
    }
}

/// Live previews use the panel's snapshot only. Never invent hardware readings, history
/// or pictures when a source is absent, even during startup or a sensor-service outage.
fn live_only(live: Option<&Snapshot>) -> Snapshot {
    let mut snapshot = live.cloned().unwrap_or_default();
    let (now, fold) = moment_now();
    snapshot.now = now;
    snapshot.fold = fold;
    snapshot
}

/// Design/Look uses live readings only when requested. Sample mode still uses the demo
/// and may overlay custom sensors missing from it. The returned drawing contains PNG,
/// boxes, warnings, grid and module boxes.
#[allow(clippy::too_many_arguments)]
pub fn render(
    raw: &Value,
    root: Option<&Path>,
    config: &Config,
    live: Option<&Snapshot>,
    all: bool,
    notice: &Value,
    look: &Value,
    env: &Env,
) -> Answer<Value> {
    let theme = lp_theme::parse_theme(raw, root, env).map_err(theme_error)?;
    let snapshot = if all {
        live_only(live)
    } else {
        let mut sample = demo(None, &env.fonts_dir)?;
        if let Some(live) = live {
            lay_over(&mut sample, raw, live);
        }
        sample
    };
    let dressed = lp_theme::modules::slots::with_cards(&theme, &config.cards, "first", "light")
        .unwrap_or_else(|| theme.clone());
    let options = lp_render::Options {
        preview: true,
        animate: false,
        dither: false,
    };
    let mut renderer = Renderer::new(dressed, env, options).map_err(undrawn)?;
    crate::plugins::attach(&mut renderer);
    crate::player::give_ffmpeg(&mut renderer);
    renderer.fan_choices = fan_choices(config);
    renderer.symbols = config.symbols.clone();
    renderer.switches = switches(&theme, config);
    let drawn = renderer.render(snapshot, lp_render::video::monotonic());
    let shown = drawn.map_err(undrawn).and_then(|(frame, boxes)| {
        if !notice.truthy() {
            return Ok((frame, boxes));
        }
        // (a test message on it, as the theme's toast style shows it)
        let style = match look {
            Value::Str(s) => s.as_str(),
            _ => "",
        };
        let shown = match notice {
            Value::Str(kind) => with_notice(&renderer, frame, kind, style)?,
            _ => None,
        };
        match shown {
            Some(frame) => Ok((frame, boxes)),
            None => Err(Refused::Said(
                "notice must be the kind of a test message".into(),
            )),
        }
    });
    renderer.close();
    let (frame, boxes) = shown?;
    let has_modules = theme
        .widgets
        .iter()
        .any(|w| w.get("type").and_then(Value::as_str) == Some("module"));
    let grid = lp_theme::grid::make_grid(
        theme.width,
        theme.height,
        grid_settings(&theme),
        &theme.model,
    );
    let warnings: Vec<Value> = theme
        .warnings
        .iter()
        .cloned()
        .chain(renderer.warnings())
        .map(Value::Str)
        .collect();
    let mut told = Dict::default();
    told.insert("png".into(), Value::Str(base64(&png(&frame)?)));
    told.insert("boxes".into(), boxes_value(&boxes));
    told.insert("width".into(), int_value(theme.width));
    told.insert("height".into(), int_value(theme.height));
    told.insert("warnings".into(), Value::List(warnings));
    told.insert("grid".into(), grid_dict(&grid));
    told.insert(
        "grid_active".into(),
        Value::Bool(has_modules || theme.grid.is_some()),
    );
    told.insert("module_boxes".into(), boxes_value(&renderer.module_boxes));
    Ok(Value::Dict(told))
}

/// module_previews: each module kind in a 2x1 box with the given look, for the library
/// (PNGs, base64).
pub fn module_previews(palette: &Value, style: &Value, symbols: &str, env: &Env) -> Answer<Value> {
    let (arctic_palette, arctic_style) =
        lp_theme::modules::info::look_theme_parts("arctic").unwrap_or_default();
    let palette = match palette.truthy() {
        true => palette.clone(),
        false => Value::Dict(arctic_palette),
    };
    let style = match style.truthy() {
        true => style.clone(),
        false => Value::Dict(arctic_style),
    };
    let snapshot = demo(Some(1_700_000_000.0), &env.fonts_dir)?;
    let mut previews = Dict::default();
    for kind in lp_theme::tables::MODULE_KINDS {
        let source = match *kind {
            "ring" => "cpu",
            "stat" => "gpu",
            "graph" => "cpu",
            _ => "cpu",
        };
        let text = format!(
            r##"{{"format": "libre-panel-theme/1", "display": {{"width": 460, "height": 220}},
            "background": {{"color": "#000000"}},
            "grid": {{"columns": 2, "rows": 1, "gap": 10, "margin": 10}},
            "widgets": [{{"type": "module", "id": "m", "module": "{kind}", "cols": 2,
            "source": "{source}"}}]}}"##
        );
        let mut data = lp_py::json::loads(&text).map_err(|e| Refused::Failed(e.to_string()))?;
        if let Value::Dict(d) = &mut data {
            d.insert("palette".into(), palette.clone());
            d.insert("style".into(), style.clone());
        }
        let theme = lp_theme::parse_theme(&data, None, env).map_err(theme_error)?;
        let options = lp_render::Options {
            preview: true,
            animate: false,
            dither: false,
        };
        let mut renderer = Renderer::new(theme, env, options).map_err(undrawn)?;
        renderer.symbols = symbols.to_string();
        let drawn = renderer.render(snapshot.clone(), lp_render::video::monotonic());
        let at = renderer.module_boxes.get("m").copied();
        renderer.close();
        let (frame, _boxes) = drawn.map_err(undrawn)?;
        let [x, y, w, h] =
            at.ok_or_else(|| Refused::Failed("the module was not laid out".into()))?;
        let part = frame.crop(x, y, x + w, y + h);
        previews.insert((*kind).to_string(), Value::Str(base64(&png(&part)?)));
    }
    Ok(Value::Dict(previews))
}

/// A theme drawn still for the library, the demo's readings at a fixed moment: its PNG in
/// base64.
pub fn still_picture(theme: Theme, symbols: &str, env: &Env) -> Answer<Value> {
    let snapshot = demo(Some(1_700_000_000.0), &env.fonts_dir)?;
    let options = lp_render::Options {
        preview: true,
        animate: false,
        dither: false,
    };
    let mut renderer = Renderer::new(theme, env, options).map_err(undrawn)?;
    crate::player::give_ffmpeg(&mut renderer);
    renderer.symbols = symbols.to_string();
    let drawn = renderer.render(snapshot, lp_render::video::monotonic());
    renderer.close();
    let (frame, _boxes) = drawn.map_err(undrawn)?;
    Ok(Value::Str(base64(&png(&frame)?)))
}

/// fan_look: a fan of that look as a picture (PNG), in its square frame and the app's accent:
/// the tiles of Settings show them. None for a look or colours there are not.
pub fn fan_look(look: &str, paint: &str, fonts: &Path) -> Answer<Option<Vec<u8>>> {
    let known = lp_theme::tables::FAN_LOOKS.contains(&look)
        && lp_theme::tables::FAN_PAINTS.contains(&paint);
    if !known {
        return Ok(None);
    }
    // (a fan that runs: lit, drawn standing, its blades sharp)
    let mut rotor = lp_render::fan::Rotor::settled("preview", Some(1800.0), 3000.0);
    rotor.speed = 0.0;
    let image = lp_render::fan::picture(
        &lp_render::fan::pictures_dir(fonts),
        [34, 211, 238],
        112,
        &rotor,
        lp_render::fan::Frame::Square,
        lp_render::fan_looks::look(look),
        paint == "own",
    )
    .map_err(|e| Refused::Failed(format!("{e:?}")))?;
    lp_devices::png::encode_with(&image, lp_devices::png::Compression::new(6))
        .map(Some)
        .map_err(Refused::Failed)
}

/// symbols_look: the weather symbols and the moon in that look as a picture (PNG), on a
/// panel's dark ground: the sun behind a cloud and snow, lit, by day, and the moon waxing.
/// None for a look there is not.
pub fn symbols_look(pack: &str, env: &Env) -> Answer<Option<Vec<u8>>> {
    if !lp_theme::tables::SYMBOL_PACKS.contains(&pack) {
        return Ok(None);
    }
    let (palette, _) = lp_theme::modules::info::look_theme_parts("arctic").unwrap_or_default();
    let text = r##"{"format": "libre-panel-theme/1", "display": {"width": 360, "height": 120},
        "background": {"color": "#0b1016"}, "widgets": [
        {"type": "symbol", "id": "sun", "x": 0, "y": 0, "size": 120, "finish": "lit",
         "sensor": "weather.code"},
        {"type": "symbol", "id": "snow", "x": 120, "y": 0, "size": 120, "finish": "lit",
         "sensor": "weather.hour.1.code"},
        {"type": "moon", "id": "moon", "x": 250, "y": 10, "size": 100}]}"##;
    let mut data = lp_py::json::loads(text).map_err(|e| Refused::Failed(e.to_string()))?;
    if let Value::Dict(d) = &mut data {
        d.insert("palette".into(), Value::Dict(palette));
    }
    let theme = lp_theme::parse_theme(&data, None, env).map_err(theme_error)?;
    let mut snapshot = demo(Some(1_700_000_000.0), &env.fonts_dir)?;
    for (key, value) in [
        ("weather.code", Value::int(2)),
        ("weather.is_day", Value::int(1)),
        ("moon.phase", Value::Float(0.36)),
        ("weather.hour.1.code", Value::int(73)),
        ("weather.hour.1.day", Value::int(1)),
    ] {
        snapshot
            .readings
            .insert(key.into(), lp_render::Reading::of(value));
    }
    let options = lp_render::Options {
        preview: true,
        animate: false,
        dither: false,
    };
    let mut renderer = Renderer::new(theme, env, options).map_err(undrawn)?;
    renderer.symbols = pack.to_string();
    let drawn = renderer.render(snapshot, lp_render::video::monotonic());
    renderer.close();
    let (frame, _boxes) = drawn.map_err(undrawn)?;
    png(&frame).map(Some)
}

/// int(value) as Python takes it; where it raises, what `key` was expected to be and what it
/// is.
pub fn int_of(value: Option<&Value>, key: &str) -> Result<BigInt, String> {
    let not = |got: &str| format!("{key}: expected a whole number, got {got}");
    match value {
        None => Err(not("nothing")),
        Some(Value::Int(n)) => Ok(n.clone()),
        Some(Value::Bool(b)) => Ok(BigInt::from(u8::from(*b))),
        Some(Value::Float(f)) if f.is_nan() => Err(not("NaN")),
        Some(Value::Float(f)) if f.is_infinite() => Err(not("infinity")),
        Some(Value::Float(f)) => {
            Ok(num_bigint::ToBigInt::to_bigint(&f.trunc()).unwrap_or_default())
        }
        Some(Value::Str(s)) => lp_py::int_of_str(s).ok_or_else(|| not(&lp_py::repr(s))),
        Some(other) => Err(not(lp_theme::model::what(other))),
    }
}

/// _templates: `{"width", "height", "model"}`: the grid of that panel and the starting layouts
/// of modules on it.
pub fn templates(payload: &Value) -> Answer<Value> {
    // (payload["width"] of what is no dict: a TypeError, caught)
    let Value::Dict(d) = payload else {
        return Err(Refused::Said(format!(
            "bad size: expected a table, got {}",
            lp_theme::model::what(payload)
        )));
    };
    let size = |key: &str| -> Answer<i64> {
        let Some(value) = d.get(key) else {
            return Err(Refused::Said(format!("bad size: {key} is missing")));
        };
        match int_of(Some(value), key) {
            Ok(n) => Ok(i64::try_from(&n).unwrap_or(i64::MAX)),
            Err(msg) => Err(Refused::Said(format!("bad size: {msg}"))),
        }
    };
    let (width, height) = (size("width")?, size("height")?);
    let model = d.get("model").map_or("custom".to_string(), Value::str);
    let grid =
        lp_theme::grid::make_grid(width, height, lp_theme::grid::Settings::default(), &model);
    let mut told = Dict::default();
    told.insert("grid".into(), grid_dict(&grid));
    told.insert(
        "templates".into(),
        lp_theme::modules::info::templates(grid.columns, grid.rows),
    );
    Ok(Value::Dict(told))
}

fn get<'a>(payload: &'a Value, key: &str) -> Answer<Option<&'a Value>> {
    match payload {
        Value::Dict(d) => Ok(d.get(key)),
        other => Err(no_table(other)),
    }
}

/// _detach: a module's parts as plain widgets.
pub fn detach(payload: &Value, root: Option<&Path>, env: &Env) -> Answer<Value> {
    let raw = get(payload, "theme")?.cloned().unwrap_or(Value::None);
    let theme = lp_theme::parse_theme(&raw, root, env).map_err(theme_error)?;
    let id = get(payload, "id")?.map_or(String::new(), Value::str);
    let widgets = lp_theme::modules::info::detach(&theme, env, &id).map_err(theme_error)?;
    let mut told = Dict::default();
    told.insert(
        "widgets".into(),
        Value::List(widgets.into_iter().map(Value::Dict).collect()),
    );
    Ok(Value::Dict(told))
}

/// _adapt: a theme made for another panel: `{"theme", "model", "orientation", "mode",
/// "width", "height"}`.
pub fn adapt(payload: &Value, env: &Env) -> Answer<Value> {
    let raw = get(payload, "theme")?.cloned().unwrap_or(Value::None);
    let text = |key: &str, default: &str| -> Answer<String> {
        Ok(get(payload, key)?.map_or(default.to_string(), Value::str))
    };
    let (model, orientation, mode) = (
        text("model", "custom")?,
        text("orientation", "landscape")?,
        text("mode", "scale")?,
    );
    let size = |key: &str| -> Answer<BigInt> {
        let given = get(payload, key)?.filter(|v| v.truthy());
        match given {
            None => Ok(BigInt::from(0)),
            Some(value) => int_of(Some(value), key).map_err(Refused::Said),
        }
    };
    let (width, height) = (size("width")?, size("height")?);
    let adapted =
        lp_theme::adapt::adapt_theme(&raw, &model, &orientation, &mode, &width, &height, env)
            .map_err(theme_error)?;
    let mut told = Dict::default();
    told.insert("theme".into(), adapted);
    Ok(Value::Dict(told))
}

#[cfg(test)]
mod tests {
    use lp_py::{Dict, Value};
    use lp_render::{Reading, Snapshot};

    fn snapshot(keys: &[(&str, f64)]) -> Snapshot {
        let mut made = Snapshot::default();
        for (key, value) in keys {
            made.readings
                .insert(key.to_string(), Reading::of(Value::Float(*value)));
            std::sync::Arc::make_mut(&mut made.history)
                .insert(key.to_string(), vec![*value, *value]);
        }
        made
    }

    fn widget(items: &str) -> Value {
        let mut list = Dict::default();
        list.insert("type".into(), Value::Str("list".into()));
        list.insert("items".into(), Value::Str(items.into()));
        let mut theme = Dict::default();
        theme.insert("widgets".into(), Value::List(vec![Value::Dict(list)]));
        Value::Dict(theme)
    }

    #[test]
    fn design_shows_the_sensors_the_demo_has_no_sample_of_with_this_pcs_readings() {
        // (issue 54: a fan of a JSON file named in "Which fans" was missing from the picture)
        let live = snapshot(&[
            ("json.dell.rpm", 1830.0),
            ("fan.lpc.fan_2", 900.0),
            ("cpu.temp", 61.0),
            ("mqtt.DellFans.rpm", 1500.0),
            ("json.other", 3.0),
        ]);
        let theme = widget("json.dell.rpm = CPU\nfan.*\nmqtt.DellFans.*\n!json.other\ncpu.temp");
        let mut shown = snapshot(&[("fan.cpu", 1200.0), ("cpu.temp", 50.0)]);
        super::lay_over(&mut shown, &theme, &live);
        let keys: Vec<&str> = shown.readings.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            ["fan.cpu", "cpu.temp", "json.dell.rpm", "mqtt.DellFans.rpm"]
        );
        assert_eq!(shown.readings["cpu.temp"].value, Value::Float(50.0)); // (the demo's)
        assert_eq!(shown.history["json.dell.rpm"], vec![1830.0, 1830.0]);
        // With this PC's sensors, the live snapshot is authoritative, not the demo.
        let shown = super::live_only(Some(&live));
        assert_eq!(shown.readings.len(), 5);
        assert_eq!(shown.readings["cpu.temp"].value, Value::Float(61.0));
        assert!(!shown.readings.contains_key("fan.cpu"));
        assert!(!shown.history.contains_key("fan.cpu"));
    }

    #[test]
    fn live_preview_missing_hardware_stays_missing() {
        let live = snapshot(&[("cpu.load", 12.0), ("gpu.temp", 48.0)]);
        let shown = super::live_only(Some(&live));
        assert_eq!(shown.value("cpu.load"), Value::Float(12.0));
        assert_eq!(shown.value("gpu.temp"), Value::Float(48.0));
        for key in ["cpu.temp", "cpu.power", "gpu.power", "gpu.freq"] {
            assert_eq!(shown.value(key), Value::None);
            assert!(!shown.history.contains_key(key));
        }
    }

    #[test]
    fn live_preview_without_snapshot_is_empty_not_demo() {
        let shown = super::live_only(None);
        assert!(shown.readings.is_empty());
        assert!(shown.history.is_empty());
        assert!(shown.images.is_empty());
        assert_eq!(shown.value("cpu.temp"), Value::None);
    }

    #[test]
    fn base64_is_the_standard_alphabet_with_padding() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }
}

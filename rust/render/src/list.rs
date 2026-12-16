//! List widgets (render/lists.py's pick and used, and the renderer's _draw_list, _list_room,
//! _list_layout, _list_rows, _list_columns, _list_cells, _list_tile, _list_bar, _list_text and
//! the fans' _list_fan_grid, _list_fan_places, _list_fan_texts and _list_turning) in a still
//! frame: the readings a list's lines pick (by key or pattern, named and sorted), as rows with
//! bars beside or below their names, as upright bars side by side, as tiles filled as high as
//! their values, or as fans turning beside their names (render/fan.py).

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use lp_devices::scene::LaidLayer;
use lp_pixels::{chops, Draw, Image, Mode};
use lp_py::fnmatch;
use lp_py::num as pn;
use lp_py::{Dict, Value};

use crate::bar;
use crate::compose::paste;
use crate::fan;
use crate::formatting::{
    auto_format, format_keys, format_readings, names_readings, safe_format, text_keys, FormatError,
};
use crate::piece::{Failed, Piece, Result};
use crate::renderer::Renderer;
use crate::shapes::{self, ink, lerp, SUPERSAMPLE};
use crate::snapshot::{Reading, Snapshot};
use crate::widget;

/// The most items a list picks (lists.MAX_ITEMS; a later line adds one more, as Python's).
const MAX_ITEMS: usize = 64;
const DIGITS: &str = "0123456789";

/// A line of a list's items: a key or pattern, the name to show, or one to leave out.
struct Entry {
    pattern: String,
    name: String,
    exclude: bool,
}

/// A reading a list shows: its key, its name, the reading, and the one beside it to show too.
pub(crate) struct Item {
    pub key: String,
    pub name: String,
    pub reading: Reading,
    pub detail: Option<Reading>,
}

impl Item {
    /// Item.number: the reading as a float; none for a bool or anything not a number.
    pub fn number(&self) -> Option<f64> {
        match &self.reading.value {
            Value::Float(x) => Some(*x),
            Value::Int(n) => lp_py::num::int_to_float(n).ok(),
            _ => None,
        }
    }
}

/// parse_items: a line each, stripped; none for an empty one or a comment.
fn parse_items(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for line in lp_py::splitlines(text) {
        let line = lp_py::strip(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let exclude = line.starts_with('!');
        let rest = line.trim_start_matches('!');
        let (pattern, name) = rest.split_once('=').unwrap_or((rest, ""));
        let pattern = lp_py::strip(pattern);
        if !pattern.is_empty() {
            entries.push(Entry {
                pattern: pattern.to_string(),
                name: lp_py::strip(name).to_string(),
                exclude,
            });
        }
    }
    entries
}

/// read_keys: the keys and patterns a list reads (for the sources that read on demand).
pub(crate) fn read_keys(text: &str) -> impl Iterator<Item = String> {
    parse_items(text)
        .into_iter()
        .filter(|e| !e.exclude)
        .map(|e| e.pattern)
}

/// What a list reads (for the sources that read on demand): its items' keys and patterns, and
/// the readings its formats name, by their keys and beside its items' (`{.cpu}` beside
/// `vm.*.status` reads `vm.*.cpu`).
pub(crate) fn reads_of(w: &Dict) -> Vec<String> {
    let items: Vec<String> = read_keys(widget::text(w, "items")).collect();
    let mut keys = items.clone();
    for field in ["format", "detail_format"] {
        let fmt = widget::text(w, field);
        if !names_readings(fmt) {
            continue;
        }
        for name in format_keys(fmt) {
            match name.strip_prefix('.') {
                Some(beside) => keys.extend(items.iter().map(|item| sibling(item, beside))),
                None => keys.push(name),
            }
        }
    }
    keys.retain(|key| !key.is_empty());
    keys
}

/// unsampled: the keys of `live` that a theme names (`texts`: every text of its JSON, read as
/// a list's lines, and the readings named in braces in it, as a text names them) and the demo's
/// readings `demo` have no sample of, so that Design's picture shows them with this PC's
/// readings: a sensor of a source the demo cannot know (a JSON file's, an MQTT topic's). A key
/// named whole, or the keys a pattern matches where it matches none of the demo's (a pattern
/// the demo answers stays the demo's: its fans are not joined by this PC's).
pub fn unsampled<'a, R>(
    texts: impl IntoIterator<Item = &'a str>,
    demo: &indexmap::IndexMap<String, R>,
    live: &indexmap::IndexMap<String, R>,
) -> Vec<String> {
    let mut found = indexmap::IndexSet::new();
    for text in texts {
        for key in text_keys(text) {
            if !demo.contains_key(key) && live.contains_key(key) {
                found.insert(key.to_string());
            }
        }
        for pattern in read_keys(text) {
            if !pattern.contains(['*', '?', '[']) {
                if !demo.contains_key(&pattern) && live.contains_key(&pattern) {
                    found.insert(pattern);
                }
                continue;
            }
            let answered = fnmatch::filter(demo.keys().map(String::as_str), &pattern)
                .is_ok_and(|keys| !keys.is_empty());
            if !answered {
                let keys = fnmatch::filter(live.keys().map(String::as_str), &pattern);
                found.extend(keys.unwrap_or_default().into_iter().map(String::from));
            }
        }
    }
    found.into_iter().collect()
}

/// A part of _natural's key: a run of digits as its number, the text between as it is.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Text(String),
    Number(num_bigint::BigInt),
}

/// _natural: the key cut at its runs of digits (re's \d: any decimal digit), each run taken
/// for its number; a run of other digits ("²") int() refuses, as Python's.
fn natural(key: &str) -> Result<Vec<Part>> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();
    let flush_text = |text: &mut String, parts: &mut Vec<Part>| -> Result<()> {
        if !text.is_empty() && text.chars().all(lp_py::isdigit) {
            return Err(Failed(format!(
                "a name to sort by: its digits {} are no number",
                lp_py::repr(text)
            )));
        }
        parts.push(Part::Text(std::mem::take(text)));
        Ok(())
    };
    for ch in key.chars() {
        if lp_py::decimal(ch).is_some() {
            if digits.is_empty() {
                flush_text(&mut text, &mut parts)?;
            }
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                let number = lp_py::int_of_str(&digits).unwrap_or_default();
                parts.push(Part::Number(number));
                digits.clear();
            }
            text.push(ch);
        }
    }
    if !digits.is_empty() {
        parts.push(Part::Number(lp_py::int_of_str(&digits).unwrap_or_default()));
    }
    flush_text(&mut text, &mut parts)?;
    Ok(parts)
}

/// _sibling: the key beside `key` named `name` ("disk.1.name" for "disk.1.load"); none for a
/// key without a dot.
fn sibling(key: &str, name: &str) -> String {
    match key.rsplit_once('.') {
        Some((head, _)) => format!("{head}.{name}"),
        None => String::new(),
    }
}

/// _matching: the keys of the readings `pattern` matches (fnmatch.filter), in natural order.
fn matching<'a>(snapshot: &'a Snapshot, pattern: &str) -> Result<Vec<&'a str>> {
    let keys = fnmatch::filter(snapshot.readings.keys().map(String::as_str), pattern)
        .map_err(|e| Failed(e.0))?;
    let mut keyed = Vec::with_capacity(keys.len());
    for key in keys {
        keyed.push((natural(key)?, key));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, key)| key).collect())
}

/// pick: the readings a list shows, a reading once (not again under the key it repeats, nor
/// one a line leaves out), named, sorted as the widget says.
pub(crate) fn pick(w: &Dict, snapshot: &Snapshot) -> Result<Vec<Item>> {
    let entries = parse_items(widget::text(w, "items"));
    let excluded: Vec<&str> = entries
        .iter()
        .filter(|e| e.exclude)
        .map(|e| e.pattern.as_str())
        .collect();
    let repeated: Vec<&str> = excluded
        .iter()
        .filter_map(|p| snapshot.readings.get(*p))
        .map(|r| r.origin.as_str())
        .filter(|o| !o.is_empty())
        .collect();
    let detail = widget::text(w, "detail");
    let mut items: Vec<Item> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for entry in entries.iter().filter(|e| !e.exclude) {
        let glob = entry.pattern.contains(['*', '?', '[']);
        let keys: Vec<&str> = if glob {
            matching(snapshot, &entry.pattern)?
        } else if snapshot.readings.contains_key(&entry.pattern) {
            vec![entry.pattern.as_str()]
        } else {
            vec![]
        };
        for key in keys {
            let reading = &snapshot.readings[key];
            let origin = if reading.origin.is_empty() {
                key
            } else {
                reading.origin.as_str()
            };
            if reading.value == Value::None || seen.contains(origin) || seen.contains(key) {
                continue;
            }
            let mut left_out = repeated.contains(&key);
            for pattern in &excluded {
                if left_out {
                    break;
                }
                let either =
                    |name: &str| fnmatch::fnmatchcase(name, pattern).map_err(|e| Failed(e.0));
                left_out = either(key)? || either(origin)?;
            }
            if left_out {
                continue;
            }
            seen.insert(origin.to_string());
            seen.insert(key.to_string());
            let mut name = entry.name.clone();
            if name.is_empty() {
                let beside_key = sibling(key, "name");
                name = match snapshot.readings.get(&beside_key) {
                    Some(beside) if matches!(beside.value, Value::Str(_)) && beside_key != key => {
                        match &beside.value {
                            Value::Str(s) => s.clone(),
                            _ => unreachable!(),
                        }
                    }
                    _ if !reading.label.is_empty() => reading.label.clone(),
                    _ => key.to_string(),
                };
            }
            let extra = if detail.is_empty() {
                None
            } else {
                snapshot.readings.get(&sibling(key, detail)).cloned()
            };
            items.push(Item {
                key: key.to_string(),
                name,
                reading: reading.clone(),
                detail: extra,
            });
            if items.len() >= MAX_ITEMS {
                break;
            }
        }
    }
    match widget::text(w, "sort") {
        order @ ("high" | "low") => {
            let (mut known, unknown): (Vec<Item>, Vec<Item>) =
                items.into_iter().partition(|i| i.number().is_some());
            // (sorted by `number or 0.0`, stably, the greatest first for "high")
            let key = |i: &Item| i.number().unwrap_or(0.0);
            known.sort_by(|a, b| {
                let (a, b) = if order == "high" {
                    (key(b), key(a))
                } else {
                    (key(a), key(b))
                };
                a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
            });
            known.extend(unknown);
            items = known;
        }
        "name" => {
            let mut keyed = Vec::with_capacity(items.len());
            for item in items {
                keyed.push((natural(&lp_py::casefold(&item.name))?, item));
            }
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            items = keyed.into_iter().map(|(_, item)| item).collect();
        }
        _ => {}
    }
    Ok(items)
}

/// The fans seen running since the process began, by key (lists._RAN: every panel's).
fn ran() -> &'static Mutex<HashSet<String>> {
    static RAN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    RAN.get_or_init(|| Mutex::new(HashSet::new()))
}

/// No fan seen running yet (as a process that has just begun: a frame that stands alone).
pub fn forget_fans_run() {
    if let Ok(mut ran) = ran().lock() {
        ran.clear();
    }
}

/// lists.used: whether a fan of a list is one (hide_unused): it has run since the process
/// began, or it is the graphics card's (which stands while the card is cool). A mainboard's
/// header that has read 0 all along has nothing on it.
pub(crate) fn used(item: &Item) -> bool {
    let Ok(mut ran) = ran().lock() else {
        return true;
    };
    if item.number().is_none_or(|n| n > 0.0) {
        ran.insert(item.key.clone());
        return true;
    }
    ran.contains(&item.key) || item.key == "gpu.fan" || item.key.starts_with("fan.gpu")
}

/// short_names: names without the words they all start with ("Core 1", "Core 2": "1", "2").
fn short_names(names: &[String]) -> Vec<String> {
    if names.len() < 2 {
        return names.to_vec();
    }
    let words: Vec<Vec<&str>> = names.iter().map(|n| n.split(' ').collect()).collect();
    let mut common = 0;
    while words.iter().all(|w| w.len() > common + 1)
        && words.iter().all(|w| w[common] == words[0][common])
    {
        common += 1;
    }
    words.iter().map(|w| w[common..].join(" ")).collect()
}

/// A row of a list: its name, its detail, its value as text, its share of the bar (rounded to
/// three places), the colour of the highest rule its number is above.
pub(crate) struct Row {
    name: String,
    detail: String,
    text: String,
    frac: f64,
    rule: Option<String>,
}

impl Row {
    /// What the row is kept by.
    fn key(&self) -> Value {
        Value::List(vec![
            self.name.clone().into(),
            self.detail.clone().into(),
            self.text.clone().into(),
            Value::Float(self.frac),
            self.rule.clone().map_or(Value::None, Value::Str),
        ])
    }
}

/// The rows' key, for the piece kept.
pub(crate) fn rows_key(rows: &[Row]) -> Value {
    Value::List(rows.iter().map(Row::key).collect())
}

/// What the rows' texts show (their bars' shares left out: a list of fans keeps its names and
/// numbers while its fans turn on them).
pub(crate) fn texts_key(rows: &[Row]) -> Value {
    Value::List(
        rows.iter()
            .map(|row| match row.key() {
                Value::List(mut parts) => {
                    parts.remove(3);
                    Value::List(parts)
                }
                other => other,
            })
            .collect(),
    )
}

/// Python's a / b of two ints (correctly rounded, whatever their size).
fn int_div(a: i64, b: i64) -> Result<f64> {
    match pn::true_div(&Value::int(a), &Value::int(b)) {
        Ok(Value::Float(x)) => Ok(x),
        Ok(other) => Err(Failed(format!("a quotient {other:?}"))),
        Err(e) => Err(Failed(e.msg)),
    }
}

/// -(-a // b) of two ints, b from 1 up: a divided by b, rounded up.
fn ceil_div(a: i64, b: i64) -> i64 {
    -(-a).div_euclid(b)
}

/// _list_fan_grid: fans side by side, as Lumen's (a 50 px fan beside a 26 px number): for
/// `count` of them the columns and lines (as even as they go: 2 + 2, not 3 + 1), the width and
/// height of each place, the fan's size, and how many fit at most.
fn fan_grid(w: &Dict, count: usize) -> Result<(i64, i64, f64, f64, i64, i64)> {
    let lw = widget::int(w, "w", 240).max(1);
    let lh = widget::int(w, "h", 160).max(1);
    let fs = widget::int(w, "font_size", 18).max(6);
    let size = round_int(fs as f64 * 1.9).max(12);
    let given = widget::int(w, "columns", 0);
    let fit = if given > 0 {
        given
    } else {
        lw.div_euclid(size + fs * 5).max(1)
    };
    let step = size as f64 + fs as f64 * 0.6;
    let lines = floordiv(lh as f64 + fs as f64 * 0.6, step).max(1);
    let most = fit.saturating_mul(lines);
    let count = (count as i64).min(most).max(1);
    let used = ceil_div(count, fit);
    let columns = if given > 0 {
        fit
    } else {
        ceil_div(count, used)
    };
    let pitch = py_min(int_div(lh, used)?, step * 1.5);
    Ok((columns, used, int_div(lw, columns)?, pitch, size, most))
}

/// _list_fan_places: where each of `count` fans stands (its top left on the list), the lines in
/// the middle.
fn fan_places(w: &Dict, count: usize) -> Result<Vec<(f64, f64)>> {
    let (columns, used, cell_w, pitch, size, _most) = fan_grid(w, count)?;
    let h = widget::int(w, "h", 160) as f64;
    let top = (h - pitch * used as f64) / 2.0 + (pitch - size as f64) / 2.0;
    Ok((0..count as i64)
        .map(|i| {
            (
                i.rem_euclid(columns) as f64 * cell_w,
                top + i.div_euclid(columns) as f64 * pitch,
            )
        })
        .collect())
}

/// _rule_color: the colour of the highest rule `value` is above (none: none).
fn rule_colour(value: Option<f64>, rules: &[(Value, String)]) -> Option<String> {
    let v = value?;
    let step = rules
        .iter()
        .filter(|(above, _)| lp_py::num::gt(&Value::Float(v), above).unwrap_or(false))
        .count();
    (step > 0).then(|| rules[step.min(rules.len()) - 1].1.clone())
}

/// Python's max(a, b) of floats: `a` unless `b` is greater.
fn py_max(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// Python's min(a, b) of floats: `a` unless `b` is less.
fn py_min(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

/// Python's round(x) of a float as an int.
fn round_int(x: f64) -> i64 {
    lp_py::round(x) as i64
}

/// Python's a // b of floats (float_div_mod's floor: 1 // 0.1 is 9), as an int.
fn floordiv(a: f64, b: f64) -> i64 {
    lp_py::num::float_div_mod(a, b).0 as i64
}

/// The font size a list's texts are at least: max(6, font_size).
fn font_size(w: &Dict) -> f64 {
    widget::int(w, "font_size", 18).max(6) as f64
}

/// What of a list _list_piece draws: all of it, its text alone (names, numbers), or its levels
/// alone (bars and tiles: they glide, the text stays).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListPart {
    All,
    Text,
    Levels,
}

/// A box by its corners: (x0, y0, x1, y1).
pub(crate) type Corners = (i64, i64, i64, i64);

/// _within: the part of `layer` that a picture of `side` x `side` at (x, y) covers (as paste
/// lays it): its corners, None where it covers none of it.
fn within(layer: &Image, side: usize, x: i64, y: i64) -> Option<Corners> {
    let (x0, y0) = (x.max(0), y.max(0));
    let x1 = (x + side as i64).min(layer.width() as i64);
    let y1 = (y + side as i64).min(layer.height() as i64);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

/// The pictures an engine lays a fan of, which it makes itself (fan::made_parts), with how the
/// fan's picture is made here where something asks for it.
type FanMade = (fan::Made, Rc<dyn Fn() -> Option<Image>>);

/// A fan of a list where it lies on the list's layer (its corner at x, y; its picture `side`
/// px square): its picture drawn here, or what an engine lays it of (_laid_fan's native).
struct ListFan {
    image: Option<Image>,
    made: Option<FanMade>,
    side: usize,
    x: i64,
    y: i64,
}

impl ListFan {
    /// Its picture: drawn here, or made here as the engine makes it.
    fn picture(&self) -> Result<std::borrow::Cow<'_, Image>> {
        use std::borrow::Cow;
        match (&self.image, &self.made) {
            (Some(image), _) => Ok(Cow::Borrowed(image)),
            (None, Some((_, make))) => make()
                .map(Cow::Owned)
                .ok_or_else(|| Failed("a fan's picture not made".into())),
            (None, None) => Err(Failed("a fan of no picture".into())),
        }
    }
}

/// Whether nothing of `layer` (RGBA) shows in the box (x0, y0, x1, y1): alpha.crop(box).getbbox()
/// is None.
fn clear_in(layer: &Image, (x0, y0, x1, y1): Corners) -> Result<bool> {
    if layer.mode() != Mode::RGBA {
        return Err(Failed("band not found".into()));
    }
    Ok(layer.crop(x0, y0, x1, y1).getbbox(true).is_none())
}

/// _fans_apart: whether the fans (their pictures at their places on `layer`) lie apart from each
/// other and on nothing of the layer (the names and numbers).
fn fans_apart(layer: &Image, fans: &[ListFan]) -> Result<bool> {
    let shown: Vec<_> = fans
        .iter()
        .filter_map(|fan| within(layer, fan.side, fan.x, fan.y))
        .collect();
    let apart = shown.iter().enumerate().all(|(i, a)| {
        shown[i + 1..]
            .iter()
            .all(|b| a.2 <= b.0 || b.2 <= a.0 || a.3 <= b.1 || b.3 <= a.1)
    });
    if !apart {
        return Ok(false);
    }
    for &place in &shown {
        if !clear_in(layer, place)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// _fan_pieces: the fans as pieces over the list (`piece`), each cut as it lies on it, by name;
/// a fan an engine lays is cut as its parts are laid (its pixels left out, made here where
/// something asks for them).
fn fan_pieces(piece: &Piece, fans: &[ListFan]) -> Vec<(String, Rc<Piece>)> {
    let mut out = Vec::new();
    for (i, fan) in fans.iter().enumerate() {
        let Some((x0, y0, x1, y1)) = within(&piece.layer, fan.side, fan.x, fan.y) else {
            continue;
        };
        // (where the cut begins in the fan's picture)
        let (cx, cy) = (x0 - fan.x, y0 - fan.y);
        let made = match (&fan.image, &fan.made) {
            (Some(image), _) => Piece::new(image.crop(cx, cy, x1 - fan.x, y1 - fan.y), 0, 0),
            (None, Some((made, make))) => {
                let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
                let mut cut = Piece::new(Image::blank(Mode::RGBA, 0, 0), 0, 0);
                cut.left_out = Some((w, h));
                let make = Rc::clone(make);
                cut.made = Some(crate::piece::Maker(Rc::new(move || {
                    Some(make()?.crop(cx, cy, cx + w as i64, cy + h as i64))
                })));
                cut.laid = Some(Rc::new(LaidLayer {
                    w,
                    h,
                    parts: (made.parts.iter())
                        .map(|(part, px, py)| (Rc::clone(part), px - cx, py - cy))
                        .collect(),
                    kept: made.kept.clone(),
                }));
                cut
            }
            (None, None) => continue,
        };
        let mut fan_piece = made;
        (fan_piece.x, fan_piece.y) = (piece.x + x0, piece.y + y0);
        out.push((format!("fan{i}"), Rc::new(fan_piece)));
    }
    out
}

/// _text_apart: whether a list's names and numbers (`text`) lie on none of its bars (`bars`:
/// where they lie in the layer of its `levels`, None where it does not say): then the bars laid
/// on the frame and the text over them give the pixels the two joined give. Not with effects
/// (a halo reaches past the bars) or where the two are not laid alike.
pub(crate) fn text_apart(
    w: &Dict,
    levels: &Piece,
    text: &Piece,
    bars: Option<&[Corners]>,
) -> Result<bool> {
    if text.layer.mode() != Mode::RGBA {
        return Ok(false);
    }
    if widget::truthy(w, "glow") || widget::truthy(w, "shadow") || widget::truthy(w, "clip") {
        return Ok(false);
    }
    if widget::number(w, "opacity", 1.0) < 0.999 {
        return Ok(false);
    }
    if (levels.x, levels.y, levels.layer.size()) != (text.x, text.y, text.layer.size()) {
        return Ok(false);
    }
    let Some(bars) = bars else {
        return Ok(false);
    };
    for &place in bars {
        if !clear_in(&text.layer, place)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// _joined: two pieces of a widget as one, `above` laid on `below` (the place of both).
pub(crate) fn joined(below: &Piece, above: &Piece) -> Result<Piece> {
    let (bw, bh) = (below.layer.width() as i64, below.layer.height() as i64);
    let (aw, ah) = (above.layer.width() as i64, above.layer.height() as i64);
    let (x0, y0) = (below.x.min(above.x), below.y.min(above.y));
    let (x1, y1) = (
        (below.x + bw).max(above.x + aw),
        (below.y + bh).max(above.y + ah),
    );
    let mut layer = if (x0, y0, x1 - x0, y1 - y0) == (below.x, below.y, bw, bh) {
        below.layer.clone()
    } else {
        let mut layer = Image::blank(Mode::RGBA, (x1 - x0) as usize, (y1 - y0) as usize);
        layer.alpha_composite_at(&below.layer, (below.x - x0, below.y - y0), (0, 0, bw, bh))?;
        layer
    };
    layer.alpha_composite_at(&above.layer, (above.x - x0, above.y - y0), (0, 0, aw, ah))?;
    let mut piece = below.clone();
    (piece.layer, piece.x, piece.y) = (layer, x0, y0);
    Ok(piece)
}

impl Renderer {
    /// _list_piece of `part`: the list's text alone or its levels alone (or all of it).
    pub(crate) fn list_part_piece(&self, w: &Dict, rows: &[Row], part: ListPart) -> Result<Piece> {
        self.list_part.set(part);
        self.bars_laid.borrow_mut().clear();
        let made = self.list_piece(w, rows);
        self.list_part.set(ListPart::All);
        let laid = std::mem::take(&mut *self.bars_laid.borrow_mut());
        // (the levels of rows and columns: where their bars lie, in the piece's layer, for
        // text_apart: _Levels.boxes, the layer's info["bars"])
        if made.is_ok()
            && part == ListPart::Levels
            && !rows.is_empty()
            && widget::text(w, "style") != "cells"
        {
            let margin = (widget::int(w, "font_size", 18).div_euclid(3)).max(2);
            let boxes = laid
                .into_iter()
                .map(|(x0, y0, x1, y1)| (x0 + margin, y0 + margin, x1 + margin, y1 + margin));
            *self.bars_drawn.borrow_mut() = Some(boxes.collect());
        }
        made
    }

    /// _draw_list: of the `items` picked, those the list shows, their rows (the bars at their
    /// readings, in a moving frame smooth ones on their glide, each with its sensor's) by its
    /// colour `rules` (sorted), and the top of its range (what a fan's ring is a share of).
    pub(crate) fn list_rows(
        &mut self,
        w: &Dict,
        mut items: Vec<Item>,
        rules: &[(Value, String)],
    ) -> Result<(Vec<Item>, Vec<Row>, f64)> {
        let room = self.list_room(w, items.len())?;
        items.truncate(room);
        let lo = widget::number(w, "min", 0.0);
        let mut hi = widget::number(w, "max", 100.0);
        if hi <= lo {
            // (the largest value shown fills the bar)
            hi = items
                .iter()
                .filter_map(Item::number)
                .fold(lo + 1e-9, py_max);
        }
        let format = widget::text(w, "format");
        let detail_format = widget::text(w, "detail_format");
        // (formats that name readings: by their keys, or beside each entry's reading)
        let (named, detail_named) = (names_readings(format), names_readings(detail_format));
        let snapshot = (named || detail_named)
            .then(|| self.snapshot.clone())
            .flatten();
        // (the bars glide to a new reading, with the other bars and rings of its sensor)
        let glide = widget::truthy(w, "smooth")
            && widget::truthy(w, "levels")
            && widget::text(w, "style") != "fans";
        let mut rows = Vec::new();
        for item in &items {
            let reading = &item.reading;
            let find = |name: &str| {
                let snapshot = snapshot.as_deref()?;
                match name.strip_prefix('.') {
                    Some(beside) => crate::metric::named(snapshot, &sibling(&item.key, beside)),
                    None => crate::metric::named(snapshot, name),
                }
            };
            let made = |fmt: &str, named: bool, extra: &Reading| {
                if named {
                    format_readings(fmt, &extra.value, &extra.unit, &item.name, &find)
                } else {
                    safe_format(fmt, &extra.value, &extra.unit, &item.name)
                }
            };
            // (auto_format raises no FormatError: what it raises, Python does not catch; of
            // safe_format's errors it catches FormatError, the text itself or "--" shown)
            let fallback = || match &reading.value {
                Value::Str(s) => s.clone(),
                _ => "--".to_string(),
            };
            let text = if format.is_empty() || format == "auto" {
                auto_format(&reading.value, &reading.unit).map_err(|e| Failed(e.msg))?
            } else {
                match made(format, named, reading) {
                    Ok(text) => text,
                    Err(FormatError::Format(_)) => fallback(),
                    Err(FormatError::Uncaught(_, msg)) => return Err(Failed(msg)),
                }
            };
            let mut detail = String::new();
            if let Some(extra) = item.detail.as_ref().filter(|d| d.value != Value::None) {
                detail = match made(detail_format, detail_named, extra) {
                    Ok(text) => text,
                    Err(FormatError::Format(_)) => String::new(),
                    Err(FormatError::Uncaught(_, msg)) => return Err(Failed(msg)),
                };
            }
            let number = item.number();
            let mut shown = number;
            if glide && number.is_some() {
                let mut spring = Dict::default();
                spring.insert("type".into(), "list".into());
                spring.insert("sensor".into(), item.key.clone().into());
                spring.insert("smooth".into(), Value::Bool(true));
                spring.insert("min".into(), Value::Float(lo));
                spring.insert("max".into(), Value::Float(hi));
                shown = self.eased(&spring, number);
            }
            let frac = bar::fraction(shown, lo, hi, widget::text(w, "scale"));
            rows.push(Row {
                name: item.name.clone(),
                detail,
                text,
                frac: lp_py::round_digits(frac, 3),
                rule: rule_colour(number, rules),
            });
        }
        Ok((items, rows, hi))
    }

    /// _list_room: how many items fit.
    fn list_room(&self, w: &Dict, count: usize) -> Result<usize> {
        let lw = widget::int(w, "w", 240).max(1) as f64;
        let fs = font_size(w);
        let limit = match widget::int(w, "max_items", 0) {
            0 => MAX_ITEMS as i64,
            n => n,
        };
        let room = match widget::text(w, "style") {
            "columns" => floordiv(lw, py_max(4.0, fs * 0.45)),
            "cells" => {
                let (iw, ih) = (
                    widget::int(w, "w", 240).max(1),
                    widget::int(w, "h", 160).max(1),
                );
                (iw / 12).saturating_mul(ih / 12)
            }
            // (as many as the grid holds: what it holds is the same whatever the count)
            "fans" => fan_grid(w, 1)?.5,
            _ => {
                let (columns, _, per_column, _, _) = list_layout(w, count);
                columns as i64 * per_column
            }
        };
        Ok((count as i64).min(limit).min(room).max(0) as usize)
    }

    /// _list_piece: the list drawn, its box the widget's (a margin round it for glyphs that
    /// overhang).
    pub(crate) fn list_piece(&self, w: &Dict, rows: &[Row]) -> Result<Piece> {
        let (lw, lh) = (
            widget::int(w, "w", 240).max(1),
            widget::int(w, "h", 160).max(1),
        );
        let margin = (widget::int(w, "font_size", 18).div_euclid(3)).max(2);
        let (x, y) = (widget::int(w, "x", 0), widget::int(w, "y", 0));
        let size = |n: i64| usize::try_from(n).map_err(|_| Failed("a list of no size".into()));
        let mut layer = Image::blank(Mode::RGBA, size(lw + 2 * margin)?, size(lh + 2 * margin)?);
        let mut inner = Image::blank(Mode::RGBA, size(lw)?, size(lh)?);
        if rows.is_empty() {
            let empty = widget::text(w, "empty");
            if !empty.is_empty() {
                let size = py_max(7.0, widget::int(w, "font_size", 18) as f64 * 0.7);
                let (muted, font) = (widget::text(w, "muted"), widget::text(w, "label_font"));
                let at = (lw as f64 / 2.0, lh as f64 / 2.0 - 0.35 * size);
                self.list_text(
                    &mut inner,
                    empty,
                    at,
                    size,
                    muted,
                    font,
                    ("center", lw as f64),
                    false,
                )?;
            }
        } else {
            match widget::text(w, "style") {
                "columns" => self.list_columns(&mut inner, w, rows)?,
                "cells" => self.list_cells(&mut inner, w, rows)?,
                "fans" => self.list_fan_texts(&mut inner, w, rows)?,
                _ => self.list_lines(&mut inner, w, rows)?,
            }
        }
        let whole = (0, 0, inner.width() as i64, inner.height() as i64);
        layer.alpha_composite_at(&inner, (margin, margin), whole)?;
        let mut piece = Piece::new(layer, x - margin, y - margin);
        piece.hit = Some([x, y, lw, lh]);
        Ok(piece)
    }

    /// _list_fan_texts: each fan's name and number beside the place it turns in.
    fn list_fan_texts(&self, layer: &mut Image, w: &Dict, rows: &[Row]) -> Result<()> {
        let fs = font_size(w);
        let (_c, _l, cell_w, _p, size, _r) = fan_grid(w, rows.len())?;
        let size = size as f64;
        // (names: small fans' a little larger)
        let ls = py_max(py_max(6.0, fs * 0.62), py_min(fs * 0.72, 11.0));
        let block = 0.7 * ls + 0.55 * fs + 0.7 * fs;
        let width = cell_w - size - fs * 0.65;
        let places = fan_places(w, rows.len())?;
        let (muted, label_font, font) = (
            widget::text(w, "muted"),
            widget::text(w, "label_font"),
            widget::text(w, "font"),
        );
        let label = widget::truthy(w, "uppercase");
        for (&(x0, y0), row) in places.iter().zip(rows) {
            let (x, cap) = (x0 + size + fs * 0.35, y0 + (size - block) / 2.0);
            let name = self.list_name(w, &row.name);
            self.list_text(
                layer,
                &name,
                (x, cap),
                ls,
                muted,
                label_font,
                ("left", width),
                label,
            )?;
            let colour = row.rule.as_deref().unwrap_or(widget::text(w, "color"));
            let at = (x, cap + 0.7 * ls + 0.55 * fs);
            self.list_text(
                layer,
                &row.text,
                at,
                fs,
                colour,
                font,
                ("left", width),
                false,
            )?;
        }
        Ok(())
    }

    /// _list_turning: the fans of a list of them, each turning with its speed in a moving frame
    /// (fan.Rotor's advance, on the beat of its item's sensor) or standing as its speed shows
    /// in a still one (its settle), in its ring (none where the list shows no levels), laid on
    /// the names and numbers (`piece`): over it as pieces of their own (`over`) where they lie
    /// apart from each other and on none of the names and numbers.
    pub(crate) fn list_turning(
        &mut self,
        w: &Dict,
        piece: &Rc<Piece>,
        items: &[Item],
        max_rpm: f64,
    ) -> Result<Rc<Piece>> {
        let size = fan_grid(w, items.len())?.4;
        let Some([r, g, b, _]) = self.colour_of(w, "color2")? else {
            return Err(Failed::no_colour("color2"));
        };
        let colour = [r, g, b].map(|v| v.clamp(0, 255) as u8);
        // (its ring where it shows levels)
        let frame = if widget::truthy(w, "levels") {
            fan::Frame::Ring
        } else {
            fan::Frame::Bare
        };
        let (ox, oy) = (
            widget::int(w, "x", 0) - piece.x,
            widget::int(w, "y", 0) - piece.y,
        );
        let dir = fan::pictures_dir(&self.env.fonts_dir);
        // (laid by an engine of the pictures it makes itself where they may go over the list as
        // pieces of their own: not in a card)
        let native = self.native_fans && !w.contains_key("_card");
        let mut fans = Vec::new();
        let places = fan_places(w, items.len())?;
        for (&(x0, y0), item) in places.iter().zip(items) {
            let key = format!("{}\0{}", widget::text(w, "id"), item.key);
            // (the look and paint the person chose for its sensor or all, else Noctua's G2 in
            // the theme's colour: fan_choices.for_widget of a widget of its sensor alone)
            let (look, own) = self.fan_choices.for_widget(&item.key, "auto", "auto");
            let rotor = if self.options.animate {
                self.turned(&key, &item.key, look.blades, item.number(), max_rpm)
            } else {
                fan::Rotor::settled(&key, item.number(), max_rpm)
            };
            let made = if native {
                fan::made_parts(&dir, colour, size, &rotor, frame, look, own, &key)?
            } else {
                None
            };
            let (image, made, side) = match made {
                Some(made) => {
                    let dir = dir.clone();
                    let make: Rc<dyn Fn() -> Option<Image>> = Rc::new(move || {
                        fan::picture(&dir, colour, size, &rotor, frame, look, own).ok()
                    });
                    self.native_fans_made.set(self.native_fans_made.get() + 1);
                    let side = made.side;
                    (None, Some((made, make)), side)
                }
                None => {
                    let image = fan::picture(&dir, colour, size, &rotor, frame, look, own)?;
                    let side = image.width();
                    (Some(image), None, side)
                }
            };
            let half = (size - side as i64) as f64 / 2.0;
            let x = round_int(ox as f64 + x0 + half);
            let y = round_int(oy as f64 + y0 + half);
            fans.push(ListFan {
                image,
                made,
                side,
                x,
                y,
            });
        }
        // (where they lie apart from each other and on none of the names and numbers, they go
        // over the list as pieces of their own, the list as it is: the pixels they give laid
        // on it; a turned list turns them apart)
        if !w.contains_key("_card") && fans_apart(&piece.layer, &fans)? {
            let over = fan_pieces(piece, &fans);
            self.over.insert(widget::text(w, "id").to_string(), over);
            return Ok(piece.clone());
        }
        let mut layer = piece.layer.clone();
        for fan in &fans {
            paste(&mut layer, &*fan.picture()?, fan.x, fan.y, false)?;
        }
        let mut turned = (**piece).clone();
        turned.layer = layer;
        Ok(Rc::new(turned))
    }

    /// _list_text: text on a list's layer, its capitals' top at `cap_top`, laid where it falls
    /// (`place`: its alignment and its width at most).
    #[allow(clippy::too_many_arguments)]
    fn list_text(
        &self,
        layer: &mut Image,
        text: &str,
        (x, cap_top): (f64, f64),
        size: f64,
        colour: &str,
        font: &str,
        (align, width): (&str, f64),
        label: bool,
    ) -> Result<()> {
        if text.is_empty() || self.list_part.get() == ListPart::Levels {
            return Ok(());
        }
        let size = round_int(size).max(6);
        let mut part = Dict::default();
        part.insert("x".into(), Value::int(round_int(x)));
        part.insert(
            "y".into(),
            Value::int(round_int(cap_top - 0.3 * size as f64)),
        );
        part.insert("font".into(), font.into());
        part.insert("font_size".into(), Value::int(size));
        part.insert("align".into(), align.into());
        part.insert("max_width".into(), Value::int(round_int(width).max(0)));
        part.insert("fit".into(), "ellipsis".into());
        let spacing = if label {
            round_int(size as f64 * 0.12).max(1)
        } else {
            0
        };
        part.insert("letter_spacing".into(), Value::int(spacing));
        part.insert("tabular".into(), Value::Bool(!label));
        let piece = self.text_piece(&part, text, colour)?;
        paste(layer, &piece.layer, piece.x, piece.y, false)
    }

    /// _list_bar: a bar of a list at `frac` (in steps of what can be seen), in its colours: the
    /// track the background, the bar the widget's second colour (or a rule's), from a deeper
    /// shade of it.
    fn list_bar(
        &self,
        layer: &mut Image,
        w: &Dict,
        frac: f64,
        rule: Option<&str>,
        bounds: (f64, f64, f64, f64),
        direction: &str,
    ) -> Result<()> {
        let (bx, by, bw, bh) = (
            round_int(bounds.0),
            round_int(bounds.1),
            round_int(bounds.2),
            round_int(bounds.3),
        );
        if bw < 2 || bh < 2 || self.list_part.get() == ListPart::Text {
            return Ok(());
        }
        let steps = (if direction == "up" || direction == "down" {
            bh
        } else {
            bw
        }) * SUPERSAMPLE as i64;
        let frac = lp_py::round(frac * steps as f64) / steps as f64;
        let accent = self.colour_of(w, "color2")?.unwrap_or([0; 4]);
        let track = self.colour_of(w, "background")?;
        let deep = match track {
            Some(track) => lerp(accent, track, 0.55),
            None => accent,
        };
        let mut piece = Dict::default();
        for (key, value) in [
            ("x", bx),
            ("y", by),
            ("w", bw),
            ("h", bh),
            ("radius", bw.min(bh).div_euclid(2)),
        ] {
            piece.insert(key.into(), Value::int(value));
        }
        piece.insert("direction".into(), direction.into());
        piece.insert("segments".into(), Value::int(0));
        piece.insert("segment_gap".into(), Value::int(0));
        let [r, g, b, a] = ink(deep);
        piece.insert(
            "color".into(),
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}").into(),
        );
        piece.insert(
            "color2".into(),
            w.get("color2").cloned().unwrap_or(Value::None),
        );
        piece.insert(
            "background".into(),
            w.get("background").cloned().unwrap_or(Value::None),
        );
        let paint = self.paint(&piece, rule)?;
        let made = self.bar_piece(&piece, frac, paint)?;
        if self.list_part.get() == ListPart::Levels {
            // (where it lies, all of it whatever its share: _Levels.put_bar's box)
            let (x0, y0) = (bx.max(0), by.max(0));
            let x1 = (bx + made.layer.width() as i64).min(layer.width() as i64);
            let y1 = (by + made.layer.height() as i64).min(layer.height() as i64);
            if x1 > x0 && y1 > y0 {
                self.bars_laid.borrow_mut().push((x0, y0, x1, y1));
            }
        }
        paste(layer, &made.layer, bx, by, false)
    }

    /// _list_rows: rows in columns: the name, its detail, the value on the right; the bar below
    /// them, or beside the name where a column is wide enough.
    fn list_lines(&self, layer: &mut Image, w: &Dict, rows: &[Row]) -> Result<()> {
        let h = widget::int(w, "h", 160) as f64;
        let fs = font_size(w);
        let (columns, mut column_w, _per, row_h, beside) = list_layout(w, rows.len());
        let columns = columns.min(rows.len()).max(1);
        let gap = fs * 1.2;
        if widget::int(w, "columns", 0) <= 0 {
            // (automatic: the columns share the width)
            column_w =
                (widget::int(w, "w", 240) as f64 - (columns - 1) as f64 * gap) / columns as f64;
        }
        let per_column = rows.len().div_ceil(columns);
        let pitch = py_min(h / per_column as f64, row_h * 1.45);
        let ls = py_max(7.0, fs * 0.62);
        let bars = widget::text(w, "style") == "bars" && widget::truthy(w, "levels");
        let bar_h = round_int(fs * 0.26).max(3) as f64;
        let font = self.font(widget::text(w, "font"), fs as i64)?;
        let cell = Self::digit_cell(&font)?;
        let mut widest: Option<f64> = None;
        for row in rows {
            let mut advances = Vec::new();
            for ch in row.text.chars() {
                advances.push(if DIGITS.contains(ch) {
                    cell
                } else {
                    Self::advance(&font, ch)?
                });
            }
            let total = lp_py::sum_floats(advances);
            widest = Some(widest.map_or(total, |m| py_max(m, total)));
        }
        let widest = widest.unwrap_or(0.0);
        let value_w = py_min(widest + fs * 0.2, column_w * if bars { 0.5 } else { 0.62 });
        let (muted, label_font, own) = (
            widget::text(w, "muted"),
            widget::text(w, "label_font"),
            widget::text(w, "font"),
        );
        let label = widget::truthy(w, "uppercase");
        for (i, row) in rows.iter().enumerate() {
            let (col, line) = (i / per_column, i % per_column);
            let x0 = col as f64 * (column_w + gap);
            let top = line as f64 * pitch + (pitch - row_h) / 2.0;
            let colour = row.rule.as_deref().unwrap_or(widget::text(w, "color"));
            let name = self.list_name(w, &row.name);
            if beside {
                // (name | bar | value)
                let mid = top + row_h / 2.0;
                let name_w = column_w * 0.3;
                self.list_text(
                    layer,
                    &name,
                    (x0, mid - 0.35 * ls),
                    ls,
                    muted,
                    label_font,
                    ("left", name_w - fs * 0.4),
                    label,
                )?;
                let bounds = (
                    x0 + name_w,
                    mid - bar_h / 2.0,
                    column_w - name_w - value_w - fs * 0.5,
                    bar_h,
                );
                self.list_bar(layer, w, row.frac, row.rule.as_deref(), bounds, "right")?;
                self.list_text(
                    layer,
                    &row.text,
                    (x0 + column_w, mid - 0.35 * fs),
                    fs,
                    colour,
                    own,
                    ("right", value_w),
                    false,
                )?;
                continue;
            }
            let cap = top + (row_h - (0.7 * fs + if bars { fs * 0.45 + bar_h } else { 0.0 })) / 2.0;
            let name_w = column_w - value_w - fs * 0.6;
            let name_cap = cap + 0.35 * (fs - ls);
            self.list_text(
                layer,
                &name,
                (x0, name_cap),
                ls,
                muted,
                label_font,
                ("left", name_w),
                label,
            )?;
            if !row.detail.is_empty() {
                let font = self.font(label_font, round_int(ls))?;
                let spacing = if label {
                    round_int(ls * 0.12).max(1) as f64
                } else {
                    0.0
                };
                let used =
                    Self::length(&font, &name)? + spacing * name.chars().count() as f64 + ls * 0.7;
                if used < name_w - ls * 3.0 {
                    self.list_text(
                        layer,
                        &row.detail,
                        (x0 + used, name_cap),
                        ls,
                        muted,
                        label_font,
                        ("left", name_w - used),
                        false,
                    )?;
                }
            }
            self.list_text(
                layer,
                &row.text,
                (x0 + column_w, cap),
                fs,
                colour,
                own,
                ("right", column_w * 0.6),
                false,
            )?;
            if bars {
                let bounds = (x0, cap + 0.7 * fs + fs * 0.45, column_w, bar_h);
                self.list_bar(layer, w, row.frac, row.rule.as_deref(), bounds, "right")?;
            }
        }
        Ok(())
    }

    /// _list_columns: upright bars side by side (the cores of a processor), their values above
    /// them and their names below where there is room.
    fn list_columns(&self, layer: &mut Image, w: &Dict, rows: &[Row]) -> Result<()> {
        let (lw, h) = (
            widget::int(w, "w", 240) as f64,
            widget::int(w, "h", 160) as f64,
        );
        let fs = font_size(w);
        let slot = lw / rows.len() as f64;
        let ls = py_max(6.0, py_min(fs * 0.62, slot * 0.5));
        let names = short_names(&rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>());
        let longest = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
        let show_names = slot >= ls * 1.4 && longest as f64 * ls * 0.62 <= slot;
        let vs = py_min(fs, slot / 2.3);
        let show_values = vs >= 7.0;
        let top = if show_values {
            vs * 0.7 + vs * 0.6
        } else {
            0.0
        };
        let bottom = h - if show_names { ls * 0.7 + ls * 0.6 } else { 0.0 };
        let bar_w = py_max(2.0, py_min(py_min(slot * 0.62, slot - 2.0), fs * 1.3));
        let (muted, label_font, own) = (
            widget::text(w, "muted"),
            widget::text(w, "label_font"),
            widget::text(w, "font"),
        );
        for (i, row) in rows.iter().enumerate() {
            let cx = slot * i as f64 + slot / 2.0;
            let bounds = (cx - bar_w / 2.0, top, bar_w, bottom - top);
            self.list_bar(layer, w, row.frac, row.rule.as_deref(), bounds, "up")?;
            if show_values {
                let colour = row.rule.as_deref().unwrap_or(widget::text(w, "color"));
                self.list_text(
                    layer,
                    &row.text,
                    (cx, 0.0),
                    vs,
                    colour,
                    own,
                    ("center", slot),
                    false,
                )?;
            }
            if show_names {
                self.list_text(
                    layer,
                    &names[i],
                    (cx, h - ls * 0.7),
                    ls,
                    muted,
                    label_font,
                    ("center", slot),
                    false,
                )?;
            }
        }
        Ok(())
    }

    /// _list_cells: a grid of tiles (as square as they go, wide ones before tall ones), each
    /// filled as high as its value, its name and number in it.
    fn list_cells(&self, layer: &mut Image, w: &Dict, rows: &[Row]) -> Result<()> {
        let (lw, h) = (
            widget::int(w, "w", 240) as f64,
            widget::int(w, "h", 160) as f64,
        );
        let fs = font_size(w);
        let n = rows.len();
        let gap = round_int(lw.min(h) * 0.03).max(2) as f64;
        let mut best = (0.0, 1, n);
        let given = widget::int(w, "columns", 0);
        let choices: Vec<usize> = if given <= 0 {
            (1..=n).collect()
        } else {
            vec![usize::try_from(given).unwrap_or(usize::MAX)]
        };
        for columns in choices {
            let lines = n.div_ceil(columns);
            let cell_w = (lw - (columns - 1) as f64 * gap) / columns as f64;
            let cell_h = (h - (lines - 1) as f64 * gap) / lines as f64;
            let size = py_min(cell_w, cell_h * 1.6);
            if size > best.0 {
                best = (size, columns, lines);
            }
        }
        let (_, columns, lines) = best;
        let cell_w = (lw - (columns - 1) as f64 * gap) / columns as f64;
        let cell_h = (h - (lines - 1) as f64 * gap) / lines as f64;
        let mut names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        let levels = widget::truthy(w, "levels");
        if levels {
            names = short_names(&names);
        }
        let (muted, label_font, own) = (
            widget::text(w, "muted"),
            widget::text(w, "label_font"),
            widget::text(w, "font"),
        );
        for (i, row) in rows.iter().enumerate() {
            let (line, col) = (i / columns, i % columns);
            let (x0, y0) = (col as f64 * (cell_w + gap), line as f64 * (cell_h + gap));
            let cw = round_int(x0 + cell_w) - round_int(x0);
            let ch = round_int(y0 + cell_h) - round_int(y0);
            let radius = cw.min(ch) as f64 * 0.16;
            self.list_tile(
                layer,
                w,
                (x0, y0, cw, ch),
                radius,
                row.frac,
                row.rule.as_deref(),
            )?;
            let (cwf, chf) = (cw as f64, ch as f64);
            let vs = py_min(
                py_min(fs, chf * 0.34),
                cwf / py_max(2.2, row.text.chars().count() as f64 * 0.62),
            );
            let ls = py_max(6.0, py_min(vs * 0.62, chf * 0.2));
            let with_name = chf >= vs * 0.7 + ls * 0.7 + ls * 1.6 && cwf >= ls * 2.0 && ls >= 7.5;
            let block = 0.7 * vs + if with_name { ls * 0.7 + ls * 0.7 } else { 0.0 };
            let mut cap = y0 + (chf - block) / 2.0;
            let cx = x0 + cwf / 2.0;
            if with_name {
                let name = self.list_name(w, &names[i]);
                let label = widget::truthy(w, "uppercase");
                self.list_text(
                    layer,
                    &name,
                    (cx, cap),
                    ls,
                    muted,
                    label_font,
                    ("center", cwf * 0.9),
                    label,
                )?;
                cap += ls * 0.7 + ls * 0.7;
            }
            let colour = row.rule.as_deref().unwrap_or(widget::text(w, "color"));
            self.list_text(
                layer,
                &row.text,
                (cx, cap),
                vs,
                colour,
                own,
                ("center", cwf * 0.9),
                false,
            )?;
        }
        Ok(())
    }

    /// _list_tile: a tile of a list's cells, its track the background, filled as high as its
    /// value in the second colour (or a rule's), two thirds opaque.
    fn list_tile(
        &self,
        layer: &mut Image,
        w: &Dict,
        (x0, y0, cw, ch): (f64, f64, i64, i64),
        radius: f64,
        frac: f64,
        rule: Option<&str>,
    ) -> Result<()> {
        if self.list_part.get() == ListPart::Text {
            return Ok(()); // (a tile is a level: not in the text alone)
        }
        let s = SUPERSAMPLE as i64;
        let track = self.colour_of(w, "background")?;
        let (tw, th) = (cw.saturating_mul(s).max(1), ch.saturating_mul(s).max(1));
        if tw.saturating_mul(th) > crate::renderer::MOST_PIXELS {
            return Err(Failed("a layer too large".into()));
        }
        let (tw, th) = (tw as usize, th as usize);
        let mut tile = Image::blank(Mode::RGBA, tw, th);
        let corners = (0.0, 0.0, (cw * s - 1) as f64, (ch * s - 1) as f64);
        let r = radius * s as f64;
        if let Some(track) = track {
            Draw::new(&mut tile).rounded_rectangle(
                corners,
                r,
                Some(ink(track)),
                None,
                1,
                [true; 4],
            )?;
        }
        if widget::truthy(w, "levels") && frac > 0.0 {
            let fill = match rule {
                Some(rule) => self.color(Some(rule), 1.0)?,
                None => self.colour_of(w, "color2")?,
            }
            .unwrap_or([0; 4]);
            let mut mask = Image::blank(Mode::L, tw, th);
            Draw::new(&mut mask).rounded_rectangle(
                corners,
                r,
                Some([255, 0, 0, 0]),
                None,
                1,
                [true; 4],
            )?;
            let mut cut = Image::blank(Mode::L, tw, th);
            // ([0, (1 - frac) * ch * s, cw * s, ch * s]: from the left, as Python counts)
            let fill_box = (
                0.0,
                (1.0 - frac) * ch as f64 * s as f64,
                (cw * s) as f64,
                (ch * s) as f64,
            );
            Draw::new(&mut cut).rectangle(fill_box, Some([170, 0, 0, 0]), None, 1)?;
            let mask = chops::multiply(&mask, &cut)?;
            let solid = Image::new(Mode::RGBA, tw, th, &ink(fill));
            tile.paste(&solid, 0, 0, Some(&mask))?;
        }
        let down = shapes::down(&tile, cw, ch, SUPERSAMPLE)?;
        paste(layer, &down, round_int(x0), round_int(y0), false)
    }

    /// _list_name: a name in capitals where the list says.
    fn list_name(&self, w: &Dict, name: &str) -> String {
        if widget::truthy(w, "uppercase") {
            lp_py::upper(name)
        } else {
            name.to_string()
        }
    }
}

/// _list_layout: rows and bars: the columns, their width, rows per column, a row's height and
/// whether bars stand beside the names (else below them); as few columns as hold them all,
/// each at least ten font sizes wide.
fn list_layout(w: &Dict, count: usize) -> (usize, f64, i64, f64, bool) {
    let (lw, lh) = (
        widget::int(w, "w", 240).max(1) as f64,
        widget::int(w, "h", 160).max(1) as f64,
    );
    let fs = font_size(w);
    let gap = fs * 1.2;
    let bars = widget::text(w, "style") == "bars" && widget::truthy(w, "levels");
    let given = widget::int(w, "columns", 0);
    let choices: Vec<i64> = if given > 0 {
        vec![given]
    } else {
        let most = floordiv(lw + gap, fs * 10.0 + gap);
        (1..=most.max(1)).collect()
    };
    let detail = widget::truthy(w, "detail");
    let mut result = (1, lw, 0, fs, false);
    for &columns in &choices {
        let column_w = (lw - (columns - 1) as f64 * gap) / columns as f64;
        let beside = bars && !detail && column_w >= fs * 15.0;
        let row_h = fs
            * if beside {
                1.8
            } else if bars {
                2.5
            } else {
                1.75
            };
        let per_column = floordiv(lh, row_h);
        result = (
            usize::try_from(columns).unwrap_or(usize::MAX),
            column_w,
            per_column,
            row_h,
            beside,
        );
        if per_column.saturating_mul(columns) >= count as i64
            || columns == *choices.last().unwrap_or(&1)
        {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> Renderer {
        let fonts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/fonts");
        let env = lp_theme::Env { fonts_dir };
        let data = lp_py::json::loads(
            r#"{"format": "libre-panel-theme/1", "name": "t",
                "display": {"width": 400, "height": 200}, "widgets": []}"#,
        )
        .expect("a theme's data");
        let theme = lp_theme::parse_theme(&data, None, &env).expect("a theme");
        Renderer::new(theme, &env, crate::Options::default()).expect("a renderer")
    }

    /// Two virtual machines of a Proxmox host over MQTT (issue 54), one of them stopped.
    fn machines() -> Snapshot {
        let mut snapshot = Snapshot::default();
        let readings = [
            ("101.status", Value::Str("running".into()), ""),
            ("101.name", Value::Str("web".into()), ""),
            ("101.cpu", Value::Float(12.4), "%"),
            ("101.memory", Value::int(2_147_483_648i64), "B"),
            ("102.status", Value::Str("stopped".into()), ""),
            ("102.name", Value::Str("db".into()), ""),
        ];
        for (key, value, unit) in readings {
            let reading = Reading {
                unit: unit.into(),
                ..Reading::of(value)
            };
            (snapshot.readings).insert(format!("mqtt.pve.vms.{key}"), reading);
        }
        snapshot
    }

    fn widget(text: &str) -> Dict {
        match lp_py::json::loads(text).expect("a widget") {
            Value::Dict(dict) => dict,
            other => panic!("no widget: {other:?}"),
        }
    }

    #[test]
    fn an_entry_of_three_readings_by_leading_dots_for_each_entry_found() {
        let mut r = renderer();
        let snapshot = machines();
        r.snapshot = Some(Rc::new(snapshot.clone()));
        let w = widget(
            r#"{"type": "list", "id": "vms", "items": "mqtt.pve.vms.*.status", "style": "rows",
                "w": 400, "h": 200, "levels": false, "detail": "name",
                "format": "{value} · {.cpu:.0f} % · {.memory:bytes}",
                "detail_format": "{value} ({.cpu})"}"#,
        );
        let items = pick(&w, &snapshot).expect("its entries");
        let (_, rows, _) = r.list_rows(&w, items, &[]).expect("its rows");
        let shown: Vec<[&str; 3]> = (rows.iter())
            .map(|row| [row.name.as_str(), row.text.as_str(), row.detail.as_str()])
            .collect();
        assert_eq!(
            shown,
            [
                ["web", "running · 12 % · 2.1 GB", "web (12%)"],
                ["db", "stopped · -- % · --", "db (--)"],
            ]
        );
        // what it reads: its entries and the readings beside them
        assert_eq!(
            reads_of(&w),
            [
                "mqtt.pve.vms.*.status",
                "mqtt.pve.vms.*.cpu",
                "mqtt.pve.vms.*.memory",
                "mqtt.pve.vms.*.cpu",
            ]
        );
    }

    #[test]
    fn a_format_of_the_entry_s_own_reading_is_as_before() {
        let mut r = renderer();
        let snapshot = machines();
        r.snapshot = Some(Rc::new(snapshot.clone()));
        let w = widget(
            r#"{"type": "list", "id": "cpu", "items": "mqtt.pve.vms.*.cpu", "style": "rows",
                "w": 400, "h": 200, "format": "{value:.1f}{unit} {label}"}"#,
        );
        let items = pick(&w, &snapshot).expect("its entries");
        let (_, rows, _) = r.list_rows(&w, items, &[]).expect("its rows");
        assert_eq!(rows[0].text, "12.4% web");
        assert_eq!(reads_of(&w), ["mqtt.pve.vms.*.cpu"]);
    }

    #[test]
    fn test_regression_duyhai_majesty_multi_account_theme_loads_and_renders() {
        use crate::renderer::Options;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fonts_dir = root.join("data/fonts");
        let env = lp_theme::Env { fonts_dir };
        let theme = lp_theme::load_theme(&root.join("data/themes/duyhai-majesty-1920x462"), &env)
            .expect("duyhai-majesty-1920x462 loads");
        assert!(theme.warnings.is_empty(), "warnings: {:?}", theme.warnings);

        if let Some(appdata) = std::env::var_os("APPDATA") {
            let personal = std::path::PathBuf::from(appdata).join("DuyHaiAIMonitor/themes/17.03");
            if personal.join("theme.json").is_file() {
                let ptheme = lp_theme::load_theme(&personal, &env).expect("personal HUY BAO theme loads");
                assert!(ptheme.warnings.is_empty(), "personal warnings: {:?}", ptheme.warnings);
            }
        }

        let mut r = Renderer::new(theme, &env, Options { preview: true, animate: false, dither: false })
            .expect("renderer");

        let add_reading = |snap: &mut Snapshot, key: &str, value: Value, unit: &str, label: &str| {
            let mut rd = Reading::of(value);
            rd.unit = unit.to_string();
            rd.label = label.to_string();
            snap.readings.insert(key.to_string(), rd);
        };
        let active_ids = |r: &Renderer, snap: &Snapshot| -> Vec<String> {
            r.widgets
                .iter()
                .filter(|w| widget::flag(w, "visible", true) && !r.missing(w, snap))
                .map(|w| widget::text(w, "id").to_string())
                .collect()
        };
        let metric_shown = |r: &mut Renderer, snap: &Snapshot, id: &str| -> String {
            let w = r
                .widgets
                .iter()
                .find(|w| widget::text(w, "id") == id)
                .cloned()
                .expect("widget id");
            match r.metric_text(&w, snap).expect("metric_text") {
                crate::metric::Shown::Text(t, _) => t,
                crate::metric::Shown::LeftOut(why) => panic!("left out: {why}"),
            }
        };
        let has_freetype = lp_text::freetype_version().is_ok();

        // 1) Single-account mode
        let mut s1 = Snapshot::default();
        s1.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_reading(&mut s1, "ai.antigravity.profile", Value::Str("Acc1".into()), "", "");
        add_reading(&mut s1, "ai.antigravity.slot_count", Value::int(1), "", "");
        add_reading(&mut s1, "ai.antigravity.gemini.five_hour", Value::Float(9.0), "%", "");
        add_reading(&mut s1, "ai.antigravity.gemini.five_hour_age", Value::Float(10.0), "s", "");
        let vis1 = active_ids(&r, &s1);
        assert!(vis1.contains(&"gemini-source".to_string()));
        assert!(!vis1.contains(&"gemini-m2-1-id".to_string()));
        assert_eq!(metric_shown(&mut r, &s1, "gemini-source"), "Acc1");
        let (_, boxes1) = r.render(s1, 1.0).expect("render 1-account");
        assert!(boxes1.contains_key("gemini-five_hour-bar"));
        assert!(!boxes1.contains_key("gemini-m2-1-bg"));
        if has_freetype {
            assert!(boxes1.contains_key("gemini-source"));
        }

        // 2) 2-account mode
        let mut s2 = Snapshot::default();
        s2.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_reading(&mut s2, "ai.antigravity.multi_active", Value::int(2), "", "");
        add_reading(&mut s2, "ai.antigravity.slot_count", Value::int(2), "", "");
        for (idx, name) in [(1, "Acc1"), (2, "Acc2")] {
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.id"), Value::Str(name.into()), "", name);
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.status"), Value::Str("current".into()), "", "");
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.gemini.five_hour"), Value::Float(10.0), "%", "");
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.gemini.five_hour_age"), Value::Float(5.0), "s", "");
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.gemini.week"), Value::Float(25.0), "%", "");
            add_reading(&mut s2, &format!("ai.antigravity.active.{idx}.gemini.week_age"), Value::Float(5.0), "s", "");
        }
        let vis2 = active_ids(&r, &s2);
        assert!(!vis2.contains(&"gemini-source".to_string()));
        assert!(vis2.contains(&"gemini-m2-1-id".to_string()));
        assert!(vis2.contains(&"gemini-m2-2-id".to_string()));
        assert!(!vis2.contains(&"gemini-m4-1-id".to_string()));
        assert_eq!(metric_shown(&mut r, &s2, "gemini-m2-1-id"), "Acc1");
        assert_eq!(metric_shown(&mut r, &s2, "gemini-m2-2-id"), "Acc2");
        let (_, boxes2) = r.render(s2, 2.0).expect("render 2-account");
        assert!(boxes2.contains_key("gemini-m2-1-bg"));
        assert!(boxes2.contains_key("gemini-m2-2-bg"));
        assert!(!boxes2.contains_key("gemini-five_hour-bar"));
        assert!(!boxes2.contains_key("gemini-m4-1-bg"));

        // 3) 4-account mode
        let mut s4 = Snapshot::default();
        s4.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_reading(&mut s4, "ai.antigravity.multi_active", Value::int(4), "", "");
        add_reading(&mut s4, "ai.antigravity.slot_count", Value::int(4), "", "");
        for idx in 1..=4 {
            let name = format!("Acc{idx}");
            add_reading(&mut s4, &format!("ai.antigravity.active.{idx}.id"), Value::Str(name.clone()), "", &name);
            add_reading(&mut s4, &format!("ai.antigravity.active.{idx}.status"), Value::Str("current".into()), "", "");
        }
        let vis4 = active_ids(&r, &s4);
        assert!(vis4.contains(&"gemini-m4-1-id".to_string()));
        assert!(vis4.contains(&"gemini-m4-4-id".to_string()));
        assert!(!vis4.contains(&"gemini-m2-1-id".to_string()));
        assert!(!vis4.contains(&"gemini-multi-list".to_string()));
        let (_, boxes4) = r.render(s4, 3.0).expect("render 4-account");
        assert!(boxes4.contains_key("gemini-m4-1-bg"));
        assert!(boxes4.contains_key("gemini-m4-4-bg"));
        assert!(!boxes4.contains_key("gemini-m2-1-bg"));

        // 4) 5-account compact bar cards (m5)
        let mut s5 = Snapshot::default();
        s5.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_reading(&mut s5, "ai.antigravity.multi_active", Value::int(5), "", "");
        add_reading(&mut s5, "ai.antigravity.slot_count", Value::int(5), "", "");
        for idx in 1..=5 {
            let name = format!("Acc{idx}");
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.id"), Value::Str(name.clone()), "", &name);
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.status"), Value::Str("current".into()), "", "");
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.gemini.five_hour"), Value::Float(15.0), "%", "");
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.gemini.five_hour_age"), Value::Float(5.0), "s", "");
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.gemini.week"), Value::Float(30.0), "%", "");
            add_reading(&mut s5, &format!("ai.antigravity.active.{idx}.gemini.week_age"), Value::Float(5.0), "s", "");
        }
        let vis5 = active_ids(&r, &s5);
        for idx in 1..=5 {
            assert!(vis5.contains(&format!("gemini-m5-{idx}-id")));
            assert!(vis5.contains(&format!("gemini-m5-{idx}-5h-bar")));
            assert!(vis5.contains(&format!("gemini-m5-{idx}-7d-bar")));
        }
        assert!(!vis5.contains(&"gemini-m4-1-id".to_string()));
        assert!(vis5.contains(&"claude-context".to_string()));
        assert!(vis5.contains(&"chatgpt-tokens-day".to_string()));
        let (_, boxes5) = r.render(s5, 4.0).expect("render 5-account m5");
        for idx in 1..=5 {
            assert!(boxes5.contains_key(&format!("gemini-m5-{idx}-bg")));
            assert!(boxes5.contains_key(&format!("gemini-m5-{idx}-5h-bar")));
            assert!(boxes5.contains_key(&format!("gemini-m5-{idx}-7d-bar")));
        }

        let unexpected_warnings: Vec<String> = r
            .warnings()
            .into_iter()
            .filter(|w| has_freetype || !w.contains("font"))
            .collect();
        assert!(unexpected_warnings.is_empty(), "unexpected warnings: {:?}", unexpected_warnings);
    }

    #[test]
    fn test_bug_majesty_overflow_borrowing_and_revert() {
        use crate::renderer::Options;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fonts_dir = root.join("data/fonts");
        let env = lp_theme::Env { fonts_dir };
        let theme = lp_theme::load_theme(&root.join("data/themes/duyhai-majesty-1920x462"), &env)
            .expect("duyhai-majesty-1920x462 loads");
        let mut r = Renderer::new(theme, &env, Options { preview: true, animate: false, dither: false })
            .expect("renderer");
        let has_freetype = lp_text::freetype_version().is_ok();

        let add_reading = |snap: &mut Snapshot, key: &str, value: Value, unit: &str, label: &str| {
            let mut rd = Reading::of(value);
            rd.unit = unit.to_string();
            rd.label = label.to_string();
            snap.readings.insert(key.to_string(), rd);
        };
        let active_ids = |r: &Renderer, snap: &Snapshot| -> Vec<String> {
            r.widgets
                .iter()
                .filter(|w| widget::flag(w, "visible", true) && !r.missing(w, snap))
                .map(|w| widget::text(w, "id").to_string())
                .collect()
        };
        let add_agy_base = |snap: &mut Snapshot, count: usize| {
            add_reading(snap, "ai.antigravity.multi_active", Value::int(count as i64), "", "");
            add_reading(snap, "ai.antigravity.slot_count", Value::int(count as i64), "", "");
            for idx in 1..=count.min(5) {
                let name = format!("AGY{idx}");
                add_reading(snap, &format!("ai.antigravity.active.{idx}.id"), Value::Str(name.clone()), "", &name);
                add_reading(snap, &format!("ai.antigravity.active.{idx}.status"), Value::Str("current".into()), "", "");
                add_reading(snap, &format!("ai.antigravity.active.{idx}.gemini.five_hour"), Value::Float(10.0), "%", "");
                add_reading(snap, &format!("ai.antigravity.active.{idx}.gemini.five_hour_age"), Value::Float(5.0), "s", "");
                add_reading(snap, &format!("ai.antigravity.active.{idx}.gemini.week"), Value::Float(20.0), "%", "");
                add_reading(snap, &format!("ai.antigravity.active.{idx}.gemini.week_age"), Value::Float(5.0), "s", "");
            }
        };
        let add_overflow_host = |snap: &mut Snapshot,
                                 host: &str,
                                 owner: &str,
                                 wing_join: &str,
                                 slots: &[(&str, f64, f64)]| {
            add_reading(
                snap,
                &format!("ai.overflow.{host}.active"),
                Value::int(slots.len() as i64),
                "",
                "",
            );
            add_reading(
                snap,
                &format!("ai.overflow.{host}.owner"),
                Value::Str(owner.into()),
                "",
                "",
            );
            add_reading(
                snap,
                &format!("ai.overflow.{host}.wing_join"),
                Value::Str(wing_join.into()),
                "",
                "",
            );
            if slots.len() >= 2 {
                add_reading(snap, &format!("ai.overflow.{host}.compact"), Value::int(1), "", "");
            }
            let (top_slot, bottom_slot): (Option<&(&str, f64, f64)>, Option<&(&str, f64, f64)>) =
                match slots {
                    [one] => (None, Some(one)),
                    [one, two, ..] => (Some(one), Some(two)),
                    [] => (None, None),
                };
            for (row_name, slot) in [("top", top_slot), ("bottom", bottom_slot)] {
                if let Some((id, v5, v7)) = slot {
                    add_reading(
                        snap,
                        &format!("ai.overflow.{host}.row.{row_name}.id"),
                        Value::Str((*id).into()),
                        "",
                        id,
                    );
                    add_reading(
                        snap,
                        &format!("ai.overflow.{host}.row.{row_name}.status"),
                        Value::Str("current".into()),
                        "",
                        "",
                    );
                    add_reading(
                        snap,
                        &format!("ai.overflow.{host}.row.{row_name}.five_hour"),
                        Value::Float(*v5),
                        "%",
                        "",
                    );
                    add_reading(
                        snap,
                        &format!("ai.overflow.{host}.row.{row_name}.five_hour_reset"),
                        Value::Float(1800.0),
                        "s",
                        "",
                    );
                    add_reading(
                        snap,
                        &format!("ai.overflow.{host}.row.{row_name}.week"),
                        Value::Float(*v7),
                        "%",
                        "",
                    );
                }
            }
        };

        let rgb_at = |img: &lp_pixels::Image, x: usize, y: usize| -> [u8; 3] {
            let row = img.row(y);
            let step = if img.mode() == lp_pixels::Mode::RGBA { 4 } else { 3 };
            let b = x * step;
            [row[b], row[b + 1], row[b + 2]]
        };

        // 0) Baseline 5 AGY accounts (no overflow, normal 3 separate panels)
        let mut s5 = Snapshot::default();
        s5.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_agy_base(&mut s5, 5);
        let (img5, boxes5) = r.render(s5, 0.5).expect("render baseline 5-account");
        assert!(boxes5.contains_key("claude-panel"));
        assert!(boxes5.contains_key("gemini-panel"));

        // 1) 6 AGY accounts: 5 in AGY + 1 full-size overflow card on Claude bottom (y=399, 418x42),
        // seamlessly L-joined across x=1447..1458 with 10px gap below donor_1 (y=381..391)
        let mut s6 = Snapshot::default();
        s6.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_agy_base(&mut s6, 6);
        add_reading(&mut s6, "ai.panel.claude.shape", Value::Str("donor_1".into()), "", "");
        add_reading(&mut s6, "ai.panel.antigravity.shape", Value::Str("ext_l1".into()), "", "");
        add_overflow_host(&mut s6, "claude", "antigravity", "right", &[("AGY6", 12.0, 44.0)]);
        let vis6 = active_ids(&r, &s6);
        assert!(vis6.contains(&"gemini-m5-5-id".to_string()));
        assert!(vis6.contains(&"overflow-claude-bottom-id".to_string()));
        assert!(vis6.contains(&"overflow-claude-bottom-5h-bar-antigravity".to_string()));
        assert!(!vis6.contains(&"overflow-claude-top-bg".to_string()));
        assert!(!vis6.contains(&"claude-context".to_string()));
        assert!(vis6.contains(&"chatgpt-tokens-day".to_string()));
        let (img6, boxes6) = r.render(s6, 1.0).expect("render 6-account overflow");
        assert_eq!(boxes6["overflow-claude-bottom-bg"], [1018, 399, 418, 42]);
        assert_eq!(boxes6["gemini-m5-5-bg"], [1470, 399, 418, 42]);
        assert_eq!(boxes6["panel-claude-donor-1"], [1006, 179, 442, 202]);
        assert_eq!(boxes6["panel-antigravity-ext-l1-fillet"], [1448, 381, 11, 11]);
        assert!(!boxes6.contains_key("claude-panel"));
        assert!(!boxes6.contains_key("gemini-panel"));
        // Former gold borders at x=1447 & x=1458 are gone, and gap x=1452 is now glass-shaded
        assert!(rgb_at(&img5, 1447, 415)[0] > rgb_at(&img6, 1447, 415)[0] + 40);
        assert!(rgb_at(&img5, 1458, 415)[0] > rgb_at(&img6, 1458, 415)[0] + 40);
        assert!(rgb_at(&img6, 1452, 415)[0] < rgb_at(&img5, 1452, 415)[0]);
        // Inner concave fillet at (1448, 381, 11, 11): (1450, 383) stays unshaded background,
        // (1458, 391) is glass fill (no sharp gold border), and (1455, 388) lies on the gold concave arc
        assert_eq!(rgb_at(&img6, 1450, 383), rgb_at(&img5, 1450, 383));
        assert!(rgb_at(&img5, 1458, 391)[0] > rgb_at(&img6, 1458, 391)[0] + 40);
        assert!(rgb_at(&img6, 1455, 388)[0] > rgb_at(&img6, 1458, 391)[0] + 40);
        // 10px gap between donor_1 (ends y=381) and wing (starts y=391) is unshaded
        assert!(rgb_at(&img6, 1018, 386)[0] > rgb_at(&img5, 1018, 386)[0]);

        // 2) 7 AGY accounts: top (y=354) + bottom (y=399) full-size cards on Claude + compact single-account donor
        let mut s7 = Snapshot::default();
        s7.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_agy_base(&mut s7, 7);
        add_reading(&mut s7, "ai.panel.claude.shape", Value::Str("donor_2".into()), "", "");
        add_reading(&mut s7, "ai.panel.antigravity.shape", Value::Str("ext_l2".into()), "", "");
        add_overflow_host(
            &mut s7,
            "claude",
            "antigravity",
            "right",
            &[("AGY6", 12.0, 44.0), ("AGY7", 25.0, 60.0)],
        );
        let vis7 = active_ids(&r, &s7);
        assert!(vis7.contains(&"claude-profile-compact".to_string()));
        assert!(!vis7.contains(&"claude-profile".to_string()));
        let (_, boxes7) = r.render(s7, 1.5).expect("render 7-account overflow");
        assert_eq!(boxes7["overflow-claude-top-bg"], [1018, 354, 418, 42]);
        assert_eq!(boxes7["overflow-claude-bottom-bg"], [1018, 399, 418, 42]);
        assert_eq!(boxes7["panel-claude-donor-2"], [1006, 179, 442, 157]);

        // 3) 9 AGY accounts: seamless bridge across Claude (#6..#7) and Codex (#8..#9)
        let mut s9 = Snapshot::default();
        s9.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_agy_base(&mut s9, 9);
        add_reading(&mut s9, "ai.panel.codex.shape", Value::Str("donor_2".into()), "", "");
        add_reading(&mut s9, "ai.panel.claude.shape", Value::Str("donor_2".into()), "", "");
        add_reading(&mut s9, "ai.panel.antigravity.shape", Value::Str("ext_l2".into()), "", "");
        add_overflow_host(
            &mut s9,
            "claude",
            "antigravity",
            "both_from_right",
            &[("AGY6", 12.0, 44.0), ("AGY7", 25.0, 60.0)],
        );
        add_overflow_host(
            &mut s9,
            "codex",
            "antigravity",
            "right",
            &[("AGY8", 30.0, 70.0), ("AGY9", 40.0, 80.0)],
        );
        let (_, boxes9) = r.render(s9, 2.0).expect("render 9-account overflow");
        assert_eq!(boxes9["overflow-claude-top-bg"], [1018, 354, 418, 42]);
        assert_eq!(boxes9["overflow-codex-bottom-bg"], [566, 399, 418, 42]);
        assert!(boxes9.contains_key("overflow-codex-bottom-7d-bar-antigravity"));
        assert!(boxes9.contains_key("overflow-claude-wing-2-both-right"));

        // 4) Revert back to 5 AGY accounts: restores Claude and Codex bottom widgets & 3 full panels
        let mut s_rev = Snapshot::default();
        s_rev.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_agy_base(&mut s_rev, 5);
        let vis_rev = active_ids(&r, &s_rev);
        assert!(vis_rev.contains(&"claude-context".to_string()));
        assert!(vis_rev.contains(&"claude-tokens-note".to_string()));
        assert!(vis_rev.contains(&"claude-footer".to_string()));
        assert!(vis_rev.contains(&"chatgpt-tokens-day".to_string()));
        assert!(vis_rev.contains(&"chatgpt-tokens-week".to_string()));
        assert!(vis_rev.contains(&"chatgpt-footer".to_string()));
        assert!(vis_rev.contains(&"claude-panel".to_string()));
        assert!(!vis_rev.contains(&"overflow-claude-bottom-bg".to_string()));
        assert!(!vis_rev.contains(&"overflow-codex-bottom-bg".to_string()));
        r.render(s_rev, 3.0).expect("render reverted 5-account");

        // 5) Cross-platform: Codex -> Claude (#6) & Claude -> AGY (#6)
        let mut s_cross = Snapshot::default();
        s_cross.now = crate::snapshot::Moment::date(2026, 12, 16);
        add_reading(&mut s_cross, "ai.panel.codex.shape", Value::Str("ext_r1".into()), "", "");
        add_reading(&mut s_cross, "ai.panel.claude.shape", Value::Str("donor_1".into()), "", "");
        add_overflow_host(&mut s_cross, "claude", "codex", "left", &[("CDX6", 15.0, 25.0)]);
        add_reading(&mut s_cross, "ai.panel.antigravity.shape", Value::Str("donor_1".into()), "", "");
        add_overflow_host(&mut s_cross, "antigravity", "claude", "isolated", &[("CLD6", 35.0, 55.0)]);
        let vis_cross = active_ids(&r, &s_cross);
        assert!(vis_cross.contains(&"overflow-claude-bottom-5h-bar-codex".to_string()));
        assert!(vis_cross.contains(&"overflow-antigravity-bottom-5h-bar-claude".to_string()));
        assert!(!vis_cross.contains(&"gemini-footer".to_string()));
        let (_, boxes_cross) = r.render(s_cross, 4.0).expect("render cross-platform overflow");
        assert!(boxes_cross.contains_key("overflow-claude-bottom-5h-bar-codex"));
        assert!(boxes_cross.contains_key("overflow-antigravity-bottom-5h-bar-claude"));

        let unexpected_warnings: Vec<String> = r
            .warnings()
            .into_iter()
            .filter(|w| has_freetype || !w.contains("font"))
            .collect();
        assert!(unexpected_warnings.is_empty(), "unexpected warnings: {:?}", unexpected_warnings);
    }

    #[test]
    fn test_regression_majesty_overflow_revert_restores_all_single_account_info() {
        use crate::renderer::Options;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fonts_dir = root.join("data/fonts");
        let env = lp_theme::Env { fonts_dir };
        let theme = lp_theme::load_theme(&root.join("data/themes/duyhai-majesty-1920x462"), &env)
            .expect("duyhai-majesty-1920x462 loads");
        let mut r = Renderer::new(
            theme,
            &env,
            Options {
                preview: true,
                animate: false,
                dither: false,
            },
        )
        .expect("renderer");

        let add = |snap: &mut Snapshot, key: &str, value: Value, unit: &str, label: &str| {
            let mut rd = Reading::of(value);
            rd.unit = unit.to_string();
            rd.label = label.to_string();
            snap.readings.insert(key.to_string(), rd);
        };
        let active_ids = |r: &Renderer, snap: &Snapshot| -> Vec<String> {
            r.widgets
                .iter()
                .filter(|w| widget::flag(w, "visible", true) && !r.missing(w, snap))
                .map(|w| widget::text(w, "id").to_string())
                .collect()
        };

        let make_full_single = || -> Snapshot {
            let mut s = Snapshot::default();
            s.now = crate::snapshot::Moment::date(2026, 12, 16);
            // Codex 1-account full info
            add(&mut s, "ai.codex.profile", Value::Str("CodexMain".into()), "", "");
            add(&mut s, "ai.codex.slot_count", Value::int(1), "", "");
            add(&mut s, "ai.codex.five_hour", Value::Float(20.0), "%", "");
            add(&mut s, "ai.codex.five_hour_age", Value::Float(10.0), "s", "");
            add(&mut s, "ai.codex.five_hour_reset", Value::Float(3600.0), "s", "");
            add(&mut s, "ai.codex.week", Value::Float(26.0), "%", "");
            add(&mut s, "ai.codex.week_age", Value::Float(10.0), "s", "");
            add(&mut s, "ai.codex.week_reset", Value::Float(86400.0), "s", "");
            add(&mut s, "ai.codex.tokens_today", Value::int(1234), "", "");
            add(&mut s, "ai.codex.tokens_week", Value::int(12_400_000), "", "");
            // Claude 1-account full info
            add(&mut s, "ai.claude.profile", Value::Str("Claude1".into()), "", "");
            add(&mut s, "ai.claude.slot_count", Value::int(1), "", "");
            add(&mut s, "ai.claude.five_hour", Value::Float(5.0), "%", "");
            add(&mut s, "ai.claude.five_hour_age", Value::Float(15.0), "s", "");
            add(&mut s, "ai.claude.five_hour_reset", Value::Float(2400.0), "s", "");
            add(&mut s, "ai.claude.week", Value::Float(10.0), "%", "");
            add(&mut s, "ai.claude.week_age", Value::Float(15.0), "s", "");
            add(&mut s, "ai.claude.week_reset", Value::Float(172800.0), "s", "");
            add(&mut s, "ai.claude.context", Value::Float(42.0), "%", "");
            // Antigravity 1-account full info
            add(&mut s, "ai.antigravity.profile", Value::Str("Acc1".into()), "", "");
            add(&mut s, "ai.antigravity.slot_count", Value::int(1), "", "");
            add(&mut s, "ai.antigravity.gemini.five_hour", Value::Float(3.0), "%", "");
            add(&mut s, "ai.antigravity.gemini.five_hour_age", Value::Float(8.0), "s", "");
            add(&mut s, "ai.antigravity.gemini.five_hour_reset", Value::Float(1800.0), "s", "");
            add(&mut s, "ai.antigravity.gemini.week", Value::Float(6.0), "%", "");
            add(&mut s, "ai.antigravity.gemini.week_age", Value::Float(8.0), "s", "");
            add(&mut s, "ai.antigravity.gemini.week_reset", Value::Float(43200.0), "s", "");
            add(&mut s, "ai.antigravity.third_party.five_hour", Value::Float(14.0), "%", "");
            add(&mut s, "ai.antigravity.third_party.week", Value::Float(28.0), "%", "");
            s
        };

        let expected_single_ids = [
            "chatgpt-panel",
            "chatgpt-profile",
            "chatgpt-five_hour-label",
            "chatgpt-five_hour-bar",
            "chatgpt-five_hour-reset",
            "chatgpt-week-label",
            "chatgpt-week-bar",
            "chatgpt-week-reset",
            "chatgpt-tokens-day",
            "chatgpt-tokens-week",
            "chatgpt-footer",
            "claude-panel",
            "claude-profile",
            "claude-five_hour-label",
            "claude-five_hour-bar",
            "claude-five_hour-reset",
            "claude-week-label",
            "claude-week-bar",
            "claude-week-reset",
            "claude-context",
            "claude-tokens-note",
            "claude-footer",
            "gemini-panel",
            "gemini-source",
            "gemini-five_hour-label",
            "gemini-five_hour-bar",
            "gemini-five_hour-reset",
            "gemini-week-label",
            "gemini-week-bar",
            "gemini-week-reset",
            "gemini-3p-5h",
            "gemini-3p-week",
            "gemini-footer",
        ];

        let s_orig = make_full_single();
        let vis_before = active_ids(&r, &s_orig);
        for id in expected_single_ids {
            assert!(vis_before.contains(&id.to_string()), "before missing {id}");
        }
        let (img_before, boxes_before) = r.render(s_orig, 0.5).expect("render original");

        // Transition (a): AGY 9-account overflow borrowing both Claude (2-row compact) and Codex (2-row compact)
        let mut s_agy9 = make_full_single();
        add(&mut s_agy9, "ai.antigravity.multi_active", Value::int(9), "", "");
        add(&mut s_agy9, "ai.antigravity.slot_count", Value::int(9), "", "");
        add(&mut s_agy9, "ai.panel.codex.shape", Value::Str("donor_2".into()), "", "");
        add(&mut s_agy9, "ai.panel.claude.shape", Value::Str("donor_2".into()), "", "");
        add(&mut s_agy9, "ai.panel.antigravity.shape", Value::Str("ext_l2".into()), "", "");
        for (host, join, rows) in [
            ("claude", "both_from_right", [("AGY6", 10.0), ("AGY7", 20.0)]),
            ("codex", "right", [("AGY8", 30.0), ("AGY9", 40.0)]),
        ] {
            add(&mut s_agy9, &format!("ai.overflow.{host}.active"), Value::int(2), "", "");
            add(&mut s_agy9, &format!("ai.overflow.{host}.owner"), Value::Str("antigravity".into()), "", "");
            add(&mut s_agy9, &format!("ai.overflow.{host}.compact"), Value::int(1), "", "");
            add(&mut s_agy9, &format!("ai.overflow.{host}.wing_join"), Value::Str(join.into()), "", "");
            for (row_name, (id, v)) in ["top", "bottom"].into_iter().zip(rows) {
                add(&mut s_agy9, &format!("ai.overflow.{host}.row.{row_name}.id"), Value::Str(id.into()), "", id);
                add(&mut s_agy9, &format!("ai.overflow.{host}.row.{row_name}.status"), Value::Str("current".into()), "", "");
                add(&mut s_agy9, &format!("ai.overflow.{host}.row.{row_name}.five_hour"), Value::Float(v), "%", "");
                add(&mut s_agy9, &format!("ai.overflow.{host}.row.{row_name}.week"), Value::Float(v), "%", "");
            }
        }
        let vis_agy9 = active_ids(&r, &s_agy9);
        assert!(vis_agy9.contains(&"chatgpt-profile-compact".to_string()));
        assert!(vis_agy9.contains(&"claude-profile-compact".to_string()));
        let (_, boxes_agy9) = r.render(s_agy9, 1.5).expect("render agy9");
        assert!(boxes_agy9.contains_key("chatgpt-five_hour-bar-compact"));
        assert!(boxes_agy9.contains_key("claude-five_hour-bar-compact"));

        // Transition (b): Codex 7-account borrowing Claude & Claude 7-account borrowing Antigravity
        let mut s_cc = make_full_single();
        add(&mut s_cc, "ai.codex.multi_active", Value::int(7), "", "");
        add(&mut s_cc, "ai.panel.codex.shape", Value::Str("ext_r2".into()), "", "");
        add(&mut s_cc, "ai.panel.claude.shape", Value::Str("donor_2".into()), "", "");
        add(&mut s_cc, "ai.overflow.claude.active", Value::int(2), "", "");
        add(&mut s_cc, "ai.overflow.claude.owner", Value::Str("codex".into()), "", "");
        add(&mut s_cc, "ai.overflow.claude.compact", Value::int(1), "", "");
        add(&mut s_cc, "ai.overflow.claude.wing_join", Value::Str("left".into()), "", "");
        add(&mut s_cc, "ai.overflow.claude.row.top.id", Value::Str("CDX6".into()), "", "CDX6");
        add(&mut s_cc, "ai.overflow.claude.row.bottom.id", Value::Str("CDX7".into()), "", "CDX7");
        add(&mut s_cc, "ai.panel.antigravity.shape", Value::Str("donor_2".into()), "", "");
        add(&mut s_cc, "ai.overflow.antigravity.active", Value::int(2), "", "");
        add(&mut s_cc, "ai.overflow.antigravity.owner", Value::Str("claude".into()), "", "");
        add(&mut s_cc, "ai.overflow.antigravity.compact", Value::int(1), "", "");
        add(&mut s_cc, "ai.overflow.antigravity.wing_join", Value::Str("isolated".into()), "", "");
        add(&mut s_cc, "ai.overflow.antigravity.row.top.id", Value::Str("CLD6".into()), "", "CLD6");
        add(&mut s_cc, "ai.overflow.antigravity.row.bottom.id", Value::Str("CLD7".into()), "", "CLD7");
        let vis_cc = active_ids(&r, &s_cc);
        assert!(vis_cc.contains(&"gemini-source-compact".to_string()));
        let (_, boxes_cc) = r.render(s_cc, 2.5).expect("render codex/claude overflow");
        assert!(boxes_cc.contains_key("gemini-five_hour-bar-compact"));

        // Revert back to original single-account state across all 3 platforms
        let s_after = make_full_single();
        let vis_after = active_ids(&r, &s_after);
        assert_eq!(vis_after, vis_before);
        for id in expected_single_ids {
            assert!(vis_after.contains(&id.to_string()), "after missing {id}");
        }
        assert!(!vis_after.iter().any(|id| id.starts_with("overflow-") || id.starts_with("panel-") || id.ends_with("-compact")));
        let (img_after, boxes_after) = r.render(s_after, 3.5).expect("render reverted");
        assert_eq!(boxes_after, boxes_before);
        assert_eq!(img_before.as_bytes(), img_after.as_bytes(), "reverted frame must be pixel-identical to original");
    }
}

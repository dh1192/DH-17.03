//! A text and the one after it laid out as one: a module's number and its small unit, of
//! other sizes, fonts and colours, in the middle of a ring for the texts they show ("6.9 %"
//! as "3204 MHz"). A module hands its number `_pair`: the id of the text after it and the gap
//! between them (no field of the theme model: a theme's author does not write it). The pair is
//! aligned on the number's `x` as its `align` says, the number's `max_width` holds for the two,
//! and the text after it goes where the number ends. Where they lie is measured when one of the
//! two texts changes, not every frame; digits of equal width keep a counting number's pair
//! still until it has another number of characters.

use std::collections::HashMap;
use std::rc::Rc;

use lp_py::{Dict, Value};
use lp_text::fallback::cursive;

use crate::piece::Result;
use crate::renderer::Renderer;
use crate::widget;

/// The text after a widget and the gap between them, where it is the first of a pair.
pub(crate) fn of(w: &Dict) -> Option<(&str, i64)> {
    match w.get("_pair") {
        Some(Value::List(pair)) => match pair.as_slice() {
            [Value::Str(other), gap] if !other.is_empty() => {
                Some((other, gap.to_f64().unwrap_or(0.0) as i64))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The widgets that follow another in a pair, by id.
pub(crate) fn seconds(widgets: &[Rc<Dict>]) -> HashMap<String, Rc<Dict>> {
    let wanted: Vec<&str> = widgets
        .iter()
        .filter_map(|w| of(w).map(|(id, _)| id))
        .collect();
    widgets
        .iter()
        .filter(|w| wanted.contains(&widget::text(w, "id")))
        .map(|w| (widget::text(w, "id").to_string(), Rc::clone(w)))
        .collect()
}

/// The widget drawn at `x`, aligned so, within `limit` where one is given.
pub(crate) fn moved(w: &Dict, x: i64, align: &str, limit: Option<i64>) -> Dict {
    let mut moved = w.clone();
    moved.insert("x".into(), x.into());
    moved.insert("align".into(), align.into());
    if let Some(limit) = limit {
        moved.insert("max_width".into(), limit.into());
    }
    moved
}

/// Where a pair lies, for its two texts: the first's right edge and room, the second's x.
pub(crate) type Kept = HashMap<String, (String, Option<String>, (i64, i64, i64))>;

impl Renderer {
    /// The text the second of a pair shows in this frame; None where it is not drawn.
    fn second_text(&self, id: &str) -> Result<Option<String>> {
        let Some(w) = self.pair_seconds.get(id).cloned() else {
            return Ok(None);
        };
        let snapshot = self.snapshot.clone().unwrap_or_default();
        if !widget::flag(&w, "visible", true) || self.missing(&w, &snapshot) {
            return Ok(None);
        }
        Ok(match widget::text(&w, "type") {
            "text" => Some(self.text_of(&w)),
            "metric" => {
                let sensor = widget::text(&w, "sensor");
                Some(
                    self.format_reading(&w, sensor, snapshot.readings.get(sensor))?
                        .0,
                )
            }
            _ => None,
        })
    }

    /// `text` as wide as the widget draws it, made to fit its max_width.
    fn fitted_width(&self, w: &Dict, text: &str) -> Result<f64> {
        let (text, size) = self.fit(w, text)?;
        let font = self.font(widget::text(w, "font"), size)?;
        Self::width(w, &font, &text, cursive(&text))
    }

    /// Where the first of a pair showing `text` ends (it is drawn right-aligned there), the
    /// room it has, and where the second begins (None: the second is not drawn).
    pub(crate) fn pair_place(
        &mut self,
        w: &Dict,
        text: &str,
        other: &str,
        gap: i64,
    ) -> Result<(i64, i64, Option<i64>)> {
        let id = widget::text(w, "id").to_string();
        let second = self.second_text(other)?;
        if let Some((kept_text, kept_second, placed)) = self.pair_kept.get(&id) {
            if kept_text == text && *kept_second == second {
                let (right, limit, after) = *placed;
                return Ok((right, limit, second.is_some().then_some(after)));
            }
        }
        let (gap, after_w) = match (&second, self.pair_seconds.get(other)) {
            (Some(shown), Some(after)) => (gap, self.fitted_width(&after.clone(), shown)?),
            _ => (0, 0.0),
        };
        let most = widget::int(w, "max_width", 0);
        let limit = if most > 0 {
            ((most as f64 - gap as f64 - after_w).floor() as i64).max(1)
        } else {
            0
        };
        let first = self.fitted_width(&moved(w, 0, "right", Some(limit)), text)?;
        let x = widget::int(w, "x", 0) as f64;
        let total = first + gap as f64 + after_w;
        let left = match widget::text(w, "align") {
            "center" => x - total / 2.0,
            "right" => x - total,
            _ => x,
        };
        let right = lp_py::round(left + first) as i64;
        let placed = (right, limit, right + gap);
        self.pair_kept
            .insert(id, (text.to_string(), second.clone(), placed));
        Ok((right, limit, second.is_some().then_some(right + gap)))
    }
}

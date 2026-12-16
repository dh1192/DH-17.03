//! Rects (render/renderer.py's _rect_piece and _card): a card drawn at its size with only its
//! round corners drawn three times larger (the pixels of drawing it all so, at a fraction of
//! the cost), anything else (a pill, a circle, an outline that fills it) drawn three times
//! larger and reduced; a colour or a gradient, an outline, a frosted backdrop.

use lp_pixels::{chops, Draw, Image, Mode, ALL_CORNERS};
use lp_py::Dict;

use crate::piece::{Failed, Piece, Result};
use crate::renderer::{Renderer, MOST_PIXELS};
use crate::shapes::{card_corners, down, gradient, gradient_down, ink, Rgba, SUPERSAMPLE};
use crate::widget;

/// The theme's card colour: a rect filled with it is a card, as see-through as asked.
pub const SURFACE: &str = "@surface";

/// Python's floor division by 2.
fn half(n: i64) -> i64 {
    n.div_euclid(2)
}

/// Parse `corners` string (`""` / `"all"`, `"none"`, or comma-separated `tl,tr,br,bl`)
/// into `[tl, tr, br, bl]` flags.
fn parse_corners(spec: &str) -> [bool; 4] {
    let s = spec.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("all") {
        return ALL_CORNERS;
    }
    if s.eq_ignore_ascii_case("none") {
        return [false; 4];
    }
    let mut out = [false; 4];
    for part in s.split(',') {
        match part.trim().to_ascii_lowercase().as_str() {
            "tl" => out[0] = true,
            "tr" => out[1] = true,
            "br" => out[2] = true,
            "bl" => out[3] = true,
            _ => {}
        }
    }
    out
}

/// Parse `outline_sides` string (`""` / `"all"`, `"none"`, or comma-separated `t,r,b,l`)
/// into `[top, right, bottom, left]` flags.
fn parse_outline_sides(spec: &str) -> [bool; 4] {
    let s = spec.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("all") {
        return [true; 4];
    }
    if s.eq_ignore_ascii_case("none") {
        return [false; 4];
    }
    let mut out = [false; 4];
    for part in s.split(',') {
        match part.trim().to_ascii_lowercase().as_str() {
            "t" | "top" => out[0] = true,
            "r" | "right" => out[1] = true,
            "b" | "bottom" => out[2] = true,
            "l" | "left" => out[3] = true,
            _ => {}
        }
    }
    out
}

/// Clear pixel strips along excluded outline sides so joining rects have no internal border seam.
fn mask_outline_sides(outline_layer: &mut Image, sides: [bool; 4], thick: usize) {
    let [top, right, bottom, left] = sides;
    let (w, h) = outline_layer.size();
    let t = thick.min(w).min(h);
    if t == 0 {
        return;
    }
    let x_lo = if left { t } else { 0 };
    let x_hi = if right { w.saturating_sub(t) } else { w };
    let y_lo = if top { t } else { 0 };
    let y_hi = if bottom { h.saturating_sub(t) } else { h };

    let clear_pixel = |row: &mut [u8], x: usize| {
        let base = x * 4;
        if base + 3 < row.len() {
            row[base] = 0;
            row[base + 1] = 0;
            row[base + 2] = 0;
            row[base + 3] = 0;
        }
    };

    if !top && x_lo < x_hi {
        for y in 0..t.min(h) {
            let row = outline_layer.row_mut(y);
            for x in x_lo..x_hi {
                clear_pixel(row, x);
            }
        }
    }
    if !bottom && x_lo < x_hi {
        for y in h.saturating_sub(t)..h {
            let row = outline_layer.row_mut(y);
            for x in x_lo..x_hi {
                clear_pixel(row, x);
            }
        }
    }
    if !left && y_lo < y_hi {
        for y in y_lo..y_hi {
            let row = outline_layer.row_mut(y);
            for x in 0..t.min(w) {
                clear_pixel(row, x);
            }
        }
    }
    if !right && y_lo < y_hi {
        for y in y_lo..y_hi {
            let row = outline_layer.row_mut(y);
            for x in w.saturating_sub(t)..w {
                clear_pixel(row, x);
            }
        }
    }
}

impl Renderer {
    /// _rect_piece: a rect as it is drawn.
    pub(crate) fn rect_piece(&self, w: &Dict) -> Result<Piece> {
        let (x, y) = (widget::int(w, "x", 0), widget::int(w, "y", 0));
        let (width, height) = (widget::int(w, "w", 100), widget::int(w, "h", 50));
        let corners_spec = widget::text(w, "corners").trim();
        if matches!(corners_spec, "concave_br" | "concave_bl") {
            return self.concave_fillet_piece(w, x, y, width, height, corners_spec);
        }
        let corners = parse_corners(corners_spec);
        let outline_sides = parse_outline_sides(widget::text(w, "outline_sides"));
        if corners == ALL_CORNERS && outline_sides == [true; 4] {
            if let Some(card) = self.card(w, x, y, width, height)? {
                return Ok(card);
            }
        }
        let s = SUPERSAMPLE as i64;
        let (lw, lh) = (
            (width.saturating_mul(s)).max(1),
            (height.saturating_mul(s)).max(1),
        );
        if lw.saturating_mul(lh) > MOST_PIXELS {
            return Err(Failed("a layer too large".into()));
        }
        let mut layer = Image::blank(Mode::RGBA, lw as usize, lh as usize);
        let radius = widget::int(w, "radius", 0)
            .min(half(width))
            .min(half(height))
            * s;
        let bounds = (0.0, 0.0, (width * s - 1) as f64, (height * s - 1) as f64);
        if widget::truthy(w, "color") {
            let a = self.colour_of(w, "color")?.expect("a colour");
            let b = self.colour_of(w, "color2")?;
            let across = widget::text(w, "gradient") == "horizontal";
            self.fill_shape_corners(&mut layer, bounds, radius as f64, a, b, across, corners)?;
        }
        if widget::truthy(w, "outline") && outline_sides != [false; 4] {
            let line = self.colour_of(w, "outline")?.expect("a colour");
            let thick = widget::int(w, "outline_width", 1).saturating_mul(s);
            let thick = i32::try_from(thick).map_err(|_| Failed("width too large".into()))?;
            if outline_sides == [true; 4] {
                Draw::new(&mut layer).rounded_rectangle(
                    bounds,
                    radius as f64,
                    None,
                    Some(ink(line)),
                    thick,
                    corners,
                )?;
            } else {
                let mut outline_layer = Image::blank(Mode::RGBA, lw as usize, lh as usize);
                Draw::new(&mut outline_layer).rounded_rectangle(
                    bounds,
                    radius as f64,
                    None,
                    Some(ink(line)),
                    thick,
                    corners,
                )?;
                mask_outline_sides(&mut outline_layer, outline_sides, thick.max(0) as usize);
                layer.alpha_composite_at(&outline_layer, (0, 0), (0, 0, lw, lh))?;
            }
        }
        let blur = widget::int(w, "backdrop_blur", 0);
        let backdrop = if blur != 0 {
            let mut mask = Image::new(Mode::L, layer.width(), layer.height(), &[0]);
            Draw::new(&mut mask).rounded_rectangle(
                bounds,
                radius as f64,
                Some([255, 0, 0, 0]),
                None,
                1,
                corners,
            )?;
            Some(down(&mask, width, height, SUPERSAMPLE)?)
        } else {
            None
        };
        let mut piece = Piece::new(down(&layer, width, height, SUPERSAMPLE)?, x, y);
        piece.hit = Some([x, y, width, height]);
        piece.backdrop = backdrop;
        piece.backdrop_radius = blur as f32;
        Ok(piece)
    }

    /// Render a 3x-supersampled anti-aliased concave rounded corner fillet (`concave_br` / `concave_bl`).
    fn concave_fillet_piece(
        &self,
        w: &Dict,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        kind: &str,
    ) -> Result<Piece> {
        let s = SUPERSAMPLE as i64;
        let (lw, lh) = (
            width.saturating_mul(s).max(1),
            height.saturating_mul(s).max(1),
        );
        if lw.saturating_mul(lh) > MOST_PIXELS {
            return Err(Failed("a layer too large".into()));
        }
        let fill = if widget::truthy(w, "color") {
            Some(ink(self.colour_of(w, "color")?.expect("a colour")))
        } else {
            None
        };
        let outline = if widget::truthy(w, "outline") {
            Some(ink(self.colour_of(w, "outline")?.expect("a colour")))
        } else {
            None
        };
        let thick = widget::int(w, "outline_width", 1).max(0).saturating_mul(s);
        let r_in = ((width.min(height).saturating_mul(s)) - thick).max(0) as f64;
        let r_out = r_in + thick as f64;
        let cx = if kind == "concave_bl" { lw as f64 } else { 0.0 };
        let cy = 0.0;

        let mut layer = Image::blank(Mode::RGBA, lw as usize, lh as usize);
        for ys in 0..lh as usize {
            let row = layer.row_mut(ys);
            let dy = (ys as f64 + 0.5) - cy;
            for xs in 0..lw as usize {
                let dx = (xs as f64 + 0.5) - cx;
                let d = dx.hypot(dy);
                let rgba = if d < r_in {
                    [0, 0, 0, 0]
                } else if d <= r_out {
                    outline.or(fill).unwrap_or([0, 0, 0, 0])
                } else {
                    fill.unwrap_or([0, 0, 0, 0])
                };
                let b = xs * 4;
                row[b..b + 4].copy_from_slice(&rgba);
            }
        }
        let mut piece = Piece::new(down(&layer, width, height, SUPERSAMPLE)?, x, y);
        piece.hit = Some([x, y, width, height]);
        Ok(piece)
    }

    /// _fill_shape: a rounded rectangle filled with a colour, or a gradient across the layer.
    pub(crate) fn fill_shape(
        &self,
        layer: &mut Image,
        bounds: (f64, f64, f64, f64),
        radius: f64,
        a: Rgba,
        b: Option<Rgba>,
        horizontal: bool,
    ) -> Result<()> {
        self.fill_shape_corners(layer, bounds, radius, a, b, horizontal, ALL_CORNERS)
    }

    /// Rounded rectangle fill with per-corner rounding control (`[tl, tr, br, bl]`).
    pub(crate) fn fill_shape_corners(
        &self,
        layer: &mut Image,
        bounds: (f64, f64, f64, f64),
        radius: f64,
        a: Rgba,
        b: Option<Rgba>,
        horizontal: bool,
        corners: [bool; 4],
    ) -> Result<()> {
        let Some(b) = b else {
            Draw::new(layer).rounded_rectangle(
                bounds,
                radius,
                Some(ink(a)),
                None,
                1,
                corners,
            )?;
            return Ok(());
        };
        let mut mask = Image::new(Mode::L, layer.width(), layer.height(), &[0]);
        Draw::new(&mut mask).rounded_rectangle(
            bounds,
            radius,
            Some([255, 0, 0, 0]),
            None,
            1,
            corners,
        )?;
        let ramp = gradient(layer.size(), a, b, horizontal, self.dither)?;
        layer.paste(&ramp, 0, 0, Some(&mask))?;
        Ok(())
    }

    /// _card: a rect drawn at its size with only its round corners supersampled; None where the
    /// corners meet (a pill, a circle) or the outline fills it: those are drawn whole.
    fn card(&self, w: &Dict, x: i64, y: i64, width: i64, height: i64) -> Result<Option<Piece>> {
        let r = widget::int(w, "radius", 0)
            .min(half(width))
            .min(half(height));
        let ring = if widget::truthy(w, "outline") {
            widget::int(w, "outline_width", 1)
        } else {
            0
        };
        let least = width.min(height);
        if least < 2 * (r + 2) + 2 || 2 * ring >= least {
            return Ok(None);
        }
        if width.saturating_mul(height) > MOST_PIXELS {
            return Err(Failed("a layer too large".into()));
        }
        let (shape, corners, c) = card_corners(r, ring)?;
        let small = shape.width() as i64;
        let (uw, uh) = (width as usize, height as usize);
        let mut full = Image::new(Mode::L, uw, uh, &[255]);
        let mut edge = (ring != 0).then(|| Image::new(Mode::L, uw, uh, &[0]));
        if let Some(edge) = edge.as_mut() {
            let mut draw = Draw::new(edge);
            for band in [
                (0, 0, width - 1, ring - 1),
                (0, height - ring, width - 1, height - 1),
                (0, 0, ring - 1, height - 1),
                (width - ring, 0, width - 1, height - 1),
            ] {
                let band = (band.0 as f64, band.1 as f64, band.2 as f64, band.3 as f64);
                draw.rectangle(band, Some([255, 0, 0, 0]), None, 1)?;
            }
        }
        let from = [
            (0, 0),
            (small - c, 0),
            (0, small - c),
            (small - c, small - c),
        ];
        let to = [
            (0, 0),
            (width - c, 0),
            (0, height - c),
            (width - c, height - c),
        ];
        for ((sx, sy), (bx, by)) in from.into_iter().zip(to) {
            full.paste(&shape.crop(sx, sy, sx + c, sy + c), bx, by, None)?;
            if let (Some(edge), Some(corners)) = (edge.as_mut(), corners.as_ref()) {
                edge.paste(&corners.crop(sx, sy, sx + c, sy + c), bx, by, None)?;
            }
        }
        let mut layer = None;
        if widget::truthy(w, "color") {
            let mut a = self.colour_of(w, "color")?.expect("a colour");
            let b = self.colour_of(w, "color2")?;
            if widget::text(w, "color") == SURFACE {
                // (a card, as see-through as asked)
                let alpha = a[3] as f64 * self.card_opacity()?;
                if !alpha.is_finite() {
                    return Err(Failed::not_finite(alpha));
                }
                a[3] = shapes_round(alpha)?;
            }
            let mut made = match b {
                None => Image::new(Mode::RGBA, uw, uh, &ink(a)),
                Some(b) => {
                    let across = widget::text(w, "gradient") == "horizontal";
                    gradient_down((uw, uh), a, b, across, self.dither)?
                }
            };
            let inside = match &edge {
                None => full.clone(),
                Some(edge) => chops::subtract(&full, edge, 1.0, 0)?,
            };
            let alpha = made.getchannel(3)?;
            let solid = alpha.getextrema() == Some(vec![(255, 255)]);
            let cover = if solid {
                inside
            } else {
                chops::multiply(&alpha, &inside)?
            };
            made.putalpha(&cover)?;
            layer = Some(made);
        }
        if let Some(edge) = &edge {
            let colour = self.colour_of(w, "outline")?.expect("a colour");
            let mut line = Image::new(Mode::RGBA, uw, uh, &ink(colour));
            let cover = if colour[3] == 255 {
                edge.clone()
            } else {
                let level = Image::new(Mode::L, uw, uh, &[ink(colour)[3]]);
                chops::multiply(edge, &level)?
            };
            line.putalpha(&cover)?;
            layer = Some(match layer {
                None => line,
                Some(made) => {
                    let sum = chops::add(
                        &made.convert(Mode::RGBa)?,
                        &line.convert(Mode::RGBa)?,
                        1.0,
                        0,
                    )?;
                    sum.convert(Mode::RGBA)?
                }
            });
        }
        let layer = layer.unwrap_or_else(|| Image::blank(Mode::RGBA, uw, uh));
        let blur = widget::int(w, "backdrop_blur", 0);
        let mut piece = Piece::new(layer, x, y);
        piece.hit = Some([x, y, width, height]);
        if blur != 0 {
            piece.backdrop = Some(full);
            piece.backdrop_radius = blur as f32;
        }
        Ok(Some(piece))
    }
}

/// round() of a card's alpha: Python's round to a whole number, an int that must fit the C int
/// Pillow takes of it.
fn shapes_round(alpha: f64) -> Result<i64> {
    let n = lp_pixels::round_half_even(alpha);
    if !(i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(&n) {
        return Err(Failed("signed integer is greater than maximum".into()));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::Options;
    use lp_py::Value;

    #[test]
    fn test_rect_selective_corners_and_outline_sides() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let env = lp_theme::Env {
            fonts_dir: root.join("data/fonts"),
        };
        let mut raw = Dict::default();
        raw.insert("format".into(), Value::Str("libre-panel-theme/1".into()));
        raw.insert("name".into(), Value::Str("rect-test".into()));
        let mut disp = Dict::default();
        disp.insert("width".into(), Value::int(120));
        disp.insert("height".into(), Value::int(80));
        raw.insert("display".into(), Value::Dict(disp));
        let mut rect = Dict::default();
        rect.insert("type".into(), Value::Str("rect".into()));
        rect.insert("id".into(), Value::Str("wing".into()));
        rect.insert("x".into(), Value::int(0));
        rect.insert("y".into(), Value::int(0));
        rect.insert("w".into(), Value::int(80));
        rect.insert("h".into(), Value::int(50));
        rect.insert("radius".into(), Value::int(12));
        rect.insert("color".into(), Value::Str("#0e0c0b88".into()));
        rect.insert("outline".into(), Value::Str("#a77942".into()));
        rect.insert("outline_width".into(), Value::int(1));
        rect.insert("corners".into(), Value::Str("tl,bl".into()));
        rect.insert("outline_sides".into(), Value::Str("t,l,b".into()));
        raw.insert("widgets".into(), Value::List(vec![Value::Dict(rect)]));
        let theme = lp_theme::parse_theme(&Value::Dict(raw), None, &env).expect("theme");
        let r = Renderer::new(
            theme,
            &env,
            Options {
                preview: true,
                animate: false,
                dither: false,
            },
        )
        .expect("renderer");
        let piece = r.rect_piece(&r.widgets[0]).expect("rect piece");
        let px = |x: usize, y: usize| -> [u8; 4] {
            let row = piece.layer.row(y);
            let b = x * 4;
            [row[b], row[b + 1], row[b + 2], row[b + 3]]
        };
        // Top-left is rounded (transparent at 0,0), top-right is sharp (gold outline at 79,0)
        assert_eq!(px(0, 0)[3], 0);
        assert_eq!(px(40, 0), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(79, 0), [0xa7, 0x79, 0x42, 0xff]);
        // Left & bottom have gold outline; right edge interior has fill only (no gold)
        assert_eq!(px(0, 25), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(40, 49), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(79, 49), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(79, 25), px(40, 25));
        assert_eq!(px(79, 25)[3], 0x88);
    }

    #[test]
    fn test_rect_concave_fillet_br_and_bl() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let env = lp_theme::Env {
            fonts_dir: root.join("data/fonts"),
        };
        let make_fillet = |kind: &str| {
            let mut raw = Dict::default();
            raw.insert("format".into(), Value::Str("libre-panel-theme/1".into()));
            raw.insert("name".into(), Value::Str("fillet-test".into()));
            let mut disp = Dict::default();
            disp.insert("width".into(), Value::int(40));
            disp.insert("height".into(), Value::int(40));
            raw.insert("display".into(), Value::Dict(disp));
            let mut rect = Dict::default();
            rect.insert("type".into(), Value::Str("rect".into()));
            rect.insert("id".into(), Value::Str("f".into()));
            rect.insert("x".into(), Value::int(0));
            rect.insert("y".into(), Value::int(0));
            rect.insert("w".into(), Value::int(11));
            rect.insert("h".into(), Value::int(11));
            rect.insert("radius".into(), Value::int(0));
            rect.insert("color".into(), Value::Str("#0e0c0b88".into()));
            rect.insert("outline".into(), Value::Str("#a77942".into()));
            rect.insert("outline_width".into(), Value::int(1));
            rect.insert("corners".into(), Value::Str(kind.into()));
            raw.insert("widgets".into(), Value::List(vec![Value::Dict(rect)]));
            let theme = lp_theme::parse_theme(&Value::Dict(raw), None, &env).expect("theme");
            let r = Renderer::new(
                theme,
                &env,
                Options {
                    preview: true,
                    animate: false,
                    dither: false,
                },
            )
            .expect("renderer");
            r.rect_piece(&r.widgets[0]).expect("fillet piece")
        };

        let px = |piece: &Piece, x: usize, y: usize| -> [u8; 4] {
            let row = piece.layer.row(y);
            let b = x * 4;
            [row[b], row[b + 1], row[b + 2], row[b + 3]]
        };

        let br = make_fillet("concave_br");
        assert_eq!(px(&br, 0, 0)[3], 0);
        assert_eq!(px(&br, 10, 0), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(&br, 0, 10), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(&br, 10, 10)[3], 0x88);
        assert!(px(&br, 7, 7)[0] > 0x60 && px(&br, 7, 7)[3] > 0xa0);

        let bl = make_fillet("concave_bl");
        assert_eq!(px(&bl, 10, 0)[3], 0);
        assert_eq!(px(&bl, 0, 0), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(&bl, 10, 10), [0xa7, 0x79, 0x42, 0xff]);
        assert_eq!(px(&bl, 0, 10)[3], 0x88);
        assert!(px(&bl, 3, 7)[0] > 0x60 && px(&bl, 3, 7)[3] > 0xa0);
    }
}

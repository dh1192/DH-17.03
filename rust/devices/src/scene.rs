//! A frame as its layers, for Libre Panel's engine, which composes them itself
//! (devices/engine.py's SceneSender, engine/src/scene.rs): each piece's layers are sent once,
//! numbered, while the piece stays in the frames; then for every frame only the order they lie
//! in. The engine forgets a layer that a frame leaves out, and so does this.
//!
//! The pieces are the renderer's; what they are does not matter here: each is known by a key
//! (the address of the piece, which the sender keeps alive while the engine has its layers),
//! and only a piece the engine does not have yet is asked for its layers.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use lp_pixels::{Image, Mode};

use crate::engine::head;

/// The records of a frame of layers (wire.rs): its ground, a layer, the frame; a lit ring and a
/// layer of it at a value (ring.rs); a picture the engine keeps, a layer it cuts from such
/// pictures, and a picture it grows from one it keeps; a lit bar and a layer of it at a value,
/// with its glow (bar.rs); a layer it lays from pictures it keeps, a rotor whose pictures it
/// makes, a rotor's picture at a position and a fan's ring (fan.rs).
const GROUND: u8 = 9;
const LAYER: u8 = 10;
const SCENE: u8 = 11;
const RING: u8 = 12;
const RING_LAYER: u8 = 13;
const SOURCE: u8 = 14;
const VIEW: u8 = 15;
const LAID: u8 = 19;
const GROWN: u8 = 20;
const BAR: u8 = 21;
const BAR_LAYER: u8 = 22;
const ROTOR: u8 = 23;
const BLADES: u8 = 24;
const FAN_RING: u8 = 25;

/// The rotors an engine keeps for a stream, those used last (scene.rs's MOST_ROTORS); the most
/// parts a layer is laid from (wire.rs's MOST_PARTS); a rotor's largest side and most positions
/// (fan.rs), the most bytes of its numbers (wire.rs's MOST_LAYER).
pub const MOST_ROTORS: usize = 8;
const MOST_PARTS: usize = 64;
const MOST_KEPT: usize = 1024;
const ROTOR_SIDE: usize = 1024;
const ROTOR_POSITIONS: usize = 256;
const MOST_LAYER: usize = 64 << 20;

/// The most a bar of the engine's is long or a glow's area wide (with its room, px), and the
/// most spans (segments) it lights (render/lit.py's NATIVE_SIDE, NATIVE_SPANS; bar.rs, wire.rs).
pub const NATIVE_SIDE: usize = 8192;
pub const NATIVE_SPANS: usize = 4096;

/// How a layer lies on the frame (scene.rs's How): through its alpha, as it is, or added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Over = 0,
    Solid = 1,
    Add = 2,
}

/// A layer of a piece: its picture at x, y, laid so; and where it is cut from pictures (a
/// scrolling graph's window from its strip), those parts.
pub struct Layer<'a> {
    pub image: &'a Image,
    pub x: i64,
    pub y: i64,
    pub how: How,
    pub cut: Option<Vec<Cut>>,
    /// the layer's size where its pixels were left out, `cut` giving them (`image` empty):
    /// cut by the engine from what it keeps, or made here from `cut` where it cannot
    pub left_out: Option<(usize, usize)>,
    /// the lit ring the engine makes itself, where it is one (`image` empty)
    pub ring: Option<Rc<RingLayer>>,
    /// the lit bar the engine makes itself, where it is one (`image` empty): its picture, and
    /// its glow where it has one (the piece's light, which goes with it)
    pub bar: Option<Rc<BarLayer>>,
    /// the pictures the engine lays it from, which it makes itself, where it is so laid (a
    /// fan's ring and its rotor over it; `image` empty)
    pub laid: Option<Rc<LaidLayer>>,
}

/// A lit ring of one colour at a value, as the engine makes it (render/lit.py's Ring,
/// engine/src/ring.rs): of `groove` and `lit` (the groove with the whole sweep lit, both RGBA
/// and square), its shape and the share of it lit.
#[derive(Debug)]
pub struct RingLayer {
    pub groove: Rc<Image>,
    pub lit: Rc<Image>,
    pub frac: f64,
    /// the gauge's width and groove, where its arc starts and ends (degrees), the core's stroke
    /// (px), the halo and the colour (RGBA)
    pub w: f64,
    pub thickness: f64,
    pub start: f64,
    pub end: f64,
    pub stroke: u32,
    pub halo: f64,
    pub colour: [u8; 4],
}

impl RingLayer {
    /// Whether the engine takes it as it is: its pictures square RGBA of one size, a share lit
    /// that is a number (any other goes as its pixels).
    pub fn fits(&self) -> bool {
        let (groove, lit) = (&self.groove, &self.lit);
        groove.height() == groove.width()
            && lit.size() == groove.size()
            && groove.mode() == Mode::RGBA
            && lit.mode() == Mode::RGBA
            && self.frac.is_finite()
    }
}

/// A lit bar's shape as the engine takes it (render/lit.py's BarBase.shape, bar.rs's Geometry):
/// lying, along its length and across its thickness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarShape {
    pub length: usize,
    pub thick: usize,
    /// the room round it on its canvas, for the light's halo
    pub pad: usize,
    /// the light's thickness, and its top on the canvas below the room
    pub core: usize,
    pub offset: i64,
    /// it stands (drawn lying, then turned), and fills from its far end
    pub upright: bool,
    pub reverse: bool,
    /// its segments (0: none)
    pub segments: u32,
    /// the softness of the light's halo (px)
    pub halo: f64,
}

/// How a lit bar's glow is worked out (render/lit.py's _glow_shape, bar.rs's Glow): the bar's
/// x, y and its area on the panel, the scale it is worked out at, its radius and strength, its
/// rise to the head and its tail, and the steps of the rise (their levels and whites).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarGlow {
    pub bar: (i64, i64),
    pub area: (i64, i64, usize, usize),
    pub scale: usize,
    pub radius: f64,
    pub strength: f64,
    pub rise: f64,
    pub tail: f64,
    pub steps: [(f64, f64); 7],
}

/// What a lit bar is made of at every value (render/scene.py's BarBase, engine/src/bar.rs): its
/// groove on its canvas (RGBA, lying, `length + 2 pad` x `thick + 2 pad`), its pill (render/
/// lit.py's _pill in whole levels, `core + 2 pad` rows): a reference's first `side` columns,
/// the column after them and its last `side` columns, and the pills of the spans 1, 2, ...
/// long whole; its shape and its glow's.
pub struct BarBase {
    pub canvas: Image,
    pub left: Vec<u8>,
    pub middle: Vec<u8>,
    pub right: Vec<u8>,
    pub side: usize,
    pub short: Vec<Vec<u8>>,
    pub shape: BarShape,
    pub glow: Option<BarGlow>,
}

impl std::fmt::Debug for BarBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BarBase")
            .field("shape", &self.shape)
            .field("glow", &self.glow)
            .finish_non_exhaustive()
    }
}

impl BarBase {
    /// Whether the engine takes it (bar.rs's Base::new): its parts of their sizes, a bar and a
    /// glow of a size and shape it makes.
    pub fn fits(&self) -> bool {
        let g = &self.shape;
        let (cw, ch) = (g.length + 2 * g.pad, g.thick + 2 * g.pad);
        let high = g.core + 2 * g.pad;
        let shape = g.length > 0
            && g.thick > 0
            && g.core > 0
            && g.core <= g.thick
            && cw <= NATIVE_SIDE
            && ch <= NATIVE_SIDE
            && g.halo > 0.0
            && g.halo.is_finite()
            && i32::try_from(g.offset).is_ok()
            && g.segments as usize <= NATIVE_SPANS;
        let parts = self.canvas.mode() == Mode::RGBA
            && self.canvas.size() == (cw, ch)
            && self.side > 0
            && self.left.len() == high * self.side
            && self.middle.len() == high
            && self.right.len() == high * self.side
            && self.short.len() + 1 + 2 * g.pad >= 2 * self.side
            && (self.short.iter().enumerate()).all(|(k, p)| p.len() == high * (k + 1 + 2 * g.pad));
        let glow = self.glow.is_none_or(|w| {
            let (ax, ay, aw, ah) = w.area;
            let known = [w.radius, w.strength, w.rise, w.tail]
                .into_iter()
                .chain(w.steps.iter().flat_map(|&(a, b)| [a, b]))
                .all(f64::is_finite);
            [w.bar.0, w.bar.1, ax, ay]
                .iter()
                .all(|&v| i32::try_from(v).is_ok())
                && (1..=NATIVE_SIDE).contains(&aw)
                && (1..=NATIVE_SIDE).contains(&ah)
                && (1..=4).contains(&w.scale)
                && known
                && w.radius > 0.0
                && w.strength > 0.0
        });
        shape && parts && glow
    }

    /// Its record's body after the head (devices/engine.py's _bar_parts): its shape and its
    /// glow's, then its groove on its canvas and its pill's parts.
    fn parts(&self) -> Vec<Vec<u8>> {
        let g = &self.shape;
        let mut head = Vec::with_capacity(224);
        let u = |head: &mut Vec<u8>, v: usize| head.extend_from_slice(&(v as u32).to_le_bytes());
        let i = |head: &mut Vec<u8>, v: i64| head.extend_from_slice(&(v as i32).to_le_bytes());
        let f = |head: &mut Vec<u8>, v: f64| head.extend_from_slice(&v.to_le_bytes());
        u(&mut head, g.length);
        u(&mut head, g.thick);
        u(&mut head, g.pad);
        u(&mut head, g.core);
        i(&mut head, g.offset);
        u(
            &mut head,
            usize::from(g.upright) | (2 * usize::from(g.reverse)),
        );
        u(&mut head, g.segments as usize);
        u(&mut head, self.side);
        u(&mut head, self.side);
        u(&mut head, self.short.len());
        let none = BarGlow {
            bar: (0, 0),
            area: (0, 0, 0, 0),
            scale: 0,
            radius: 0.0,
            strength: 0.0,
            rise: 0.0,
            tail: 0.0,
            steps: [(0.0, 0.0); 7],
        };
        let w = self.glow.unwrap_or(none);
        u(&mut head, w.scale);
        for v in [w.bar.0, w.bar.1, w.area.0, w.area.1] {
            i(&mut head, v);
        }
        u(&mut head, w.area.2);
        u(&mut head, w.area.3);
        head.extend_from_slice(&[0; 4]);
        for v in [g.halo, w.radius, w.strength, w.rise, w.tail] {
            f(&mut head, v);
        }
        for (level, _) in w.steps {
            f(&mut head, level);
        }
        for (_, white) in w.steps {
            f(&mut head, white);
        }
        let mut parts = vec![
            head,
            self.canvas.as_bytes().to_vec(),
            self.left.clone(),
            self.middle.clone(),
            self.right.clone(),
        ];
        parts.extend(self.short.iter().cloned());
        parts
    }
}

/// A lit bar at a value, as the engine makes it (render/scene.py's Bar): of `base`, its lit
/// `spans` (from, to along it) in its colour (RGBA) and the one its gradient runs to; `glow`:
/// its glow goes with it (the piece's light, a layer added over its area).
#[derive(Debug)]
pub struct BarLayer {
    pub base: Rc<BarBase>,
    pub spans: Vec<(f64, f64)>,
    pub colour: [u8; 4],
    pub to: Option<[u8; 4]>,
    pub glow: bool,
}

impl BarLayer {
    /// Whether the engine takes it as it is (wire.rs's BAR_LAYER, bar.rs): its base, spans it
    /// knows (each from no further than it goes, within a million pixels), not too many; a
    /// glow where its base has one.
    pub fn fits(&self) -> bool {
        let known =
            |&(a, b): &(f64, f64)| a.is_finite() && b.is_finite() && a <= b && a > -1e6 && b < 1e6;
        self.base.fits()
            && self.spans.len() <= NATIVE_SPANS
            && self.spans.iter().all(known)
            && (!self.glow || self.base.glow.is_some())
    }
}

/// What a rotor's pictures are made of (render/fan.py's rotor_layers): its grey layers at each
/// of its positions, position after position, layer after layer, row after row.
pub trait Planes {
    fn numbers(&self) -> &[f32];
}

/// A rotor of a look at a size, as the engine takes it once for the stream (ROTOR; fan.rs's
/// Rotor): `k` x `k`, its `layers` grey layers at each of its `positions`, and how they make a
/// colour (ambient, diffuse, flat, core, gloss: fan.py's SHADING).
pub struct RotorPlanes {
    pub look: String,
    pub k: usize,
    pub positions: usize,
    pub layers: usize,
    pub shading: [f32; 5],
    pub planes: std::sync::Arc<dyn Planes + Send + Sync>,
}

impl std::fmt::Debug for RotorPlanes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RotorPlanes({} at {} px)", self.look, self.k)
    }
}

impl RotorPlanes {
    /// Whether the engine takes it (fan.rs's Rotor::new, wire.rs's ROTOR).
    pub fn fits(&self) -> bool {
        let n = self.planes.numbers().len();
        (1..=ROTOR_SIDE).contains(&self.k)
            && (1..=ROTOR_POSITIONS).contains(&self.positions)
            && (4..=5).contains(&self.layers)
            && Some(n) == self.positions.checked_mul(self.layers * self.k * self.k)
            && n.checked_mul(4).is_some_and(|bytes| bytes <= MOST_LAYER)
    }
}

/// A fan's ring as the engine makes it (render/fan.py's RingRecipe, fan.rs's RingSpec): on its
/// `canvas`, in `colour`, the groove all round and its arc (`arc`: 0 none, 1 all round, 2 from
/// one of its `angles` to the other, as Pillow's arc takes them), a ring `width` wide in
/// `bounds` (Pillow's box, three times larger, in whole pixels), blurred into its halo by
/// `halo`; `groove`, `white` and `share` as fan.py has them.
#[derive(Clone, Debug, PartialEq)]
pub struct FanRing {
    pub canvas: usize,
    pub colour: [u8; 3],
    pub arc: u8,
    pub bounds: [i32; 4],
    pub width: i32,
    pub angles: (f32, f32),
    pub halo: f32,
    pub groove: f32,
    pub white: f32,
    pub share: f32,
}

/// What the engine makes a picture of itself (render/scene.py's Made of render/fan.py's
/// recipes): a rotor at a position in its colours, blurred into its disc by `blend`
/// (Image.blend's alpha, 0 for none) and its alpha put through `dim` (Image.point's table)
/// where it is dimmed (BLADES); a fan's ring (FAN_RING).
#[derive(Debug)]
pub enum Recipe {
    Blades {
        rotor: Rc<RotorPlanes>,
        phase: usize,
        colour: [u8; 3],
        second: [u8; 3],
        blend: f32,
        dim: Option<Vec<u8>>,
    },
    Ring(FanRing),
}

/// A picture the engine makes itself, `side` x `side` (render/scene.py's Made): what it is made
/// of.
#[derive(Debug)]
pub struct MadePicture {
    pub side: usize,
    pub recipe: Recipe,
}

impl MadePicture {
    /// Whether the engine makes it (fan.rs's limits, wire.rs's BLADES and FAN_RING).
    pub fn fits(&self) -> bool {
        match &self.recipe {
            Recipe::Blades {
                rotor, blend, dim, ..
            } => {
                rotor.fits()
                    && self.side == rotor.k
                    && blend.is_finite()
                    && dim.as_ref().is_none_or(|table| table.len() == 256)
            }
            Recipe::Ring(ring) => {
                let numbers = [
                    ring.angles.0,
                    ring.angles.1,
                    ring.halo,
                    ring.groove,
                    ring.white,
                    ring.share,
                ];
                (1..=ROTOR_SIDE).contains(&ring.canvas)
                    && self.side == ring.canvas
                    && ring.arc <= 2
                    && numbers.iter().all(|v| v.is_finite())
            }
        }
    }
}

/// A layer the engine lays from pictures it makes itself (render/scene.py's Laid of Made
/// pictures): `w` x `h`, its `parts` (a picture, where its top left lies on it) each laid over
/// those before on a clear picture, nothing where one hangs off it (a fan's ring, its rotor
/// over it); `kept`, pictures the engine keeps with it besides, unused, where it has them (a
/// turning rotor's positions it made before: laid when the rotor comes back to them, not made
/// again).
#[derive(Debug)]
pub struct LaidLayer {
    pub w: usize,
    pub h: usize,
    pub parts: Vec<(Rc<MadePicture>, i64, i64)>,
    pub kept: Vec<Rc<MadePicture>>,
}

impl LaidLayer {
    /// Whether the engine lays it as it is (wire.rs's LAID, scene.rs's laid).
    pub fn fits(&self) -> bool {
        let place = |v: i64| i32::try_from(v).is_ok();
        (1..=NATIVE_SIDE).contains(&self.w)
            && (1..=NATIVE_SIDE).contains(&self.h)
            && (1..=MOST_PARTS).contains(&self.parts.len())
            && self.kept.len() <= MOST_KEPT
            && self
                .parts
                .iter()
                .all(|(picture, x, y)| picture.fits() && place(*x) && place(*y))
    }
}

/// A ring the engine has by its pictures and shape: the pictures kept alive, its number there.
type RingKey = (usize, usize, [u64; 5], u32, [u8; 4]);
type Rings = HashMap<RingKey, (Rc<Image>, Rc<Image>, u32)>;

fn ring_key(ring: &RingLayer) -> RingKey {
    let shape = [ring.w, ring.thickness, ring.start, ring.end, ring.halo].map(f64::to_bits);
    (
        Rc::as_ptr(&ring.groove) as usize,
        Rc::as_ptr(&ring.lit) as usize,
        shape,
        ring.stroke,
        ring.colour,
    )
}

/// A part a layer is cut from (render/scene.py's View): `image` from (sx, sy), w x h, pasted at
/// (dx, dy) on a clear picture of the layer's size; `grown` where `image`'s first `keep` columns
/// are those of `base` from column `shift` on (render/scene.py's grew).
pub struct Cut {
    pub image: Rc<Image>,
    pub grown: Option<(Rc<Image>, i64, i64)>,
    pub sx: i64,
    pub sy: i64,
    pub dx: i64,
    pub dy: i64,
    pub w: i64,
    pub h: i64,
}

/// The ground under the layers: the theme's colour, or its picture (RGB, the frame's size;
/// the renderer keeps it: the same picture, the same Rc).
pub enum Ground<'a> {
    Colour([u8; 3]),
    Picture(&'a Rc<Image>),
    /// a light field (render/field.rs's Light) the engine draws up: its points, `fw` x `fh`
    /// (RGB, row by row, in sixteenths of a level), and what keeps it alive (the same light:
    /// the same Rc)
    Light {
        fw: u32,
        fh: u32,
        levels: &'a [u16],
        keep: Rc<dyn Any>,
    },
}

/// A piece of the frame, in its order: one the engine has (its key), or one it has not, with
/// what keeps it alive and its layers.
pub enum Entry<'a> {
    Known(usize),
    New {
        key: usize,
        keep: Rc<dyn Any>,
        layers: Vec<Layer<'a>>,
    },
}

#[derive(PartialEq)]
enum Kept {
    Colour([u8; 3]),
    Picture(usize),
    Light(usize),
}

/// A piece the engine has: kept alive (its key stays its own), its layers, the pictures they
/// are cut from, the rings and bars they are of and the pictures the engine made them of.
#[derive(Clone)]
struct Had {
    /// (never read: it keeps the piece, and so its key, alive)
    _keep: Rc<dyn Any>,
    ids: Vec<u32>,
    cut_from: Vec<usize>,
    rings: Vec<RingKey>,
    bars: Vec<usize>,
    made_of: Vec<usize>,
}

/// The bars the engine has, by their base's address: the base kept alive, its number there.
type Bars = HashMap<usize, (Rc<BarBase>, u32)>;

/// The pictures the engine keeps by their key (the picture's address): the picture kept alive,
/// its number there.
type Sources = HashMap<usize, (Rc<Image>, u32)>;

/// The same of the pictures the engine made itself.
type MadeSources = HashMap<usize, (Rc<MadePicture>, u32)>;

/// What one stream of the engine has of the frames' layers. Used by the stream's writer alone.
#[derive(Default)]
pub struct SceneSender {
    /// the ground the engine has, and what keeps it alive (its key stays its own)
    ground: Option<(Kept, Option<Rc<dyn Any>>)>,
    /// each piece's layers by its key
    pieces: HashMap<usize, Had>,
    /// the pictures layers are cut from, while the frames' layers are (the engine forgets the
    /// others with them)
    sources: Sources,
    /// the rings and bars the engine has, while the frames' layers are of them
    rings: Rings,
    bars: Bars,
    /// the pictures the engine made itself, while the frames' layers are laid from them; the
    /// rotors it keeps for the stream by look and size (the one used last at the end), their
    /// numbers there
    made: MadeSources,
    rotors: Vec<((String, usize), u32)>,
    /// whether the engine cuts layers from pictures it keeps ("views"), grows a picture from
    /// one it keeps ("grown"), makes lit rings ("rings") and lit bars ("bars"), and lays layers
    /// of a fan's pictures it makes itself ("laid", "fans"); draws a light field up from its
    /// points in sixteenths and lays a frame's layers in front of it ("light16")
    views: bool,
    grown: bool,
    makes_rings: bool,
    makes_bars: bool,
    makes_fans: bool,
    draws_lights: bool,
    next: u32,
    /// layers sent, and their bytes (pictures to cut from with them)
    pub layers: u64,
    pub bytes: u64,
    /// layers the engine cut from pictures it keeps, and pictures it grew; layers it laid from
    /// pictures it made itself, and those pictures
    pub cut: u64,
    pub grew: u64,
    pub laid: u64,
    pub made_pictures: u64,
}

impl SceneSender {
    pub fn new() -> SceneSender {
        SceneSender::default()
    }

    /// A sender for an engine that cuts layers from pictures it keeps (`views`) and grows a
    /// picture from one it keeps (`grown`), as it says it does.
    pub fn with(views: bool, grown: bool) -> SceneSender {
        SceneSender {
            views,
            grown: views && grown,
            ..SceneSender::default()
        }
    }

    /// The same for an engine that makes lit rings itself (`rings`: RING records).
    pub fn with_rings(mut self, rings: bool) -> SceneSender {
        self.makes_rings = rings;
        self
    }

    /// The same for an engine that makes lit bars itself (`bars`: BAR records).
    pub fn with_bars(mut self, bars: bool) -> SceneSender {
        self.makes_bars = bars;
        self
    }

    /// The same for an engine that lays layers of a fan's pictures it makes itself (`fans`: it
    /// says both "laid" and "fans"; LAID of ROTOR, BLADES and FAN_RING records).
    pub fn with_fans(mut self, fans: bool) -> SceneSender {
        self.makes_fans = fans;
        self
    }

    /// The same for an engine that draws a light field up and lays a frame's layers in front of
    /// it (`light16`: GROUND records of kind 3).
    pub fn with_lights(mut self, lights: bool) -> SceneSender {
        self.draws_lights = lights;
        self
    }

    /// Whether the engine draws a light field up (GROUND records of kind 3).
    pub fn lights(&self) -> bool {
        self.draws_lights
    }

    /// Whether the engine lays layers of a fan's pictures it makes itself.
    pub fn fans(&self) -> bool {
        self.makes_fans
    }

    /// Whether the engine cuts layers from pictures it keeps (VIEW records).
    pub fn views(&self) -> bool {
        self.views
    }

    /// Whether the engine makes lit rings itself (RING records).
    pub fn rings(&self) -> bool {
        self.makes_rings
    }

    /// Whether the engine makes lit bars itself (BAR records).
    pub fn bars(&self) -> bool {
        self.makes_bars
    }

    /// The layers of a bar the engine makes at a value, its picture's and its glow's
    /// (devices/engine.py's _bar), the bar sent once while the frames' layers are of it; None
    /// where it goes as its pixels: an engine that makes no bars, or a layer that is no bar it
    /// makes.
    fn bar(
        &mut self,
        parts: &mut Vec<Vec<u8>>,
        layer: &Layer<'_>,
        now: &mut Bars,
    ) -> Option<(Vec<u32>, usize)> {
        let bar = layer.bar.as_ref()?;
        if !self.makes_bars || layer.how != How::Over || !bar.fits() {
            return None;
        }
        let key = Rc::as_ptr(&bar.base) as usize;
        let known = (now.get(&key).or_else(|| self.bars.get(&key)))
            .filter(|(base, _)| Rc::ptr_eq(base, &bar.base))
            .map(|hit| hit.1);
        let number = match known {
            Some(number) => number,
            None => {
                let number = self.next.wrapping_add(1);
                self.next = number;
                let body = bar.base.parts();
                let size: usize = body.iter().map(Vec::len).sum();
                parts.push(head(BAR, number, size as u32));
                parts.extend(body);
                self.bytes += size as u64;
                number
            }
        };
        now.insert(key, (Rc::clone(&bar.base), number));
        let id = self.next.wrapping_add(1);
        self.next = id;
        let glow = if bar.glow {
            self.next = self.next.wrapping_add(1);
            self.next
        } else {
            0
        };
        let mut record = head(BAR_LAYER, id, (32 + 16 * bar.spans.len()) as u32);
        record.extend_from_slice(&number.to_le_bytes());
        record.extend_from_slice(&(layer.x as i32).to_le_bytes());
        record.extend_from_slice(&(layer.y as i32).to_le_bytes());
        record.extend_from_slice(&glow.to_le_bytes());
        record.extend_from_slice(&bar.colour);
        record.extend_from_slice(&bar.to.unwrap_or([0; 4]));
        record.extend_from_slice(&u32::from(bar.to.is_some()).to_le_bytes());
        record.extend_from_slice(&(bar.spans.len() as u32).to_le_bytes());
        for &(a, b) in &bar.spans {
            record.extend_from_slice(&a.to_le_bytes());
            record.extend_from_slice(&b.to_le_bytes());
        }
        parts.push(record);
        if glow == 0 {
            self.layers += 1;
            Some((vec![id], key))
        } else {
            self.layers += 2;
            Some((vec![id, glow], key))
        }
    }

    /// The layer of a ring the engine makes (devices/engine.py's _ring), the ring sent once
    /// while the frames' layers are of it; None where it goes as its pixels: an engine that
    /// makes no rings, or a layer that is no ring it makes (laid otherwise than through its
    /// alpha, its pictures not square RGBA of one size).
    fn ring(
        &mut self,
        parts: &mut Vec<Vec<u8>>,
        layer: &Layer<'_>,
        now: &mut Rings,
    ) -> Option<(u32, RingKey)> {
        let ring: &RingLayer = layer.ring.as_ref()?;
        let (groove, lit) = (&ring.groove, &ring.lit);
        let side = groove.width();
        if !self.makes_rings || layer.how != How::Over || !ring.fits() {
            return None;
        }
        let key = ring_key(ring);
        let known = (now.get(&key).or_else(|| self.rings.get(&key)))
            .filter(|(g, l, _)| Rc::ptr_eq(g, groove) && Rc::ptr_eq(l, lit))
            .map(|hit| hit.2);
        let number = match known {
            Some(number) => number,
            None => {
                let number = self.next.wrapping_add(1);
                self.next = number;
                let mut head_bytes = Vec::with_capacity(56);
                head_bytes.extend_from_slice(&(side as u32).to_le_bytes());
                head_bytes.extend_from_slice(&ring.stroke.to_le_bytes());
                for v in [ring.w, ring.thickness, ring.start, ring.end, ring.halo] {
                    head_bytes.extend_from_slice(&v.to_le_bytes());
                }
                head_bytes.extend_from_slice(&ring.colour);
                head_bytes.extend_from_slice(&[0; 4]);
                let pictures = groove.as_bytes().len() + lit.as_bytes().len();
                let mut record = head(RING, number, (head_bytes.len() + pictures) as u32);
                record.extend_from_slice(&head_bytes);
                parts.push(record);
                parts.push(groove.as_bytes().to_vec());
                parts.push(lit.as_bytes().to_vec());
                self.bytes += pictures as u64;
                number
            }
        };
        now.insert(key, (Rc::clone(groove), Rc::clone(lit), number));
        let id = self.next.wrapping_add(1);
        self.next = id;
        let mut record = head(RING_LAYER, id, 24);
        record.extend_from_slice(&number.to_le_bytes());
        record.extend_from_slice(&(layer.x as i32).to_le_bytes());
        record.extend_from_slice(&(layer.y as i32).to_le_bytes());
        record.extend_from_slice(&0u32.to_le_bytes());
        record.extend_from_slice(&ring.frac.to_le_bytes());
        parts.push(record);
        self.layers += 1;
        Some((id, key))
    }

    /// Whether the engine has the layers of the piece of `key` (from the frame before).
    pub fn knows(&self, key: usize) -> bool {
        self.pieces.contains_key(&key)
    }

    /// The layer of `image` at x, y, numbered, as much of it as shows: where it lies through
    /// its alpha, not its see-through margin; where it adds light, not the black round it
    /// (neither changes a pixel). None for one that shows nothing.
    fn layer(&mut self, parts: &mut Vec<Vec<u8>>, layer: &Layer<'_>) -> Option<u32> {
        let how = layer.how;
        let converted;
        let made;
        let mut image = layer.image;
        if let (Some((w, h)), Some(cut)) = (layer.left_out, &layer.cut) {
            made = cut_image(cut, w, h)?;
            image = &made;
        }
        // (added light onto RGB, as Pillow pastes it there and adds it; laid as it is: RGB)
        let rgb_wanted = how != How::Over;
        if rgb_wanted && image.mode() != Mode::RGB {
            converted = image.convert(Mode::RGB).ok()?;
            image = &converted;
        }
        let (mut x, mut y) = (layer.x, layer.y);
        // (what shows of it: its rows cut to the box, copied once into the record's pixels)
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, image.width(), image.height());
        if how != How::Solid {
            (x0, y0, x1, y1) = image.getbbox(how == How::Over)?;
            x += x0 as i64;
            y += y0 as i64;
        }
        let bands = image.bands();
        let data = if (x0, y0, x1, y1) == (0, 0, image.width(), image.height()) {
            image.as_bytes().to_vec()
        } else {
            let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0) * bands);
            for row in y0..y1 {
                data.extend_from_slice(&image.row(row)[x0 * bands..x1 * bands]);
            }
            data
        };
        let number = self.next.wrapping_add(1);
        self.next = number;
        let mut geometry = Vec::with_capacity(20);
        geometry.extend_from_slice(&(x as i32).to_le_bytes());
        geometry.extend_from_slice(&(y as i32).to_le_bytes());
        geometry.extend_from_slice(&((x1 - x0) as u32).to_le_bytes());
        geometry.extend_from_slice(&((y1 - y0) as u32).to_le_bytes());
        geometry.extend_from_slice(&(how as u32).to_le_bytes());
        let mut record = head(LAYER, number, (geometry.len() + data.len()) as u32);
        record.extend_from_slice(&geometry);
        parts.push(record);
        self.layers += 1;
        self.bytes += data.len() as u64;
        parts.push(data);
        Some(number)
    }

    /// The layer the engine cuts from pictures it keeps (devices/engine.py's _view), those sent
    /// once while the frames' layers are cut from them; None where it goes as its pixels: an
    /// engine that does not cut, a layer laid otherwise than through its alpha, or one that is
    /// not (byte for byte) what its parts cut.
    fn view(
        &mut self,
        parts: &mut Vec<Vec<u8>>,
        layer: &Layer<'_>,
        now: &mut Sources,
    ) -> Option<(u32, Vec<usize>)> {
        let cut = layer.cut.as_ref().filter(|cut| !cut.is_empty())?;
        let image = layer.image;
        let rgba = |image: &Image| image.mode() == Mode::RGBA;
        if !self.views || layer.how != How::Over || !rgba(image) {
            return None;
        }
        // (a layer whose pixels were left out is what its parts cut, by the renderer's making)
        let (width, height) = layer.left_out.unwrap_or_else(|| image.size());
        if !cut.iter().all(|part| rgba(&part.image))
            || (layer.left_out.is_none() && !cut_is(image, cut))
        {
            return None;
        }
        let mut keys = Vec::with_capacity(cut.len());
        let mut body = Vec::with_capacity(20 + 28 * cut.len());
        body.extend_from_slice(&(layer.x as i32).to_le_bytes());
        body.extend_from_slice(&(layer.y as i32).to_le_bytes());
        body.extend_from_slice(&(width as u32).to_le_bytes());
        body.extend_from_slice(&(height as u32).to_le_bytes());
        body.extend_from_slice(&(cut.len() as u32).to_le_bytes());
        for part in cut {
            keys.push(Rc::as_ptr(&part.image) as usize);
            let number = self.source(parts, part, now);
            body.extend_from_slice(&number.to_le_bytes());
            for v in [part.sx, part.sy, part.dx, part.dy] {
                body.extend_from_slice(&(v as i32).to_le_bytes());
            }
            body.extend_from_slice(&(part.w as u32).to_le_bytes());
            body.extend_from_slice(&(part.h as u32).to_le_bytes());
        }
        let number = self.next.wrapping_add(1);
        self.next = number;
        let mut record = head(VIEW, number, body.len() as u32);
        record.extend_from_slice(&body);
        parts.push(record);
        self.layers += 1;
        self.cut += 1;
        Some((number, keys))
    }

    /// The layer the engine lays from pictures it makes itself (devices/engine.py's _laid of
    /// _made pictures), those sent once while the frames' layers are laid from them; None where
    /// it goes as its pixels: an engine that does not make them, a layer laid otherwise than
    /// through its alpha, or one it would not take.
    fn laid(
        &mut self,
        parts: &mut Vec<Vec<u8>>,
        layer: &Layer<'_>,
        now: &mut MadeSources,
    ) -> Option<(u32, Vec<usize>)> {
        let laid = layer.laid.as_ref()?;
        if !self.makes_fans || layer.how != How::Over || !laid.fits() {
            return None;
        }
        let mut keys = Vec::with_capacity(laid.parts.len() + laid.kept.len());
        let mut placed = Vec::with_capacity(12 * laid.parts.len());
        for (picture, x, y) in &laid.parts {
            keys.push(Rc::as_ptr(picture) as usize);
            let number = self.made(parts, picture, now);
            placed.extend_from_slice(&number.to_le_bytes());
            placed.extend_from_slice(&(*x as i32).to_le_bytes());
            placed.extend_from_slice(&(*y as i32).to_le_bytes());
        }
        // (those kept besides that the engine has: it keeps them on; one it has not is not
        // sent for it, nor made there)
        let mut kept = Vec::new();
        for picture in &laid.kept {
            let key = Rc::as_ptr(picture) as usize;
            if keys.contains(&key) {
                continue;
            }
            let known = (now.get(&key).or_else(|| self.made.get(&key)))
                .filter(|(had, _)| Rc::ptr_eq(had, picture))
                .map(|(had, number)| (Rc::clone(had), *number));
            if let Some(hit) = known {
                kept.extend_from_slice(&hit.1.to_le_bytes());
                now.insert(key, hit);
                keys.push(key);
            }
        }
        let mut body = Vec::with_capacity(24 + placed.len() + kept.len());
        body.extend_from_slice(&(layer.x as i32).to_le_bytes());
        body.extend_from_slice(&(layer.y as i32).to_le_bytes());
        body.extend_from_slice(&(laid.w as u32).to_le_bytes());
        body.extend_from_slice(&(laid.h as u32).to_le_bytes());
        body.extend_from_slice(&(laid.parts.len() as u32).to_le_bytes());
        body.extend_from_slice(&((kept.len() / 4) as u32).to_le_bytes());
        body.extend_from_slice(&placed);
        body.extend_from_slice(&kept);
        let number = self.next.wrapping_add(1);
        self.next = number;
        let mut record = head(LAID, number, body.len() as u32);
        record.extend_from_slice(&body);
        parts.push(record);
        self.layers += 1;
        self.laid += 1;
        Some((number, keys))
    }

    /// The number of the picture the engine makes itself for `picture`, sent the first time
    /// and kept while the frames' layers are laid from it (devices/engine.py's _made): a
    /// rotor's at a position, of the rotor sent first where the engine does not keep it; a
    /// fan's ring.
    fn made(
        &mut self,
        parts: &mut Vec<Vec<u8>>,
        picture: &Rc<MadePicture>,
        now: &mut MadeSources,
    ) -> u32 {
        let key = Rc::as_ptr(picture) as usize;
        let known = (now.get(&key).or_else(|| self.made.get(&key)))
            .filter(|(had, _)| Rc::ptr_eq(had, picture))
            .map(|(had, number)| (Rc::clone(had), *number));
        if let Some(hit) = known {
            let number = hit.1;
            now.insert(key, hit);
            return number;
        }
        let number = match &picture.recipe {
            Recipe::Blades {
                rotor,
                phase,
                colour,
                second,
                blend,
                dim,
            } => {
                let made_of = self.rotor(parts, rotor);
                let number = self.next.wrapping_add(1);
                self.next = number;
                let table = dim.as_deref().unwrap_or_default();
                let mut record = head(BLADES, number, (20 + table.len()) as u32);
                record.extend_from_slice(&made_of.to_le_bytes());
                record.extend_from_slice(&(*phase as u32).to_le_bytes());
                record.extend_from_slice(colour);
                record.extend_from_slice(second);
                record.extend_from_slice(&[u8::from(dim.is_some()), 0]);
                record.extend_from_slice(&blend.to_le_bytes());
                record.extend_from_slice(table);
                parts.push(record);
                number
            }
            Recipe::Ring(ring) => {
                let number = self.next.wrapping_add(1);
                self.next = number;
                let mut record = head(FAN_RING, number, (52 + 256 * 4) as u32);
                record.extend_from_slice(&(ring.canvas as u32).to_le_bytes());
                record.extend_from_slice(&ring.colour);
                record.push(ring.arc);
                for v in ring.bounds.iter().chain([&ring.width]) {
                    record.extend_from_slice(&v.to_le_bytes());
                }
                for v in [
                    ring.angles.0,
                    ring.angles.1,
                    ring.halo,
                    ring.groove,
                    ring.white,
                    ring.share,
                ] {
                    record.extend_from_slice(&v.to_le_bytes());
                }
                // (the core of each level of the arc's coverage, as fan.py's CORE_LEVELS has
                // it: single precision, the levels a 255th each)
                for level in 0..256u16 {
                    let core = (f32::from(level) / 255.0).powf(0.7);
                    record.extend_from_slice(&core.to_le_bytes());
                }
                parts.push(record);
                number
            }
        };
        self.made_pictures += 1;
        now.insert(key, (Rc::clone(picture), number));
        number
    }

    /// The number of `rotor` where the engine keeps it, sent first where it does not: it keeps
    /// the MOST_ROTORS used last for the stream (scene.rs's rotor and blades), as this counts.
    fn rotor(&mut self, parts: &mut Vec<Vec<u8>>, rotor: &RotorPlanes) -> u32 {
        let key = (rotor.look.clone(), rotor.k);
        if let Some(at) = self.rotors.iter().position(|(kept, _)| *kept == key) {
            let used = self.rotors.remove(at);
            let number = used.1;
            self.rotors.push(used);
            return number;
        }
        let number = self.next.wrapping_add(1);
        self.next = number;
        let numbers = rotor.planes.numbers();
        let mut record = head(ROTOR, number, (32 + numbers.len() * 4) as u32);
        for v in [rotor.k, rotor.positions, rotor.layers] {
            record.extend_from_slice(&(v as u32).to_le_bytes());
        }
        for v in rotor.shading {
            record.extend_from_slice(&v.to_le_bytes());
        }
        parts.push(record);
        let mut data = Vec::with_capacity(numbers.len() * 4);
        for v in numbers {
            data.extend_from_slice(&v.to_le_bytes());
        }
        self.bytes += data.len() as u64;
        parts.push(data);
        self.rotors.push((key, number));
        if self.rotors.len() > MOST_ROTORS {
            self.rotors.remove(0);
        }
        number
    }

    /// The number of the picture the engine keeps for `part`'s image, sent the first time and
    /// kept while the frames' layers are cut from it (devices/engine.py's _source); one grown
    /// from a picture it keeps goes as the rest of its columns.
    fn source(&mut self, parts: &mut Vec<Vec<u8>>, part: &Cut, now: &mut Sources) -> u32 {
        let key = Rc::as_ptr(&part.image) as usize;
        let known = (now.get(&key).or_else(|| self.sources.get(&key)))
            .filter(|(image, _)| Rc::ptr_eq(image, &part.image))
            .map(|(image, number)| (Rc::clone(image), *number));
        if let Some(hit) = known {
            let number = hit.1;
            now.insert(key, hit);
            return number;
        }
        let number = self.next.wrapping_add(1);
        self.next = number;
        let image = &part.image;
        let (w, h) = (image.width(), image.height());
        let base = part
            .grown
            .as_ref()
            .filter(|_| self.grown)
            .and_then(|(base, shift, keep)| {
                let at = Rc::as_ptr(base) as usize;
                let (had, n) = now.get(&at).or_else(|| self.sources.get(&at))?;
                let (shift, keep) = (usize::try_from(*shift).ok()?, usize::try_from(*keep).ok()?);
                let fits = Rc::ptr_eq(had, base)
                    && base.height() == h
                    && keep <= w
                    && shift
                        .checked_add(keep)
                        .is_some_and(|end| end <= base.width());
                // (and its first columns are those of the one it grew from, byte for byte)
                let same = fits
                    && (0..h).all(|y| {
                        image.row(y)[..keep * 4] == base.row(y)[shift * 4..(shift + keep) * 4]
                    });
                same.then_some((*n, shift, keep))
            });
        match base {
            Some((from, shift, keep)) => {
                let mut rest = Vec::with_capacity((w - keep) * h * 4);
                for y in 0..h {
                    rest.extend_from_slice(&image.row(y)[keep * 4..]);
                }
                let mut record = head(GROWN, number, (20 + rest.len()) as u32);
                for v in [w, h, from as usize, shift, keep] {
                    record.extend_from_slice(&(v as u32).to_le_bytes());
                }
                parts.push(record);
                self.bytes += rest.len() as u64;
                self.grew += 1;
                parts.push(rest);
            }
            None => {
                let data = image.as_bytes().to_vec();
                let mut record = head(SOURCE, number, (8 + data.len()) as u32);
                record.extend_from_slice(&(w as u32).to_le_bytes());
                record.extend_from_slice(&(h as u32).to_le_bytes());
                parts.push(record);
                self.bytes += data.len() as u64;
                parts.push(data);
            }
        }
        now.insert(key, (Rc::clone(&part.image), number));
        number
    }

    /// The records of the frame numbered `number` (drawn for `planned`; turned half a turn
    /// where `half`), with the ground and the layers the engine does not have yet.
    pub fn records(
        &mut self,
        ground: &Ground<'_>,
        entries: Vec<Entry<'_>>,
        number: u32,
        planned: Option<f64>,
        half: bool,
    ) -> Vec<Vec<u8>> {
        let mut parts = Vec::new();
        let kept = match ground {
            Ground::Colour(rgb) => Kept::Colour(*rgb),
            Ground::Picture(picture) => Kept::Picture(Rc::as_ptr(picture) as usize),
            Ground::Light { keep, .. } => Kept::Light(Rc::as_ptr(keep) as *const () as usize),
        };
        if self.ground.as_ref().map(|(k, _)| k) != Some(&kept) {
            match ground {
                Ground::Colour(rgb) => {
                    let mut record = head(GROUND, 0, 3);
                    record.extend_from_slice(rgb);
                    parts.push(record);
                    self.ground = Some((kept, None));
                }
                Ground::Picture(picture) => {
                    let rgb;
                    let data = match picture.mode() {
                        Mode::RGB => picture.as_bytes(),
                        _ => {
                            rgb = picture
                                .convert(Mode::RGB)
                                .unwrap_or_else(|_| (***picture).clone());
                            rgb.as_bytes()
                        }
                    };
                    parts.push(head(GROUND, 1, data.len() as u32));
                    parts.push(data.to_vec());
                    self.bytes += data.len() as u64;
                    let keep: Rc<dyn Any> = Rc::clone(picture) as Rc<dyn Any>;
                    self.ground = Some((kept, Some(keep)));
                }
                Ground::Light {
                    fw,
                    fh,
                    levels,
                    keep,
                } => {
                    // (a light the engine draws up from its points: two bytes each)
                    let mut data = Vec::with_capacity(8 + 2 * levels.len());
                    data.extend_from_slice(&fw.to_le_bytes());
                    data.extend_from_slice(&fh.to_le_bytes());
                    data.extend(levels.iter().flat_map(|v| v.to_le_bytes()));
                    parts.push(head(GROUND, 3, data.len() as u32));
                    self.bytes += data.len() as u64;
                    parts.push(data);
                    self.ground = Some((kept, Some(Rc::clone(keep))));
                }
            }
        }
        let mut order: Vec<u32> = Vec::new();
        let mut now: HashMap<usize, Had> = HashMap::with_capacity(entries.len());
        let mut sources: Sources = HashMap::new();
        let mut rings: Rings = HashMap::new();
        let mut bars: Bars = HashMap::new();
        let mut made: MadeSources = HashMap::new();
        for entry in entries {
            match entry {
                Entry::Known(key) => {
                    if let Some(had) = now.get(&key).or_else(|| self.pieces.get(&key)) {
                        let had = had.clone();
                        order.extend_from_slice(&had.ids);
                        // (the pictures its layers are cut from stay, and its rings and bars)
                        for at in &had.cut_from {
                            if let Some(source) = self.sources.get(at) {
                                sources.insert(*at, (Rc::clone(&source.0), source.1));
                            }
                        }
                        for at in &had.rings {
                            if let Some(ring) = self.rings.get(at) {
                                rings.insert(*at, (Rc::clone(&ring.0), Rc::clone(&ring.1), ring.2));
                            }
                        }
                        for at in &had.bars {
                            if let Some(bar) = self.bars.get(at) {
                                bars.insert(*at, (Rc::clone(&bar.0), bar.1));
                            }
                        }
                        for at in &had.made_of {
                            if let Some(picture) = self.made.get(at) {
                                made.insert(*at, (Rc::clone(&picture.0), picture.1));
                            }
                        }
                        now.insert(key, had);
                    }
                }
                Entry::New { key, keep, layers } => {
                    let mut had = Had {
                        _keep: keep,
                        ids: Vec::new(),
                        cut_from: Vec::new(),
                        rings: Vec::new(),
                        bars: Vec::new(),
                        made_of: Vec::new(),
                    };
                    for layer in &layers {
                        if let Some((id, ring)) = self.ring(&mut parts, layer, &mut rings) {
                            had.ids.push(id);
                            had.rings.push(ring);
                        } else if let Some((ids, bar)) = self.bar(&mut parts, layer, &mut bars) {
                            had.ids.extend(ids);
                            had.bars.push(bar);
                        } else if let Some((id, keys)) = self.laid(&mut parts, layer, &mut made) {
                            had.ids.push(id);
                            had.made_of.extend(keys);
                        } else if let Some((id, keys)) = self.view(&mut parts, layer, &mut sources)
                        {
                            had.ids.push(id);
                            had.cut_from.extend(keys);
                        } else if let Some(id) = self.layer(&mut parts, layer) {
                            had.ids.push(id);
                        }
                    }
                    order.extend_from_slice(&had.ids);
                    now.insert(key, had);
                }
            }
        }
        self.pieces = now;
        self.sources = sources;
        self.rings = rings;
        self.bars = bars;
        self.made = made;
        let mut record = head(SCENE, number, order.len() as u32);
        record.extend_from_slice(&planned.unwrap_or(f64::NAN).to_le_bytes());
        record.extend_from_slice(&(if half { 180u32 } else { 0 }).to_le_bytes());
        for id in &order {
            record.extend_from_slice(&id.to_le_bytes());
        }
        parts.push(record);
        parts
    }

    /// Everything forgotten: a new stream begins without the layers of the one before.
    pub fn forget(&mut self) {
        self.ground = None;
        self.pieces.clear();
        self.sources.clear();
        self.rings.clear();
        self.bars.clear();
        self.made.clear();
        self.rotors.clear();
    }
}

/// Whether `image` is what `cut` cuts: its parts pasted in turn on a clear picture of its size,
/// each nothing where it lies off its picture (as Pillow crops and pastes).
fn cut_is(image: &Image, cut: &[Cut]) -> bool {
    let (w, h) = (image.width() as i64, image.height() as i64);
    // (the usual one: a part over all of it, its rows compared where they are)
    if let [part] = cut {
        if (part.dx, part.dy, part.w, part.h) == (0, 0, w, h) {
            let (pw, ph) = (part.image.width() as i64, part.image.height() as i64);
            let (a, b) = ((-part.sx).clamp(0, w), (pw - part.sx).clamp(0, w));
            return (0..h).all(|y| {
                let row = image.row(y as usize);
                let sy = part.sy + y;
                if !(0..ph).contains(&sy) || b <= a {
                    return row.iter().all(|&v| v == 0);
                }
                let from = &part.image.row(sy as usize)[((part.sx + a) * 4) as usize..];
                row[..(a * 4) as usize].iter().all(|&v| v == 0)
                    && row[(a * 4) as usize..(b * 4) as usize] == from[..((b - a) * 4) as usize]
                    && row[(b * 4) as usize..].iter().all(|&v| v == 0)
            });
        }
    }
    cut_image(cut, w as usize, h as usize).is_some_and(|made| made.as_bytes() == image.as_bytes())
}

/// The picture `cut` makes, `w` x `h`: each part pasted on a clear picture in turn (the
/// renderer's View.image); None where a part cannot be.
fn cut_image(cut: &[Cut], w: usize, h: usize) -> Option<Image> {
    let mut made = Image::blank(Mode::RGBA, w, h);
    for part in cut {
        let piece = part
            .image
            .crop(part.sx, part.sy, part.sx + part.w, part.sy + part.h);
        made.paste(&piece, part.dx, part.dy, None).ok()?;
    }
    Some(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(parts: &[Vec<u8>]) -> Vec<(u8, u32, u32)> {
        parts
            .iter()
            .filter(|p| p.len() >= 16 && &p[..4] == b"LPE1")
            .map(|p| {
                let a = u32::from_le_bytes(p[8..12].try_into().unwrap());
                let b = u32::from_le_bytes(p[12..16].try_into().unwrap());
                (p[4], a, b)
            })
            .collect()
    }

    #[test]
    fn a_pieces_layers_go_once_cut_to_what_shows_and_each_frame_their_order() {
        let mut layer = Image::blank(Mode::RGBA, 10, 6);
        // one opaque pixel at (3, 2) and one see-through at (7, 4): the box between them
        layer.as_bytes_mut()[(2 * 10 + 3) * 4..(2 * 10 + 3) * 4 + 4]
            .copy_from_slice(&[9, 8, 7, 255]);
        layer.as_bytes_mut()[(4 * 10 + 7) * 4 + 3] = 1;
        let piece: Rc<dyn Any> = Rc::new(1u8);
        let key = Rc::as_ptr(&piece) as *const () as usize;
        let mut sender = SceneSender::new();
        let entries = vec![Entry::New {
            key,
            keep: Rc::clone(&piece),
            layers: vec![Layer {
                image: &layer,
                x: 100,
                y: 50,
                how: How::Over,
                cut: None,
                left_out: None,
                ring: None,
                bar: None,
                laid: None,
            }],
        }];
        let parts = sender.records(&Ground::Colour([1, 2, 3]), entries, 7, Some(1.5), false);
        assert_eq!(
            kinds(&parts),
            vec![(GROUND, 0, 3), (LAYER, 1, 20 + 5 * 3 * 4), (SCENE, 7, 1)]
        );
        // the layer's geometry: cut to (3, 2)-(8, 5)
        let geometry = &parts[1][16..36];
        let at = |k: usize| i32::from_le_bytes(geometry[k..k + 4].try_into().unwrap());
        assert_eq!((at(0), at(4), at(8), at(12), at(16)), (103, 52, 5, 3, 0));
        assert_eq!(&parts[2][..4], &[9, 8, 7, 255]);
        assert!(sender.knows(key));
        // the next frame: the piece known, the ground the same: the order alone
        let parts = sender.records(
            &Ground::Colour([1, 2, 3]),
            vec![Entry::Known(key)],
            8,
            None,
            true,
        );
        assert_eq!(kinds(&parts), vec![(SCENE, 8, 1)]);
        let scene = &parts[0];
        assert!(f64::from_le_bytes(scene[16..24].try_into().unwrap()).is_nan());
        assert_eq!(u32::from_le_bytes(scene[24..28].try_into().unwrap()), 180);
        assert_eq!(u32::from_le_bytes(scene[28..32].try_into().unwrap()), 1);
        // a frame without it: forgotten
        let parts = sender.records(&Ground::Colour([1, 2, 3]), vec![], 9, None, false);
        assert_eq!(kinds(&parts), vec![(SCENE, 9, 0)]);
        assert!(!sender.knows(key));
    }

    #[test]
    fn light_goes_as_rgb_without_the_black_round_it_and_nothing_seen_goes_not() {
        let mut light = Image::blank(Mode::RGBA, 4, 4);
        // (the pixel at (1, 1))
        light.as_bytes_mut()[5 * 4..5 * 4 + 4].copy_from_slice(&[5, 0, 0, 0]);
        let empty = Image::blank(Mode::RGBA, 4, 4);
        let piece: Rc<dyn Any> = Rc::new(2u8);
        let key = Rc::as_ptr(&piece) as *const () as usize;
        let mut sender = SceneSender::new();
        let entries = vec![Entry::New {
            key,
            keep: piece,
            layers: vec![
                Layer {
                    image: &empty,
                    x: 0,
                    y: 0,
                    how: How::Over,
                    cut: None,
                    left_out: None,
                    ring: None,
                    bar: None,
                    laid: None,
                },
                Layer {
                    image: &light,
                    x: 10,
                    y: 10,
                    how: How::Add,
                    cut: None,
                    left_out: None,
                    ring: None,
                    bar: None,
                    laid: None,
                },
            ],
        }];
        let ground = Rc::new(Image::blank(Mode::RGB, 4, 4));
        let parts = sender.records(&Ground::Picture(&ground), entries, 1, None, false);
        assert_eq!(
            kinds(&parts),
            vec![(GROUND, 1, 48), (LAYER, 1, 20 + 3), (SCENE, 1, 1)]
        );
        assert_eq!(&parts[3], &vec![5, 0, 0]);
        // the same ground picture: not sent again
        let parts = sender.records(&Ground::Picture(&ground), vec![], 2, None, false);
        assert_eq!(kinds(&parts), vec![(SCENE, 2, 0)]);
    }

    #[test]
    fn a_light_goes_as_its_points_once_and_again_when_it_is_another() {
        // (render/field.rs's Light: its points at an eighth in sixteenths, which the engine
        // draws up; kind 3, its width and height first, two bytes a level; the same light,
        // kept alive, is not sent again)
        let mut sender = SceneSender::new().with_lights(true);
        let levels: Vec<u16> = (0..2 * 3 * 3).map(|i| i * 200 + 1).collect();
        let keep: Rc<dyn Any> = Rc::new(1u8);
        let light = |keep: &Rc<dyn Any>| Ground::Light {
            fw: 2,
            fh: 3,
            levels: &levels,
            keep: Rc::clone(keep),
        };
        let parts = sender.records(&light(&keep), vec![], 1, None, false);
        assert_eq!(kinds(&parts), vec![(GROUND, 3, 8 + 36), (SCENE, 1, 0)]);
        let mut want = vec![2, 0, 0, 0, 3, 0, 0, 0];
        want.extend(levels.iter().flat_map(|v| v.to_le_bytes()));
        assert_eq!(&parts[1], &want);
        let parts = sender.records(&light(&keep), vec![], 2, None, false);
        assert_eq!(kinds(&parts), vec![(SCENE, 2, 0)]);
        // another light (the one before gone: its address may come back)
        drop(keep);
        let other: Rc<dyn Any> = Rc::new(2u8);
        let parts = sender.records(&light(&other), vec![], 3, None, false);
        assert_eq!(kinds(&parts), vec![(GROUND, 3, 44), (SCENE, 3, 0)]);
        // a colour after it, and the light again
        let parts = sender.records(&Ground::Colour([1, 2, 3]), vec![], 4, None, false);
        assert_eq!(kinds(&parts), vec![(GROUND, 0, 3), (SCENE, 4, 0)]);
        let parts = sender.records(&light(&other), vec![], 5, None, false);
        assert_eq!(kinds(&parts), vec![(GROUND, 3, 44), (SCENE, 5, 0)]);
        assert!(sender.lights() && !SceneSender::new().lights());
    }

    /// A picture of `w` x `h` whose pixels are their place: no two alike.
    fn numbered(w: usize, h: usize) -> Image {
        let data = (0..w * h * 4).map(|i| (i * 7 % 251) as u8 | 1).collect();
        Image::from_bytes(Mode::RGBA, w, h, data).unwrap()
    }

    #[test]
    fn a_layer_cut_from_a_picture_goes_as_its_parts_the_picture_once_and_grown_as_its_rest() {
        let strip = Rc::new(numbered(12, 3));
        let window = strip.crop(2, 0, 7, 3);
        let cut = |image: &Rc<Image>, grown: Option<(Rc<Image>, i64, i64)>, sx: i64| {
            Some(vec![Cut {
                image: Rc::clone(image),
                grown,
                sx,
                sy: 0,
                dx: 0,
                dy: 0,
                w: 5,
                h: 3,
            }])
        };
        let mut sender = SceneSender::with(true, true);
        let piece: Rc<dyn Any> = Rc::new(1u8);
        let key = Rc::as_ptr(&piece) as *const () as usize;
        let layer = Layer {
            image: &window,
            x: 4,
            y: 5,
            how: How::Over,
            cut: cut(&strip, None, 2),
            left_out: None,
            ring: None,
            bar: None,
            laid: None,
        };
        let entries = vec![Entry::New {
            key,
            keep: Rc::clone(&piece),
            layers: vec![layer],
        }];
        let parts = sender.records(&Ground::Colour([0, 0, 0]), entries, 1, None, false);
        assert_eq!(
            kinds(&parts),
            vec![
                (GROUND, 0, 3),
                (SOURCE, 1, 8 + 12 * 3 * 4),
                (VIEW, 2, 20 + 28),
                (SCENE, 1, 1)
            ]
        );
        // the next window of the same strip: the strip not again
        let window = strip.crop(3, 0, 8, 3);
        let piece2: Rc<dyn Any> = Rc::new(2u8);
        let key2 = Rc::as_ptr(&piece2) as *const () as usize;
        let entries = vec![Entry::New {
            key: key2,
            keep: Rc::clone(&piece2),
            layers: vec![Layer {
                image: &window,
                x: 4,
                y: 5,
                how: How::Over,
                cut: cut(&strip, None, 3),
                left_out: None,
                ring: None,
                bar: None,
                laid: None,
            }],
        }];
        let parts = sender.records(&Ground::Colour([0, 0, 0]), entries, 2, None, false);
        assert_eq!(kinds(&parts), vec![(VIEW, 3, 20 + 28), (SCENE, 2, 1)]);
        // a strip grown from it: its first 9 columns those of the one before from column 3 on
        let mut grown = numbered(12, 3);
        for y in 0..3 {
            let from = strip.row(y)[3 * 4..12 * 4].to_vec();
            grown.row_mut(y)[..9 * 4].copy_from_slice(&from);
        }
        let grown = Rc::new(grown);
        let window = grown.crop(0, 0, 5, 3);
        let piece3: Rc<dyn Any> = Rc::new(3u8);
        let key3 = Rc::as_ptr(&piece3) as *const () as usize;
        let entries = vec![Entry::New {
            key: key3,
            keep: Rc::clone(&piece3),
            layers: vec![Layer {
                image: &window,
                x: 4,
                y: 5,
                how: How::Over,
                cut: cut(&grown, Some((Rc::clone(&strip), 3, 9)), 0),
                left_out: None,
                ring: None,
                bar: None,
                laid: None,
            }],
        }];
        let parts = sender.records(&Ground::Colour([0, 0, 0]), entries, 3, None, false);
        assert_eq!(
            kinds(&parts),
            vec![
                (GROWN, 4, 20 + 3 * 3 * 4),
                (VIEW, 5, 20 + 28),
                (SCENE, 3, 1)
            ]
        );
        assert_eq!((sender.cut, sender.grew), (3, 1));
        // a layer that is not what its parts cut goes as its pixels
        let mut other = grown.crop(1, 0, 6, 3);
        other.as_bytes_mut()[0] ^= 0xFF;
        let piece4: Rc<dyn Any> = Rc::new(4u8);
        let key4 = Rc::as_ptr(&piece4) as *const () as usize;
        let entries = vec![Entry::New {
            key: key4,
            keep: Rc::clone(&piece4),
            layers: vec![Layer {
                image: &other,
                x: 4,
                y: 5,
                how: How::Over,
                cut: cut(&grown, None, 1),
                left_out: None,
                ring: None,
                bar: None,
                laid: None,
            }],
        }];
        let parts = sender.records(&Ground::Colour([0, 0, 0]), entries, 4, None, false);
        assert_eq!(kinds(&parts)[0].0, LAYER);
        // an engine that does not cut: its pixels too
        let mut plain = SceneSender::with(false, false);
        let first = strip.crop(2, 0, 7, 3);
        let entries = vec![Entry::New {
            key,
            keep: Rc::clone(&piece),
            layers: vec![Layer {
                image: &first,
                x: 4,
                y: 5,
                how: How::Over,
                cut: cut(&strip, None, 2),
                left_out: None,
                ring: None,
                bar: None,
                laid: None,
            }],
        }];
        let parts = plain.records(&Ground::Colour([0, 0, 0]), entries, 1, None, false);
        assert_eq!(kinds(&parts)[1].0, LAYER);
    }
    #[test]
    fn a_ring_goes_to_the_engine_once_and_each_value_as_its_share_lit() {
        let side = 6usize;
        let groove = Rc::new(Image::blank(Mode::RGBA, side, side));
        let mut lit_picture = Image::blank(Mode::RGBA, side, side);
        lit_picture.as_bytes_mut().iter_mut().for_each(|v| *v = 200);
        let lit = Rc::new(lit_picture);
        let empty = Image::blank(Mode::RGBA, 0, 0);
        let ring = |frac: f64| RingLayer {
            groove: Rc::clone(&groove),
            lit: Rc::clone(&lit),
            frac,
            w: 4.0,
            thickness: 1.0,
            start: 135.0,
            end: 405.0,
            stroke: 2,
            halo: 1.5,
            colour: [10, 20, 30, 255],
        };
        let entry = |key: usize, frac: f64| {
            vec![Entry::New {
                key,
                keep: Rc::new(key) as Rc<dyn Any>,
                layers: vec![Layer {
                    image: &empty,
                    x: -3,
                    y: 7,
                    how: How::Over,
                    cut: None,
                    left_out: Some((side, side)),
                    ring: Some(Rc::new(ring(frac))),
                    bar: None,
                    laid: None,
                }],
            }]
        };
        let mut sender = SceneSender::with(true, true).with_rings(true);
        let ground = Ground::Colour([0, 0, 0]);
        let first = sender.records(&ground, entry(1, 0.25), 0, None, false);
        let kinds_of =
            |parts: &[Vec<u8>]| -> Vec<u8> { kinds(parts).iter().map(|k| k.0).collect() };
        assert_eq!(kinds_of(&first), [GROUND, RING, RING_LAYER, SCENE]);
        // (the ring as the engine reads it, wire.rs's kind 12: its side, its stroke, five
        // doubles, the colour and four bytes, then the groove and the lit sweep)
        let at = first
            .iter()
            .position(|p| p.len() >= 16 && p[4] == RING)
            .unwrap();
        let record = &first[at];
        let word = |p: &[u8], i: usize| u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
        assert_eq!(word(record, 12) as usize, 56 + 2 * side * side * 4);
        let body = &record[16..];
        assert_eq!(body.len(), 56);
        assert_eq!(word(body, 0), side as u32);
        assert_eq!(word(body, 4), 2);
        let f = |i: usize| f64::from_le_bytes(body[i..i + 8].try_into().unwrap());
        assert_eq!(
            [f(8), f(16), f(24), f(32), f(40)],
            [4.0, 1.0, 135.0, 405.0, 1.5]
        );
        assert_eq!(&body[48..56], &[10, 20, 30, 255, 0, 0, 0, 0]);
        assert_eq!(first[at + 1], groove.as_bytes());
        assert_eq!(first[at + 2], lit.as_bytes());
        // (a layer of it: the ring's number, x, y, nothing, the share lit)
        let layer = first
            .iter()
            .find(|p| p.len() >= 16 && p[4] == RING_LAYER)
            .unwrap();
        assert_eq!(word(layer, 12), 24);
        assert_eq!(word(&layer[16..], 0), word(record, 8));
        assert_eq!(i32::from_le_bytes(layer[20..24].try_into().unwrap()), -3);
        assert_eq!(i32::from_le_bytes(layer[24..28].try_into().unwrap()), 7);
        assert_eq!(f64::from_le_bytes(layer[32..40].try_into().unwrap()), 0.25);
        // another value of the same ring: a layer of it alone
        let next = sender.records(&ground, entry(2, 0.5), 1, None, false);
        assert_eq!(kinds_of(&next), [RING_LAYER, SCENE]);
        // a frame without it forgets it: it goes again with the next that has it
        sender.records(&ground, vec![], 2, None, false);
        let again = sender.records(&ground, entry(3, 0.75), 3, None, false);
        assert_eq!(kinds_of(&again), [RING, RING_LAYER, SCENE]);
        // an engine that makes no rings takes no ring (its pixels come from the app)
        let mut plain = SceneSender::with(true, true);
        let parts = plain.records(&ground, entry(4, 0.5), 0, None, false);
        assert!(!kinds_of(&parts).contains(&RING));
    }

    /// A bar of `length` x `thick` with its pill in parts as render/lit.py's _bar_base cuts
    /// them, and a glow where `glow`.
    fn bar_base(glow: bool) -> BarBase {
        let (length, thick, pad, core) = (10usize, 4usize, 2usize, 3usize);
        let side = pad + core + 4;
        let high = core + 2 * pad;
        let mut canvas = Image::blank(Mode::RGBA, length + 2 * pad, thick + 2 * pad);
        canvas.as_bytes_mut().iter_mut().for_each(|v| *v = 7);
        BarBase {
            canvas,
            left: vec![1; high * side],
            middle: vec![2; high],
            right: vec![3; high * side],
            side,
            short: (1..2 * (side - pad))
                .map(|k| vec![4; high * (k + 2 * pad)])
                .collect(),
            shape: BarShape {
                length,
                thick,
                pad,
                core,
                offset: 1,
                upright: true,
                reverse: false,
                segments: 3,
                halo: 4.5,
            },
            glow: glow.then_some(BarGlow {
                bar: (40, -5),
                area: (30, -15, 30, 24),
                scale: 2,
                radius: 6.0,
                strength: 0.5,
                rise: 30.0,
                tail: 0.187,
                steps: std::array::from_fn(|i| (i as f64 / 10.0, i as f64 / 20.0)),
            }),
        }
    }

    #[test]
    fn a_bar_goes_to_the_engine_once_and_each_value_as_its_spans_with_its_glow() {
        let base = Rc::new(bar_base(true));
        assert!(base.fits());
        let empty = Image::blank(Mode::RGBA, 0, 0);
        let bar = |spans: Vec<(f64, f64)>, glow: bool| BarLayer {
            base: Rc::clone(&base),
            spans,
            colour: [10, 20, 30, 255],
            to: glow.then_some([200, 100, 50, 255]),
            glow,
        };
        let entry = |key: usize, layer: BarLayer| {
            vec![Entry::New {
                key,
                keep: Rc::new(key) as Rc<dyn Any>,
                layers: vec![Layer {
                    image: &empty,
                    x: 38,
                    y: -7,
                    how: How::Over,
                    cut: None,
                    left_out: Some((8, 14)),
                    ring: None,
                    bar: Some(Rc::new(layer)),
                    laid: None,
                }],
            }]
        };
        let kinds_of =
            |parts: &[Vec<u8>]| -> Vec<u8> { kinds(parts).iter().map(|k| k.0).collect() };
        let mut sender = SceneSender::with(true, true).with_bars(true);
        let ground = Ground::Colour([0, 0, 0]);
        let lit = vec![(0.0, 3.5), (4.0, 7.25)];
        let first = sender.records(&ground, entry(1, bar(lit.clone(), true)), 0, None, false);
        assert_eq!(kinds_of(&first), [GROUND, BAR, BAR_LAYER, SCENE]);
        // (the bar as the engine reads it, wire.rs's kind 21: its head of 224 bytes, then the
        // groove on its canvas and the pill's parts)
        let at = first
            .iter()
            .position(|p| p.len() >= 16 && p[4] == BAR)
            .unwrap();
        let word = |p: &[u8], i: usize| u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
        let int = |p: &[u8], i: usize| i32::from_le_bytes(p[i..i + 4].try_into().unwrap());
        let float = |p: &[u8], i: usize| f64::from_le_bytes(p[i..i + 8].try_into().unwrap());
        let body: Vec<u8> = first[at + 1..at + 6 + base.short.len()].concat();
        assert_eq!(word(&first[at], 12) as usize, body.len());
        let head = &first[at + 1];
        assert_eq!(head.len(), 224);
        let fields: Vec<u32> = (0..11).map(|k| word(head, 4 * k)).collect();
        assert_eq!(fields, [10, 4, 2, 3, 1, 1, 3, 9, 9, 13, 2]);
        assert_eq!(
            [int(head, 44), int(head, 48), int(head, 52), int(head, 56)],
            [40, -5, 30, -15]
        );
        assert_eq!((word(head, 60), word(head, 64)), (30, 24));
        assert_eq!(
            [72, 80, 88, 96, 104].map(|i| float(head, i)),
            [4.5, 6.0, 0.5, 30.0, 0.187]
        );
        assert_eq!((float(head, 112 + 8), float(head, 168 + 8)), (0.1, 0.05));
        assert_eq!(first[at + 2], base.canvas.as_bytes());
        assert_eq!(
            (first[at + 3][0], first[at + 4][0], first[at + 5][0]),
            (1, 2, 3)
        );
        // (a layer of it: the bar's number, x, y, its glow's number, the colours, the spans)
        let layer = first
            .iter()
            .find(|p| p.len() >= 16 && p[4] == BAR_LAYER)
            .unwrap();
        assert_eq!(word(layer, 12) as usize, 32 + 16 * lit.len());
        let more = &layer[16..];
        assert_eq!(word(more, 0), word(&first[at], 8));
        assert_eq!((int(more, 4), int(more, 8)), (38, -7));
        let glow = word(more, 12);
        assert_ne!(glow, 0);
        assert_eq!(&more[16..24], &[10, 20, 30, 255, 200, 100, 50, 255]);
        assert_eq!((word(more, 24), word(more, 28)), (1, 2));
        assert_eq!([float(more, 32), float(more, 40)], [0.0, 3.5]);
        assert_eq!([float(more, 48), float(more, 56)], [4.0, 7.25]);
        // the frame lays the bar and then its glow
        let scene = first.last().unwrap();
        assert_eq!(word(scene, 12), 2);
        assert_eq!((word(scene, 28), word(scene, 32)), (word(layer, 8), glow));
        // another value of the same bar, unlit: a layer of it alone, without a glow
        let next = sender.records(&ground, entry(2, bar(vec![], false)), 1, None, false);
        assert_eq!(kinds_of(&next), [BAR_LAYER, SCENE]);
        assert_eq!(word(&next[0][16..], 12), 0);
        assert_eq!(word(next.last().unwrap(), 12), 1);
        // the piece known: its layers again, the bar kept for it
        let known = sender.records(&ground, vec![Entry::Known(2)], 2, None, false);
        assert_eq!(kinds_of(&known), [SCENE]);
        let after = sender.records(&ground, entry(3, bar(lit.clone(), true)), 3, None, false);
        assert_eq!(kinds_of(&after), [BAR_LAYER, SCENE]);
        // a frame without it forgets it: it goes again with the next that has it
        sender.records(&ground, vec![], 4, None, false);
        let again = sender.records(&ground, entry(4, bar(lit.clone(), true)), 5, None, false);
        assert_eq!(kinds_of(&again), [BAR, BAR_LAYER, SCENE]);
        // an engine that makes no bars takes no bar (its pixels come from the app)
        let mut plain = SceneSender::with(true, true);
        let parts = plain.records(&ground, entry(5, bar(lit, true)), 0, None, false);
        assert!(!kinds_of(&parts).contains(&BAR));
    }

    #[test]
    fn a_bar_the_engine_would_refuse_is_not_one_it_takes() {
        let base = bar_base(false);
        assert!(base.fits());
        let bar = |spans: Vec<(f64, f64)>, glow: bool| BarLayer {
            base: Rc::new(bar_base(false)),
            spans,
            colour: [1, 2, 3, 4],
            to: None,
            glow,
        };
        assert!(bar(vec![(0.0, 2.0)], false).fits());
        // (a glow where its base has none; spans it does not know)
        assert!(!bar(vec![(0.0, 2.0)], true).fits());
        for span in [
            (2.0, 1.0),
            (f64::NAN, 1.0),
            (0.0, f64::INFINITY),
            (-2e6, 0.0),
            (0.0, 1e6),
        ] {
            assert!(!bar(vec![span], false).fits(), "{span:?}");
        }
        assert!(!bar(vec![(0.0, 1.0); NATIVE_SPANS + 1], false).fits());
        // (parts not of its sizes, a light thicker than the bar, a halo of none)
        let mut short = bar_base(false);
        short.short.pop();
        short.short.pop();
        assert!(!short.fits());
        let mut thick = bar_base(false);
        thick.shape.core = 5;
        assert!(!thick.fits());
        let mut soft = bar_base(false);
        soft.shape.halo = 0.0;
        assert!(!soft.fits());
        let mut far = bar_base(true);
        if let Some(glow) = far.glow.as_mut() {
            glow.area.0 = 1 << 40;
        }
        assert!(!far.fits());
    }

    struct Numbers(Vec<f32>);

    impl Planes for Numbers {
        fn numbers(&self) -> &[f32] {
            &self.0
        }
    }

    fn rotor(look: &str) -> Rc<RotorPlanes> {
        Rc::new(RotorPlanes {
            look: look.into(),
            k: 3,
            positions: 2,
            layers: 5,
            shading: [0.35, 0.65, 0.7, 0.3, 0.55],
            planes: std::sync::Arc::new(Numbers((0..90).map(|v| v as f32 / 90.0).collect())),
        })
    }

    fn blades(rotor: &Rc<RotorPlanes>, phase: usize, dim: bool) -> Rc<MadePicture> {
        Rc::new(MadePicture {
            side: 3,
            recipe: Recipe::Blades {
                rotor: Rc::clone(rotor),
                phase,
                colour: [10, 20, 30],
                second: [40, 50, 60],
                blend: 0.25,
                dim: dim.then(|| (0..=255).collect()),
            },
        })
    }

    #[test]
    fn a_fan_goes_as_what_the_engine_makes_it_of_its_rotor_once_its_positions_kept() {
        let mut sender = SceneSender::with(true, true).with_fans(true);
        let r = rotor("noctua-g2");
        let ring = Rc::new(MadePicture {
            side: 8,
            recipe: Recipe::Ring(FanRing {
                canvas: 8,
                colour: [1, 2, 3],
                arc: 2,
                bounds: [1, 1, 22, 22],
                width: 4,
                angles: (-90.0, 30.0),
                halo: 1.5,
                groove: 0.22,
                white: 0.75,
                share: 1.45,
            }),
        });
        let empty = Image::blank(Mode::RGBA, 0, 0);
        let fan = |parts: Vec<(Rc<MadePicture>, i64, i64)>, kept: Vec<Rc<MadePicture>>| {
            let piece: Rc<dyn Any> = Rc::new(0u8);
            let key = Rc::as_ptr(&piece) as *const () as usize;
            let laid = Rc::new(LaidLayer {
                w: 8,
                h: 8,
                parts,
                kept,
            });
            (key, piece, laid)
        };
        fn entry<'a>(
            key: usize,
            keep: Rc<dyn Any>,
            laid: &Rc<LaidLayer>,
            image: &'a Image,
        ) -> Entry<'a> {
            Entry::New {
                key,
                keep,
                layers: vec![Layer {
                    image,
                    x: 5,
                    y: 6,
                    how: How::Over,
                    cut: None,
                    left_out: Some((8, 8)),
                    ring: None,
                    bar: None,
                    laid: Some(Rc::clone(laid)),
                }],
            }
        }
        // the first frame: the ring, the rotor, its position, the layer laid of them
        let first = blades(&r, 0, false);
        let (k1, p1, l1) = fan(
            vec![(Rc::clone(&ring), 0, 0), (Rc::clone(&first), 2, 2)],
            vec![],
        );
        let parts = sender.records(
            &Ground::Colour([0; 3]),
            vec![entry(k1, p1, &l1, &empty)],
            1,
            None,
            false,
        );
        let got = kinds(&parts);
        assert_eq!(got[1], (FAN_RING, 1, 52 + 1024));
        assert_eq!(got[2], (ROTOR, 2, 32 + 90 * 4));
        assert_eq!(got[3], (BLADES, 3, 20));
        assert_eq!(got[4], (LAID, 4, 24 + 2 * 12));
        // (the rotor's head and its numbers; the blades of it; the layer's parts)
        let head = &parts[2][16..48];
        let u = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        assert_eq!((u(head, 0), u(head, 4), u(head, 8)), (3, 2, 5));
        assert_eq!(f32::from_le_bytes(head[12..16].try_into().unwrap()), 0.35);
        assert_eq!(parts[3].len(), 90 * 4);
        let blades_record = &parts[4][16..];
        assert_eq!((u(blades_record, 0), u(blades_record, 4)), (2, 0));
        assert_eq!(&blades_record[8..16], &[10, 20, 30, 40, 50, 60, 0, 0]);
        assert_eq!(
            f32::from_le_bytes(blades_record[16..20].try_into().unwrap()),
            0.25
        );
        let body = &parts[5][16..];
        assert_eq!(
            (u(body, 0), u(body, 4), u(body, 8), u(body, 12)),
            (5, 6, 8, 8)
        );
        assert_eq!((u(body, 16), u(body, 20)), (2, 0));
        assert_eq!((u(body, 24), u(body, 36), u(body, 40)), (1, 3, 2));
        // the next: the ring as it was, the rotor further on (dimmed): no rotor again, the
        // position before kept, one never made not sent for it
        let second = blades(&r, 1, true);
        let never = blades(&r, 0, true);
        let (k2, p2, l2) = fan(
            vec![(Rc::clone(&ring), 0, 0), (Rc::clone(&second), 2, 2)],
            vec![Rc::clone(&first), Rc::clone(&never)],
        );
        let parts = sender.records(
            &Ground::Colour([0; 3]),
            vec![entry(k2, p2, &l2, &empty)],
            2,
            None,
            false,
        );
        let got = kinds(&parts);
        assert_eq!(got[0], (BLADES, 5, 20 + 256));
        assert_eq!(got[1], (LAID, 6, 24 + 2 * 12 + 4));
        let body = &parts[1][16..];
        assert_eq!((u(body, 16), u(body, 20)), (2, 1));
        assert_eq!((u(body, 24), u(body, 36), u(body, 48)), (1, 5, 3));
        assert_eq!(got[2].0, SCENE);
        // the one after: the position kept comes back, laid, not made again
        let (k3, p3, l3) = fan(
            vec![(Rc::clone(&ring), 0, 0), (Rc::clone(&first), 2, 2)],
            vec![Rc::clone(&second)],
        );
        let parts = sender.records(
            &Ground::Colour([0; 3]),
            vec![entry(k3, p3, &l3, &empty)],
            3,
            None,
            false,
        );
        let got = kinds(&parts);
        assert_eq!(got[0], (LAID, 7, 24 + 2 * 12 + 4));
        assert_eq!(got[1].0, SCENE);
        // the engine keeps the MOST_ROTORS used last: a ninth sends the first again
        for n in 0..MOST_ROTORS {
            let other = rotor(&format!("look {n}"));
            let (k, p, l) = fan(vec![(blades(&other, 0, false), 0, 0)], vec![]);
            sender.records(
                &Ground::Colour([0; 3]),
                vec![entry(k, p, &l, &empty)],
                4,
                None,
                false,
            );
        }
        let (k4, p4, l4) = fan(vec![(blades(&r, 1, false), 0, 0)], vec![]);
        let parts = sender.records(
            &Ground::Colour([0; 3]),
            vec![entry(k4, p4, &l4, &empty)],
            5,
            None,
            false,
        );
        assert_eq!(kinds(&parts)[0].0, ROTOR);
        // an engine that makes no fans is sent none
        let mut plain = SceneSender::with(true, true);
        let (k5, p5, l5) = fan(vec![(blades(&r, 1, false), 0, 0)], vec![]);
        let parts = plain.records(
            &Ground::Colour([0; 3]),
            vec![entry(k5, p5, &l5, &empty)],
            1,
            None,
            false,
        );
        assert!(kinds(&parts)
            .iter()
            .all(|k| ![LAID, ROTOR, BLADES].contains(&k.0)));
    }
}

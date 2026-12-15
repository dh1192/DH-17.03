//! What plugins draw (render/renderer.py `_draw_plugin`, `_screen_image`): widget types and
//! screens of installed plugins, which are Python code. The app gives the renderer a [`Plugins`]
//! that has them drawn (its plugin host, plugins/drawing.py); without one, a frame that holds
//! either is not made here. A widget type's piece comes as the plugin drew it: the renderer
//! gives it the widget's effects, as its own widgets'.

use std::rc::Rc;

use lp_pixels::Image;
use lp_py::Dict;

use crate::piece::Piece;
use crate::snapshot::Snapshot;

/// What a plugin's drawing is told of the frame, beyond the readings (RenderContext's fps,
/// continuous, and the readings' timing its progress is made from).
#[derive(Clone)]
pub struct Frame {
    pub now: f64,
    pub fps: f64,
    pub continuous: bool,
    /// when the last reading came and the seconds to the next (Renderer.sample, as the main
    /// loop sets it): the plugin host makes context.progress(now) of it, (now - at) / interval
    /// held to 0..1, for whatever `now` (and delay) a plugin asks it with
    pub sample: (f64, f64),
    /// the frame the panel showed last (context.shown), and the toast on show with its age
    /// (context.toast)
    pub shown: Option<Rc<Image>>,
    pub toast: Option<(Rc<crate::overlays::Toast>, f64)>,
}

/// A plugin's drawing: its piece or picture, and whether it asks for the next frame at full
/// rate (context.keep_moving, a screen's `moving`).
pub struct Drawing<T> {
    pub made: Option<T>,
    pub moving: bool,
    /// what the drawing warned of (the renderer's warnings)
    pub warnings: Vec<String>,
}

pub trait Plugins {
    /// The piece a plugin's widget type draws of `widget`, without the widget's effects (the
    /// renderer applies them, as `_cached` does); None where it draws nothing, or no plugin has
    /// the type (the theme loader has warned). Err: it failed (the widget is left out, with a
    /// warning). (the same piece as the frame before, the same Rc: its effects are not applied
    /// again)
    fn widget(
        &self,
        widget: &Dict,
        snapshot: &Snapshot,
        frame: &Frame,
    ) -> Result<Drawing<Rc<Piece>>, String>;

    /// The picture of the theme's screen (theme.screen), RGB or RGBA; None where no plugin has
    /// it or it failed to start. Err: it failed this frame.
    /// (the same picture as the frame before, the same Rc: its piece is not made again)
    fn screen(&self, snapshot: &Snapshot, frame: &Frame) -> Result<Drawing<Rc<Image>>, String>;

    /// A plugin's transition `name` with `params`, made for this renderer's theme: None where
    /// no plugin has it; Err where it failed to start.
    fn transition(&self, _name: &str, _params: &Dict) -> Option<Result<Started, String>> {
        None
    }

    /// A plugin's toast style `name` with its `options`, for this renderer's theme: None where
    /// no plugin has it; Err where it failed to start.
    fn toast_style(
        &self,
        _name: &str,
        _options: &Dict,
        _anchor: &str,
    ) -> Option<Result<Box<dyn PluginToastStyle>, String>> {
        None
    }

    /// Which of the drawings this is (a toast style that goes on is bound to it).
    fn handle(&self) -> i64 {
        0
    }

    /// A frame begins: what it is told of (the frame shown, the toast on show), for all the
    /// plugin parts drawn for this renderer.
    fn begin(&self, _frame: &Frame) {}

    /// What this drawing keeps of the frame, for a toast style that goes on with it.
    fn seen(&self) -> Option<Rc<dyn std::any::Any>> {
        None
    }

    /// The toast kinds the theme's screen shows itself (Screen.suppresses): the toasts leave
    /// them out, as the kinds the theme's widgets show.
    fn suppresses(&self) -> Vec<String> {
        Vec::new()
    }

    /// Whether something of a plugin draws into each of the theme's frames (its screen, a
    /// plugin's widget type), which then needs its pixels here (context.shown). Where plugins
    /// bring only a transition or a toast style, nothing does: those draw while one plays or
    /// a toast shows, and such a frame needs its pixels for that already.
    fn draws(&self) -> bool {
        true
    }

    /// Whether the theme's screen is prepared: its `prepare()`, which the plugin host runs on a
    /// thread of its own as the drawing opens, is done (or there is none). A switch to the
    /// theme waits for it a while, the theme before going on meanwhile.
    fn prepared(&self) -> bool {
        true
    }
}

/// What a plugin's transition says of itself (Transition's duration, switch, toasts and
/// from_shown).
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionInfo {
    pub duration: f64,
    pub switch: String,
    pub toasts: String,
    pub from_shown: bool,
}

/// A plugin's transition, playing.
pub trait PluginTransition {
    /// frame(old, new, t): the frame it shows `t` of the way (RGB, the frames' size).
    fn frame(&mut self, old: &Image, new: &Image, t: f64) -> Result<Image, String>;

    /// on_switch(theme, mode, mode_changed): what a switch does while it plays.
    fn on_switch(
        &mut self,
        theme: &str,
        mode: Option<&str>,
        mode_changed: bool,
    ) -> Result<String, String>;
}

/// A started plugin transition: what it says of itself, and it.
pub type Started = (TransitionInfo, Box<dyn PluginTransition>);

/// A plugin's toast style (ToastStyle), started for a theme.
pub trait PluginToastStyle {
    /// draw(frame, toast, age, previous): the frame with the toast on it.
    fn draw(
        &self,
        frame: &Image,
        toast: &crate::overlays::Toast,
        age: f64,
        previous: Option<(&crate::overlays::Toast, f64)>,
    ) -> Result<Image, String>;

    /// lifetime(toast, previous): seconds from its arrival until the toast is gone.
    fn lifetime(
        &self,
        toast: &crate::overlays::Toast,
        previous: Option<(&crate::overlays::Toast, f64)>,
    ) -> Result<f64, String>;

    /// hold_s(toast, theme_seconds): how long a toast without its own seconds holds.
    fn hold_s(&self, toast: &crate::overlays::Toast, theme_seconds: f64) -> Result<f64, String>;

    /// The time a toast takes to leave after its hold time (leave_s).
    fn leave_s(&self) -> f64;

    /// The style goes on with a new theme (the same style and options at the same size): its
    /// context becomes that theme's, from what draws its plugins.
    fn rebind(&self, plugins: &dyn Plugins, anchor: &str);

    /// Whether it lays its toast as one picture through its alpha (it has `layer`): then
    /// `layer` is asked instead of `draw`, and the picture is laid as the built-in card's.
    fn lays(&self) -> bool {
        false
    }

    /// layer(size, toast, age, previous): the toast's picture (RGBA, with the alpha it is laid
    /// through) and where it goes on a frame of `size`; None while nothing shows. The same Rc
    /// while it gives the same picture.
    fn layer(
        &self,
        _size: (i64, i64),
        _toast: &crate::overlays::Toast,
        _age: f64,
        _previous: Option<(&crate::overlays::Toast, f64)>,
    ) -> Result<Option<(Rc<Image>, i64, i64)>, String> {
        Ok(None)
    }
}

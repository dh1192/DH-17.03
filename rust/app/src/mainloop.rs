//! The panel's loop (app.py's MainLoop, as far as this build has it): config.toml followed as
//! it changes, the theme that is due (the screens in turn, the one config.toml names, the
//! panel's own) in its version for the panel and dressed as the person chose, the readings
//! taken at the theme's pace, a frame drawn of them and shown, at the frame rate while
//! something moves and at rest otherwise. What the services ask of it through their host: a
//! theme of theirs, a mode (with its page and frame rate), messages, the transition of a
//! switch; and the pages it switches to by itself (music, the PC at rest).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, UNIX_EPOCH};

use indexmap::IndexMap;
use lp_config::sequence::Rotation;
use lp_config::Config;
use lp_devices::base::clockwise;
use lp_devices::models::{find_model, PanelModel};
use lp_pixels::{Filter, Image};
use lp_py::Value;
use lp_render::alarm::AlarmEdge;
use lp_render::overlays::{ToastLayer, TOAST_PIECE};
use lp_render::renderer::Drawing;
use lp_render::{Moment, Options, Renderer, Snapshot};
use lp_services::host::{Delivery, Event, PluginHost, LEFT_OUT, NO_PANEL, OFF_IN_THEME};
use lp_theme::versions::{self, Places};
use lp_theme::{Env, Theme};

use crate::beside::More;
use crate::company::Company;
use crate::display::{Display, Failed};
use crate::home::Home;
use crate::modes::{self, PageSwitch};
use crate::sensors::{Hub, View};
use crate::switch::{self, Blend};

/// a panel that is missing or gone is tried again after so long, longer each time (_Link)
const BACKOFF_S: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 30.0];
/// ... and one that restarts to clear its hung decoder, after so long
const RESTART_RETRY_S: f64 = 1.0;
/// while a panel stays away, so many further reasons are written to the log (each try's where
/// it is another than the last said): a reason that changes with every try must not fill it
const MORE_REASONS: u32 = 5;

/// What a failed try of the panel writes to the log. The first of a run says that it is tried
/// again in the background. A later try says its reason only where it is another than the one
/// last `said`, and only `MORE_REASONS` times in a run (`more` counts them): a panel that
/// stopped answering and does not come back shows in the log what each new try met (issue 54
/// on GitHub: a MAJESTY that hung, and nothing after the first line), and one that is simply
/// not plugged in is one line, as before.
fn failure_line(failures: u32, why: &str, said: &str, more: u32) -> Option<String> {
    if failures == 0 {
        Some(format!(
            "panel not available: {why} (retrying in the background)"
        ))
    } else if why != said && more < MORE_REASONS {
        Some(format!("panel still not available: {why}"))
    } else {
        None
    }
}

/// Whether a change of config.toml's `[device]` from `was` to `now` opens the panel again: any
/// but one of the brightness alone, as it is at day, at night and while you are away. That
/// reaches the open panel as the loop sets the brightness each round, which every driver takes
/// while it is open (issue #81: a MAJESTY 9.16" closed and opened again for it was left dark).
fn opens_again(was: &lp_config::DeviceConfig, now: &lp_config::DeviceConfig) -> bool {
    let unlit = |device: &lp_config::DeviceConfig| lp_config::DeviceConfig {
        brightness: 0,
        night: false,
        night_from: String::new(),
        night_to: String::new(),
        night_brightness: 0,
        dark_when_away: false,
        away_brightness: 0,
        ..device.clone()
    };
    was != now && unlit(was) != unlit(now)
}

/// config.toml is looked at this often
const WATCH_S: f64 = 1.0;
/// a switch waits this long at most for the new theme's screen to prepare (app.py's
/// _Warmup.LIMIT_S), the theme before going on meanwhile
const PREPARE_S: f64 = 2.0;
/// a video panel's frame rate while a game runs, where [modes.game] names none
const GAME_STREAM_FPS: i64 = 24;
/// the notices service's reading: a sensor is at its critical limit
const ALARM: &str = "alarm";
/// a companion that is away a moment (a reconnect) keeps the first panel's pair versions
const PAIR_HOLD_S: f64 = 10.0;
/// the frame on the panel is kept for the live picture this long after it was last asked for
pub const LIVE_HOLD_S: f64 = 10.0;
/// a panel beside the first takes its readings this long after the first panel took them, so
/// that a value glides on both at once
const IN_STEP_S: f64 = 0.1;
/// how much sooner than due a frame still takes the readings
const SAMPLE_SLACK_S: f64 = 1e-6;

/// What `notify` is told of a message, kept where any thread may ask: whether the panel is
/// connected, the kinds the theme switches off and those the screen shows itself.
#[derive(Default)]
struct Judged {
    connected: bool,
    off: HashSet<String>,
    left_out: HashSet<String>,
}

/// What the loop does now (app.py's RunStatus, as far as this build has it).
#[derive(Clone, Debug, Default)]
pub struct RunStatus {
    /// "starting", "waiting" (for the panel) or "showing"
    pub state: &'static str,
    /// the theme on show
    pub theme: String,
    pub frames: u64,
    /// which run of the loop this is, counted from 1 (0: none runs)
    pub run: u64,
    /// the size of the panel's frames
    pub size: Option<(i64, i64)>,
    /// where the screens in turn stand: the step, its theme and the seconds left of it
    pub sequence: Option<(usize, String, f64)>,
    /// why the panel is not available ("waiting"), or why a panel beside the first stopped
    /// ("error")
    pub detail: String,
    /// where frames go: a panel, or a PNG file
    pub target: String,
    /// whether they go to a panel (not to a PNG file): the panel is there and takes them
    pub on_panel: bool,
    /// the panel's model, set or reported ("": not known yet)
    pub model: String,
    /// the mode a service set (a game, music)
    pub mode: Option<String>,
    /// what a config.toml without a theme shows on this panel
    pub default_theme: String,
    /// a theme config.toml names that cannot be shown (removed, or of a plugin that is not
    /// there): the panel shows its own instead until another is chosen
    pub missing_theme: String,
    /// what is wrong with `missing_theme` where it is there and cannot be loaded (an error in
    /// its theme.json); empty for one that is not installed
    pub missing_why: String,
    /// the frame on the panel now, after transitions and messages, in the theme's orientation:
    /// kept while the live picture was asked for a moment ago (`live_asked`)
    pub shown: Option<Arc<Image>>,
    pub live_asked: Option<Instant>,
    /// the sensor sources the loop reads (the first panel's), for the app's pages
    pub hub: Option<Arc<Mutex<Hub>>>,
    /// the meter's numbers of the last seconds (None before the first second is over)
    pub stats: Option<lp_py::Dict>,
    /// the loops of the panels beside the first, by their place in `[[panels]]`
    pub more: IndexMap<usize, Arc<Mutex<RunStatus>>>,
}

/// the runs of the loop so far
static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What the loop was started with (the command line's).
#[derive(Clone, Debug, Default)]
pub struct Asked {
    /// config.toml (None: the settings folder's)
    pub config: Option<PathBuf>,
    /// a theme shown instead of config.toml's
    pub theme: Option<String>,
    /// readings made up instead of the computer's
    pub demo: bool,
    /// frames written to this PNG file instead of the configured panel
    pub output: Option<PathBuf>,
    /// so many frames, then the loop ends (None: until it is stopped)
    pub frames: Option<u64>,
    /// the port of the app's server (None: its usual one)
    pub port: Option<u16>,
    /// this driver instead of config.toml's `[device] driver` (`run --driver virtual`)
    pub driver: Option<String>,
    /// a clip's (`libre-panel clip`): none of this computer's readings, the clip adds its own
    pub clip: bool,
}

/// What a loop of a panel beside the first has of it: its place in `[[panels]]`, and the
/// first panel's status (the theme it shows, which a companion follows).
/// Why a panel's loop ends: Libre Panel quits, or the computer goes to sleep; the panel may
/// go dark then (`[device] dark_on_quit`, `dark_on_sleep`). A pause or a restart leaves it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ending {
    #[default]
    No,
    Quit,
    Sleep,
}

impl Ending {
    pub fn of(n: u8) -> Ending {
        match n {
            1 => Ending::Quit,
            2 => Ending::Sleep,
            _ => Ending::No,
        }
    }

    pub fn number(self) -> u8 {
        match self {
            Ending::No => 0,
            Ending::Quit => 1,
            Ending::Sleep => 2,
        }
    }
}

pub struct Beside {
    pub n: usize,
    pub first: Arc<Mutex<RunStatus>>,
}

/// _look: the theme whose look a panel beside the first takes (`same_look`): the one the
/// first panel shows, its folder (looked for once per theme; none where it is not found) and
/// when its theme.json last changed (a change saved in Design follows).
#[derive(Clone, Debug, PartialEq)]
struct Look {
    name: String,
    folder: Option<PathBuf>,
    stamp: Option<std::time::SystemTime>,
}

/// _Versions: the version of a theme a panel shows (versions::theme_for, pair_version,
/// unpaired_version: they look into the theme folders), looked up again after [`LOOK_S`]: a
/// panel's loop asks for it every frame, and each lookup asks the disk. A version installed
/// meanwhile is shown within [`LOOK_S`].
#[derive(Default)]
struct Versions {
    /// (the theme named, the orientation, the panel's size, paired): the version, and when
    known: HashMap<VersionAsked, (String, f64)>,
}

type VersionAsked = (String, String, Option<(i64, i64)>, bool);

impl Versions {
    /// How long a version looked up stands (s).
    const LOOK_S: f64 = 1.0;
    /// Names kept at most (a theme in turn, a page, a mode: each one name).
    const MOST: usize = 64;

    fn of(
        &mut self,
        named: &str,
        orientation: &str,
        size: Option<(i64, i64)>,
        paired: bool,
        now: f64,
        places: &Places,
    ) -> String {
        let key = (named.to_string(), orientation.to_string(), size, paired);
        if let Some((name, when)) = self.known.get(&key) {
            if (0.0..Self::LOOK_S).contains(&(now - when)) {
                return name.clone();
            }
        }
        let shown = versions::theme_for(named, orientation, size, places);
        let version = match paired {
            true => versions::pair_version(&shown, places),
            false => versions::unpaired_version(&shown, places),
        };
        let name = version.unwrap_or(shown);
        if self.known.len() >= Self::MOST {
            self.known.clear();
        }
        self.known.insert(key, (name.clone(), now));
        name
    }
}

pub struct MainLoop {
    home: Home,
    env: Env,
    places: Places,
    asked: Asked,
    config: Config,
    config_file: PathBuf,
    /// a panel beside the first: config.toml whole as it read it last for where the panels
    /// stand (arranged), with the file's stamp then (read again only once the file changed)
    full_config: std::cell::RefCell<Option<(i128, Config)>>,
    watched: f64,
    /// the sources' hub: the first panel's loop reads them, those beside it share it
    hub: Arc<Mutex<Hub>>,
    /// a panel beside the first: its own history of the shared readings
    view: Option<View>,
    beside: Option<Beside>,
    /// the TURZX panel on the USB bus while none is open (panel_model), and when it was looked
    /// for
    on_bus: std::cell::Cell<Option<(Instant, Option<&'static PanelModel>)>>,
    /// the first panel's: the loops of the panels beside it
    more: Option<More>,
    /// a clip's panels beside the first: their loops are the clip's, not threads of `more`
    clip_beside: Vec<Arc<Mutex<RunStatus>>>,
    /// when a companion was last seen showing beside the first panel
    paired_at: Option<f64>,
    /// frame rate, drawing time, data rate, the video link, faults; and what the drivers
    /// counted in this run
    meter: crate::meter::Meter,
    counted: crate::meter::Counted,
    panel: Option<Display>,
    /// how often the panel failed in a row, and when it is tried again
    failures: u32,
    retry_at: f64,
    /// the reason of a failed try last written to the log, and how many more of this run were
    said_why: String,
    said_more: u32,
    /// why the one frame asked for (`run --once`) could not be shown: the loop ends with it
    pub fatal: Option<String>,
    /// what is wrong with the theme that cannot be shown, where it is there (`instead`)
    missing_why: String,
    /// a panel was in use: one that is gone is waited for (`driver = "auto"`)
    had_panel: bool,
    renderer: Option<Renderer>,
    /// the renderer of a theme a switch goes to once its screen is prepared (a plugin's
    /// `prepare()`), its name and since when it waits
    preparing: Option<(String, f64, Renderer)>,
    /// the name of the theme the renderer draws
    shown: String,
    /// a theme that could not be shown, and why: not tried again until something changes
    refused: Option<(String, String)>,
    /// nothing can be shown: neither the theme that is due nor the panel's own in its place
    /// (not tried again until config.toml changes)
    dark: bool,
    /// the theme on show is drawn anew (config.toml changed, another panel): kept on show
    /// where the new one cannot be
    relook: bool,
    /// this panel's part of the picture across the panels (arrangement.rs), as the renderer
    /// was made with it, and when that was last looked at
    across: Option<crate::arrangement::Across>,
    across_watched: f64,
    /// a panel beside the first in its look (`same_look`): the theme the first panel shows
    look: Option<Look>,
    look_watched: f64,
    /// the theme on show and when its theme.json last changed, as it was read and looked at
    /// since: one written anew on disk (a community theme updated, a change saved) is drawn
    /// anew
    on_disk: Option<(String, Option<std::time::SystemTime>)>,
    on_disk_watched: f64,
    rotation: Rotation,
    /// the versions of themes looked up a moment ago (theme_name, every frame)
    versions: Versions,
    snapshot: Option<Snapshot>,
    next_sample: f64,
    brightness: Option<i64>,
    /// the day's sun at the weather's place, for a night from sunset to sunrise
    sun: crate::night::Kept,
    began: Instant,
    pub frames: u64,
    /// the services' host, and the services that run (the loop's own: stopped with it)
    host: Arc<PluginHost>,
    company: Arc<Company>,
    owns: bool,
    /// what the loop does now, for who asks from another thread
    status: Arc<Mutex<RunStatus>>,
    pages: PageSwitch,
    /// the readings asked of the sources: the theme's, the services' and the pages'
    wants: BTreeSet<String>,
    /// what the themes on show read, as the services' host was told
    theme_reads: BTreeSet<String>,
    /// what `theme_reads` and the wants were last worked out of (rewant)
    rewanted: Option<(u64, u64, u64)>,
    toasts: Option<ToastLayer>,
    /// how many of the renderer's warnings were logged (each is said once)
    warned: usize,
    judged: Arc<Mutex<Judged>>,
    alarm: AlarmEdge,
    /// a transition under way, and the mode it began in
    blend: Option<Blend>,
    /// a transition shown to see it (Settings → Transitions), while it goes on
    showing: Option<crate::transition_show::Show>,
    began_in: Option<String>,
    /// the plugin transitions' failures to say how to switch, said once each
    failed_switches: std::collections::HashSet<String>,
    /// the frame before toasts, and with them where one showed
    last_frame: Option<Rc<Image>>,
    /// the frame shown last where it went as its layers (its pixels made only when a
    /// transition starts from it)
    last_scene: Option<lp_render::scene::SceneFrame>,
    /// frames of layers the engine composed as here (LP_SCENE_CHECK), and those it did not
    scenes_same: u64,
    scenes_apart: u64,
    shown_frame: Option<Rc<Image>>,
    /// the scene of the config.toml read before the last (a scene's change goes over all the
    /// panels as one: Python's `before`)
    scene_before: String,
    /// the renderer and its count of frames of the frame the panel showed last, where that
    /// was the theme's frame as drawn (no transition, message, edge or picture over it): the
    /// next such frame of that renderer differs from it only where the renderer says
    shown_drawn: Option<(u64, u64)>,
    /// what the app's Player plays here (player.rs), drawn instead of the theme
    player: crate::player::Screen,
    playing: bool,
    /// the screen shown here as a monitor (mirror.rs) ...
    mirror: crate::mirror::Screen,
    /// ... instead of the theme
    mirrored: bool,
    /// the host's switches seen, the occasion of the theme on show, and whether it is a step
    /// of the screens in turn
    switches: u64,
    occasion: &'static str,
    in_sequence: bool,
    /// the step of the screens in turn the theme was last taken from
    sequence_at: Option<(usize, String, f64)>,
    /// the seconds of a step of the screens in turn, in seconds (a clip's are tenths)
    sequence_unit: f64,
    /// counts the transitions (each breaks its old frame anew)
    blends: u64,
    connected: bool,
}

fn say(message: &str) {
    crate::logs::say("libre_panel.app", message);
}

/// For the test of what happens when the loop has a bug: where LP_BUG_AT_FRAME names a frame,
/// the loop fails at it, once in this process. (The environment is asked once, not each frame.)
fn bug_for_the_test(frames: u64) {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let at = *AT.get_or_init(|| {
        let at = std::env::var_os("LP_BUG_AT_FRAME")?;
        at.to_str()?.parse::<u64>().ok()
    });
    if at == Some(frames) && !DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        panic!("a bug at frame {frames}, as LP_BUG_AT_FRAME asks for");
    }
}

/// _alarm: whether a sensor is at its critical limit (the notices service says).
fn alarm_in(snapshot: Option<&Snapshot>) -> bool {
    let alarm = snapshot.and_then(|snapshot| snapshot.readings.get(ALARM));
    alarm.is_some_and(|alarm| alarm.value.to_f64() == Some(1.0))
}

/// panel_config: for a panel beside the first, the config of `[[panels]]` at `n`.
pub fn panel_config(config: &Config, n: usize) -> Result<Config, String> {
    let gone = || format!("panels[{n}]: no longer in config.toml");
    match config.panels.get(n) {
        Some(panel) if panel.on => config.for_panel(n).ok_or_else(gone),
        _ => Err(gone()),
    }
}

/// how long the panel found on the USB bus counts before it is looked for again
const BUS_LOOK_S: u64 = 5;

/// a transition over all the panels as one (render/canvas.rs) begins on each this long after
/// the change: each notices it in its own time, and warms its theme first
const SWEEP_LEAD_S: f64 = 0.8;
/// what all the panels change for at once, besides a scene: a game, music, the PC at rest
const TOGETHER: [&str; 3] = ["game", "media", "idle"];
/// a moment is kept this long after it, for the panels that come to it late
const MOMENT_KEEP_S: f64 = 5.0;
/// the moments the changes all the panels make at once begin (shared_moment)
#[allow(clippy::type_complexity)]
static MOMENTS: Mutex<Vec<((&'static str, bool), f64)>> = Mutex::new(Vec::new());

/// The canvas of the panel `index` of those standing at `rects` (millimetres, the first
/// panel's first; None for one whose size is not known): `{"own": [x, y, w, h], "whole":
/// [x, y, w, h]}`, around all of them that are known, and which of them this is and how many
/// there are ("panel", "panels": a morph's things fly between them); None for this one not
/// known, or for fewer than two known.
fn canvas_of(rects: &[Option<crate::arrangement::Rect>], index: usize) -> Option<Value> {
    let (own, whole, panels) = canvas_rects(rects, index)?;
    let rect = |(x, y, w, h): crate::arrangement::Rect| {
        Value::List([x, y, w, h].into_iter().map(Value::Float).collect())
    };
    let mut canvas = lp_py::Dict::default();
    canvas.insert("own".into(), rect(own));
    canvas.insert("whole".into(), rect(whole));
    canvas.insert("panel".into(), Value::int(index as i64));
    canvas.insert("panels".into(), Value::int(panels as i64));
    Some(Value::Dict(canvas))
}

/// The box of the panel `index` of those standing at `rects` and the canvas around all of
/// them that are known (millimetres), and how many those are; None for this one not known, or
/// for fewer than two known.
fn canvas_rects(
    rects: &[Option<crate::arrangement::Rect>],
    index: usize,
) -> Option<(crate::arrangement::Rect, crate::arrangement::Rect, usize)> {
    let own = rects.get(index).copied().flatten()?;
    let shown: Vec<_> = rects.iter().flatten().copied().collect();
    if shown.len() < 2 {
        return None;
    }
    let least = |of: fn(&crate::arrangement::Rect) -> f64| {
        shown.iter().map(of).fold(f64::INFINITY, f64::min)
    };
    let most = |of: fn(&crate::arrangement::Rect) -> f64| {
        shown.iter().map(of).fold(f64::NEG_INFINITY, f64::max)
    };
    let (left, top) = (least(|r| r.0), least(|r| r.1));
    let (right, bottom) = (most(|r| r.0 + r.2), most(|r| r.1 + r.3));
    Some((own, (left, top, right - left, bottom - top), shown.len()))
}

/// Now on the wall clock, in seconds since 1970.
fn wall_clock() -> f64 {
    lp_render::clock::wall()
}

/// _moment: when the change `key` (its occasion, and whether it leaves it) begins on every
/// panel, on the wall clock: the first panel's loop to come to it sets it, [`SWEEP_LEAD_S`]
/// from now, and those that come to it after take it.
fn shared_moment(key: (&'static str, bool)) -> f64 {
    let now = wall_clock();
    let Ok(mut moments) = MOMENTS.lock() else {
        return now + SWEEP_LEAD_S;
    };
    moments.retain(|(_, at)| *at >= now - MOMENT_KEEP_S);
    if let Some((_, at)) = moments.iter().find(|(known, _)| *known == key) {
        return *at;
    }
    moments.push((key, now + SWEEP_LEAD_S));
    now + SWEEP_LEAD_S
}

/// LP_SCENE_CHECK: each frame that goes as its layers compared with the engine's (a check while
/// measuring: it composes the frame here too).
fn scene_check() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LP_SCENE_CHECK").is_some_and(|v| !v.is_empty()))
}

/// The local time of now, and its fold.
pub(crate) fn moment() -> (Moment, bool) {
    // (where LP_NOW names a moment, the time of day stands still at it: crate::clock)
    let since = crate::clock::named().unwrap_or_else(lp_render::clock::wall);
    let utc = lp_py::zones::Zone::utc();
    let zone = lp_py::zones::local().unwrap_or(&utc);
    lp_py::zones::fromtimestamp(zone, since).unwrap_or((Moment::date(1970, 1, 1), false))
}

impl MainLoop {
    /// A loop with services of its own, which end with it.
    pub fn new(home: Home, asked: Asked) -> Result<MainLoop, String> {
        let company = Company::new(&home.settings);
        MainLoop::with(home, asked, company, true, Arc::default())
    }

    /// A loop in the `company` of the background app: its services go on when the loop ends
    /// (unless it `owns` them).
    pub fn with(
        home: Home,
        asked: Asked,
        company: Arc<Company>,
        owns: bool,
        status: Arc<Mutex<RunStatus>>,
    ) -> Result<MainLoop, String> {
        let config_file = asked.config.clone().unwrap_or_else(|| home.config_file());
        let config =
            lp_config::load_config(&config_file, lp_config::platform()).map_err(|e| e.msg)?;
        crate::player::follow_config(&config); // (the ffmpeg it names: the videos look for it)
        let host = Arc::clone(&company.host);
        if let Ok(mut status) = status.lock() {
            *status = RunStatus {
                state: "starting",
                run: RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
                ..RunStatus::default()
            };
        }
        // (a source nobody brings is noted by the hub, and said with its first readings)
        let mut hub = match asked.clip {
            true => Hub::bare(&config),
            false => Hub::of(&config, asked.demo).0,
        };
        hub.add(Box::new(crate::sensors::Services(Arc::clone(&host))));
        if !asked.clip {
            say(&format!("readings from: {}", hub.names().join(", ")));
        }
        let judged: Arc<Mutex<Judged>> = Arc::default();
        let asks = Arc::clone(&judged);
        host.set_judge(Some(Box::new(move |toast| {
            let Ok(judged) = asks.lock() else {
                return Delivery::held(NO_PANEL);
            };
            if !judged.connected {
                Delivery::held(NO_PANEL)
            } else if judged.off.contains(&toast.kind) {
                Delivery::held(OFF_IN_THEME)
            } else if judged.left_out.contains(&toast.kind) {
                Delivery::held(LEFT_OUT)
            } else {
                Delivery::shown()
            }
        })));
        let themes = home.places();
        host.set_themes(Some(Box::new(move |name| {
            versions::find_theme(name, &themes).is_ok()
        })));
        let hub = Arc::new(Mutex::new(hub));
        // (the panels beside the first: not for a look at a few frames or into a file)
        let more = (asked.frames.is_none() && asked.output.is_none()).then(|| {
            More::new(
                home.clone(),
                asked.clone(),
                Arc::clone(&company),
                Arc::clone(&hub),
                Arc::clone(&status),
            )
        });
        if let Ok(mut status) = status.lock() {
            status.hub = Some(Arc::clone(&hub));
        }
        let mut made = MainLoop::made(home, asked, config_file, config, hub, host, company, owns);
        made.status = status;
        made.judged = judged;
        made.more = more;
        made.speak();
        made.follow_services();
        Ok(made)
    }

    /// The loop of the panel beside the first at `[[panels]]` `n`, on the first panel's
    /// readings (`hub`), with no services of its own: of a mode the first panel is in (a game,
    /// music) it shows only a theme config.toml gives it for that.
    pub fn beside(
        home: Home,
        asked: Asked,
        company: Arc<Company>,
        hub: Arc<Mutex<Hub>>,
        beside: Beside,
        status: Arc<Mutex<RunStatus>>,
    ) -> Result<MainLoop, String> {
        let config_file = asked.config.clone().unwrap_or_else(|| home.config_file());
        let config =
            lp_config::load_config(&config_file, lp_config::platform()).map_err(|e| e.msg)?;
        let config = panel_config(&config, beside.n)?;
        if let Ok(mut status) = status.lock() {
            *status = RunStatus {
                state: "starting",
                ..RunStatus::default()
            };
        }
        let began = company.began;
        let host = PluginHost::new(Box::new(move || crate::company::since(began)));
        let asked = Asked {
            theme: None,
            output: None,
            ..asked
        };
        let mut made = MainLoop::made(home, asked, config_file, config, hub, host, company, false);
        made.status = status;
        made.view = Some(View::default());
        made.beside = Some(beside);
        Ok(made)
    }

    #[allow(clippy::too_many_arguments)]
    fn made(
        home: Home,
        asked: Asked,
        config_file: PathBuf,
        config: Config,
        hub: Arc<Mutex<Hub>>,
        host: Arc<PluginHost>,
        company: Arc<Company>,
        owns: bool,
    ) -> MainLoop {
        let began = company.began;
        let scene_before = config.scene.clone();
        MainLoop {
            on_bus: std::cell::Cell::new(None),
            env: Env {
                fonts_dir: home.fonts(),
            },
            places: home.places(),
            home,
            asked,
            config,
            config_file,
            full_config: std::cell::RefCell::new(None),
            watched: 0.0,
            hub,
            view: None,
            beside: None,
            more: None,
            clip_beside: Vec::new(),
            paired_at: None,
            meter: crate::meter::Meter::new(crate::company::since(began), &Default::default()),
            counted: Default::default(),
            panel: None,
            failures: 0,
            retry_at: 0.0,
            said_why: String::new(),
            said_more: 0,
            fatal: None,
            missing_why: String::new(),
            had_panel: false,
            renderer: None,
            preparing: None,
            shown: String::new(),
            refused: None,
            dark: false,
            relook: false,
            across: None,
            across_watched: f64::NEG_INFINITY,
            look: None,
            look_watched: f64::NEG_INFINITY,
            on_disk: None,
            on_disk_watched: f64::NEG_INFINITY,
            rotation: Rotation::default(),
            versions: Versions::default(),
            snapshot: None,
            next_sample: 0.0,
            brightness: None,
            sun: crate::night::Kept::default(),
            began,
            frames: 0,
            host,
            company,
            owns,
            status: Arc::default(),
            pages: PageSwitch::new(),
            wants: BTreeSet::new(),
            theme_reads: BTreeSet::new(),
            rewanted: None,
            toasts: None,
            warned: 0,
            judged: Arc::default(),
            alarm: AlarmEdge::new(),
            blend: None,
            showing: None,
            scene_before,
            began_in: None,
            failed_switches: std::collections::HashSet::new(),
            last_frame: None,
            last_scene: None,
            scenes_same: 0,
            scenes_apart: 0,
            shown_frame: None,
            shown_drawn: None,
            player: crate::player::Screen::default(),
            playing: false,
            mirror: crate::mirror::Screen::default(),
            mirrored: false,
            switches: 0,
            occasion: "manual",
            in_sequence: false,
            sequence_at: None,
            sequence_unit: 1.0,
            blends: 0,
            connected: false,
        }
    }

    /// The sources' hub, while this loop reads it.
    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Who the hub is told the readings of: 0 for the first panel's loop, n + 1 for that of
    /// `[[panels]]` n.
    fn owner(&self) -> usize {
        self.beside.as_ref().map_or(0, |beside| beside.n + 1)
    }

    // -- what `libre-panel clip` does with a loop (clip.rs) --------------------------------

    /// The services' host of the loop.
    pub(crate) fn host(&self) -> Arc<PluginHost> {
        Arc::clone(&self.host)
    }

    pub(crate) fn company(&self) -> Arc<Company> {
        Arc::clone(&self.company)
    }

    pub(crate) fn shared_hub(&self) -> Arc<Mutex<Hub>> {
        Arc::clone(&self.hub)
    }

    pub(crate) fn status(&self) -> Arc<Mutex<RunStatus>> {
        Arc::clone(&self.status)
    }

    /// The sources of a clip (`Asked::clip`): its own, beside the services'.
    pub(crate) fn clip_sources(&self, given: Vec<Box<dyn crate::sensors::Source>>) {
        if let Ok(mut hub) = self.hub.lock() {
            for source in given {
                hub.add(source);
            }
            say(&format!("readings from: {}", hub.names().join(", ")));
        }
    }

    /// The panel the loop shows on, instead of looking for one.
    pub(crate) fn set_display(&mut self, display: Display) {
        self.panel = Some(display);
    }

    /// The sources read once into the graphs' history, without a frame.
    pub(crate) fn prefill(&mut self) {
        let (now, fold) = moment();
        if let Ok(mut hub) = self.hub.lock() {
            hub.snapshot(now, fold);
        }
    }

    /// A clip's pages: none asks this computer how long it has been idle; music's stays
    /// `leave_s` after a track stops (None: its usual time).
    pub(crate) fn clip_pages(&mut self, leave_s: Option<f64>) {
        self.pages.without_idle();
        if let Some(leave_s) = leave_s {
            self.pages.leave_s = leave_s;
        }
    }

    /// A clip's screens in turn: config.toml's seconds of a step are `unit` seconds each
    /// (0.1: tenths, for steps shorter than a step can be).
    pub(crate) fn clip_pace(&mut self, unit: f64) {
        if unit > 0.0 {
            self.sequence_unit = unit;
        }
    }

    /// A clip's panels beside the first (their statuses): the loops the clip runs itself.
    pub(crate) fn clip_beside(&mut self, statuses: Vec<Arc<Mutex<RunStatus>>>) {
        self.clip_beside = statuses;
    }

    /// config.toml read again in the next frame (a clip changed it), not at the next look.
    pub(crate) fn clip_config(&mut self) {
        self.watched = f64::NEG_INFINITY;
    }

    /// The cards of the first card slot on show take turns of `seconds` from now on (None: as
    /// they do), `way` their transition (None: as it is).
    pub(crate) fn clip_slot(&mut self, seconds: Option<f64>, way: Option<&str>) {
        let now = self.clock();
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.clip_slot(seconds, now, way);
        }
    }

    /// The loop's clock: seconds since it began.
    fn clock(&self) -> f64 {
        crate::company::since(self.began)
    }

    /// The app's language as config.toml sets it ("auto": the system's), and how it says
    /// amounts of data.
    fn speak(&self) {
        crate::say_data_as(&self.config);
        let code = lp_i18n::resolve(Some(&self.config.language), lp_i18n::system_language_here);
        match lp_i18n::Language::load(&self.home.locale(), &code) {
            Ok(language) => lp_i18n::set_language(language),
            Err(why) => say(&format!("language {code}: {why}")),
        }
    }

    /// The services (and what else the company has) brought in line with config.toml (the
    /// first panel's loop: its config has them).
    fn follow_services(&mut self) {
        if self.beside.is_none() {
            self.company.follow(&self.config);
        }
    }

    /// The readings the sources are asked for: those the theme on show reads, those the
    /// services want and those the pages read.
    fn rewant(&mut self, renderer: &Renderer) {
        // (worked out again only where what it is made of changed: the renderer, what the
        // services read, the pages' own)
        let pages = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            self.pages.reads.hash(&mut hasher);
            hasher.finish()
        };
        let made_of = (renderer.serial, self.host.wanted_version(), pages);
        if self.rewanted == Some(made_of) {
            return;
        }
        self.rewanted = Some(made_of);
        let mut wants: BTreeSet<String> = self.host.wanted();
        let mut shown: BTreeSet<String> = (self.pages.reads.iter())
            .map(|key| (*key).to_string())
            .collect();
        shown.extend(renderer.reads());
        wants.extend(shown.iter().cloned());
        if shown != self.theme_reads {
            self.host.set_shown(shown.clone());
            self.theme_reads = shown;
        }
        if wants != self.wants {
            let owner = self.owner();
            self.hub().want(owner, wants.iter().cloned());
            self.wants = wants;
        }
    }

    /// What the host is told of the panel: connected, lost, back after a restart.
    fn follow_link(&mut self, restarting: bool) {
        let connected = self.panel.is_some();
        if connected == self.connected {
            return;
        }
        self.connected = connected;
        if let Ok(mut judged) = self.judged.lock() {
            judged.connected = connected;
        }
        match connected {
            true => {
                self.host.emit(Event::PanelConnected, false);
                if restarting {
                    self.host.emit(Event::PanelRestarted, false);
                }
            }
            false => self.host.emit(Event::PanelLost, false),
        }
    }

    /// _follow_pages: the page that is due (music while it plays, the clock when the PC is
    /// idle), or back; never over a mode a service set (a game).
    fn follow_pages(&mut self, now: f64) {
        if self.beside.is_some() {
            return; // (the first panel's loop switches the pages)
        }
        let owner = self.host.mode_owner();
        if self.host.mode().is_some() && owner.as_deref() != Some(modes::OWNER) {
            return;
        }
        let readings = self.snapshot.as_ref().map(|snapshot| &snapshot.readings);
        let due = self.pages.due(&self.config, readings, now);
        if due.map(str::to_string) != self.host.mode() {
            self.host.set_mode(due, Some(modes::OWNER), None);
        }
    }

    /// _fps: frames per second: one where the motion is calm, else the active mode's, else a
    /// streaming display's (in game mode at most 24), else config.toml's.
    /// calm: whether the panel's motion is kept calm (`[device] motion`): a picture a second,
    /// no gliding, turning or fading, for a slow panel (a USB serial one) by itself.
    fn calm(&self) -> bool {
        let motion = self.config.device.motion.as_str();
        motion == "calm" || (motion == "auto" && self.panel.as_ref().is_some_and(Display::slow))
    }

    fn fps(&self) -> i64 {
        let streams = self.panel.as_ref().is_some_and(Display::streams);
        let mode = self.host.mode().unwrap_or_default();
        let own = self.config.modes.get(&mode).and_then(|mode| mode.fps);
        let video = (self.panel.as_ref().and_then(Display::stream_fps))
            .unwrap_or(self.config.device.video.fps);
        let rate = frames_a_second(streams, self.calm(), &mode, own, video, self.config.fps);
        self.renderer.as_ref().map_or(rate, |renderer| self.background_rate(renderer, rate))
    }

    fn background_rate(&self, renderer: &Renderer, normal: i64) -> i64 {
        if !renderer.theme.moving_background() || self.config.device.motion == "calm" {
            return normal;
        }
        let mode = self.host.mode().unwrap_or_default();
        let requested = renderer.theme.background_fps();
        // Respect explicit mode caps and streaming bandwidth; no FPS override while gaming.
        if mode == "game" || self.config.modes.get(&mode).and_then(|m| m.fps).is_some_and(|n| n > 0) {
            return normal.min(requested).max(1);
        }
        if self.panel.as_ref().is_some_and(Display::streams) {
            return normal.min(requested).max(1);
        }
        requested
    }

    /// The transition of a switch that begins now, where config.toml has one for it.
    fn hand_over(&mut self, renderer: &Renderer, policy: Option<&'static str>, now: f64) {
        let chosen = self.host.take_transition();
        let came = match self.beside {
            Some(_) => {
                let mode = self.beside_mode().unwrap_or_default();
                switch::beside_occasion(&self.config, &mode, self.in_sequence)
            }
            None => switch::occasion(&self.config, &self.host, self.in_sequence),
        };
        let (occasion, leaving) = switch::switch_occasion(self.occasion, came);
        self.occasion = came;
        if policy == Some("follow") && self.host.switches() == self.switches {
            return; // (a following one uncovers the new theme)
        }
        // a calm panel changes at once: a fade is a whole picture a frame
        if self.calm() {
            return;
        }
        // all the panels change at once (a scene, a game, music, the rest): a slide, the wipe
        // or the line of light goes over them as one
        let together = self.scene_before != self.config.scene || TOGETHER.contains(&occasion);
        let mut canvas = if together { self.canvas() } else { None };
        if let Some(Value::Dict(canvas)) = canvas.as_mut() {
            // (the switch, as every panel knows it)
            let at = self.together_at(occasion, leaving);
            canvas.insert("key".into(), Value::Str(format!("switch {at:?}")));
        }
        let (moment, _) = moment();
        self.blends += 1;
        let mut kind = switch::handover(
            &self.config,
            occasion,
            leaving,
            chosen,
            renderer,
            self.snapshot.as_ref().map(|snapshot| &snapshot.readings),
            &renderer.theme.name,
            &moment,
            self.blends as usize + now.to_bits() as usize,
            canvas.as_ref(),
        );
        if let Some(morph) = kind.as_mut().filter(|kind| kind.name == "morph") {
            morph.set_before(self.parting(now));
        }
        // (over all of them: on each from the same moment)
        let begins = match &kind {
            Some(kind) if kind.on_canvas() => now + self.together(occasion, leaving),
            _ => now,
        };
        if self.last_frame.is_none() {
            // (the frame shown last went as its layers: its pixels made now, the theme's alone
            // and, where a message lay over it, as it showed)
            if let Some(scene) = &self.last_scene {
                let mut theirs = scene.clone();
                theirs.pieces.retain(|(name, _)| name != TOAST_PIECE);
                if theirs.pieces.len() < scene.pieces.len() {
                    self.shown_frame = scene.compose().ok().map(Rc::new);
                }
                self.last_frame = theirs.compose().ok().map(Rc::new);
            }
        }
        let began = Blend::begin(
            kind,
            self.last_frame.as_deref(),
            self.shown_frame.as_deref(),
            begins,
            self.blends,
            self.toasts.as_mut(),
        );
        if let Some(blend) = began {
            self.blend = Some(blend);
            self.began_in = self.host.mode();
        }
    }

    /// The old screen for a morph, from the renderer that drew it (still the loop's while the
    /// switch is made): its last frame as it was composed; composed here once where its layers
    /// went to the engine.
    fn parting(&mut self, now: f64) -> Option<lp_render::morph::Parting> {
        let was = self.renderer.as_mut()?;
        if let Ok(Some(parting)) = was.parting() {
            return Some(parting);
        }
        let snapshot = self.snapshot.clone()?;
        if let Err(why) = was.render_shared(snapshot, now) {
            say(&format!(
                "the old screen could not be drawn for the morph: {}",
                why.0
            ));
            return None;
        }
        was.parting().ok().flatten()
    }

    /// config.toml read again where it changed; one that cannot be read leaves the last.
    fn follow_config(&mut self, now: f64) {
        if now - self.watched < WATCH_S {
            return;
        }
        self.watched = now;
        let stamp = std::fs::metadata(&self.config_file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as i128);
        if stamp == self.config.stamp {
            return;
        }
        let loaded = lp_config::load_config(&self.config_file, lp_config::platform())
            .map_err(|e| e.msg)
            .and_then(|fresh| match &self.beside {
                Some(beside) => panel_config(&fresh, beside.n),
                None => Ok(fresh),
            });
        match loaded {
            Ok(fresh) => {
                if opens_again(&self.config.device, &fresh.device) {
                    self.close_panel();
                }
                if self.beside.is_none() {
                    // (the sources: the first panel's loop tells them, its config has the
                    // same readings)
                    // (a clip's are its own, whatever config.toml says)
                    if fresh.sensors != self.config.sensors && !self.asked.clip {
                        let (mut hub, _) = Hub::of(&fresh, self.asked.demo);
                        hub.add(Box::new(crate::sensors::Services(Arc::clone(&self.host))));
                        self.hub().replace(hub);
                        self.wants.clear();
                    }
                    // ([hardware]: the names of this computer's parts and its fans)
                    self.hub().follow_config(&fresh);
                }
                if self.beside.is_none() {
                    // (a panel beside it has its own [video] table: the first one's is the app's)
                    crate::player::follow_config(&fresh);
                }
                self.scene_before = std::mem::take(&mut self.config.scene);
                self.config = fresh;
                self.relook = true;
                self.look_watched = f64::NEG_INFINITY; // (same_look may have changed)
                self.refused = None;
                self.dark = false;
                if self.beside.is_none() {
                    self.speak();
                    say("config.toml changed: read again");
                }
                self.follow_services();
            }
            Err(why) => {
                // (the stamp kept, so that the same mistake is said once)
                self.config.stamp = stamp;
                say(&format!("config.toml: {why}"));
            }
        }
    }

    fn close_panel(&mut self) {
        if let Ok(mut status) = self.status.lock() {
            status.on_panel = false;
        }
        if let Some(mut panel) = self.panel.take() {
            // (the frame that went last as its layers: its pixels made now, to stay, turned as
            // the panel got it)
            if let Some(Ok(frame)) = self.last_scene.take().map(|scene| scene.compose()) {
                let frame = match clockwise(self.turn()) {
                    Some(turn) => frame.transpose(turn),
                    None => frame,
                };
                panel.keep_last(Rc::new(frame));
            }
            panel.close();
            self.counted.follow(panel.counters(), panel.bit_rate());
            self.counted.closed();
            for note in panel.notes() {
                say(&note); // (its last words: what it sent)
            }
        }
        self.brightness = None;
    }

    /// The panel opened, where it is not; tried again a while after it failed.
    fn ensure_panel(&mut self, now: f64) -> bool {
        if self.panel.is_some() {
            return true;
        }
        // (no new start on the way out of a Windows session)
        if now < self.retry_at || crate::winsession::ending() {
            return false;
        }
        let asked_for;
        let device = match &self.asked.driver {
            Some(driver) => {
                asked_for = lp_config::DeviceConfig {
                    driver: driver.clone(),
                    ..self.config.device.clone()
                };
                &asked_for
            }
            None => &self.config.device,
        };
        let (moment, _) = moment();
        let away = crate::presence::away();
        let sun = self.sun.sun(device, &self.config.weather, &moment);
        let level = lp_config::night::brightness_now(device, &moment, away, sun.as_ref());
        let opened = match &self.asked.output {
            Some(path) => Ok(Display::file(device, path.clone())),
            None => Display::open(device, &self.home.settings, level, self.had_panel, now),
        };
        let opened = opened.and_then(|mut panel| match panel.set_brightness(level) {
            Ok(()) => Ok(panel),
            Err(why) => {
                panel.close();
                Err(why)
            }
        });
        match opened {
            Ok(mut panel) => {
                for note in panel.notes() {
                    say(&note);
                }
                if self.failures > 0 {
                    say("panel connected");
                }
                say(&format!("showing on {}{}", panel.describe(), panel.way()));
                if let Ok(mut status) = self.status.lock() {
                    status.target = panel.describe();
                    status.on_panel = panel.on_panel();
                    status.detail.clear();
                }
                self.failures = 0;
                self.had_panel |= panel.on_panel();
                self.panel = Some(panel);
                self.brightness = Some(level);
                self.relook = true; // (its size may be the panel's)
                true
            }
            Err(why) => {
                self.failed(&why, now);
                false
            }
        }
    }

    /// _Link._failed: a panel that is missing or gone is tried again with growing pauses (one
    /// that restarts to clear its hung decoder: soon), said once.
    fn failed(&mut self, why: &str, now: f64) {
        if self.asked.frames == Some(1) && self.beside.is_none() {
            // (app.run's `once`: a single frame is sent, and a device's error is raised)
            self.fatal = Some(why.to_string());
            return;
        }
        if let Some(line) = failure_line(self.failures, why, &self.said_why, self.said_more) {
            say(&line);
            self.said_more = match self.failures {
                0 => 0,
                _ => self.said_more + 1,
            };
            self.said_why = why.to_string();
        }
        if let Ok(mut status) = self.status.lock() {
            status.detail = why.to_string();
        }
        let step = (self.failures as usize).min(BACKOFF_S.len() - 1);
        let delay = if lp_devices::turzx::restart_under_way() {
            RESTART_RETRY_S
        } else {
            BACKOFF_S[step]
        };
        // The MAJESTY may re-enumerate while recovering. Avoid rapid open attempts.
        let delay = if self.config.device.model == "majesty-9.16" { delay.max(10.0) } else { delay };
        self.failures += 1;
        self.retry_at = now + delay;
    }

    /// panel_model: the configured model, else the one the panel that is there is.
    /// panel_model: the configured model; else the one the panel says it is; else, with `model =
    /// "auto"` and a driver that looks for TURZX USB panels, the one on the USB bus (found by
    /// its ids, never opened; looked for again after a while).
    fn model(&self) -> Option<&'static PanelModel> {
        let device = &self.config.device;
        let known =
            find_model(&device.model).or_else(|| self.panel.as_ref().and_then(Display::model));
        if known.is_some()
            || device.model != "auto"
            || !["auto", "turzx"].contains(&device.driver.as_str())
        {
            return known;
        }
        if let Some((at, found)) = self.on_bus.get() {
            if at.elapsed() < Duration::from_secs(BUS_LOOK_S) {
                return found;
            }
        }
        let found = lp_devices::usb::present_model(&device.beside, 0);
        self.on_bus.set(Some((Instant::now(), found)));
        found
    }

    /// panel_size: the size of the panel's picture, turned as it is mounted, and across it
    /// where `rotate` turns it a quarter (DeviceConfig::picture_size).
    fn panel_size(&self) -> Option<(i64, i64)> {
        self.model()
            .map(|model| self.config.device.picture_size(model))
    }

    /// The way the picture is drawn, for the version of a theme: `orientation`, the other way
    /// where `rotate` turns it across the panel (DeviceConfig::picture_way).
    fn picture_way(&self) -> String {
        self.config.device.picture_way(self.model()).to_string()
    }

    /// The size a picture of `theme` (laid out or as made) is drawn in on `model`: the panel's
    /// size the way the theme is made; across the panel where `rotate` turns it a quarter,
    /// whatever way the theme is made (a theme without a version for that way is laid out on
    /// it, or fitted into it): it then goes out turned into the panel's way.
    fn drawn_size(&self, model: &PanelModel, theme: &Theme) -> (i64, i64) {
        drawn_size_of(&self.config.device, model, theme.orientation())
    }

    /// How far the frames are turned clockwise as they go out: `rotate`, on a panel (the PNG
    /// file that stands in for one stays upright).
    fn turn(&self) -> i64 {
        match self.panel.as_ref().is_some_and(Display::on_panel) {
            true => self.config.device.rotate,
            false => 0,
        }
    }

    /// _theme_name: the theme asked for on the command line, else the step of the screens in
    /// turn that is due, else config.toml's; where that names none, the panel's own. In its
    /// version for the panel.
    fn theme_name(&mut self, now: f64) -> String {
        self.in_sequence = false;
        self.sequence_at = None;
        let page = match self.beside {
            // a panel beside the first: only a page it was given a theme for
            Some(_) => self.beside_mode().and_then(|mode| {
                let own = self.config.modes.get(&mode)?.theme.clone();
                own.filter(|theme| !theme.is_empty())
            }),
            None => modes::page_theme(&self.config, self.host.mode().as_deref()),
        };
        // beside Encore, Encore's companion
        let first = self.beside.as_ref().and_then(|beside| {
            let first = beside
                .first
                .lock()
                .map(|s| s.theme.clone())
                .unwrap_or_default();
            let follows = versions::follows_first(self.config.follow, &self.config.theme);
            (follows && !first.is_empty())
                .then(|| versions::companion_for(&first, &self.places))
                .flatten()
        });
        let named = if let Some(theme) = self.host.theme() {
            theme // (a theme a service shows)
        } else if let Some(theme) = page {
            theme // (the active mode's: music's page has Encore of its own)
        } else if let Some(theme) = first {
            theme
        } else if let Some(theme) = &self.asked.theme {
            theme.clone()
        } else if let Some(place) = self
            .config
            .sequence
            .on
            .then(|| {
                (self.rotation).at(
                    &self.config.sequence.steps,
                    now * (1.0 / self.sequence_unit),
                )
            })
            .flatten()
        {
            self.in_sequence = true;
            self.sequence_at = Some((place.index, place.theme.clone(), place.left_s));
            place.theme
        } else if self.config.theme_given {
            self.config.theme.clone()
        } else {
            lp_theme::defaults::default_theme(self.model(), &self.places).to_string()
        };
        // (while a companion runs beside it, the first panel's pair version: Lumen without
        // the fans the companion shows)
        let paired = self.paired(now);
        let size = self.panel_size();
        let way = self.picture_way();
        self.versions
            .of(&named, &way, size, paired, now, &self.places)
    }

    /// _instead_of: where the theme that is due cannot be shown and none is on show yet: the
    /// theme config.toml names (or the panel's own, where it names none), else the panel's
    /// own while that one cannot be, so the panel stays lit and the app says which theme is
    /// missing. The renderer, the theme it draws and the missing one ("" for none).
    fn instead(&mut self, wanted: &str, why: String) -> Option<(Renderer, String, String)> {
        // (tried again when config.toml changes, not on every frame)
        self.refused = Some((wanted.to_string(), why.clone()));
        self.missing_why.clear();
        let mut reason = why;
        let default = lp_theme::defaults::default_theme(self.model(), &self.places).to_string();
        let base = match self.config.theme_given {
            true => self.config.theme.clone(),
            false => default.clone(),
        };
        let way = self.picture_way();
        let named = versions::theme_for(&base, &way, self.panel_size(), &self.places);
        if wanted != named {
            say(&format!(
                "theme {} not found; showing {}",
                lp_py::repr(wanted),
                lp_py::repr(&named)
            ));
            match self.renderer_of(&named) {
                Ok(renderer) => return Some((renderer, named, String::new())),
                Err(again) => reason = again,
            }
        }
        let why = match versions::find_theme(&named, &self.places) {
            Err(e) => e.msg,
            // (it is there: what is wrong with it is said, and it is not called "gone")
            Ok(_) => {
                let why = format!("theme {} cannot be loaded ({reason})", lp_py::repr(&named));
                self.missing_why = reason;
                why
            }
        };
        if named == default {
            say(&format!("theme {named}: {why}"));
            return None;
        }
        match self.renderer_of(&default) {
            Ok(renderer) => {
                say(&format!(
                    "{why}: showing {}, the panel's own, until it is back or another is chosen",
                    lp_py::repr(&default)
                ));
                Some((renderer, default, named))
            }
            Err(also) => {
                say(&format!("theme {named}: {why}; the panel's own: {also}"));
                None
            }
        }
    }

    /// _pairing: for the first panel, whether a companion runs beside it, and PAIR_HOLD_S
    /// after the last one was seen, so that a reconnect does not switch back and forth.
    fn paired(&mut self, now: f64) -> bool {
        let statuses = match &self.more {
            Some(more) => more.statuses(),
            None if !self.clip_beside.is_empty() => self.clip_beside.clone(),
            None => return false,
        };
        let showing = statuses.iter().any(|status| {
            status.lock().is_ok_and(|status| {
                status.state == "showing" && versions::is_companion(&status.theme)
            })
        });
        if showing {
            self.paired_at = Some(now);
        }
        self.paired_at.is_some_and(|seen| now - seen < PAIR_HOLD_S)
    }

    /// _mode: the mode of a panel beside the first: "alarm" while a sensor is at its critical
    /// limit, for one with a theme for that; else the mode the first panel is in.
    fn beside_mode(&self) -> Option<String> {
        if self.config.modes.contains_key(ALARM) && alarm_in(self.snapshot.as_ref()) {
            return Some(ALARM.into());
        }
        self.company.host.mode()
    }

    /// _dressed: the theme as it is drawn: in the first panel's look (`source`, for a panel
    /// beside it with `same_look`), in the accent, in light colours where asked, its cards as
    /// see-through as asked, with the person's cards in its card slots.
    fn dressed(&self, theme: &Theme, source: Option<&Theme>) -> Result<Theme, String> {
        let config = &self.config;
        let accent = crate::accent::accent_of(&config.accent);
        let dressed = versions::with_look(theme, source);
        let dressed = versions::with_accent(&dressed, accent.as_deref());
        let dressed =
            versions::with_light_colours(&dressed, config.light_colours).map_err(|e| e.msg)?;
        let dressed = versions::with_card_opacity(&dressed, config.card_opacity);
        Ok(lp_theme::modules::slots::with_cards(
            &dressed,
            &config.cards,
            &config.card_order,
            &config.card_transition,
        )
        .unwrap_or(dressed))
    }

    /// _across: this panel's part of the picture across the panels (`across`): its file, when
    /// it was written, where every panel stands and which of them this is; None without a
    /// picture, or while this panel is not placed.
    fn across_now(&self) -> Option<crate::arrangement::Across> {
        if self.config.across.is_empty() {
            return None;
        }
        let index = self.beside.as_ref().map_or(0, |beside| beside.n + 1);
        let folder = self
            .config_file
            .parent()
            .map_or_else(lp_config::dirs::config_dir, std::path::Path::to_path_buf);
        self.arranged(|full, statuses| {
            let places = crate::arrangement::places(full, statuses);
            crate::arrangement::across_of(full, &folder, &places, index)
        })
        .flatten()
    }

    /// `then` of the whole config.toml (the first panel's: where every panel stands) and what
    /// each panel told of itself, the first panel's first; None where it cannot be read.
    fn arranged<T>(
        &self,
        then: impl FnOnce(&Config, &[Option<crate::arrangement::Told>]) -> T,
    ) -> Option<T> {
        let kept;
        let full = match (&self.beside, self.config.stamp) {
            (None, _) => &self.config,
            (Some(_), stamp) => {
                let fresh = self
                    .full_config
                    .borrow()
                    .as_ref()
                    .is_some_and(|(at, _)| Some(*at) == stamp);
                if !fresh {
                    let loaded =
                        lp_config::load_config(&self.config_file, lp_config::platform()).ok()?;
                    *self.full_config.borrow_mut() = stamp.map(|at| (at, loaded.clone()));
                    if stamp.is_none() {
                        return self.arranged_of(&loaded, then);
                    }
                }
                kept = self.full_config.borrow();
                &kept.as_ref().expect("kept above").1
            }
        };
        self.arranged_of(full, then)
    }

    /// arranged of `full`, config.toml whole.
    fn arranged_of<T>(
        &self,
        full: &Config,
        then: impl FnOnce(&Config, &[Option<crate::arrangement::Told>]) -> T,
    ) -> Option<T> {
        use crate::arrangement::Told;
        let first = match &self.beside {
            Some(beside) => Arc::clone(&beside.first),
            None => Arc::clone(&self.status),
        };
        let told = |status: &RunStatus| Told {
            model: status.model.clone(),
            size: status.size,
        };
        let (own, more) = {
            let status = first.lock().ok()?;
            let more: Vec<Option<Arc<Mutex<RunStatus>>>> = (0..full.panels.len())
                .map(|n| status.more.get(&n).map(Arc::clone))
                .collect();
            (told(&status), more)
        };
        let mut statuses = vec![Some(own)];
        for each in more {
            statuses.push(each.and_then(|each| each.lock().ok().map(|s| told(&s))));
        }
        Some(then(full, &statuses))
    }

    /// _place: where this panel stands among all of them, in millimetres, as Settings → More
    /// panels shows them (arrangement::laid_out), for a light across them (render/field.rs):
    /// its own box and the canvas around all of them; None for a panel alone, or one whose
    /// place is not known yet (its light as on a panel by itself).
    fn place(&self) -> Option<(lp_render::field::Rect, lp_render::field::Rect)> {
        let rects = self.arranged(crate::arrangement::laid_out)?;
        let index = self.beside.as_ref().map_or(0, |beside| beside.n + 1);
        canvas_rects(&rects, index).map(|(own, whole, _)| (own, whole))
    }

    /// _canvas: where this panel and all of them stand, in millimetres, as Settings → More
    /// panels shows them (arrangement::laid_out), for a transition over all the panels as one
    /// (render/canvas.rs): `{"own": [x, y, w, h], "whole": [x, y, w, h]}`; None where
    /// `[transitions] canvas` is off, or there is no other panel.
    fn canvas(&self) -> Option<Value> {
        if !self.config.transitions.canvas {
            return None;
        }
        let rects = self.arranged(crate::arrangement::laid_out)?;
        canvas_of(
            &rects,
            self.beside.as_ref().map_or(0, |beside| beside.n + 1),
        )
    }

    /// _together: how much later this panel's part of a transition over all the panels
    /// begins: every panel at the same moment, [`SWEEP_LEAD_S`] after the change (each notices
    /// it in its own time, and warms its theme first).
    fn together(&self, occasion: &'static str, leaving: bool) -> f64 {
        (self.together_at(occasion, leaving) - wall_clock()).clamp(0.0, SWEEP_LEAD_S)
    }

    /// _together_at: when a transition over all the panels begins on every panel, on the wall
    /// clock: a scene's from the moment config.toml was written; a game's, music's or the
    /// rest's from the moment the first panel to come to it did ([`shared_moment`]). The same
    /// on every panel: what tells their parts of one switch apart from another's.
    fn together_at(&self, occasion: &'static str, leaving: bool) -> f64 {
        match self.config.stamp {
            Some(stamp) if self.scene_before != self.config.scene => {
                stamp as f64 / 1e9 + SWEEP_LEAD_S
            }
            _ => shared_moment((occasion, leaving)),
        }
    }

    /// The part of the picture across the panels followed: a new one (another picture, a
    /// panel placed or moved, its size said) makes the renderer again.
    fn follow_across(&mut self, now: f64) {
        if now - self.across_watched < WATCH_S {
            return;
        }
        self.across_watched = now;
        let across = self.across_now();
        if across != self.across {
            self.across = across;
            self.relook = true;
        }
    }

    /// The first panel's look followed, for a panel beside it in that look: another theme
    /// there, or its theme.json saved anew, makes the renderer again (looked at every
    /// [`WATCH_S`], as config.toml is).
    fn follow_look(&mut self, now: f64) {
        if now - self.look_watched < WATCH_S {
            return;
        }
        self.look_watched = now;
        let look = self.look_now();
        if look != self.look {
            self.look = look;
            self.relook = true;
        }
    }

    /// When the theme.json of the theme `name` last changed (None: it is not there).
    fn theme_stamp(&self, name: &str) -> Option<std::time::SystemTime> {
        let folder = versions::find_theme(name, &self.places).ok()?;
        let file = folder.join(lp_theme::tables::THEME_FILENAME);
        std::fs::metadata(file)
            .and_then(|meta| meta.modified())
            .ok()
    }

    /// The theme on show followed on disk: its theme.json written anew since it was read (the
    /// theme put in its place: a community theme updated, a change saved) makes the renderer
    /// again, of what is there now; where that could not be read, it is tried again at the
    /// next. Looked at every [`WATCH_S`], as config.toml is; while the theme is not there (a
    /// moment, as it is put in its place) the one on show stays.
    fn follow_theme(&mut self, now: f64) {
        if now - self.on_disk_watched < WATCH_S || self.shown.is_empty() {
            return;
        }
        self.on_disk_watched = now;
        let stamp = self.theme_stamp(&self.shown);
        let written = matches!(&self.on_disk, Some((name, before))
            if *name == self.shown && *before != stamp && stamp.is_some());
        if written {
            self.relook = true;
            if (self.refused.as_ref()).is_some_and(|(theme, _)| *theme == self.shown) {
                self.refused = None;
            }
        }
        self.on_disk = Some((self.shown.clone(), stamp));
    }

    /// _look: for a panel beside the first in its look, the theme the first panel shows now;
    /// None for any other panel, or while the first shows none.
    fn look_now(&self) -> Option<Look> {
        let beside = self.beside.as_ref().filter(|_| self.config.same_look)?;
        let name = beside.first.lock().ok()?.theme.clone();
        if name.is_empty() {
            return None;
        }
        let folder = match &self.look {
            Some(look) if look.name == name => look.folder.clone(),
            _ => versions::find_theme(&name, &self.places).ok(),
        };
        let stamp = (folder.as_ref())
            .and_then(|folder| {
                std::fs::metadata(folder.join(lp_theme::tables::THEME_FILENAME)).ok()
            })
            .and_then(|meta| meta.modified().ok());
        Some(Look {
            name,
            folder,
            stamp,
        })
    }

    /// The theme whose look this panel takes ([`Self::look_now`]), loaded; None: its own.
    fn look_source(&self) -> Option<Theme> {
        let folder = self.look.as_ref()?.folder.as_ref()?;
        match lp_theme::load_theme(folder, &self.env) {
            Ok(theme) => Some(theme),
            Err(why) => {
                say(&format!("keeps its own look: {}", why.msg));
                None
            }
        }
    }

    /// _renderer: the renderer of the theme `name`, laid out on the panel's frames and dressed.
    fn renderer_of(&self, name: &str) -> Result<Renderer, String> {
        let folder = versions::find_theme(name, &self.places).map_err(|e| e.msg)?;
        let theme = lp_theme::load_theme(&folder, &self.env).map_err(|e| e.msg)?;
        let theme = match self.model() {
            Some(model) => lp_theme::adapt::laid_out(
                &theme,
                Some(self.drawn_size(model, &theme)),
                model.id,
                &self.places.builtin,
                &self.env,
            )
            .map_err(|e| e.msg)?,
            None => theme,
        };
        let config = &self.config;
        let chosen: lp_py::Dict = config
            .switches
            .iter()
            .map(|(theme, switches)| {
                let table = switches
                    .iter()
                    .map(|(name, on)| (name.clone(), Value::Bool(*on)))
                    .collect();
                (theme.clone(), Value::Dict(table))
            })
            .collect();
        let source = self.look_source();
        let mut switched = versions::switches_for(&theme, &chosen);
        if let Some(source) = &source {
            // in the first panel's look, the switches both themes have (its module frames)
            // as they are chosen for the first panel's
            for (name, on) in versions::switches_for(source, &chosen) {
                if theme.switches.contains_key(&name) {
                    switched.insert(name, on);
                }
            }
        }
        let switches: IndexMap<String, bool> = switched
            .into_iter()
            .filter_map(|(name, on)| match on {
                Value::Bool(on) => Some((name, on)),
                _ => None,
            })
            .collect();
        let options = Options {
            preview: false,
            animate: config.fps > 1,
            dither: false,
        };
        let mut renderer =
            Renderer::new(self.dressed(&theme, source.as_ref())?, &self.env, options)
                .map_err(|e| e.0)?;
        crate::plugins::attach(&mut renderer);
        // under the theme: this panel's part of the picture across the panels
        if let Some(backdrop) = crate::arrangement::backdrop(self.across.as_ref()) {
            renderer.set_backdrop(Some(backdrop)).map_err(|e| e.0)?;
        }
        renderer.place = config.weather.latitude.zip(config.weather.longitude);
        // (videos in themes: ffmpeg found as Python's renderer finds it, else none)
        crate::player::give_ffmpeg(&mut renderer);
        let hardware = &config.hardware;
        renderer.fan_choices = lp_render::fan::Choices {
            look: hardware.fan_look.clone(),
            paint: hardware.fan_paint.clone(),
            looks: hardware.fan_looks.clone().into_iter().collect(),
            paints: hardware.fan_paints.clone().into_iter().collect(),
        };
        renderer.symbols = config.symbols.clone();
        renderer.switches = switches;
        renderer.canvas = self.place(); // (its part of a light across the panels)
        let streams = self.panel.as_ref().is_some_and(Display::streams);
        renderer.fps = if streams {
            config.device.video.fps as f64
        } else {
            config.fps as f64
        };
        Ok(renderer)
    }

    /// The renderer of the theme `name` for a switch to it, once it may come (app.py's
    /// _warmed): at once, unless its plugin screen prepares while another theme is on show,
    /// which then goes on until it is prepared or PREPARE_S have passed (None meanwhile).
    fn prepared_renderer(&mut self, name: &str, now: f64) -> Result<Option<Renderer>, String> {
        let renderer = match self.preparing.take() {
            Some((waits, since, renderer)) if waits == name => {
                let over = now - since >= PREPARE_S || self.renderer.is_none();
                if !over && !renderer.plugins.as_ref().is_none_or(|p| p.prepared()) {
                    self.preparing = Some((waits, since, renderer));
                    return Ok(None);
                }
                return Ok(Some(renderer));
            }
            // (another theme is due now: that one goes)
            _ => self.renderer_of(name)?,
        };
        let prepares = renderer.plugins.as_ref().is_some_and(|p| !p.prepared());
        if prepares && self.renderer.is_some() {
            self.preparing = Some((name.to_string(), now, renderer));
            return Ok(None);
        }
        Ok(Some(renderer))
    }

    /// The frame made the panel's size where the theme is another (fit_frame: scaled into it,
    /// the theme's background round it).
    fn fitted(&self, frame: Rc<Image>, renderer: &Renderer) -> Result<Rc<Image>, String> {
        let mut frame = frame;
        if let Some(model) = self.model() {
            let (width, height) = self.drawn_size(model, &renderer.theme);
            let size = (width as usize, height as usize);
            if frame.size() != size {
                let ground = renderer
                    .color(Some(&renderer.theme.background_color), 1.0)
                    .map_err(|e| e.0)?
                    .unwrap_or([0, 0, 0, 255]);
                let colour: Vec<u8> = ground[..3].iter().map(|c| *c as u8).collect();
                frame = Rc::new(
                    frame
                        .pad(size, Filter::Lanczos, Some(&colour), (0.5, 0.5))
                        .map_err(|e| e.to_string())?,
                );
            }
        }
        Ok(frame)
    }

    /// _layered (the main loop's choice): whether this frame may go as its layers, the engine
    /// composing it: a panel that takes them, and nothing here that needs its pixels (a
    /// transition, a message in a style that lays none, the alarm's edge, a plugin's screen or
    /// widget type, the live picture, the colour check, the panel's number, a frame fitted to
    /// another size). A message in the built-in card or a volume's look goes as one more piece
    /// (ToastLayer::layered); a plugin's transition or toast style needs the pixels only while
    /// it plays or shows, which the transition and the message say.
    fn layered_now(&self, renderer: &Renderer, size: (usize, usize), now: f64) -> bool {
        if !self.panel.as_ref().is_some_and(Display::takes_scenes) {
            return false;
        }
        let watched = self.status.lock().is_ok_and(|status| {
            status
                .live_asked
                .is_some_and(|at| at.elapsed().as_secs_f64() < LIVE_HOLD_S)
        });
        let number = self.beside.as_ref().map_or(1, |beside| beside.n + 2) as i64;
        let theme = (
            renderer.theme.width.max(1) as usize,
            renderer.theme.height.max(1) as usize,
        );
        // (the engine composes them upright or half a turn round: a quarter turn is made here)
        self.turn() % 180 == 0
            && self.blend.is_none()
            && self.toasts.as_ref().is_none_or(ToastLayer::layered)
            && !self.alarm.showing(now)
            && renderer
                .plugins
                .as_ref()
                .is_none_or(|plugins| !plugins.draws())
            && !watched
            && theme == size
            && crate::colour_show::now(number).is_none()
            && crate::transition_show::asked().is_none()
            && self.showing.is_none()
            && !crate::identify::showing()
    }

    /// The frame as its layers to the panel, the engine composing it (engine_scene): upside
    /// down on a panel mounted so.
    fn show_scene(&mut self, scene: lp_render::scene::SceneFrame, now: f64) {
        let half = self.turn() == 180;
        self.last_frame = None;
        self.shown_frame = None;
        if let Ok(mut status) = self.status.lock() {
            status.shown = None; // (no one looks: the frame composed here would be its pixels)
        }
        if let Some(panel) = self.panel.as_mut() {
            panel.set_range(None);
        }
        let shown = lp_render::prof::part("show", || match &mut self.panel {
            Some(panel) => panel.show_scene(&scene, now, half),
            None => Ok(()),
        });
        match shown {
            Ok(()) => {
                self.frames += 1;
                if let Ok(mut status) = self.status.lock() {
                    status.state = "showing";
                    status.sequence.clone_from(&self.sequence_at);
                    status.size = Some(scene.size);
                    status.frames = self.frames;
                    status.theme.clone_from(&self.shown);
                }
            }
            Err(Failed::Frame(why)) => say(&format!("frame skipped: {why}")),
            Err(Failed::Panel(why)) => {
                self.close_panel();
                self.failed(&why, now);
            }
        }
        if scene_check() {
            self.check_scene(&scene);
        }
        self.last_scene = Some(scene);
    }

    /// LP_SCENE_CHECK: the frame the engine composed of the layers against the one composed
    /// here of the same pieces, pixel for pixel; a frame that differs is said, and how many
    /// were the same now and then.
    fn check_scene(&mut self, scene: &lp_render::scene::SceneFrame) {
        let Some(theirs) = self
            .panel
            .as_ref()
            .and_then(|panel| panel.shown(Duration::from_secs(2)))
        else {
            say("scene check: the engine gave no frame");
            return;
        };
        let ours = match scene.compose() {
            Ok(ours) => ours,
            Err(why) => return say(&format!("scene check: not composed here: {}", why.0)),
        };
        if ours.size() != theirs.size() {
            return say(&format!(
                "scene check: {:?} here, {:?} by the engine",
                ours.size(),
                theirs.size()
            ));
        }
        let (a, b) = (ours.as_bytes(), theirs.as_bytes());
        if a == b {
            self.scenes_same += 1;
            if self.scenes_same % 100 == 1 {
                say(&format!(
                    "scene check: {} frames the same as composed here",
                    self.scenes_same
                ));
            }
            return;
        }
        self.scenes_apart += 1;
        let differ: Vec<usize> = (0..a.len() / 3)
            .filter(|&i| a[i * 3..i * 3 + 3] != b[i * 3..i * 3 + 3])
            .collect();
        let first = differ[0];
        let (x, y) = (first % ours.width(), first / ours.width());
        let most = a
            .iter()
            .zip(b)
            .map(|(p, q)| p.abs_diff(*q))
            .max()
            .unwrap_or(0);
        say(&format!(
            "scene check: the engine's frame differs in {} pixels by up to {most}, the first at ({x}, {y}): {:?} here, {:?} by the engine",
            differ.len(),
            &a[first * 3..first * 3 + 3],
            &b[first * 3..first * 3 + 3]
        ));
    }

    /// The frame on the panel kept for the live picture, while it is asked for.
    fn keep_shown(&self, frame: &Image) {
        if let Ok(mut status) = self.status.lock() {
            let asked = status.live_asked;
            let wanted = asked.is_some_and(|at| at.elapsed().as_secs_f64() < LIVE_HOLD_S);
            status.shown = wanted.then(|| Arc::new((*frame).clone()));
        }
    }

    /// _show_transition: the frame while a transition is shown to see it
    /// (transition_show.rs), else `frame`.
    fn transition_shown(&mut self, frame: Rc<Image>, renderer: &Renderer, now: f64) -> Rc<Image> {
        let Some((number, name, label)) = crate::transition_show::asked() else {
            self.showing = None;
            return frame;
        };
        if self.showing.as_ref().map(|show| show.number) != Some(number) {
            let size = (frame.width(), frame.height());
            let card = match lp_render::transitions::show_card(&label, size, renderer) {
                Ok(card) => card,
                Err(why) => {
                    say(&format!("transition {name} not shown: {}", why.0));
                    crate::transition_show::done(number);
                    return frame;
                }
            };
            // (a calm panel: the card alone; else the transition each way, as a switch makes
            // it: at the speed set, one of the list where it is "random")
            let calm = self.calm();
            let (moment, _) = moment();
            let canvas = self.canvas(); // (every panel shows it at once: over all of them)
            let mut made = |pick: usize| {
                if calm {
                    return None;
                }
                let mut params = lp_py::Dict::default();
                if name == "entrance" {
                    params.insert("title".into(), Value::Str(label.clone()));
                }
                let asked = lp_services::host::Transition {
                    name: name.clone(),
                    params: (name == "entrance").then_some(params),
                };
                self.blends += 1;
                switch::handover(
                    &self.config,
                    "",
                    false,
                    Some(asked),
                    renderer,
                    self.snapshot.as_ref().map(|snapshot| &snapshot.readings),
                    &renderer.theme.name,
                    &moment,
                    pick + self.blends as usize,
                    canvas.as_ref(),
                )
            };
            let picked = now.to_bits() as usize;
            let (mut out, mut back) = (made(picked), made(picked.wrapping_add(1)));
            let mut card = card;
            // (a morph turns the screen into another theme and back: what both show flies)
            if let (Some(out), Some(back)) = (out.as_mut(), back.as_mut()) {
                if out.name == "morph" {
                    if let Some((before, after, picture)) = self.morph_shown(renderer, now) {
                        card = picture;
                        out.set_before(Some(before));
                        out.set_after(Some(after.clone()));
                        back.set_before(Some(after));
                        // (each way a switch of its own, over all the panels)
                        out.across(&format!("show {number} out"));
                        back.across(&format!("show {number} back"));
                    }
                }
            }
            let mut show = crate::transition_show::Show::new(number, &frame, card, out, back);
            if show.on_canvas() {
                // (all from one moment)
                show.begin_at(now + crate::transition_show::lead(number));
            }
            self.showing = Some(show);
        }
        let Some(show) = self.showing.as_mut() else {
            return frame;
        };
        match show.frame(&frame, now, renderer) {
            Ok(Some(shown)) => Rc::new(shown),
            Ok(None) => {
                crate::transition_show::done(number);
                self.showing = None;
                frame
            }
            Err(why) => {
                say(&format!("transition {name} failed: {why}"));
                crate::transition_show::done(number);
                self.showing = None;
                frame
            }
        }
    }

    /// _morph_shown: for a morph shown to see it, the screen as `renderer` composed it last,
    /// another of Libre Panel's themes (transition_show::morph_partner) drawn with the readings
    /// of now as it composed it, and its frame, which stays in the card's place; None where
    /// either cannot be drawn, or is of another size (it fades to the card and back).
    fn morph_shown(
        &self,
        renderer: &Renderer,
        now: f64,
    ) -> Option<(lp_render::morph::Parting, lp_render::morph::Parting, Image)> {
        let before = renderer.parting().ok().flatten()?;
        let snapshot = self.snapshot.clone()?;
        let (w, h) = before.size();
        let named = crate::transition_show::morph_partner(&self.shown, &self.places);
        let way = self.picture_way();
        let version = versions::theme_for(&named, &way, Some((w as i64, h as i64)), &self.places);
        let drawn = self.renderer_of(&version).and_then(|mut other| {
            other.render_shared(snapshot, now).map_err(|e| e.0)?;
            other.parting().map_err(|e| e.0)
        });
        let after = match drawn {
            Ok(after) => after?,
            Err(why) => {
                say(&format!("{version} not drawn for the morph shown: {why}"));
                return None;
            }
        };
        if after.size() != (w, h) {
            return None;
        }
        let frame = after.frame.as_ref()?;
        let picture = match frame.mode() {
            lp_pixels::Mode::RGB => frame.clone(),
            _ => frame.convert(lp_pixels::Mode::RGB).ok()?,
        };
        Some((before, after, picture))
    }

    /// The frame as it goes out: turned as `rotate` says on a panel mounted so (a picture
    /// across the panel into the panel's way), one copy of its pixels.
    fn turned(&self, frame: Rc<Image>) -> Rc<Image> {
        turned_by(frame, self.turn())
    }

    /// The frame as the panel shows it: the transition under way, the message on show and the
    /// alarm's edge over the theme's own.
    fn dressed_frame(&mut self, frame: Rc<Image>, renderer: &Renderer, now: f64) -> Rc<Image> {
        let mut frame = frame;
        if let Some(mut blend) = self.blend.take() {
            let (shown, goes_on, failed) = blend.frame(Rc::unwrap_or_clone(frame), now, renderer);
            frame = Rc::new(shown);
            if let Some(why) = failed {
                say(&format!("transition {} failed: {why}", blend.kind.name));
            }
            if goes_on {
                self.blend = Some(blend);
            }
        }
        // decided after the blend: the frame a hiding transition ends shows the toast
        let hidden = self
            .blend
            .as_ref()
            .is_some_and(|blend| blend.kind.toasts == "hide");
        self.shown_frame = None;
        // (the frame is shared: what the panel showed last is kept for the transitions and
        // the plugins without a copy)
        if let Some(toasts) = &mut self.toasts {
            match toasts.draw(&frame, now, hidden, renderer) {
                Some(with) => {
                    self.last_frame = Some(frame);
                    let with = Rc::new(with);
                    self.shown_frame = Some(with.clone());
                    frame = with;
                }
                None => self.last_frame = Some(frame.clone()),
            }
        } else {
            self.last_frame = Some(frame.clone());
        }
        let crit = renderer.theme.palette.get("crit").and_then(Value::as_str);
        let still = self.config.fps <= 1 || self.calm();
        let frame = match self.alarm.draw(&frame, now, crit, still) {
            Ok(Some(edged)) => Rc::new(edged),
            _ => frame,
        };
        // the colour check's picture (Settings → Panel), its video made in the range its
        // moment says
        let number = self.beside.as_ref().map_or(1, |beside| beside.n + 2) as i64;
        let streaming = self.panel.as_ref().is_some_and(|panel| panel.streams());
        let checking = streaming.then(|| crate::colour_show::now(number)).flatten();
        if let Some(panel) = self.panel.as_mut() {
            let wanted = checking.filter(|(_, kind, _)| *kind == "range");
            panel.set_range(wanted.map(|(_, _, value)| value));
        }
        let frame = match checking {
            Some((letter, ..)) => {
                let env = lp_theme::Env {
                    fonts_dir: self.home.fonts(),
                };
                let size = (frame.width(), frame.height());
                match crate::colour_show::picture(&env, size, letter) {
                    Ok(picture) => Rc::new(picture),
                    Err(why) => {
                        say(&format!("the colour check's picture not drawn: {why}"));
                        frame
                    }
                }
            }
            None => frame,
        };
        let frame = self.transition_shown(frame, renderer, now);
        // which panel is which: its number instead, a moment
        if crate::identify::showing() {
            let accent = (renderer.theme.palette.get("accent").and_then(Value::as_str))
                .filter(|accent| !accent.is_empty());
            let number = self.beside.as_ref().map_or(1, |beside| beside.n + 2);
            let env = lp_theme::Env {
                fonts_dir: self.home.fonts(),
            };
            let size = (frame.width(), frame.height());
            let colour = accent.unwrap_or(crate::identify::ACCENT);
            match crate::identify::picture(&env, number, size, colour) {
                Ok(numbered) => return Rc::new(numbered),
                Err(why) => say(&format!("the panel's number not drawn: {why}")),
            }
        }
        frame
    }

    /// One frame: config.toml followed, the theme that is due drawn of the readings and
    /// shown. How long to wait before the next.
    pub fn step(&mut self) -> Duration {
        let began = std::time::Instant::now();
        crate::heap::tick();
        // (what this thread draws with is a panel's: it stays where light mode lets go)
        lp_render::shared::for_a_panel();
        let wait = self.step_inner();
        lp_render::prof::add("step", began.elapsed());
        wait
    }

    fn step_inner(&mut self) -> Duration {
        let started = self.clock();
        let heading = lp_render::prof::Span::new("loop head");
        let following = lp_render::prof::Span::new("head follow");
        self.follow_config(started);
        self.follow_across(started);
        self.follow_look(started);
        self.follow_theme(started);
        for note in self.host.notes() {
            say(&note);
        }
        self.follow_pages(started);
        drop(following);
        let restarting = lp_devices::turzx::restart_under_way();
        let there = lp_render::prof::part("head panel", || self.ensure_panel(started));
        self.follow_link(restarting);
        if !there {
            if let Ok(mut status) = self.status.lock() {
                status.state = "waiting";
            }
            return Duration::from_millis(250);
        }
        let name = lp_render::prof::part("head theme", || self.theme_name(started));
        let default = lp_theme::defaults::default_theme(self.model(), &self.places);
        let (model, size) = (self.model().map(|model| model.id), self.panel_size());
        if let Ok(mut status) = self.status.lock() {
            status.model = model.unwrap_or_default().to_string();
            status.size = size;
            status.mode = self.host.mode();
            status.default_theme = default.to_string();
        }
        // while a transition plays, a switch waits for its end, unless the transition says
        // otherwise (follow or restart)
        let mode = self.host.mode();
        let began_in = self.began_in.clone();
        let policy = self.blend.as_mut().map(|blend| {
            let (policy, failed) = blend.policy(&name, mode.as_deref(), began_in.as_deref());
            if let Some(why) = failed {
                let said = format!("transition {}: {why}", lp_py::repr(blend.kind.name));
                if self.failed_switches.insert(said.clone()) {
                    crate::logs::say(
                        "libre_panel.render.overlays",
                        &format!("transition {said} failed to say how to switch"),
                    );
                }
            }
            policy
        });
        let may_switch = policy != Some("wait");
        if self
            .preparing
            .as_ref()
            .is_some_and(|(waits, ..)| *waits != name)
        {
            self.preparing = None; // (a theme that prepared and is due no more)
        }
        let rebuild = self.renderer.is_none() || self.relook;
        if may_switch && (rebuild || name != self.shown) {
            let refused = (self.refused.as_ref())
                .filter(|(theme, _)| *theme == name)
                .map(|(_, why)| why.clone());
            // (its theme.json as it is before it is read; not asked while it is refused)
            let read = refused.is_none().then(|| self.theme_stamp(&name)).flatten();
            let made = match refused {
                // (a theme whose frame could not be drawn, with none on show: the panel's
                // own in its place, as for one that cannot be loaded; a panel does not stay
                // dark while there is something to show)
                Some(why) if self.renderer.is_none() && !self.dark => {
                    let made = self.instead(&name, why);
                    self.dark = made.is_none();
                    made
                }
                Some(_) => None,
                None => match self.prepared_renderer(&name, started) {
                    Ok(Some(renderer)) => Some((renderer, name.clone(), String::new())),
                    // (the theme on show goes on while the next one's screen prepares)
                    Ok(None) => None,
                    Err(why) if self.renderer.is_some() && !self.shown.is_empty() => {
                        // (a half-written file, a theme taken away: the one on show stays)
                        say(&format!(
                            "keeping theme {}: {why}",
                            lp_py::repr(&self.shown)
                        ));
                        self.refused = Some((name.clone(), why));
                        None
                    }
                    Err(why) => {
                        let made = self.instead(&name, why);
                        self.dark = made.is_none();
                        made
                    }
                },
            };
            let due = name.clone();
            if let Some((renderer, name, missing)) = made {
                let warnings = renderer.warnings();
                for warning in &warnings {
                    say(&format!("theme {name}: {warning}"));
                }
                self.warned = warnings.len();
                say(&format!("theme {name}"));
                let toasts = match self.toasts.take() {
                    Some(mut toasts) => {
                        toasts.set_renderer(&renderer);
                        toasts
                    }
                    None => ToastLayer::new(&renderer),
                };
                if let Ok(mut judged) = self.judged.lock() {
                    judged.off = toasts.off().clone();
                    judged.left_out = toasts.left_out().clone();
                }
                self.toasts = Some(toasts);
                if name != self.shown {
                    self.hand_over(&renderer, policy, started);
                    self.switches = self.host.switches(); // (this was the switch)
                    let theme = name.clone();
                    self.host.emit(Event::ThemeChanged { theme }, false);
                }
                self.renderer = Some(renderer);
                if name == due {
                    self.refused = None;
                }
                self.shown = name;
                // (a change from when it was read on is followed: follow_theme)
                let read = match self.shown == due {
                    true => read,
                    false => self.theme_stamp(&self.shown),
                };
                self.on_disk = Some((self.shown.clone(), read));
                self.relook = false;
                self.next_sample = started; // (its readings at once)
                if missing.is_empty() {
                    self.missing_why.clear();
                }
                if let Ok(mut status) = self.status.lock() {
                    status.missing_theme = missing;
                    status.missing_why.clone_from(&self.missing_why);
                    status.theme.clone_from(&self.shown);
                }
            }
        }
        let Some(mut renderer) = self.renderer.take() else {
            return Duration::from_millis(500);
        };
        if self.host.switches() != self.switches && policy != Some("wait") {
            // a mode change that keeps the theme, with a transition
            self.switches = self.host.switches();
            self.hand_over(&renderer, None, started);
        }
        let rate = self.background_rate(&renderer, self.fps());
        renderer.fps = rate as f64;
        // Explicit Calm freezes a motion background. A chosen movie may animate at its own
        // conservative rate even on a serial JPEG panel, while static themes stay unchanged.
        renderer.options.animate = if renderer.theme.moving_background() {
            self.config.device.motion != "calm" && rate > 1
        } else {
            self.config.fps > 1 && !self.calm()
        };
        // the light that moves: the kinds [shine] has on, of the ones the theme shows
        let kinds = shine_kinds(&self.config, &renderer.theme);
        renderer.shine.borrow_mut().set_kinds(kinds);

        // the readings, at the theme's pace; between them the last ones at the time of now
        let every = match (&self.config.refresh_ms, &renderer.theme.refresh_ms) {
            (Some(ms), _) => lp_py::num::int_to_float(ms).unwrap_or(1000.0),
            (None, Value::Int(ms)) => lp_py::num::int_to_float(ms).unwrap_or(1000.0),
            _ => 1000.0,
        } / 1000.0;
        let (now, fold) = moment();
        drop(heading);
        let snapshotting = lp_render::prof::Span::new("snapshot");
        let mut sampled = false; // (fresh readings: Renderer.new_sample)

        // (due within a microsecond: the clock's nanoseconds put a frame that is due a hair
        // before it, and the readings a frame late every time)
        let snapshot = match self.snapshot.take() {
            Some(mut last) if started + SAMPLE_SLACK_S < self.next_sample => {
                if self.hub().every_frame() {
                    // cheap sources follow on every frame, not only with the readings
                    let streams = self.panel.as_ref().is_some_and(|panel| panel.streams());
                    let hub = Arc::clone(&self.hub);
                    let mut hub = hub
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let latest = hub.fresh(streams);
                    // (a service hears of a change at once, not at the sample)
                    let before = self.host.hears("fresh").then(|| last.readings.clone());
                    last.readings
                        .extend(latest.iter().map(|(key, r)| (key.clone(), r.clone())));
                    match &mut self.view {
                        Some(view) => view.refresh_images(&hub, &mut last.images, streams),
                        None => hub.refresh_images(&mut last.images, false, streams),
                    }
                    drop(hub);
                    if let Some(before) = before {
                        let told = Arc::new(Snapshot {
                            now,
                            fold,
                            ..last.clone()
                        });
                        self.host.fresh(told, &before, &latest);
                    }
                }
                Snapshot { now, fold, ..last }
            }
            _ => {
                sampled = true;
                self.next_sample = started + every;
                let hub = Arc::clone(&self.hub);
                let mut hub = hub
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let snapshot = match &mut self.view {
                    Some(view) => {
                        let snapshot = view.snapshot(&mut hub, now, fold);
                        // just after the first panel's next ones
                        if let Some(age) = hub.age().filter(|age| *age < every) {
                            self.next_sample = started - age + every + IN_STEP_S;
                        }
                        snapshot
                    }
                    None => {
                        let snapshot = hub.snapshot(now, fold);
                        for note in hub.notes() {
                            say(&note);
                        }
                        snapshot
                    }
                };
                drop(hub);
                let told = Arc::new(snapshot.clone());
                self.host.set_latest(Arc::clone(&told));
                self.host.emit(Event::Sample { snapshot: told }, false);
                snapshot
            }
        };
        self.snapshot = Some(snapshot.clone());
        drop(snapshotting);
        let middle = lp_render::prof::Span::new("loop mid");
        lp_render::prof::part("rewant", || self.rewant(&renderer));
        if sampled {
            renderer.new_sample(started, every);
            if renderer.theme.background_field.is_some() {
                renderer.canvas = self.place(); // (panels moved meanwhile)
            }
        }
        renderer.continuous = self.panel.as_ref().is_some_and(Display::streams);
        renderer.left_out_windows = self.panel.as_ref().is_some_and(Display::cuts_windows);
        renderer.native_rings = self.panel.as_ref().is_some_and(Display::makes_rings);
        renderer.native_bars = self.panel.as_ref().is_some_and(Display::makes_bars);
        renderer.native_fans = self.panel.as_ref().is_some_and(Display::makes_fans);
        renderer.native_lights = self.panel.as_ref().is_some_and(Display::draws_lights);
        // (graphs that rest: frames that rest)
        renderer.graph_steps = self.config.graph_steps;

        // the messages (while the panel is away they wait at the host, the newest), and the
        // alarm's edge
        if let Some(toasts) = &mut self.toasts {
            toasts.add(self.host.take_toasts().into_iter().map(Rc::new));
            let go_on = self
                .blend
                .as_ref()
                .is_none_or(|blend| matches!(blend.kind.toasts, "over" | "hide"));
            toasts.advance(started, !go_on);
            renderer.toast = toasts.showing(started); // (screens see a toast as it begins)
        }
        if renderer.plugins.is_some() {
            // what the panel showed last, for the plugins (context.shown)
            renderer.shown = self
                .shown_frame
                .as_ref()
                .or(self.last_frame.as_ref())
                .cloned();
        }
        let alarm = alarm_in(Some(&snapshot));
        self.alarm.follow(alarm, started);

        let away = crate::presence::away();
        let level = lp_render::prof::part("brightness", || {
            // (the sun: computed anew only on a new day or at a new place)
            let device = &self.config.device;
            let sun = self.sun.sun(device, &self.config.weather, &now);
            lp_config::night::brightness_now(device, &now, away, sun.as_ref())
        });
        if self.brightness != Some(level) {
            if let Some(panel) = &mut self.panel {
                match panel.set_brightness(level) {
                    Ok(()) => self.brightness = Some(level),
                    Err(why) => say(&format!("brightness: {why}")),
                }
            }
        }

        drop(middle);
        let drawing = self.clock();
        // the app's Player: instead of the theme, on the panels it plays on
        let number = self.beside.as_ref().map_or(1, |beside| beside.n + 2) as i64;
        // the panel as a monitor: instead of the theme (mirror.rs)
        let mirrored = crate::mirror::now(number);
        let playing = match mirrored {
            None => crate::player::now(number),
            Some(_) => None,
        };
        let size = match self.model() {
            Some(model) => {
                let (w, h) = self.drawn_size(model, &renderer.theme);
                (w as usize, h as usize)
            }
            None => (
                renderer.theme.width.max(1) as usize,
                renderer.theme.height.max(1) as usize,
            ),
        };
        // the frame as its layers, for the engine to compose, where nothing here needs its
        // pixels (render/scene.py; the main loop's choice of devices/turzx_video.py)
        let layered =
            mirrored.is_none() && playing.is_none() && self.layered_now(&renderer, size, started);
        let mut scene = None;
        let drawn = match (&mirrored, &playing) {
            (Some(source), _) => Ok(Rc::new(self.mirror.frame(source, size, renderer.fps))),
            (None, Some(showing)) => Ok(Rc::new(self.player.frame(showing, size, renderer.fps))),
            (None, None) if layered => {
                match lp_render::prof::part("render", || renderer.render_scene(snapshot, started)) {
                    Ok((Drawing::Scene(mut layers), _)) => {
                        // the message on show, as one more piece over the theme's
                        if let Some(toasts) = &mut self.toasts {
                            let size = layers.size;
                            let laid = lp_render::prof::part("dress", || {
                                toasts.piece(size, started, &renderer)
                            });
                            if let Some(piece) = laid {
                                layers.pieces.push((TOAST_PIECE.into(), piece));
                            }
                        }
                        scene = Some(layers);
                        Err(String::new()) // (the frame goes as its layers below)
                    }
                    Ok((Drawing::Frame(frame), _)) => self.fitted(frame, &renderer),
                    Err(e) => Err(format!("not drawn: {}", e.0)),
                }
            }
            (None, None) => {
                lp_render::prof::part("render", || renderer.render_shared(snapshot, started))
                    .map_err(|e| format!("not drawn: {}", e.0))
                    .and_then(|(frame, _)| self.fitted(frame, &renderer))
            }
        };
        // (what the frame warned of anew, a part left out among it: said once each)
        for warning in renderer.warnings_since(self.warned) {
            say(&format!("theme {}: {warning}", self.shown));
            self.warned += 1;
        }
        if self.playing && playing.is_none() {
            self.player.close(); // (it ended: ffmpeg stops)
        }
        self.playing = playing.is_some();
        if self.mirrored && mirrored.is_none() {
            self.mirror.close();
        }
        self.mirrored = mirrored.is_some();
        let (moving, due) = if let Some(scene) = scene {
            self.meter.drew(self.clock() - drawing);
            self.shown_drawn = None;
            let (mut moving, due) = (renderer.moving, renderer.due);
            moving |= self.toasts.as_ref().is_some_and(ToastLayer::active);
            self.renderer = Some(renderer);
            self.show_scene(scene, started);
            (moving, due)
        } else {
            self.last_scene = None;
            // the theme's frame as drawn: where it changed since the one shown before, if that
            // was the frame the same renderer drew just before it
            let mut drawn_as = None;
            let drawn = drawn
                .map(|frame| {
                    let theirs =
                        (mirrored.is_none() && playing.is_none()).then(|| Rc::clone(&frame));
                    let dressed = lp_render::prof::part("dress", || {
                        self.dressed_frame(frame, &renderer, started)
                    });
                    if theirs.is_some_and(|theirs| Rc::ptr_eq(&theirs, &dressed)) {
                        drawn_as = Some((renderer.serial, renderer.renders));
                    }
                    dressed
                })
                .map(|frame| {
                    self.keep_shown(&frame);
                    let turned = self.turned(frame.clone());
                    if !Rc::ptr_eq(&turned, &frame) {
                        drawn_as = None;
                    }
                    turned
                });
            let follows = match (drawn_as, self.shown_drawn) {
                (Some((serial, count)), Some((before, then))) => {
                    serial == before && count == then + 1
                }
                _ => false,
            };
            let changed = renderer.changed.clone().filter(|_| follows);
            self.shown_drawn = None;
            if drawn.is_ok() {
                self.meter.drew(self.clock() - drawing);
            }
            let (mut moving, due) = (renderer.moving, renderer.due);
            moving |= self.playing
                || self.mirrored
                || self.blend.is_some()
                || self.showing.is_some()
                || self.toasts.as_ref().is_some_and(ToastLayer::active)
                || self.alarm.showing(started);
            self.renderer = Some(renderer);
            match drawn {
                Ok(frame) => {
                    // (the picture's size, as drawn: a quarter turn swapped its sides)
                    let size = match self.turn() % 180 {
                        90 => (frame.size().1, frame.size().0),
                        _ => frame.size(),
                    };
                    let shown = lp_render::prof::part("show", || match &mut self.panel {
                        Some(panel) => panel.show_changed(frame, started, changed.as_deref()),
                        None => Ok(false),
                    });
                    match shown {
                        Ok(found) => {
                            self.frames += 1;
                            bug_for_the_test(self.frames);
                            self.shown_drawn = drawn_as.filter(|_| !found);
                            if let Ok(mut status) = self.status.lock() {
                                status.state = "showing";
                                status.sequence.clone_from(&self.sequence_at);
                                status.size = Some((size.0 as i64, size.1 as i64));
                                status.frames = self.frames;
                                status.theme.clone_from(&self.shown);
                            }
                            if found {
                                if let Some(panel) = &self.panel {
                                    let target = panel.describe();
                                    if let Ok(mut status) = self.status.lock() {
                                        status.target = target;
                                        status.on_panel = true;
                                    }
                                }
                                // (a panel took over from the PNG file: drawn for it from now on)
                                self.had_panel = true;
                                self.relook = true;
                                self.brightness = None;
                            }
                        }
                        Err(Failed::Frame(why)) => say(&format!("frame skipped: {why}")),
                        Err(Failed::Panel(why)) => {
                            self.close_panel();
                            self.failed(&why, started);
                        }
                    }
                }
                Err(why) => {
                    say(&format!("theme {}: {why}", self.shown));
                    let stands_in =
                        (self.refused.as_ref()).is_some_and(|(theme, _)| *theme != self.shown);
                    if stands_in {
                        // (shown in place of one that cannot be shown, and not drawn either)
                        self.dark = true;
                    } else {
                        self.refused = Some((self.shown.clone(), why));
                    }
                    self.renderer = None;
                    // (the transition to it has no frames to go on with: while it waited
                    // for them, no other theme could take its place)
                    self.blend = None;
                }
            }
            (moving, due)
        };

        let _tail = lp_render::prof::Span::new("loop tail");
        if let Some(panel) = &mut self.panel {
            for note in panel.notes() {
                say(&note);
            }
            self.counted.follow(panel.counters(), panel.bit_rate());
        }
        // (what went wrong while no frame went: a theme that stands still finds it too)
        if let Some(why) = self.panel.as_mut().and_then(Display::lost) {
            self.close_panel();
            self.failed(&why, started);
        }
        self.follow_link(false);
        let streams = self.panel.as_ref().is_some_and(Display::streams);
        let fps = self.fps();
        if let Some(stats) = self.meter.tick(started, fps, streams, &self.counted) {
            if let Ok(mut status) = self.status.lock() {
                status.stats = Some(stats);
            }
        }
        if let Some(more) = &mut self.more {
            more.follow(&self.config);
        }

        // pause: while something moves at the frame rate (a panel showing video: its own);
        // otherwise until the next reading, but at least twice a second, so that a seconds
        // clock never skips
        let mut interval = 1.0 / self.fps() as f64;
        if !moving {
            let mut longest = (self.next_sample - started).min(0.5);
            if let Some(due) = due {
                longest = longest.min(due - started);
            }
            interval = interval.max(longest);
        }
        Duration::from_secs_f64((interval - (self.clock() - started)).max(0.0))
    }

    /// The loop, until `stop` is set or the frames asked for are shown. `ending`: why it
    /// ends (Libre Panel quits, the computer sleeps: the panel may go dark), asked when it
    /// ends.
    pub fn run(&mut self, stop: &AtomicBool, ending: &dyn Fn() -> Ending) {
        while !stop.load(Ordering::Relaxed) {
            let mut wait = self.step();
            let drawn = (self.asked.frames).is_some_and(|frames| self.frames >= frames);
            if drawn || self.fatal.is_some() {
                break;
            }
            // (in short naps, so that a stop is followed at once)
            while !wait.is_zero() && !stop.load(Ordering::Relaxed) {
                let nap = wait.min(Duration::from_millis(50));
                std::thread::sleep(nap);
                wait -= nap;
            }
        }
        let checked = self.scenes_same + self.scenes_apart;
        if checked > 0 {
            // (LP_SCENE_CHECK's sum: how many are the same depends on the readings, which
            // the lit rings and bars the engine makes follow to a level)
            say(&format!(
                "scene check: {} of {checked} frames the same as composed here",
                self.scenes_same
            ));
        }
        self.close(ending());
    }

    /// The panel let go: dark where config.toml says so for why the loop ends
    /// (`[device] dark_on_quit`, `dark_on_sleep`).
    pub fn close(&mut self, ending: Ending) {
        // (on the first panel's readings, which close with it)
        if let Some(mut more) = self.more.take() {
            more.close(ending);
        }
        // (dark while the renderer and the panel are still there, as app.py's loop went dark
        // before it closed)
        let device = &self.config.device;
        let dark = match ending {
            Ending::Quit => device.dark_on_quit,
            Ending::Sleep => device.dark_on_sleep,
            Ending::No => false,
        };
        if dark {
            self.go_dark(ending);
        }
        if self.beside.is_some() {
            let owner = self.owner();
            self.hub().forget(owner);
        }
        if self.owns {
            self.company.stop_services();
        }
        self.host.set_judge(None);
        if self.owns {
            self.company.close();
        }
        if let Ok(mut status) = self.status.lock() {
            // What the loop showed stays said while it rests (paused, or stopped), as
            // service.py's status keeps it: the theme, where the frames went, their size
            // and number. Start named no theme for a paused panel, and no panel. What only
            // a running loop has goes: its state, its run, the sources, the numbers, the
            // picture and the panels beside it.
            *status = RunStatus {
                theme: std::mem::take(&mut status.theme),
                frames: status.frames,
                size: status.size,
                target: std::mem::take(&mut status.target),
                model: std::mem::take(&mut status.model),
                mode: status.mode.take(),
                default_theme: std::mem::take(&mut status.default_theme),
                missing_theme: std::mem::take(&mut status.missing_theme),
                missing_why: std::mem::take(&mut status.missing_why),
                ..RunStatus::default()
            };
        }
        if let Some(toasts) = &mut self.toasts {
            toasts.close();
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.close();
        }
        self.close_panel();
    }

    /// go_dark: the panel of this loop dark as it ends (`darken`), at the size of the frame it
    /// was sent last, and the log says so ("the panel went dark, its screen off: Libre Panel
    /// quits") or why not. The quitting goes on either way.
    fn go_dark(&mut self, ending: Ending) {
        let shown = self.status.lock().ok().and_then(|status| status.size);
        let size = shown.or_else(|| self.panel_size());
        // (the size the panel gets: the picture's turned into its way)
        let size = size.map(|(w, h)| {
            if self.turn() % 180 == 90 {
                (h, w)
            } else {
                (w, h)
            }
        });
        let now = self.clock();
        let Some(panel) = &mut self.panel else {
            return;
        };
        let why = match ending {
            Ending::Sleep => "the computer goes to sleep",
            _ => "Libre Panel quits",
        };
        match darken(panel, size, now) {
            Some(Ok(off)) => {
                let off = if off { ", its screen off" } else { "" };
                say(&format!("the panel went dark{off}: {why}"));
            }
            Some(Err(failed)) => say(&format!("the panel did not go dark: {failed}")),
            None => {}
        }
    }
}

/// darken: a panel dark as Libre Panel quits or the computer goes to sleep (app.py's
/// go_dark): a black picture of `size`, its light off, and its screen off where its driver has
/// a command for that (Display::screen_off); the next start lights it again. A slow panel (USB
/// serial) gets no black picture: a whole one takes it up to half a minute. A black picture
/// that does not go is noted, and the light goes off all the same. Whether its screen went
/// off, or why its light did not go off; None for the PNG file that stands in for a panel,
/// which is left as it is.
/// The size a picture is drawn in on `model` for a theme made `made` ("landscape" or
/// "portrait"): the panel's size that way; across the panel where `rotate` turns it a quarter
/// (DeviceConfig::across), whatever way the theme is made.
fn drawn_size_of(device: &lp_config::DeviceConfig, model: &PanelModel, made: &str) -> (i64, i64) {
    match device.across(Some(model)) {
        true => device.picture_size(model),
        false => model.size(made),
    }
}

/// A frame as it goes out: turned `turn` degrees clockwise, one copy of its pixels (none where
/// it is not turned).
fn turned_by(frame: Rc<Image>, turn: i64) -> Rc<Image> {
    match clockwise(turn) {
        Some(turn) => Rc::new(frame.transpose(turn)),
        None => frame,
    }
}

fn darken(panel: &mut Display, size: Option<(i64, i64)>, now: f64) -> Option<Result<bool, String>> {
    if !panel.on_panel() {
        return None;
    }
    if let (false, Some((width, height))) = (panel.slow(), size) {
        // (it stays: a TURZX panel keeps the frame of pixels sent last, not the frame of layers
        // before it, TurzxVideo::keep_last)
        let black = Image::new(
            lp_pixels::Mode::RGB,
            width as usize,
            height as usize,
            &[0, 0, 0],
        );
        if let Err(Failed::Frame(why) | Failed::Panel(why)) = panel.show(Rc::new(black), now) {
            let said = format!("no black picture before going dark: {why}");
            crate::logs::log(crate::logs::Level::Debug, "libre_panel.app", &said);
        }
    }
    Some(panel.set_brightness(0).map(|()| panel.screen_off()))
}

/// shine_kinds: the kinds of moving light a panel shows (render/shine.py): those `[shine]` has
/// on, of the ones the theme shows (`animation.shine`; all where it names none).
fn shine_kinds<'a>(config: &'a Config, theme: &'a lp_theme::Theme) -> Vec<&'a str> {
    let own = theme.shine.as_deref();
    config
        .shine
        .kinds()
        .into_iter()
        .filter(|kind| own.is_none_or(|own| own.iter().any(|o| o == kind)))
        .collect()
}

/// frames_a_second: one where the motion is calm (and nothing streams), else the active
/// mode's own (`own`, not 0), else a streaming display's (`video`; in game mode at most 24),
/// else config.toml's `fps`.
fn frames_a_second(
    streams: bool,
    calm: bool,
    mode: &str,
    own: Option<i64>,
    video: i64,
    fps: i64,
) -> i64 {
    if !streams && calm {
        return 1;
    }
    if let Some(own) = own.filter(|fps| *fps != 0) {
        return own.max(1);
    }
    if streams {
        return match mode {
            "game" => video.min(GAME_STREAM_FPS),
            _ => video,
        }
        .max(1);
    }
    fps.max(1)
}

#[cfg(test)]
mod failure_tests {
    use super::*;

    #[test]
    fn a_panel_that_stays_away_says_each_new_reason_and_not_the_same_one_again() {
        let first = failure_line(0, "no panel found", "", 0);
        assert_eq!(
            first.as_deref(),
            Some("panel not available: no panel found (retrying in the background)")
        );
        // (not plugged in: the same answer at every try is one line)
        assert_eq!(failure_line(1, "no panel found", "no panel found", 0), None);
        assert_eq!(
            failure_line(40, "no panel found", "no panel found", 0),
            None
        );
        // (another answer at a later try is said)
        let next = failure_line(3, "COM4 does not answer", "serial write failed", 0);
        assert_eq!(
            next.as_deref(),
            Some("panel still not available: COM4 does not answer")
        );
        // (and one that changes with every try does not fill the log)
        assert!(failure_line(9, "try 9", "try 8", MORE_REASONS - 1).is_some());
        assert_eq!(failure_line(9, "try 9", "try 8", MORE_REASONS), None);
        // (a new run of failures begins with the first line again, whatever was said before)
        assert!(failure_line(0, "x", "x", MORE_REASONS).is_some());
    }
}

#[cfg(test)]
mod dark_tests {
    use std::sync::{Arc, Mutex};

    use lp_devices::base::{Counters, DeviceError};
    use lp_devices::driver::{Driver, Region};

    use super::*;

    /// A panel's driver the test makes up: what it was asked, in order.
    #[derive(Default)]
    struct Made {
        asked: Arc<Mutex<Vec<String>>>,
        /// a USB serial panel's slow link
        slow: bool,
        /// a command of its own that turns its screen off
        off: bool,
        /// its pictures fail, its light fails
        broken_pictures: bool,
        broken_light: bool,
    }

    impl Driver for Made {
        fn model(&self) -> Option<&'static PanelModel> {
            None
        }
        fn describe(&self) -> String {
            "made up".into()
        }
        fn show(&mut self, frame: &Image, _: Option<Region>) -> lp_devices::base::Result<()> {
            let black = frame.as_bytes().iter().all(|&byte| byte == 0);
            let (w, h) = (frame.width(), frame.height());
            let shown = format!("{w}x{h} {}", if black { "black" } else { "lit" });
            self.asked.lock().unwrap().push(shown);
            match self.broken_pictures {
                true => Err(DeviceError("the picture did not go".into())),
                false => Ok(()),
            }
        }
        fn set_brightness(&mut self, percent: i64) -> lp_devices::base::Result<()> {
            self.asked.lock().unwrap().push(format!("light {percent}"));
            match self.broken_light {
                true => Err(DeviceError("the panel is gone".into())),
                false => Ok(()),
            }
        }
        fn counters(&self) -> Counters {
            Counters::default()
        }
        fn slow(&self) -> bool {
            self.slow
        }
        fn screen_off(&mut self) -> bool {
            self.asked.lock().unwrap().push("screen off".into());
            self.off
        }
        fn close(&mut self) {}
    }

    /// `made` darkened, a frame of 320x480 shown last: what came of it and what it was asked.
    fn darkened(made: Made) -> (Option<Result<bool, String>>, Vec<String>) {
        let asked = Arc::clone(&made.asked);
        let mut panel = Display::of_driver(Box::new(made));
        let went = darken(&mut panel, Some((320, 480)), 1.0);
        let asked = asked.lock().unwrap().clone();
        (went, asked)
    }

    #[test]
    fn a_panel_goes_dark_with_a_black_picture_then_its_light_off_then_its_screen_off() {
        let off = || Made {
            off: true,
            ..Made::default()
        };
        let (went, asked) = darkened(off());
        assert_eq!(went, Some(Ok(true)));
        assert_eq!(asked, ["320x480 black", "light 0", "screen off"]);
        // a slow panel (USB serial, Turing rev. A among them) gets no picture
        let (went, asked) = darkened(Made {
            slow: true,
            ..off()
        });
        assert_eq!(went, Some(Ok(true)));
        assert_eq!(asked, ["light 0", "screen off"]);
        // a panel without a command of its own: its light off alone
        let (went, asked) = darkened(Made::default());
        assert_eq!(went, Some(Ok(false)));
        assert_eq!(asked, ["320x480 black", "light 0", "screen off"]);
    }

    #[test]
    fn a_picture_that_does_not_go_leaves_the_light_to_go_off_and_a_light_that_fails_is_said() {
        let broken = Made {
            off: true,
            broken_pictures: true,
            ..Made::default()
        };
        let (went, asked) = darkened(broken);
        assert_eq!(went, Some(Ok(true)));
        assert_eq!(asked, ["320x480 black", "light 0", "screen off"]);
        let broken = Made {
            off: true,
            broken_light: true,
            ..Made::default()
        };
        let (went, asked) = darkened(broken);
        assert_eq!(went, Some(Err("the panel is gone".to_string())));
        assert_eq!(asked, ["320x480 black", "light 0"]);
    }

    #[test]
    fn the_picture_file_that_stands_in_for_a_panel_is_left_as_it_is() {
        let path = std::env::temp_dir().join(format!("lp-dark-{}.png", std::process::id()));
        let mut file = Display::file(&lp_config::DeviceConfig::default(), path.clone());
        assert_eq!(darken(&mut file, Some((320, 480)), 1.0), None);
        assert!(!path.exists());
    }
}

#[cfg(test)]
mod turn_tests {
    use super::*;
    use lp_config::DeviceConfig;
    use lp_devices::{ms9132, turzx};
    use lp_pixels::Mode;

    /// A picture of `size`, black, a pixel at `at` red.
    fn marked((w, h): (i64, i64), at: (usize, usize)) -> Rc<Image> {
        let mut picture = Image::new(Mode::RGB, w as usize, h as usize, &[0, 0, 0]);
        let n = (at.1 * w as usize + at.0) * 3;
        picture.as_bytes_mut()[n..n + 3].copy_from_slice(&[255, 0, 0]);
        Rc::new(picture)
    }

    /// Where the red pixel is.
    fn red(picture: &Image) -> (usize, usize) {
        let n = picture
            .as_bytes()
            .chunks_exact(3)
            .position(|p| p == [255, 0, 0]);
        let n = n.expect("the red pixel");
        (n % picture.width(), n / picture.width())
    }

    /// A panel of `model` mounted `orientation` and turned `rotate`: the size its picture is
    /// drawn in (for a theme made the way it stands, its version for that way), and the frame
    /// that goes to it, turned as the main loop turns it, of a picture marked at its top left.
    fn shown(id: &str, orientation: &str, rotate: i64) -> ((i64, i64), Rc<Image>) {
        let model = find_model(id).expect("in the catalog");
        let device = DeviceConfig {
            orientation: orientation.into(),
            rotate,
            ..DeviceConfig::default()
        };
        let way = match device.picture_way(Some(model)) {
            "portrait" => "portrait",
            _ => "landscape",
        };
        let drawn = drawn_size_of(&device, model, way);
        (drawn, turned_by(marked(drawn, (0, 0)), rotate))
    }

    /// The framebuffer a frame goes into, where the driver that turns it is this crate's: a
    /// TURZX USB panel's, a panel's on the MS9132 (its model's own turn too).
    fn framebuffer(id: &str, frame: &Image) -> Option<Image> {
        let model = find_model(id)?;
        match model.protocol {
            "usb-turing" => Some(turzx::to_native(frame)),
            "usb-ms9132" => {
                let native = (model.native_width, model.native_height);
                ms9132::turned_to_native(frame, native, ms9132::own_turn(model)).ok()
            }
            _ => None,
        }
    }

    #[test]
    fn a_turn_keeps_the_panel_s_frames_and_turns_the_picture_on_them_clockwise() {
        // a square panel (the TX360, the Valkyrie's revision), a landscape bar (the 9.2" either
        // way, the 12.3"), a Turing serial panel whose framebuffer stands on end (the 3.5"),
        // the 8" of the Hummer case: each mounted as it may be, "" too
        let panels = [
            ("jonsbo-tx360", ""),
            ("valkyrie-b360gt-vk-ms9132", "landscape"),
            ("turing-9.2-usb", "landscape"),
            ("turing-9.2-usb", "portrait"),
            ("turing-9.2-usb", ""),
            ("turing-12.3-usb", "landscape"),
            ("turing-3.5", "portrait"),
            ("turing-3.5", "landscape"),
            ("turing-8", "portrait"),
            ("turing-8", "landscape"),
        ];
        for (id, way) in panels {
            let model = find_model(id).unwrap();
            let square = model.native_width == model.native_height;
            let (upright, frame) = shown(id, way, 0);
            let (w, h) = frame.size();
            assert_eq!(
                (red(&frame), (w as i64, h as i64)),
                ((0, 0), upright),
                "{id} {way}"
            );
            // (where the picture's top left lands: its top right, bottom right, bottom left)
            for (rotate, corner) in [(90, (w - 1, 0)), (180, (w - 1, h - 1)), (270, (0, h - 1))] {
                let (drawn, turned) = shown(id, way, rotate);
                let what = format!("{id} {way} {rotate}");
                // the panel gets frames of the same size: the same way into its framebuffer
                assert_eq!(turned.size(), (w, h), "{what}");
                assert_eq!(red(&turned), corner, "{what}");
                // drawn across a panel that is not square, the other way's size
                let across = rotate != 180 && !square;
                let expected = if across {
                    (upright.1, upright.0)
                } else {
                    upright
                };
                assert_eq!(drawn, expected, "{what}");
                // into the framebuffer as a frame of rotate 0 marked at that corner goes
                if let Some(native) = framebuffer(id, &turned) {
                    let then = framebuffer(id, &marked((w as i64, h as i64), corner)).unwrap();
                    assert_eq!(
                        (native.size(), red(&native)),
                        (then.size(), red(&then)),
                        "{what}"
                    );
                }
            }
        }
    }

    #[test]
    fn across_a_bar_its_theme_is_the_version_for_the_other_way() {
        let bar = find_model("turing-9.2-usb").unwrap();
        let square = find_model("jonsbo-tx360").unwrap();
        let device = |orientation: &str, rotate| DeviceConfig {
            orientation: orientation.into(),
            rotate,
            ..DeviceConfig::default()
        };
        for (orientation, rotate, way, size) in [
            ("landscape", 0, "landscape", (1920, 480)),
            ("landscape", 90, "portrait", (480, 1920)),
            ("landscape", 180, "landscape", (1920, 480)),
            ("landscape", 270, "portrait", (480, 1920)),
            ("portrait", 90, "landscape", (1920, 480)),
            ("portrait", 270, "landscape", (1920, 480)),
            // ("" as each theme is made; across, the bar counts as lying on its side)
            ("", 0, "", (1920, 480)),
            ("", 90, "portrait", (480, 1920)),
        ] {
            let device = device(orientation, rotate);
            assert_eq!(device.picture_way(Some(bar)), way, "{orientation} {rotate}");
            assert_eq!(device.picture_size(bar), size, "{orientation} {rotate}");
            // a theme made the other way is drawn across too (laid out or fitted into it)
            if rotate % 180 == 90 {
                assert_eq!(drawn_size_of(&device, bar, "landscape"), size);
                assert_eq!(drawn_size_of(&device, bar, "portrait"), size);
            }
        }
        // a square panel: a quarter turn turns the frame alone, its theme the same version
        for rotate in [90, 270] {
            let turned = device("landscape", rotate);
            assert!(!turned.across(Some(square)) && turned.across(Some(bar)));
            assert_eq!(turned.picture_way(Some(square)), "landscape");
            assert_eq!(turned.picture_size(square), (480, 480));
        }
        // (a model not known: nothing is taken to stand across)
        assert!(!device("landscape", 90).across(None));
    }

    #[test]
    fn a_frame_is_turned_with_one_copy_and_not_copied_where_it_is_not() {
        let frame = marked((480, 480), (0, 0));
        assert!(Rc::ptr_eq(&turned_by(Rc::clone(&frame), 0), &frame));
        assert!(!Rc::ptr_eq(&turned_by(Rc::clone(&frame), 90), &frame));
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;

    #[test]
    fn the_panel_is_opened_again_for_any_change_of_its_device_but_the_brightness_alone() {
        let was = lp_config::DeviceConfig::default();
        let lit = |change: fn(&mut lp_config::DeviceConfig)| {
            let mut now = was.clone();
            change(&mut now);
            opens_again(&was, &now)
        };
        assert!(!lit(|_| {}));
        assert!(!lit(|d| d.brightness = 30));
        assert!(!lit(|d| {
            d.night = true;
            d.night_from = "sunset".into();
            d.night_brightness = 5;
            d.dark_when_away = false;
            d.away_brightness = 20;
        }));
        assert!(lit(|d| d.rotate = 180));
        assert!(lit(|d| d.rotate = 90));
        assert!(lit(|d| d.model = "majesty-9.16".into()));
        assert!(lit(|d| d.port = "COM3".into()));
        assert!(lit(|d| {
            d.brightness = 30;
            d.orientation = "portrait".into();
        }));
    }
}

#[cfg(test)]
mod canvas_tests {
    use super::*;

    // a 12.3" (293 x 110 mm) and, 30 mm to its right, a 9.2" (227 x 57 mm), their middles level
    const BIG: (f64, f64, f64, f64) = (0.0, 0.0, 292.5, 109.7);
    const BAR: (f64, f64, f64, f64) = (322.5, 26.2, 226.7, 56.7);

    fn told(own: (f64, f64, f64, f64), whole: (f64, f64, f64, f64), panel: i64) -> Option<Value> {
        let rect = |(x, y, w, h): (f64, f64, f64, f64)| {
            Value::List([x, y, w, h].into_iter().map(Value::Float).collect())
        };
        let mut canvas = lp_py::Dict::default();
        canvas.insert("own".into(), rect(own));
        canvas.insert("whole".into(), rect(whole));
        canvas.insert("panel".into(), Value::int(panel));
        canvas.insert("panels".into(), Value::int(2)); // (the two whose size is known)
        Some(Value::Dict(canvas))
    }

    #[test]
    fn a_panel_is_told_where_it_and_all_of_them_stand() {
        let whole = (0.0, 0.0, 322.5 + 226.7, 109.7);
        let rects = [Some(BIG), None, Some(BAR)];
        assert_eq!(canvas_of(&rects, 0), told(BIG, whole, 0));
        assert_eq!(canvas_of(&rects, 2), told(BAR, whole, 2)); // ([[panels]][1]: the third)
        assert_eq!(canvas_of(&rects, 1), None); // (one whose size is not known)
        assert_eq!(canvas_of(&rects, 3), None);
        assert_eq!(canvas_of(&[Some(BIG)], 0), None); // (one panel)
        assert_eq!(canvas_of(&[Some(BIG), None], 0), None);
    }

    #[test]
    fn every_panel_begins_a_change_they_all_make_at_the_same_moment() {
        let first = shared_moment(("media", false));
        assert!((first - wall_clock() - SWEEP_LEAD_S).abs() < 0.05);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(shared_moment(("media", false)), first); // (the panels after take it)
        let ending = shared_moment(("media", true)); // (music stops: another change)
        assert!(ending - first > 0.05, "{ending} {first}");
        assert_eq!(TOGETHER, ["game", "media", "idle"]);
    }

    #[test]
    fn a_mode_sets_the_frame_rate_and_game_mode_slows_a_stream() {
        // (as app.py's _fps: a mode's own rate replaces the stream's 50; game mode without
        // one streams 24 at most; a calm panel that does not stream draws one a second)
        assert_eq!(frames_a_second(true, false, "game", Some(10), 50, 5), 10);
        assert_eq!(
            frames_a_second(true, false, "game", None, 50, 5),
            GAME_STREAM_FPS
        );
        assert_eq!(frames_a_second(true, false, "", None, 50, 5), 50);
        assert_eq!(frames_a_second(true, false, "game", Some(0), 20, 5), 20);
        assert_eq!(frames_a_second(false, false, "", None, 50, 5), 5);
        assert_eq!(frames_a_second(false, false, "night", Some(2), 50, 5), 2);
        assert_eq!(frames_a_second(false, true, "night", Some(2), 50, 5), 1);
        assert_eq!(frames_a_second(true, true, "", None, 25, 5), 25); // (a stream is never calm)
        assert_eq!(frames_a_second(false, false, "", None, 50, 0), 1);
    }
}

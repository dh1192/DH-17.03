//! Where the frames go (devices/auto.py, devices/turzx.py's TurzxDisplay and
//! devices/virtual.py): a TURZX USB panel, which Libre Panel's engine has, a panel of the
//! Hongtai family or the MAJESTY on a serial port, a PNG file, which stands in for a
//! panel, or the panel of a plugin's driver (in the plugin host: plugins.rs PluginDisplay).
//! With `driver = "auto"` a panel that is there is used, otherwise the frames go into
//! the PNG file while a panel is looked for, so that one plugged in later is picked up; a
//! panel that was in use and is gone is not replaced by the file: it is waited for.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use lp_config::DeviceConfig;
use lp_devices::changes::{changed_region, changed_regions};
use lp_devices::driver::Driver;
use lp_devices::hongtai::{HongtaiDisplay, Kind, Timing, BAUD};
use lp_devices::models::{find_model, models_for_usb, PanelModel, PROTOCOLS};
use lp_devices::rate::VideoState;
use lp_devices::serial::{ports, SerialPort};
use lp_devices::turzx::{Setup, Turzx, Video};
use lp_pixels::Image;

/// The drivers this build has; config.toml's `driver` names one, or one a plugin brings.
/// (A plugin cannot take these names: plugins.rs BUILT_IN_PARTS.)
pub const DRIVERS: [&str; 4] = ["auto", "virtual", "turzx", "hongtai"];
/// While frames go into the PNG file, a panel is looked for this often.
const PROBE_S: f64 = 5.0;

enum Panel {
    /// frames written to a PNG file (none: kept nowhere)
    File {
        path: Option<PathBuf>,
    },
    Hongtai {
        display: Box<HongtaiDisplay<SerialPort>>,
        port: String,
        model: Option<&'static PanelModel>,
    },
    Turzx(Turzx),
    /// a serial panel or another maker's USB screen, and the frame it was sent last
    Other {
        driver: Box<dyn Driver>,
        previous: Option<Rc<Image>>,
    },
}

/// The driver of a protocol of the panels that are neither TURZX USB nor the Hongtai family
/// (turzx.py's SERIAL_DRIVERS and OTHER_DRIVERS), opened; None for a protocol this build has
/// no driver for.
fn other(
    device: &DeviceConfig,
    model: Option<&'static PanelModel>,
    protocol: &str,
) -> Option<Result<Panel, String>> {
    let opened: Result<Box<dyn Driver>, String> = match protocol {
        "usb-udisp" => {
            let mut driver = lp_devices::udisp::Udisp::new(
                lp_devices::udisp::Options {
                    jpeg: device.jpeg.clone(),
                    jpeg_quality: device.jpeg_quality,
                    fps: device.video.fps,
                },
                model,
            );
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-beada" => {
            let mut driver = lp_devices::beada::Beada::new(model, device.brightness);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-thermaltake" => {
            let mut driver = lp_devices::thermaltake::Thermaltake::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-thermalright" => {
            let mut driver = lp_devices::thermalright::Trofeo::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-aigo" => {
            let mut driver = lp_devices::aigo::Aigo::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-valkyrie" => {
            let mut driver = lp_devices::valkyrie::Valkyrie::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-nzxt" => {
            let mut driver = lp_devices::nzxt::Kraken::new(model, device.brightness);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-jonsbo" => {
            let mut driver =
                lp_devices::jonsbo_zc360::Zc360::new(model, &device.port, device.brightness);
            driver.numbers = Some(Box::new(zc360_numbers));
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        // (only where device.model names it: never by auto, USB-to-HDMI adapters have the chip)
        "usb-ms9132" => {
            let mut driver = lp_devices::ms9132::Ms9132::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        "usb-lianli" => {
            let mut driver = lp_devices::lianli::LianLi::new(model);
            driver.open().map(|()| Box::new(driver) as Box<dyn Driver>)
        }
        _ => {
            return serial(device, model, protocol, true).map(|opened| {
                opened
                    .map(|driver| Panel::Other {
                        driver,
                        previous: None,
                    })
                    .map_err(|e| e.0)
            })
        }
    }
    .map_err(|e| e.0);
    Some(opened.map(|driver| Panel::Other {
        driver,
        previous: None,
    }))
}

/// "Which is which?" on the ZC-360's three screens: each its number, while it shows.
fn zc360_numbers(size: (usize, usize)) -> Option<Vec<Image>> {
    if !crate::identify::showing() {
        return None;
    }
    let home = crate::home::Home::find().ok()?;
    let env = lp_theme::Env {
        fonts_dir: home.fonts(),
    };
    (1..=lp_devices::jonsbo_zc360::SCREENS)
        .map(|n| crate::identify::picture(&env, n, size, crate::identify::ACCENT).ok())
        .collect()
}

/// A serial panel of a family the driver of which is SerialPanel's (turzx.py's SERIAL_DRIVERS
/// but the Hongtai family and the DS916): `configured`, as config.toml names its model, or
/// found by auto.
fn serial(
    device: &DeviceConfig,
    model: Option<&'static PanelModel>,
    protocol: &str,
    configured: bool,
) -> Option<Result<Box<dyn Driver>, lp_devices::base::DeviceError>> {
    use lp_devices::serial_panel::{RevA, RevB, RevD, SerialPanel, WeAct};
    macro_rules! opened {
        ($family:expr) => {{
            let mut panel = SerialPanel::new($family, model, configured, &device.port);
            Some(panel.open().map(|()| Box::new(panel) as Box<dyn Driver>))
        }};
    }
    match protocol {
        "serial-a" => opened!(RevA),
        "serial-b" => opened!(RevB::default()),
        "serial-d" => opened!(RevD),
        "serial-weact" => opened!(WeAct),
        "serial-c" => {
            use lp_devices::turing_rev_c;
            let mut panel = turing_rev_c::panel(model, configured, &device.port);
            let mut opening = |port: &str| {
                lp_devices::serial::SerialPort::open(port, 115_200, true)
                    .map(|link| Box::new(link) as Box<dyn lp_devices::link::Link>)
            };
            let opened = turing_rev_c::open(
                &mut panel,
                &device.port,
                &lp_devices::serial::ports,
                &mut opening,
            );
            Some(opened.map(|()| Box::new(panel) as Box<dyn Driver>))
        }
        "serial-jonsbo" => {
            let mut panel = lp_devices::jonsbo_ds916::Ds916::new(model, &device.port);
            Some(panel.open().map(|()| Box::new(panel) as Box<dyn Driver>))
        }
        _ => None,
    }
}

/// other_usb_model: the USB screen of another maker on the bus, as `auto` finds it, in this
/// order (turzx.py's: Lian Li, Thermalright, BeadaPanel, NZXT, Thermaltake, udisp; then AIGO
/// and Valkyrie), without opening it.
pub fn other_usb_model() -> Option<&'static PanelModel> {
    lp_devices::lianli::present_model()
        .or_else(lp_devices::thermalright::present_model)
        .or_else(lp_devices::beada::present_model)
        .or_else(lp_devices::nzxt::present_model)
        .or_else(lp_devices::thermaltake::present_model)
        .or_else(lp_devices::udisp::present_model)
        .or_else(lp_devices::aigo::present_model)
        .or_else(lp_devices::valkyrie::present_model)
}

/// output_path: the file of `[device] output`; a relative one is inside the settings folder.
fn output_path(output: &str, settings: &Path) -> Option<PathBuf> {
    if output.is_empty() {
        return None;
    }
    let path = PathBuf::from(output);
    Some(if path.is_absolute() {
        path
    } else {
        settings.join(path)
    })
}

/// Where the frames of `[device] output` (`path`) are written with the rights Libre Panel has
/// (rights.py): without the highest rights where it says; with them only into a folder that
/// nobody without them may change (the nearest one that is there, as `checked` judges it:
/// lp_devices::rights::checked), and into that folder as it was judged, its links followed;
/// none elsewhere. config.toml, which names it, and a Windows user's settings folder are the
/// user's own, which every program the user runs may change (a link in the folder too): the
/// frame would be written with the rights over whatever file they lead to.
fn writable(path: &Path, checked: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    let name = path.file_name()?;
    let mut folder = path.parent()?;
    let mut below = Vec::new();
    while !folder.exists() {
        below.push(folder.file_name()?);
        folder = folder.parent()?;
    }
    let mut place = checked(folder)?;
    place.extend(below.into_iter().rev());
    Some(place.join(name))
}

/// The file the frames go to (`output_path`, `writable`), and the one named but held back
/// from the highest rights.
pub(crate) fn output_place(output: &str, settings: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    match output_path(output, settings) {
        Some(path) => match writable(&path, lp_devices::rights::checked) {
            Some(place) => (Some(place), None),
            None => (None, Some(path)),
        },
        None => (None, None),
    }
}

/// What the log says, once a run, of a picture file held back from the highest rights.
fn held_back_note(path: &Path) -> Option<String> {
    static SAID: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.iter().any(|known| known == path) {
        return None;
    }
    said.push(path.to_path_buf());
    Some(format!(
        "{} is not written: Libre Panel runs with the highest rights, and programs without them \
         may change that folder; name a file in a folder that only administrators may change \
         (device.output in config.toml), or none",
        path.display()
    ))
}

/// A panel of the Hongtai family on a port: the port config.toml names, else the first whose
/// USB ids are the family's.
fn hongtai_model_matches(model: &str, ids: (u16, u16)) -> bool {
    model != "majesty-9.16" || ids == lp_devices::hongtai::MAJESTY_USB
}

fn hongtai_port(device: &DeviceConfig) -> Option<(String, Kind, Option<&'static PanelModel>)> {
    for port in ports() {
        if !device.port.is_empty() && port.device != device.port {
            continue;
        }
        let Some(ids) = port.vid.zip(port.pid) else {
            continue;
        };
        if !hongtai_model_matches(&device.model, ids) {
            continue;
        }
        let Some(kind) = Kind::of_usb(ids) else {
            continue;
        };
        let model = find_model(&device.model).or_else(|| {
            (models_for_usb(ids.0, ids.1, port.serial_number.as_deref()).into_iter()).next()
        });
        return Some((port.device, kind, model));
    }
    None
}

fn hongtai(device: &DeviceConfig) -> Result<Panel, String> {
    let Some((port, kind, model)) = hongtai_port(device) else {
        return Err("no panel of the Hongtai family was found on a serial port".into());
    };
    // (a MAJESTY let go a moment ago hangs where its port is opened before its rest is over)
    lp_devices::hongtai::rest(&port);
    let link = SerialPort::open(&port, BAUD, false).map_err(|e| e.to_string())?;
    let native = model.map(|m| (m.native_width, m.native_height));
    let (display, _identity) = HongtaiDisplay::open(link, kind, native, &port, Timing::PANEL)
        .map_err(|e| e.to_string())?;
    Ok(Panel::Hongtai {
        display: Box::new(display),
        port,
        model,
    })
}

/// The TURZX USB panel `[device]` and `[video]` name, opened by Libre Panel's engine.
fn turzx(device: &DeviceConfig, settings: &Path, brightness: i64) -> Result<Panel, String> {
    let Some(engine) = lp_devices::engine::find_engine() else {
        return Err(
            "Libre Panel's engine (libre-panel-engine) is not here: it has the TURZX panels".into(),
        );
    };
    if !lp_devices::engine::can_send(&engine) {
        return Err(format!(
            "{} cannot have a panel (an engine of before)",
            engine.display()
        ));
    }
    let video = &device.video;
    // (the tests' simulated panel instead of USB, whether it is on the bus, and more
    // arguments for the engine: believed only where no program without this program's
    // rights can have set them, lp_rights)
    let env = |name: &str| lp_devices::rights::believed_var(name);
    let setup = Setup {
        engine,
        model: find_model(&device.model),
        beside: device.beside.clone(),
        video: Video {
            mode: video.mode.clone(),
            fps: video.fps,
            device_fps: video.device_fps,
            crf: video.crf,
            preset: video.preset.clone(),
            keyframe_s: video.keyframe_s,
            maxrate: video.maxrate.clone(),
            profile: video.profile.clone(),
            engine_encoder: video.engine_encoder.clone(),
            local_clip: video.local_clip.clone(),
            video_range: device.video_range.clone(),
            engine_layers: video.engine_layers,
        },
        still: device.still.clone(),
        brightness,
        state: Some(VideoState::in_folder(settings)),
        test_link: env("LP_ENGINE_LINK"),
        test_present: env("LP_ENGINE_PRESENT").map(PathBuf::from),
        test_args: env("LP_ENGINE_ARGS")
            .map(|args| args.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default(),
    };
    Turzx::open(setup)
        .map(Panel::Turzx)
        .map_err(|e| e.to_string())
}

/// What the start screen opens a TURZX USB panel with for its files (panel_files.py's
/// open_panel): the engine, the model asked for and the models the other panels name; the
/// tests' simulated panel as for the video.
pub fn files_setup(
    model: Option<&'static lp_devices::models::PanelModel>,
    beside: &[String],
) -> Result<Setup, String> {
    let Some(engine) = lp_devices::engine::find_engine() else {
        return Err(
            "Libre Panel's engine (libre-panel-engine) is not here: it has the TURZX panels".into(),
        );
    };
    let env = |name: &str| lp_devices::rights::believed_var(name);
    let text = |t: &str| t.to_string();
    Ok(Setup {
        engine,
        model,
        beside: beside.to_vec(),
        video: Video {
            mode: text("off"),
            fps: 0,
            device_fps: 0,
            crf: 0,
            preset: String::new(),
            keyframe_s: 0.0,
            maxrate: String::new(),
            profile: String::new(),
            engine_encoder: String::new(),
            local_clip: String::new(),
            video_range: text("auto"),
            engine_layers: false,
        },
        still: text("auto"),
        brightness: 0,
        state: None,
        test_link: env("LP_ENGINE_LINK"),
        test_present: env("LP_ENGINE_PRESENT").map(PathBuf::from),
        test_args: env("LP_ENGINE_ARGS")
            .map(|args| args.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default(),
    })
}

/// TurzxDisplay: the panel `[device]` names by its model's protocol; with the model "auto"
/// a TURZX USB panel, else one of the Hongtai family on a serial port.
fn any_panel(device: &DeviceConfig, settings: &Path, brightness: i64) -> Result<Panel, String> {
    match find_model(&device.model).map(|model| (model, model.protocol)) {
        Some((_, "usb-turing")) => turzx(device, settings, brightness),
        Some((_, "serial-hongtai")) => hongtai(device),
        Some((model, protocol)) => {
            if let Some(opened) = other(device, Some(model), protocol) {
                return opened;
            }
            let name = PROTOCOLS
                .iter()
                .find(|(id, _)| *id == protocol)
                .map_or(protocol, |(_, name)| name);
            Err(format!(
                "{}: the {name} protocol is not implemented yet. Use driver = \"virtual\" \
                 meanwhile; see docs/HARDWARE.md for the plan.",
                model.label()
            ))
        }
        None => match turzx(device, settings, brightness) {
            Ok(panel) => Ok(panel),
            Err(why) => {
                // another maker's USB screen, else a panel on a serial port
                if let Some(model) = other_usb_model() {
                    if let Some(Ok(panel)) = other(device, Some(model), model.protocol) {
                        return Ok(panel);
                    }
                }
                // a JONSBO ZC-360 with its three screens free
                if lp_devices::jonsbo_zc360::all_free() {
                    let model = find_model(lp_devices::jonsbo_zc360::MODEL_ID);
                    if let Some(opened) = other(device, model, "usb-jonsbo") {
                        return opened;
                    }
                }
                // else a panel on a serial port
                match lp_devices::ports::find_port(None, &device.port) {
                    Ok(Some(found)) if found.model.protocol != "serial-hongtai" => {
                        let protocol = found.model.protocol;
                        match serial(device, Some(found.model), protocol, false) {
                            Some(opened) => opened
                                .map(|driver| Panel::Other {
                                    driver,
                                    previous: None,
                                })
                                .map_err(|e| e.0),
                            None => hongtai(device).map_err(|_| why),
                        }
                    }
                    Err(e) if !device.port.is_empty() => Err(e.0),
                    _ => hongtai(device).map_err(|_| why),
                }
            }
        },
    }
}

/// Why a frame was not shown.
pub enum Failed {
    /// the frame cannot be shown (too detailed for the panel): it is skipped
    Frame(String),
    /// the panel failed: it is opened again
    Panel(String),
}

/// The panel of config.toml's `[device]`, as its driver finds it.
pub struct Display {
    device: DeviceConfig,
    settings: PathBuf,
    panel: Panel,
    brightness: i64,
    /// `driver = "auto"` writing the PNG file: when a panel is looked for again
    next_probe: f64,
    notes: Vec<String>,
}

impl Display {
    /// The panel opened at `now` (the loop's clock), at `brightness`. `had_panel`: one was in
    /// use before (`driver = "auto"` waits for it then, where it would write the file).
    pub fn open(
        device: &DeviceConfig,
        settings: &Path,
        brightness: i64,
        had_panel: bool,
        now: f64,
    ) -> Result<Display, String> {
        let (output, held_back) = output_place(&device.output, settings);
        let file = || Panel::File {
            path: output.clone(),
        };
        let mut notes = Vec::new();
        let panel = match device.driver.as_str() {
            "virtual" => file(),
            "turzx" => any_panel(device, settings, brightness)?,
            "hongtai" => hongtai(device)?,
            "auto" => match any_panel(device, settings, brightness) {
                Ok(panel) => panel,
                Err(why) if had_panel => return Err(why), // (as the panel said it)
                Err(why) => {
                    notes.push(format!(
                        "no panel in use ({why}); rendering to {} and looking for a panel \
                         every {PROBE_S} s",
                        device.output
                    ));
                    file()
                }
            },
            other => match crate::plugins::PluginDisplay::open(settings, device) {
                Some(opened) => Panel::Other {
                    driver: Box::new(opened?),
                    previous: None,
                },
                None => {
                    // (create_display's words; a plugin's drivers among them)
                    let mut known: Vec<String> = DRIVERS.map(String::from).to_vec();
                    known.extend(crate::plugins::driver_names(settings));
                    known.sort_unstable();
                    return Err(format!(
                        "unknown display driver {} (available: {})",
                        lp_py::repr(other),
                        known.join(", ")
                    ));
                }
            },
        };
        if let (Panel::File { .. }, Some(held_back)) = (&panel, held_back) {
            notes.extend(held_back_note(&held_back));
        }
        Ok(Display {
            device: device.clone(),
            settings: settings.to_path_buf(),
            panel,
            brightness,
            next_probe: now + PROBE_S,
            notes,
        })
    }

    /// A display that writes its frames to `path` and nothing else.
    /// A display of a driver of the app's own: a test's, a clip's recorder (clip.rs).
    pub(crate) fn of_driver(driver: Box<dyn Driver>) -> Display {
        Display {
            device: DeviceConfig::default(),
            settings: PathBuf::new(),
            panel: Panel::Other {
                driver,
                previous: None,
            },
            brightness: 60,
            next_probe: 0.0,
            notes: Vec::new(),
        }
    }

    pub fn file(device: &DeviceConfig, path: PathBuf) -> Display {
        Display {
            device: DeviceConfig {
                driver: "virtual".into(),
                ..device.clone()
            },
            settings: PathBuf::new(),
            panel: Panel::File { path: Some(path) },
            brightness: device.brightness,
            next_probe: f64::INFINITY,
            notes: Vec::new(),
        }
    }

    /// Whether frames go to a panel: only a panel is turned, never the PNG file that stands
    /// in for one.
    pub fn on_panel(&self) -> bool {
        !matches!(self.panel, Panel::File { .. })
    }

    /// The model of the panel that is there, where it is known.
    pub fn model(&self) -> Option<&'static PanelModel> {
        match &self.panel {
            Panel::File { .. } => None,
            Panel::Hongtai { model, .. } => *model,
            Panel::Turzx(panel) => panel.model(),
            Panel::Other { driver, .. } => driver.model(),
        }
    }

    /// A slow link (pixels over a serial port): the motion is kept calm with `[device] motion`
    /// "auto", and the parts that changed go one by one.
    pub fn slow(&self) -> bool {
        matches!(&self.panel, Panel::Other { driver, .. } if driver.slow())
    }

    /// The frames a second of a panel that wants every frame where its driver says (a udisp
    /// display: fewer than `[video] fps` where it takes fewer); None: `[video] fps`.
    pub fn stream_fps(&self) -> Option<i64> {
        match &self.panel {
            Panel::Other { driver, .. } if driver.streaming() => Some(driver.stream_fps()),
            _ => None,
        }
    }

    /// Whether the panel shows video: it is drawn for at `[video] fps`.
    /// Whether a graph's window may leave its pixels out: frames go as their layers to an
    /// engine that cuts such a window itself (Piece::left_out).
    pub fn cuts_windows(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.cuts_views())
    }

    /// Whether frames go as their layers to an engine that makes lit rings itself
    /// (renderer.native_rings).
    pub fn makes_rings(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.makes_rings())
    }

    /// Whether frames go as their layers to an engine that makes lit bars itself
    /// (renderer.native_bars).
    pub fn makes_bars(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.makes_bars())
    }

    /// Whether frames go as their layers to an engine that lays a fan's pictures it makes
    /// itself (renderer.native_fans).
    pub fn makes_fans(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.makes_fans())
    }

    /// Whether frames go as their layers to an engine that draws a light field up and lays
    /// their layers in front of it (renderer.native_lights).
    pub fn draws_lights(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.draws_lights())
    }

    pub fn streams(&self) -> bool {
        match &self.panel {
            Panel::Turzx(panel) => panel.streams(),
            Panel::Other { driver, .. } => driver.streaming(),
            _ => false,
        }
    }

    /// How the pictures get to the panel, for the log (after `describe`): "" where the
    /// description says it all.
    pub fn way(&self) -> String {
        match &self.panel {
            Panel::Turzx(panel) => panel.way(),
            _ => String::new(),
        }
    }

    pub fn describe(&self) -> String {
        match &self.panel {
            Panel::File { path: Some(path) } => {
                // (virtual.py's describe, in the app's language)
                let path = lp_py::Value::Str(path.display().to_string());
                lp_i18n::t_format("PNG file {path}", &[("path", path)])
                    .unwrap_or_else(|why| why.msg)
            }
            Panel::File { path: None } => lp_i18n::t("virtual display"),
            Panel::Hongtai { port, model, .. } => match model {
                Some(model) => format!("{} on {port}", model.label()),
                None => format!("panel on {port}"),
            },
            Panel::Turzx(panel) => panel.describe(),
            Panel::Other { driver, .. } => driver.describe(),
        }
    }

    /// The frame shown; `now`: the time it was drawn for, on the loop's clock (a panel
    /// showing video gets it on its time). While `driver = "auto"` writes the PNG file, a
    /// panel is looked for every few seconds and takes over when one is there: true then
    /// (the frame went to it, and what is shown is to be drawn for it from now on).
    pub fn show(&mut self, frame: Rc<Image>, now: f64) -> Result<bool, Failed> {
        self.show_changed(frame, now, None)
    }

    /// show, the frame differing from the one shown before only in `changed` (x0, y0, x1, y1;
    /// None: anywhere): a panel showing video compares the two only there.
    pub fn show_changed(
        &mut self,
        frame: Rc<Image>,
        now: f64,
        changed: Option<&[(i64, i64, i64, i64)]>,
    ) -> Result<bool, Failed> {
        let mut found = false;
        if self.device.driver == "auto" && !self.on_panel() && now >= self.next_probe {
            self.next_probe = now + PROBE_S;
            if let Ok(panel) = any_panel(&self.device, &self.settings, self.brightness) {
                self.panel = panel;
                self.notes.push(format!("panel found: {}", self.describe()));
                found = true;
            }
        }
        let failed = |e: lp_devices::base::DeviceError| {
            if e.is_frame() {
                Failed::Frame(e.0)
            } else {
                Failed::Panel(e.0)
            }
        };
        match &mut self.panel {
            Panel::File { path: Some(path) } => {
                lp_devices::png::save(&frame, path).map_err(Failed::Panel)
            }
            Panel::File { path: None } => Ok(()),
            Panel::Hongtai { display, .. } => display.show(&frame).map_err(failed),
            Panel::Turzx(panel) => panel
                .show_changed(frame, Some(now), changed)
                .map_err(failed),
            Panel::Other { driver, previous } => {
                // app.py's loop: a streaming display every frame whole; a slow one the parts
                // that changed, each on its own; the others the box around what changed
                let parts: Vec<Option<lp_devices::driver::Region>> = if driver.streaming() {
                    vec![None]
                } else if driver.slow() {
                    let parts = changed_regions(previous.as_deref(), &frame, 24, 4);
                    if parts.is_empty() {
                        return Ok(found);
                    }
                    parts.into_iter().map(Some).collect()
                } else {
                    match changed_region(previous.as_deref(), &frame) {
                        Some(region) => vec![Some(region)],
                        None => return Ok(found),
                    }
                };
                let shown = driver.show_parts(&frame, &parts).map_err(failed);
                *previous = match (&shown, driver.streaming()) {
                    (Ok(()), false) => Some(frame),
                    _ => None,
                };
                shown
            }
        }?;
        Ok(found)
    }

    /// set_range: the range a colour check compares on a panel showing video (None: its
    /// own again).
    /// Whether a frame may come as its layers (`show_scene`): video through an engine that
    /// composes them.
    pub fn takes_scenes(&self) -> bool {
        matches!(&self.panel, Panel::Turzx(panel) if panel.takes_scenes())
    }

    /// show_scene: the frame `scene` as its layers, drawn for `now`, turned half a turn where
    /// `half`: the pieces the engine has from the frame before go as their key alone.
    pub fn show_scene(
        &mut self,
        scene: &lp_render::scene::SceneFrame,
        now: f64,
        half: bool,
    ) -> Result<(), Failed> {
        use lp_devices::scene::{BarLayer, Entry, Ground, How, LaidLayer, Layer, RingLayer};
        let Panel::Turzx(panel) = &mut self.panel else {
            return Err(Failed::Frame("this panel takes no frames of layers".into()));
        };
        // (a ring, a bar or a fan the engine makes: what it is made of, its pixels and its
        // glow's left out; one made for an engine that makes them where this one does not, or
        // one it does not take as it is: its pixels, and its glow's)
        #[derive(Default)]
        struct Made {
            ring: Option<Rc<RingLayer>>,
            bar: Option<Rc<BarLayer>>,
            laid: Option<Rc<LaidLayer>>,
            layer: Option<lp_pixels::Image>,
            light: Option<lp_pixels::Image>,
        }
        let (rings, bars) = (panel.makes_rings(), panel.makes_bars());
        let fans = panel.makes_fans();
        let made: Vec<Made> = scene
            .pieces
            .iter()
            .map(|(_, piece)| {
                let mut out = Made::default();
                if panel.knows_piece(Rc::as_ptr(piece) as usize) {
                    return out;
                }
                if let Some(ring) = piece.ring.as_ref().filter(|r| rings && r.fits()) {
                    out.ring = Some(Rc::clone(ring));
                    return out;
                }
                if let Some(bar) = piece.bar.as_ref().filter(|b| bars && b.fits()) {
                    // (its glow where the engine makes it: a piece moved goes as its pixels)
                    let glow_there = match (&piece.light, bar.base.glow) {
                        (Some(light), Some(g)) => {
                            bar.glow && (light.x, light.y) == (g.area.0, g.area.1)
                        }
                        (None, _) => !bar.glow,
                        (Some(_), None) => false,
                    };
                    if glow_there {
                        out.bar = Some(Rc::clone(bar));
                        return out;
                    }
                }
                // (laid by the engine of what it makes: a piece of no light of its own)
                if let Some(laid) = piece.laid.as_ref().filter(|l| fans && l.fits()) {
                    if !piece.add && piece.light.is_none() {
                        out.laid = Some(Rc::clone(laid));
                        return out;
                    }
                }
                if piece.left_out.is_some() && piece.made.is_some() {
                    out.layer = Some(piece.whole().into_owned());
                }
                if let Some(light) = piece.light.as_ref().filter(|l| l.left_out.is_some()) {
                    out.light = Some(light.whole().into_owned());
                }
                out
            })
            .collect();
        let ground = match &scene.ground {
            lp_render::scene::Ground::Colour(rgb) => Ground::Colour(*rgb),
            lp_render::scene::Ground::Picture(picture) => Ground::Picture(picture),
            lp_render::scene::Ground::Light(light) => Ground::Light {
                fw: light.fw as u32,
                fh: light.fh as u32,
                levels: &light.small,
                keep: Rc::clone(light) as Rc<dyn std::any::Any>,
            },
        };
        let entries: Vec<Entry<'_>> = scene
            .pieces
            .iter()
            .zip(&made)
            .map(|((_, piece), made)| {
                let key = Rc::as_ptr(piece) as usize;
                if panel.knows_piece(key) {
                    return Entry::Known(key);
                }
                // (as Renderer._composite lays them on the opaque frame)
                let mut layers = Vec::with_capacity(2);
                if piece.add {
                    // (light is never left out: only a window cut from a strip is)
                    layers.push(Layer {
                        image: &piece.layer,
                        x: piece.x,
                        y: piece.y,
                        how: How::Add,
                        cut: None,
                        left_out: None,
                        ring: None,
                        bar: None,
                        laid: None,
                    });
                } else {
                    // (what its layer is cut from, as devices/engine.py's _view takes it: a
                    // piece with no light of its own; and always where its pixels were left
                    // out, which that cut gives)
                    let cut = piece
                        .cut
                        .as_ref()
                        .filter(|_| piece.light.is_none() || piece.left_out.is_some())
                        .map(|parts| {
                            parts
                                .iter()
                                .map(|part| lp_devices::scene::Cut {
                                    image: Rc::clone(&part.image),
                                    grown: part.growth.as_ref().and_then(|growth| {
                                        let base = growth.base.upgrade()?;
                                        Some((base, growth.shift, growth.keep))
                                    }),
                                    sx: part.sx,
                                    sy: part.sy,
                                    dx: part.dx,
                                    dy: part.dy,
                                    w: part.w,
                                    h: part.h,
                                })
                                .collect()
                        });
                    layers.push(Layer {
                        image: made.layer.as_ref().unwrap_or(&piece.layer),
                        x: piece.x,
                        y: piece.y,
                        how: How::Over,
                        cut,
                        left_out: if made.layer.is_some() {
                            None
                        } else {
                            piece.left_out
                        },
                        ring: made.ring.clone(),
                        bar: made.bar.clone(),
                        laid: made.laid.clone(),
                    });
                    // (a bar the engine makes: its glow goes with it)
                    if let Some(light) = piece.light.as_ref().filter(|_| made.bar.is_none()) {
                        layers.push(Layer {
                            image: made.light.as_ref().unwrap_or(&light.layer),
                            x: light.x,
                            y: light.y,
                            how: How::Add,
                            cut: None,
                            left_out: None,
                            ring: None,
                            bar: None,
                            laid: None,
                        });
                    }
                }
                let keep: Rc<dyn std::any::Any> = Rc::clone(piece) as Rc<dyn std::any::Any>;
                Entry::New { key, keep, layers }
            })
            .collect();
        let failed = |e: lp_devices::base::DeviceError| {
            if e.is_frame() {
                Failed::Frame(e.0)
            } else {
                Failed::Panel(e.0)
            }
        };
        panel
            .show_scene(&ground, entries, scene.size, Some(now), half)
            .map_err(failed)
    }

    /// The pixels of the frame that went last as its layers: what stays on the panel when it
    /// closes.
    pub fn keep_last(&mut self, frame: Rc<Image>) {
        if let Panel::Turzx(panel) = &mut self.panel {
            panel.keep_last(frame);
        }
    }

    /// The frame of layers the engine composed last, whole (for the checks of LP_SCENE_CHECK).
    pub fn shown(&self, timeout: std::time::Duration) -> Option<Image> {
        match &self.panel {
            Panel::Turzx(panel) => panel.shown(timeout),
            _ => None,
        }
    }

    pub fn set_range(&mut self, range: Option<&str>) {
        if let Panel::Turzx(panel) = &mut self.panel {
            panel.set_range(range.map(str::to_string));
        }
    }

    /// The kind of picture a frame goes to the panel as (the panel test's speed names it).
    pub fn picture(&self) -> String {
        match &self.panel {
            Panel::Other { driver, .. } => driver.picture(),
            _ => "RGB565".into(),
        }
    }

    /// The layout of JPEG the panel is sent (another maker's screen that takes JPEG), None
    /// for a panel that is sent no JPEG of a layout to choose.
    pub fn jpeg_layout(&self) -> Option<String> {
        match &self.panel {
            Panel::Other { driver, .. } => driver.jpeg_layout(),
            _ => None,
        }
    }

    /// set_jpeg: the panel's pictures as JPEG of `layout` from now on, the next one whole.
    pub fn set_jpeg(&mut self, layout: &str) -> Result<(), String> {
        match &mut self.panel {
            Panel::Other { driver, previous } => {
                *previous = None;
                driver.set_jpeg(layout).map_err(|e| e.0)
            }
            _ => Ok(()),
        }
    }

    pub fn set_brightness(&mut self, percent: i64) -> Result<(), String> {
        self.brightness = percent;
        match &mut self.panel {
            Panel::File { .. } => Ok(()),
            Panel::Hongtai { display, .. } => {
                display.set_brightness(percent).map_err(|e| e.to_string())
            }
            Panel::Turzx(panel) => panel.set_brightness(percent).map_err(|e| e.to_string()),
            Panel::Other { driver, .. } => driver.set_brightness(percent).map_err(|e| e.0),
        }
    }

    /// screen_off: the panel's own command that turns its screen off, where its driver has one
    /// (Turing rev. A, BeadaPanel and others: Driver::screen_off); whether it did. A TURZX USB
    /// panel and the Hongtai family have none here, as in the Python app: their light goes
    /// off alone. The next opening turns the screen on again.
    pub fn screen_off(&mut self) -> bool {
        match &mut self.panel {
            Panel::Other { driver, .. } => driver.screen_off(),
            _ => false,
        }
    }

    /// What the panel's driver counted since it was opened (none for the PNG file).
    pub fn counters(&self) -> lp_devices::base::Counters {
        match &self.panel {
            Panel::File { .. } => lp_devices::base::Counters::default(),
            Panel::Hongtai { display, .. } => display.counters(),
            Panel::Turzx(panel) => panel.counters(),
            Panel::Other { driver, .. } => driver.counters(),
        }
    }

    /// The video's bit rate cap in force, Mbit/s (0: no video).
    pub fn bit_rate(&self) -> f64 {
        match &self.panel {
            Panel::Turzx(panel) => panel.bit_rate(),
            _ => 0.0,
        }
    }

    /// What went wrong with the panel while no frame went to it, as its driver's own thread
    /// found it, taken; None for nothing (the app lets the panel go and opens it again).
    pub fn lost(&mut self) -> Option<String> {
        match &mut self.panel {
            Panel::Hongtai { display, .. } => display.take_fault().map(|why| why.0),
            _ => None,
        }
    }

    /// What the panel's driver noted for the log since it was last asked.
    pub fn notes(&mut self) -> Vec<String> {
        let mut notes = std::mem::take(&mut self.notes);
        match &mut self.panel {
            Panel::Turzx(panel) => notes.extend(panel.notes()),
            Panel::Hongtai { display, .. } => notes.extend(display.notes()),
            Panel::Other { driver, .. } => notes.extend(driver.notes()),
            Panel::File { .. } => {}
        }
        notes
    }

    pub fn close(&mut self) {
        match &mut self.panel {
            Panel::File { .. } => {}
            Panel::Hongtai { display, .. } => display.close(),
            Panel::Turzx(panel) => panel.close(),
            Panel::Other { driver, .. } => driver.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_the_highest_rights_the_picture_file_goes_only_into_a_folder_judged_safe() {
        let own = std::env::temp_dir().join(format!("lp-output-{}", std::process::id()));
        for folder in ["safe", "user"] {
            std::fs::create_dir_all(own.join(folder)).unwrap();
        }
        // (a folder is safe here where it is called so, and judged as /judged)
        let judge = |folder: &Path| folder.ends_with("safe").then(|| PathBuf::from("/judged"));
        let place = |path: &str| writable(&own.join(path), judge);
        assert_eq!(
            place("safe/frame.png"),
            Some(PathBuf::from("/judged/frame.png"))
        );
        // (a folder not made yet is judged by the nearest one that is there)
        let deeper = PathBuf::from("/judged/a/b/frame.png");
        assert_eq!(place("safe/a/b/frame.png"), Some(deeper));
        assert_eq!(place("user/frame.png"), None);
        assert_eq!(place("user/safe/frame.png"), None);
        // (without the rights `checked` gives every path back as it is written)
        let written = own.join("user/x/frame.png");
        let as_written = writable(&written, |folder: &Path| Some(folder.to_path_buf()));
        assert_eq!(as_written, Some(written));
        std::fs::remove_dir_all(&own).unwrap();
    }

    #[test]
    fn a_picture_file_held_back_is_said_once() {
        let path = Path::new("/nowhere/lp-held-back.png");
        let said = held_back_note(path).expect("said the first time");
        assert!(
            said.starts_with("/nowhere/lp-held-back.png is not written"),
            "{said}"
        );
        assert_eq!(held_back_note(path), None);
    }
}

#[cfg(test)]
mod duyhai_panel_tests {
    use super::*;
    #[test]
    fn majesty_never_selects_another_usb_device() {
        assert!(hongtai_model_matches("majesty-9.16", (0x33C3, 0x7792)));
        assert!(!hongtai_model_matches("majesty-9.16", (0x33C3, 0x7788)));
        assert!(!hongtai_model_matches("majesty-9.16", (0x1CBE, 0xA068)));
        assert!(hongtai_model_matches("auto", (0x33C3, 0x7788)));
    }
}

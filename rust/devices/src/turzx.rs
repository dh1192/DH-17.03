//! TURZX USB panels, through Libre Panel's engine, which has the panel (devices/turzx.py,
//! devices/turzx_video.py and devices/turzx_usb.py with devices/engine.py): in their video
//! mode every frame goes into the panel's H.264 decoder; without it each frame goes as a
//! picture, a PNG to the panel's upper layer or a JPEG to the one under it.
//!
//! The video (docs/protocol/turzx-usb.md, "Video layer"):
//! - **Start:** 110 with the standby clip's name clears the framebuffer, 111 stops the
//!   playback 110 started, 112 asks whether it still plays, then the brightness, a
//!   transparent PNG layer, the player's rate (15) and the block size (17).
//! - **Frames:** the engine is given the parts of each frame that changed, with the time
//!   it was drawn for; it makes the picture and sends it a fixed lead later, with the
//!   panel's flow control.
//! - **The bit rate** "auto" follows the panel: a step down while it takes less than it is
//!   sent, a step up after a calm minute, into the running stream; where it got to is kept
//!   for the next run (video-state.json).
//! - **Stop:** 123 ends the stream, 15 = 30 gives the panel its power-on rate back, and the
//!   last frame stays on the panel as a sharp PNG.
//! - **A hung decoder** (the engine finds it: slow blocks, a queue stuck high) is cleared
//!   by a restart of the panel only: 11, wait until it leaves the bus (at most 20 s) and
//!   comes back (at most 90 s), 2 s more, then a full start. At most three times in a row;
//!   after 300 s without a hang the count starts again. After that: replug.
//!
//! Nothing here stores anything on the panel.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use lp_pixels::{Image, Mode, Transpose};

use crate::base::{leave_place, take_place, tf, Counters, DeviceError, Result};
use crate::engine::{capabilities, frame_record, EngineLink, Failure};
use crate::models::{orientation_of, PanelModel, MODELS};
use crate::png;
use crate::rate::{auto_rate, mbit, rate_text, rates, RateControl, RateKey, VideoState};
use crate::usb;

pub const VENDOR_ID: u16 = 0x1CBE;
pub const CMD_SYNC: u8 = 10;
/// restarts the panel (clears a hung decoder)
pub const CMD_RESTART: u8 = 11;
pub const CMD_BRIGHTNESS: u8 = 14;
pub const CMD_FRAME_RATE: u8 = 15;
pub const CMD_CHUNK_SIZE: u8 = 17;
pub const CMD_UPLOAD_JPEG: u8 = 101;
pub const CMD_UPLOAD_PNG: u8 = 102;
/// clears the framebuffer; the name goes into the panel's settings in RAM
pub const CMD_PLAY_LOCAL: u8 = 110;
pub const CMD_STOP_LOCAL: u8 = 111;
pub const CMD_LOCAL_PLAYING: u8 = 112;
pub const CMD_STOP_STREAM: u8 = 123;
/// The most a command's payload may be: a picture of more is not sent.
pub const MAX_PAYLOAD: usize = 1024 * 1024;
/// The panel's own block size; it answers 17 with 0, meaning this default.
pub const DEFAULT_BLOCK: u32 = 202_752;
/// The player's rate after power-on. Set again on exit, because the panel's own standby clip
/// plays at the last rate set.
pub const POWER_ON_FPS: u8 = 30;
/// What x264 is told for drawn frames (h264.py's DRAWN_X264).
pub const DRAWN_X264: &str = "no-deblock=1:subme=0:deadzone-inter=6:deadzone-intra=6";
/// The models whose decoder shows the high profile (HIGH_PROFILE_MODELS).
pub const HIGH_PROFILE_MODELS: [&str; 2] = ["turing-9.2-usb", "turing-12.3-usb"];
/// 4:4:4 at 90 keeps coloured text crisp; busy frames step down.
pub const JPEG_QUALITY: i64 = 90;
pub const JPEG_FALLBACK: [i64; 3] = [75, 60, 45];
/// The models whose stills go as JPEG with `device.still = "auto"`: the 5.2" shows nothing
/// of a PNG.
pub const JPEG_STILLS: [&str; 1] = ["turing-5.2-usb"];
/// The bit rate "auto" got to goes into video-state.json at most this often.
const RATE_KEPT_S: f64 = 10.0;
const RESTARTING: &str = "the panel restarts to clear its hung video decoder";

/// The video's settings, as `[video]` of config.toml has them (VideoConfig), with the
/// panel's video range.
#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    /// "auto", "on" or "off"
    pub mode: String,
    pub fps: i64,
    pub device_fps: i64,
    pub crf: i64,
    pub preset: String,
    pub keyframe_s: f64,
    pub maxrate: String,
    pub profile: String,
    pub engine_encoder: String,
    pub local_clip: String,
    /// `[device] video_range`: "auto" (the model's), "limited" or "full"
    pub video_range: String,
    /// `[video] engine_layers`: frames of layers composed by the engine, where it can
    pub engine_layers: bool,
}

/// What a TURZX panel is opened with.
#[derive(Clone, Debug)]
pub struct Setup {
    /// Libre Panel's engine, the program
    pub engine: PathBuf,
    /// the configured model (None: "auto", a panel that is there)
    pub model: Option<&'static PanelModel>,
    /// the models the other panels name
    pub beside: Vec<String>,
    pub video: Video,
    /// `[device] still`: "auto", "png" or "jpeg"
    pub still: String,
    pub brightness: i64,
    /// where the bit rate "auto" got to is kept (None: nowhere)
    pub state: Option<VideoState>,
    /// the tests' simulated panel instead of USB: `tcp:HOST:PORT`, the engine's `--link`
    pub test_link: Option<String>,
    /// with it: a file that is there while the simulated panel is on the bus
    pub test_present: Option<PathBuf>,
    /// with it: more arguments for the engine
    pub test_args: Vec<String>,
}

/// The TURZX USB models by their product ids (USB_PIDS).
pub fn usb_models() -> impl Iterator<Item = (u16, &'static PanelModel)> {
    MODELS
        .iter()
        .filter(|model| model.protocol == "usb-turing")
        .flat_map(|model| model.usb_ids.iter().map(move |(_, pid)| (*pid, model)))
}

/// firmware_of: the firmware's name in the sync reply: the ASCII after `turzx_`; "" when
/// there is none.
pub fn firmware_of(reply: &[u8]) -> String {
    let head = &reply[..reply.len().min(64)];
    let Some(start) = head.windows(6).position(|part| part == b"turzx_") else {
        return String::new();
    };
    reply[start..]
        .iter()
        .take(32)
        .take_while(|&&byte| 0x20 < byte && byte < 0x7F)
        .map(|&byte| byte as char)
        .collect()
}

/// brightness_arg: 0-100 % as the panel's 0-102 scale.
pub fn brightness_arg(percent: i64) -> u8 {
    (percent.clamp(0, 100) as f64 / 100.0 * 102.0) as u8
}

/// encode_png_rgba: the PNG of a picture as the panel decodes it: colour type 6 (RGBA)
/// only; an RGB one comes out shifted by a byte a pixel and tiled four times.
pub fn encode_png_rgba(image: &Image, level: png::Compression) -> Result<Vec<u8>> {
    let rgba;
    let image = if image.mode() == Mode::RGBA {
        image
    } else {
        rgba = image.convert(Mode::RGBA)?;
        &rgba
    };
    png::encode_with(image, level).map_err(DeviceError)
}

/// transparent_layer: a fully transparent PNG layer. Opaque black would hide the video, or
/// the JPEG stills, completely.
pub fn transparent_layer(size: (i64, i64)) -> Result<Vec<u8>> {
    let layer = Image::blank(Mode::RGBA, size.0 as usize, size.1 as usize);
    encode_png_rgba(&layer, png::Compression::best())
}

fn too_detailed(bytes: usize) -> DeviceError {
    DeviceError(format!(
        "{} ({} KB, limit {} KB); use fewer photos or gradients in the theme",
        crate::base::FRAME_ERROR,
        bytes / 1024,
        MAX_PAYLOAD / 1024
    ))
}

/// encode_frame: the PNG of one frame (as the panel lies), within the panel's payload limit:
/// packed fast, a busy frame as well as zlib can; one too detailed even so is refused.
pub fn encode_frame(native: &Image) -> Result<Vec<u8>> {
    let mut data = encode_png_rgba(native, png::Compression::new(2))?;
    if data.len() > MAX_PAYLOAD {
        data = encode_png_rgba(native, png::Compression::best())?;
    }
    if data.len() > MAX_PAYLOAD {
        return Err(too_detailed(data.len()));
    }
    Ok(data)
}

/// jpeg_width: how wide a JPEG still is for a framebuffer `width` columns wide: the columns
/// that show, rounded up to whole blocks of 16 (464 on the 9.2", not its framebuffer's 480:
/// a 480-wide JPEG wraps its last rows onto the first there).
pub fn jpeg_width(model: Option<&PanelModel>, width: i64) -> i64 {
    let shown = width - model.map_or(0, |model| model.hidden[1]);
    (shown + 15).div_euclid(16) * 16
}

/// encode_jpeg: a baseline JPEG (4:4:4) of a frame as the panel lies, for 101, within the
/// payload limit: cut to jpeg_width from the left, never stretched; a busy frame at a lower
/// quality.
pub fn encode_jpeg(native: &Image, quality: i64, model: Option<&PanelModel>) -> Result<Vec<u8>> {
    let width = jpeg_width(model, native.width() as i64);
    let cut;
    let native = if width != native.width() as i64 {
        cut = native.crop(0, 0, width, native.height() as i64);
        &cut
    } else {
        native
    };
    let rgb;
    let native = if native.mode() == Mode::RGB {
        native
    } else {
        rgb = native.convert(Mode::RGB)?;
        &rgb
    };
    let mut size = 0;
    let lower = JPEG_FALLBACK.iter().copied().filter(|step| *step < quality);
    for step in std::iter::once(quality).chain(lower) {
        let data = lp_decode::save_jpeg_with(native, step, true)?;
        if data.len() <= MAX_PAYLOAD {
            return Ok(data);
        }
        size = data.len();
    }
    Err(too_detailed(size))
}

/// still_format: how a panel takes its stills with `device.still`: "png" or "jpeg"; "auto"
/// is JPEG on the models of JPEG_STILLS, else PNG.
pub fn still_format(still: &str, model: Option<&PanelModel>) -> &'static str {
    match still {
        "jpeg" => "jpeg",
        "png" => "png",
        _ if model.is_some_and(|model| JPEG_STILLS.contains(&model.id)) => "jpeg",
        _ => "png",
    }
}

/// to_native: a theme's frame turned into the panel's portrait framebuffer.
pub fn to_native(frame: &Image) -> Image {
    if orientation_of(frame.width() as i64, frame.height() as i64) == "landscape" {
        frame.transpose(Transpose::Rotate270)
    } else {
        frame.transpose(Transpose::Rotate180)
    }
}

/// rotation_of: how a frame of `size` is turned into the panel's framebuffer: a landscape
/// frame a quarter turn clockwise, a portrait one half a turn.
pub fn rotation_of(size: (i64, i64)) -> i64 {
    if orientation_of(size.0, size.1) == "landscape" {
        270
    } else {
        180
    }
}

/// full_range: whether a panel gets its video in full range: `video_range` "full", or "auto"
/// on a model whose decoder shows every stream as full range.
pub fn full_range(video_range: &str, model: Option<&PanelModel>) -> bool {
    match video_range {
        "auto" => model.is_some_and(|model| model.video_range == "full"),
        given => given == "full",
    }
}

/// resolve_profile: the H.264 profile for a panel: "auto" is high where it was measured to
/// show, baseline elsewhere.
pub fn resolve_profile<'a>(profile: &'a str, model_id: &str) -> &'a str {
    match profile {
        "auto" if HIGH_PROFILE_MODELS.contains(&model_id) => "high",
        "auto" => "baseline",
        given => given,
    }
}

/// engine_lead: how long after the time a frame was drawn for the engine sends its picture:
/// two frames' time, between 30 and 100 ms.
pub fn engine_lead(fps: i64) -> f64 {
    (2.0 / fps.max(1) as f64).clamp(0.03, 0.1)
}

/// block_of: the blocks in which a frame of `size` is compared: 16 pixels, or 8 where the
/// frame is not made of whole blocks of 16; None where neither fits.
pub fn block_of(size: (i64, i64)) -> Option<i64> {
    [16, 8]
        .into_iter()
        .find(|block| size.0 % block == 0 && size.1 % block == 0)
}

/// engine_encoder: the encoder the engine is asked for, as video.engine_encoder says and the
/// engine at hand can (its `capabilities`): "card" where it has the graphics card's encoders
/// (else x264, which is said), "auto" on Windows where it proves the card with the panels,
/// x264 otherwise; and the note to say.
pub fn engine_encoder(
    setting: &str,
    capabilities: &str,
    windows: bool,
) -> (String, Option<String>) {
    let (encoder, note) = match setting {
        "card" if !capabilities.contains("cards") => (
            "x264",
            Some(
                "video: this engine has no graphics card's encoder (one of before); x264 in the \
                 engine encodes",
            ),
        ),
        "card" => ("card", None),
        "auto" if windows && capabilities.contains("proven") => ("auto", None),
        _ => ("x264", None),
    };
    (encoder.to_string(), note.map(str::to_string))
}

/// engine_options: how the engine encodes frames of `size` into the panel's framebuffer, as
/// h264.py's engine_options says it, at `rate` (Mbit/s) and with the stream's lead.
/// `encoder`: "x264", "card" or "auto", as the engine at hand can.
pub fn engine_options(
    size: (i64, i64),
    video: &Video,
    model_id: &str,
    full: bool,
    rate: f64,
    encoder: &str,
) -> Vec<String> {
    let keyint = ((video.fps as f64 * video.keyframe_s).round_ties_even() as i64).max(1);
    let kbit = ((rate * 1000.0).round_ties_even() as i64).max(1);
    let mut options: Vec<String> = [
        "--size",
        &format!("{}x{}", size.0, size.1),
        "--turn",
        &rotation_of(size).to_string(),
        "--fps",
        &video.fps.to_string(),
        "--crf",
        &video.crf.to_string(),
        "--kbit",
        &kbit.to_string(),
        "--keyint",
        &keyint.to_string(),
        "--preset",
        &video.preset,
        "--profile",
        resolve_profile(&video.profile, model_id),
        "--x264",
        DRAWN_X264,
    ]
    .iter()
    .map(|option| option.to_string())
    .collect();
    if encoder == "card" || encoder == "auto" {
        options.extend(["--encoder".to_string(), encoder.to_string()]);
    }
    if full {
        options.push("--full".into());
    }
    let lead_ms = ((engine_lead(video.fps) * 1000.0).round_ties_even() as i64).max(1);
    options.extend(["--lead-ms".to_string(), lead_ms.to_string()]);
    options
}

/// video_mode: whether a TURZX USB panel runs in video mode, and what keeps "auto" from it.
/// "on" and "off" decide alone. "auto" needs a model the video mode is proven on and the
/// name its start command carries (`local_clip`: never made up, it lands in the panel's
/// settings).
pub fn video_mode(video: &Video, model: Option<&PanelModel>) -> (bool, Vec<String>) {
    if video.mode != "auto" {
        return (video.mode == "on", Vec::new());
    }
    let Some(model) = model else {
        return (false, Vec::new());
    };
    let gaps = video_gaps(&video.local_clip, Some(model), true);
    let texts = gaps.iter().map(|gap| match *gap {
        "model" => tf(
            "the video mode is not proven on the {panel} yet",
            &[("panel", &model.label())],
        ),
        _ => lp_i18n::t("video.local_clip is not set (see docs/CONFIGURATION.md, Video)"),
    });
    (gaps.is_empty(), texts.collect())
}

/// video_gaps: what the video mode lacks, as codes: "model" (not proven on this panel; it is
/// then the only one) and "clip" (`local_clip` is not set). `proven` false does not ask for
/// a proven model, as `mode = "on"` does not. (Libre Panel's engine encodes: no ffmpeg is
/// looked for, as Python looks for one.)
pub fn video_gaps(local_clip: &str, model: Option<&PanelModel>, proven: bool) -> Vec<&'static str> {
    if proven && model.is_some_and(|model| !model.video) {
        return vec!["model"];
    }
    match local_clip.is_empty() {
        true => vec!["clip"],
        false => Vec::new(),
    }
}

/// changed_boxes: where the frame `now` differs from `before` (both of `size`, three bytes
/// a pixel), as boxes grown to whole blocks of `block` pixels: a band of blocks for each
/// stretch of rows that changed between the same columns. None changed: none.
/// Where two rows of the same length first differ (0 where they do not): eight bytes at a
/// time, then the byte.
fn first_difference(a: &[u8], b: &[u8]) -> usize {
    let whole = a.len() / 8 * 8;
    let mut at = 0;
    while at < whole && a[at..at + 8] == b[at..at + 8] {
        at += 8;
    }
    (at..a.len()).find(|&i| a[i] != b[i]).unwrap_or(0)
}

/// Where two rows of the same length last differ (0 where they do not).
fn last_difference(a: &[u8], b: &[u8]) -> usize {
    let mut end = a.len();
    while end >= 8 && a[end - 8..end] == b[end - 8..end] {
        end -= 8;
    }
    (0..end).rev().find(|&i| a[i] != b[i]).unwrap_or(0)
}

pub fn changed_boxes(
    before: &[u8],
    now: &[u8],
    size: (usize, usize),
    block: usize,
) -> Vec<[u16; 4]> {
    let whole = [(0, 0, size.0 as i64, size.1 as i64)];
    changed_boxes_in(before, now, size, block, &whole)
}

/// changed_boxes where the frames can differ only in `areas` (x0, y0, x1, y1 on the frame):
/// the same boxes, the rest of the frames not compared.
pub fn changed_boxes_in(
    before: &[u8],
    now: &[u8],
    size: (usize, usize),
    block: usize,
    areas: &[(i64, i64, i64, i64)],
) -> Vec<[u16; 4]> {
    let (width, height) = size;
    let (row, block) = (width * 3, block.max(1));
    let (wide, high) = (width as i64, height as i64);
    let mut spans: Vec<(usize, usize, usize, usize)> = areas
        .iter()
        .filter_map(|&(x0, y0, x1, y1)| {
            let (x0, y0) = (x0.clamp(0, wide) as usize, y0.clamp(0, high) as usize);
            let (x1, y1) = (x1.clamp(0, wide) as usize, y1.clamp(0, high) as usize);
            (x0 < x1 && y0 < y1).then_some((x0, y0, x1, y1))
        })
        .collect();
    spans.sort_unstable_by_key(|span| span.1);
    let mut boxes: Vec<[u16; 4]> = Vec::new();
    for top in (0..height).step_by(block) {
        let bottom = (top + block).min(height);
        let mut span: Option<(usize, usize)> = None;
        for &(x0, y0, x1, y1) in &spans {
            if y0 >= bottom {
                break;
            }
            if y1 <= top {
                continue;
            }
            for y in y0.max(top)..y1.min(bottom) {
                let (a, b) = (y * row + x0 * 3, y * row + x1 * 3);
                let (old, new) = (&before[a..b], &now[a..b]);
                if old == new {
                    continue;
                }
                let first = x0 + first_difference(old, new) / 3;
                let last = x0 + last_difference(old, new) / 3;
                span = Some(match span {
                    Some((f, l)) => (f.min(first), l.max(last)),
                    None => (first, last),
                });
            }
        }
        let Some((first, last)) = span else { continue };
        let x0 = first - first % block;
        let x1 = (last + 1).div_ceil(block).saturating_mul(block).min(width);
        let band = [x0 as u16, top as u16, x1 as u16, bottom as u16];
        match boxes.last_mut() {
            // (the band below one of the same columns: one box)
            Some(above) if above[0] == band[0] && above[2] == band[2] && above[3] == band[1] => {
                above[3] = band[3];
            }
            _ => boxes.push(band),
        }
    }
    boxes
}

/// A restart of the panel under way, and how many came in a row (_Restart). Kept for the
/// process: a panel is opened anew each time the loop opens it again.
#[derive(Debug)]
struct Restart {
    began: Instant,
    count: u32,
    last: f64,
    /// set while a restart is under way
    pid: Option<u16>,
    sent: f64,
    gone: Option<f64>,
    back: Option<f64>,
}

impl Restart {
    /// then: replug
    const IN_A_ROW: u32 = 3;
    /// this long without a hang and the count starts again
    const RESET_S: f64 = 300.0;
    const LEAVE_S: f64 = 20.0;
    const RETURN_S: f64 = 90.0;
    const SETTLE_S: f64 = 2.0;

    fn new() -> Restart {
        Restart {
            began: Instant::now(),
            count: 0,
            last: -1e9,
            pid: None,
            sent: 0.0,
            gone: None,
            back: None,
        }
    }

    fn clock(&self) -> f64 {
        self.began.elapsed().as_secs_f64()
    }

    fn allowed(&mut self) -> bool {
        if self.clock() - self.last > Self::RESET_S {
            self.count = 0;
        }
        self.count < Self::IN_A_ROW
    }

    fn begin(&mut self, pid: u16) {
        self.count += 1;
        self.last = self.clock();
        self.sent = self.last;
        (self.pid, self.gone, self.back) = (Some(pid), None, None);
    }

    /// wait: an error until the panel has left the bus, is back and has settled: that it
    /// restarts, or that it did not come back.
    fn wait(&mut self, present: impl Fn(u16) -> bool) -> Result<()> {
        let Some(pid) = self.pid else {
            return Ok(());
        };
        let (now, here) = (self.clock(), present(pid));
        let restarting = || Err(DeviceError(lp_i18n::t(RESTARTING)));
        let gone = match self.gone {
            Some(gone) => gone,
            None => {
                if here && now - self.sent < Self::LEAVE_S {
                    return restarting();
                }
                // (left the bus, or never seemed to: go on after 20 s)
                self.gone = Some(now);
                now
            }
        };
        let back = match self.back {
            Some(back) => back,
            None => {
                if !here {
                    if now - gone < Self::RETURN_S {
                        return restarting();
                    }
                    self.pid = None;
                    return Err(DeviceError(lp_i18n::t(
                        "the panel did not come back after its restart; replug it, please",
                    )));
                }
                self.back = Some(now);
                now
            }
        };
        if now - back < Self::SETTLE_S {
            return restarting();
        }
        self.pid = None; // back and settled: open it as usual
        Ok(())
    }
}

fn restart() -> MutexGuard<'static, Restart> {
    static RESTART: OnceLock<Mutex<Restart>> = OnceLock::new();
    RESTART
        .get_or_init(|| Mutex::new(Restart::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Whether a panel restarts to clear its hung decoder (PanelRestarting): the loop looks
/// again soon, not with its usual pause.
pub fn restart_under_way() -> bool {
    restart().pid.is_some()
}

/// The engine with a panel it opened: its link, which panel it is and where.
struct Connection {
    link: EngineLink,
    pid: u16,
    model: Option<&'static PanelModel>,
    firmware: String,
    /// what the panel answered to the sync
    reply: Vec<u8>,
    /// where it is on the bus, while it is open (take_place)
    place: Option<String>,
}

impl Connection {
    /// EngineTransport.open and TurzxUsbDisplay.open: the panel the setup names (the same
    /// choice as devices/turzx_usb.py's _pick), opened by the engine, which is told its
    /// product id and where it is on the bus; then asked to sync.
    fn open(setup: &Setup) -> Result<Connection> {
        Connection::open_at(setup, 0)
    }

    /// As [`Connection::open`], passing over `skip` panels that would do first (a panel
    /// beside others of the same model).
    fn open_at(setup: &Setup, skip: usize) -> Result<Connection> {
        let wanted = setup
            .model
            .and_then(|model| model.usb_ids.first())
            .map(|(_, pid)| *pid);
        let mut command = vec![
            setup.engine.to_string_lossy().into_owned(),
            "panel".to_string(),
        ];
        let (pid, place) = match &setup.test_link {
            Some(spec) => {
                // (the simulated panel: no bus to look on; the 9.2" where none is named)
                let pid = wanted.unwrap_or(0x0092);
                command.extend(["--pid".to_string(), format!("{pid:04x}")]);
                command.extend(["--link".to_string(), spec.clone()]);
                command.extend(setup.test_args.iter().cloned());
                (pid, None)
            }
            None => {
                let devices = usb::list();
                let Some(device) = usb::pick(wanted, &setup.beside, &devices, true, skip) else {
                    return Err(DeviceError(lp_i18n::t(
                        "no Turing/TURZX USB panel found. Is it plugged in, and is the TURZX \
                         app closed? (it holds the device exclusively)",
                    )));
                };
                let place = device.place();
                if !take_place(&place) {
                    return Err(DeviceError(lp_i18n::t(
                        "the panel is in use by another panel of Libre Panel",
                    )));
                }
                command.extend(["--pid".to_string(), format!("{:04x}", device.pid)]);
                if !device.ports.is_empty() {
                    let ports: Vec<String> = device.ports.iter().map(u8::to_string).collect();
                    command.extend(["--ports".to_string(), ports.join(".")]);
                }
                if let Some(bus) = device.busnum {
                    command.extend(["--bus".to_string(), bus.to_string()]);
                }
                command.extend(["--address".to_string(), device.address.to_string()]);
                (device.pid, Some(place))
            }
        };
        let let_go = |place: &Option<String>| {
            if let Some(place) = place {
                leave_place(place);
            }
        };
        let mut link = match EngineLink::start(&command) {
            Ok(link) => link,
            Err(e) => {
                let_go(&place);
                return Err(e);
            }
        };
        let reply = match link.sync(CMD_SYNC, 3) {
            Ok(reply) => reply,
            Err(e) => {
                link.close(Duration::from_secs(5));
                let_go(&place);
                return Err(e);
            }
        };
        Ok(Connection {
            link,
            pid,
            model: setup.model.or_else(|| usb::model_of(pid)),
            firmware: firmware_of(&reply),
            reply,
            place,
        })
    }

    /// The panel's size as it lies (the model's; 480x1920 where it is not known).
    fn native(&self) -> (i64, i64) {
        self.model
            .map_or((480, 1920), |m| (m.native_width, m.native_height))
    }

    fn describe(&self) -> String {
        let name = match self.model {
            Some(model) => model.label(),
            None => format!("TURZX USB panel {:04x}", self.pid),
        };
        if self.firmware.is_empty() {
            name
        } else {
            format!("{name} (firmware {})", self.firmware)
        }
    }

    fn close(&mut self) {
        self.link.close(Duration::from_secs(5));
        if let Some(place) = self.place.take() {
            leave_place(&place);
        }
    }
}

/// A TURZX USB panel opened by the engine for its file commands (panel_files.py's
/// open_panel: the start screen's boot logo and standby clip), in step; closed when dropped.
pub struct FileLink {
    conn: Connection,
}

impl FileLink {
    /// open_panel: the panel the setup names (its model if given), `skip` panels alike passed
    /// over, opened and in step.
    pub fn open(setup: &Setup, skip: usize) -> Result<FileLink> {
        Connection::open_at(setup, skip).map(|conn| FileLink { conn })
    }

    /// The panel's model: the one its product id is, else the one asked for.
    pub fn model(&self) -> Option<&'static PanelModel> {
        usb::model_of(self.conn.pid).or(self.conn.model)
    }

    /// The panel's product id (the 1cbe:pid of its USB ids).
    pub fn pid(&self) -> u16 {
        self.conn.pid
    }

    /// What the panel answered to the sync when it was opened.
    pub fn reply(&self) -> &[u8] {
        &self.conn.reply
    }

    /// A command and its reply, accepted (UsbTransport.command).
    pub fn command(
        &self,
        cmd: u8,
        args: &[u8],
        payload: &[u8],
        timeout_ms: u32,
    ) -> Result<Vec<u8>> {
        self.conn.link.command(cmd, args, payload, timeout_ms)
    }

    /// A question whose reply carries data (UsbTransport.ask; `echo`: it begins with the
    /// command's number).
    pub fn ask(&self, cmd: u8, args: &[u8], echo: bool) -> Result<Vec<u8>> {
        self.conn.link.ask(cmd, args, 2000, echo)
    }

    /// What the panel still had to say read away (UsbTransport.drain): how many replies.
    pub fn drain(&self) -> u32 {
        self.conn.link.drain(50, 64)
    }
}

impl Drop for FileLink {
    fn drop(&mut self) {
        self.conn.close();
    }
}

/// What stopped the video.
enum Trouble {
    /// the engine found the panel's decoder hung: the depth its queue stood at
    Hung(String),
    /// its link failed, or the engine ended
    Failed(String),
}

/// A TURZX panel showing video, the engine having it (TurzxVideoDisplay with its
/// EngineTransport and EngineStream).
pub struct TurzxVideo {
    setup: Setup,
    conn: Connection,
    block: u32,
    /// the encoder the engine at hand is asked for ("x264", "card" or "auto")
    encoder: String,
    /// the size of the frames the running stream takes, and the next frame's number
    stream: Option<((i64, i64), u32)>,
    /// the frame sent last: what the next is compared with, and what stays on the panel
    last: Option<std::rc::Rc<Image>>,
    /// the panel the bit rate "auto" is followed for
    rate_key: Option<RateKey>,
    /// what video-state.json has of it, and when it was written
    rate_kept: (f64, f64),
    /// the bit rate's cap in force, Mbit/s
    bit_rate: f64,
    floor_told: bool,
    began: Instant,
    pub counters: Counters,
    notes: Vec<String>,
    /// the range a colour check compares now ("limited", "full"; None: `[device]
    /// video_range`), and whether the running stream is in full range
    range: Option<String>,
    stream_full: bool,
    /// the theme's last frame while a colour check's picture is shown (what stays on the
    /// panel when it closes)
    left: Option<std::rc::Rc<Image>>,
    /// what the engine has of the frames' layers, where it composes frames of layers
    /// (`[video] engine_layers` and an engine that says "scenes")
    scenes: Option<crate::scene::SceneSender>,
}

impl TurzxVideo {
    /// The panel opened by the engine and its video started: once a panel that restarts is
    /// back.
    pub fn open(setup: Setup) -> Result<TurzxVideo> {
        if setup.video.local_clip.is_empty() {
            // (an empty name would erase the panel's standby clip setting)
            return Err(DeviceError(lp_i18n::t(
                "video.local_clip is not set (see docs/CONFIGURATION.md, Video)",
            )));
        }
        let was_restarting = restart_under_way();
        let present = |pid: u16| match (&setup.test_link, &setup.test_present) {
            (Some(_), Some(file)) => file.exists(),
            (Some(_), None) => true,
            (None, _) => usb::present(pid),
        };
        restart().wait(present)?;
        let conn = Connection::open(&setup)?;
        let mut notes = Vec::new();
        if was_restarting {
            notes.push("the panel is back after its restart".to_string());
        }
        // (the graphics card's encoder where this engine has it; on Windows only)
        let can = capabilities(&setup.engine);
        let (encoder, note) = engine_encoder(&setup.video.engine_encoder, &can, cfg!(windows));
        notes.extend(note);
        let scenes = (setup.video.engine_layers && can.contains("scenes")).then(|| {
            crate::scene::SceneSender::with(can.contains("views"), can.contains("grown"))
                .with_rings(can.contains("rings"))
                .with_bars(can.contains("bars"))
                .with_fans(can.contains("laid") && can.contains("fans"))
                .with_lights(can.contains("light16"))
        });
        let mut panel = TurzxVideo {
            conn,
            block: DEFAULT_BLOCK,
            encoder,
            stream: None,
            last: None,
            rate_key: None,
            rate_kept: (0.0, -1e9),
            bit_rate: 0.0,
            floor_told: false,
            began: Instant::now(),
            counters: Counters::default(),
            notes,
            setup,
            range: None,
            stream_full: false,
            left: None,
            scenes,
        };
        if let Err(e) = panel.start() {
            panel.conn.close();
            return Err(e);
        }
        Ok(panel)
    }

    pub fn model(&self) -> Option<&'static PanelModel> {
        self.conn.model
    }

    /// describe: the panel and its video, as the app names it (turzx_video.py's describe).
    pub fn describe(&self) -> String {
        tf(
            "{panel}, video {fps} fps",
            &[
                ("panel", &self.conn.describe()),
                ("fps", &self.setup.video.fps.to_string()),
            ],
        )
    }

    /// How the pictures get there, for the log.
    pub fn way(&self) -> String {
        format!(" through the engine ({})", self.conn.link.place())
    }

    /// VideoSession.start: the video layer made ready.
    fn start(&mut self) -> Result<()> {
        let name = self.setup.video.local_clip.as_bytes();
        let mut play = (name.len() as u32).to_be_bytes().to_vec();
        play.extend_from_slice(&[0; 4]);
        play.extend_from_slice(name);
        let link = &self.conn.link;
        link.command(CMD_PLAY_LOCAL, &play, &[], 2000)?;
        link.command(CMD_STOP_LOCAL, &[], &[], 2000)?;
        link.command(CMD_LOCAL_PLAYING, &[], &[], 2000)?;
        let level = brightness_arg(self.setup.brightness);
        link.command(CMD_BRIGHTNESS, &[level], &[], 2000)?;
        let layer = transparent_layer(self.conn.native())?;
        let length = (layer.len() as u32).to_be_bytes();
        link.command(CMD_UPLOAD_PNG, &length, &layer, 5000)?;
        let rate = self.setup.video.device_fps as u8;
        link.command(CMD_FRAME_RATE, &[rate], &[], 2000)?;
        let reply = link.command(CMD_CHUNK_SIZE, &[], &[], 2000)?;
        if let Some(size) = reply.get(8..12) {
            let size = u32::from_be_bytes([size[0], size[1], size[2], size[3]]);
            if 0 < size && size <= 1024 * 1024 {
                self.block = size;
            }
        }
        Ok(())
    }

    pub fn set_brightness(&mut self, percent: i64) -> Result<()> {
        self.setup.brightness = percent;
        self.conn
            .link
            .command(CMD_BRIGHTNESS, &[brightness_arg(percent)], &[], 2000)
            .map(|_| ())
    }

    fn trouble(&self) -> Option<Trouble> {
        if let Some(Failure { hung, text }) = self.conn.link.failed() {
            return Some(if hung {
                Trouble::Hung(text)
            } else {
                Trouble::Failed(text)
            });
        }
        (!self.conn.link.alive()).then(|| {
            Trouble::Failed(format!(
                "Libre Panel's engine stopped ({})",
                self.conn.link.reason()
            ))
        })
    }

    /// What the engine counted so far, in the run's counters.
    fn count(&mut self) -> (u64, u64, u64) {
        let counted = self.conn.link.counts();
        let of = |name: &str| counted.get(name).copied().unwrap_or(0.0).max(0.0) as u64;
        let counters = &mut self.counters;
        counters.blocks = counters.blocks.max(of("blocks"));
        counters.bytes = counters.bytes.max(of("bytes"));
        counters.waits = counters.waits.max(of("waits"));
        counters.slow_blocks = counters.slow_blocks.max(of("slow_blocks"));
        counters.drops = counters.drops.max(of("drops"));
        counters.max_depth = counters.max_depth.max(of("max_depth"));
        (counters.waits, counters.blocks, counters.slow_blocks)
    }

    /// _restart_panel: the panel restarted (11) to clear its hung decoder, as SPUR II does;
    /// the loop opens it again once it is back. The error says that it restarts, or, where
    /// restarts did not help, that it hangs (then: replug).
    fn restart_panel(&mut self, depth: &str) -> DeviceError {
        let hung = DeviceError(tf(
            "the panel's video decoder hangs (queue stuck at {depth}). Unplug the panel and \
             plug it in again.",
            &[("depth", depth)],
        ));
        let mut restart = restart();
        if !restart.allowed() {
            return hung;
        }
        restart.begin(self.conn.pid);
        self.counters.panel_restarts += 1;
        self.notes.push(format!(
            "the panel's video decoder hangs; restarting the panel ({} of {} in a row)",
            restart.count,
            Restart::IN_A_ROW
        ));
        drop(restart);
        if self.stream.take().is_some() {
            let _ = self.conn.link.end();
        }
        // (it may be gone before it answers)
        let _ = self.conn.link.query(CMD_RESTART, 200);
        self.last = None; // (nothing more is sent to a hung decoder: no stop, no last frame)
        self.conn.close();
        DeviceError(lp_i18n::t(RESTARTING))
    }

    /// _follow_the_panel: `maxrate` "auto": a step down while the panel takes less than it
    /// is sent, a step up again after a calm minute, into the running stream; and where it
    /// got to kept for the next run.
    fn follow_the_panel(&mut self) {
        let counts = self.count();
        let now = self.began.elapsed().as_secs_f64();
        let Some(key) = self.rate_key.clone() else {
            return;
        };
        let Some((before, moved, rate, floored)) = rates().get_mut(&key).map(|control| {
            let before = control.rate;
            let moved = control.judge(counts, now);
            (before, moved, control.rate, control.floored)
        }) else {
            return;
        };
        match moved {
            Some(rate) => {
                let why = if rate < before {
                    "the panel takes less than it is sent"
                } else {
                    "calm for a minute"
                };
                self.notes.push(format!(
                    "video: bit rate {} -> {} ({why})",
                    rate_text(before),
                    rate_text(rate)
                ));
            }
            None if floored && !self.floor_told => {
                self.floor_told = true;
                self.notes.push(format!(
                    "video: the panel takes fewer pictures than it is sent at {} already; \
                     fewer frames a second (video.fps) would help, fewer bits would not",
                    rate_text(rate)
                ));
            }
            None => {}
        }
        self.keep_rate(now, false);
        if rate != self.bit_rate && self.stream.is_some() {
            // (into the running stream: x264 goes on with the new cap, no new encoder and no
            // keyframe, nothing for the panel to wait for)
            let kbit = ((rate * 1000.0).round_ties_even() as u32).max(1);
            if self.conn.link.rate(kbit).is_ok() {
                self.bit_rate = rate;
            }
        }
    }

    /// _keep_rate: the bit rate "auto" got to, for the next run: written when it changed, at
    /// most every RATE_KEPT_S, and when the panel is closed (`at_once`).
    fn keep_rate(&mut self, now: f64, at_once: bool) {
        let (Some(state), Some(key)) = (&self.setup.state, &self.rate_key) else {
            return;
        };
        let Some(rate) = rates().get(key).map(|control| control.rate) else {
            return;
        };
        if rate == self.rate_kept.0 || (!at_once && now - self.rate_kept.1 < RATE_KEPT_S) {
            return;
        }
        state.keep_rate(key, rate);
        self.rate_kept = (rate, now);
    }

    /// A new stream for frames of `size`: the engine's encoder with its options, at the bit
    /// rate config.toml names or "auto" has got to.
    fn begin_stream(&mut self, size: (i64, i64)) -> Result<()> {
        if self.stream.take().is_some() {
            self.conn.link.end()?;
        }
        let video = &self.setup.video;
        let model_id = self.conn.model.map_or("", |model| model.id);
        let rate = if video.maxrate == "auto" {
            let place = match &self.conn.place {
                Some(place) => place.clone(),
                None => self.conn.pid.to_string(),
            };
            let key: RateKey = (model_id.to_string(), place, size);
            let rate = rates()
                .entry(key.clone())
                .or_insert_with(|| {
                    // (where the last run got to, if it is known)
                    let remembered = self.setup.state.as_ref().map_or(0.0, |s| s.rate(&key));
                    RateControl::new(auto_rate(video.fps, size), remembered)
                })
                .rate;
            if self.rate_key.as_ref() != Some(&key) {
                self.rate_key = Some(key);
                self.rate_kept.0 = rate;
            }
            rate
        } else {
            self.rate_key = None;
            mbit(&video.maxrate)
        };
        let full = self.full();
        let options = engine_options(size, video, model_id, full, rate, &self.encoder);
        self.conn.link.stream(&options, self.block)?;
        self.bit_rate = rate;
        let feed = match self.encoder.as_str() {
            "card" => ", the graphics card's encoder where it opens",
            "auto" => ", the graphics card's encoder where it is AMD's or NVIDIA's",
            _ => "",
        };
        self.notes.push(format!(
            "video: encoding with the engine, profile {}{feed}, {} range, {}",
            resolve_profile(&video.profile, model_id),
            if full { "full" } else { "limited" },
            rate_text(rate)
        ));
        self.stream = Some((size, 0));
        self.stream_full = full;
        self.last = None; // (its first frame whole)
        if let Some(scenes) = &mut self.scenes {
            scenes.forget(); // (a new stream has none of the layers of the one before)
        }
        Ok(())
    }

    /// Whether a frame may come as its layers (`show_scene`): the engine composes it.
    pub fn takes_scenes(&self) -> bool {
        self.scenes.is_some()
    }

    /// Whether the engine has the layers of the piece of `key` from the frame before.
    pub fn knows_piece(&self, key: usize) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.knows(key))
    }

    /// Whether frames go as their layers to an engine that cuts layers from pictures it keeps.
    pub fn cuts_views(&self) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.views())
    }

    /// Whether frames go as their layers to an engine that makes lit rings itself.
    pub fn makes_rings(&self) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.rings())
    }

    /// Whether frames go as their layers to an engine that makes lit bars itself.
    pub fn makes_bars(&self) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.bars())
    }

    /// Whether frames go as their layers to an engine that lays a fan's pictures it makes
    /// itself.
    pub fn makes_fans(&self) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.fans())
    }

    /// Whether frames go as their layers to an engine that draws a light field up.
    pub fn draws_lights(&self) -> bool {
        self.scenes.as_ref().is_some_and(|scenes| scenes.lights())
    }

    /// The frame of layers the engine composed last (EngineLink::shown), within `timeout`.
    pub fn shown(&self, timeout: std::time::Duration) -> Option<Image> {
        self.scenes.as_ref()?;
        self.conn.link.shown(timeout)
    }

    /// The pixels of the frame that went last as its layers, composed where they were drawn:
    /// what stays on the panel when it closes (`close`), as a frame of pixels would.
    pub fn keep_last(&mut self, frame: std::rc::Rc<Image>) {
        if self.last.is_none() {
            self.last = Some(frame);
        }
    }

    /// show_scene: a frame of `size` as its layers (engine_scene): its ground and its pieces,
    /// those the engine has by their key and the others with their layers; drawn for
    /// `planned`, turned half a turn where `half`. The engine composes it where it changed.
    pub fn show_scene(
        &mut self,
        ground: &crate::scene::Ground<'_>,
        entries: Vec<crate::scene::Entry<'_>>,
        size: (i64, i64),
        planned: Option<f64>,
        half: bool,
    ) -> Result<()> {
        match self.trouble() {
            Some(Trouble::Hung(depth)) => return Err(self.restart_panel(&depth)),
            Some(Trouble::Failed(why)) => {
                self.counters.usb_errors += 1;
                return Err(DeviceError(why));
            }
            None => {}
        }
        if self.scenes.is_none() {
            return Err(DeviceError(
                "this engine composes no frames of layers".into(),
            ));
        }
        let same = matches!(self.stream, Some((running, _)) if running == size);
        if !same || self.stream_full != self.full() {
            self.begin_stream(size)?;
        }
        self.follow_the_panel();
        let number = self.stream.map_or(0, |(_, number)| number);
        let Some(scenes) = &mut self.scenes else {
            return Err(DeviceError(
                "this engine composes no frames of layers".into(),
            ));
        };
        let parts = scenes.records(ground, entries, number, planned, half);
        // (heads go out with what follows; pixels as they are; the frame's records to the
        // engine's writer at once)
        let mut batch: Vec<Vec<u8>> = Vec::new();
        let mut small: Vec<u8> = Vec::new();
        for part in parts {
            if part.len() < 4096 {
                small.extend_from_slice(&part);
                continue;
            }
            if !small.is_empty() {
                batch.push(std::mem::take(&mut small));
            }
            batch.push(part);
        }
        if !small.is_empty() {
            batch.push(small);
        }
        self.conn.link.write_all(batch)?;
        self.stream = Some((size, number.wrapping_add(1)));
        // (a frame of pixels after it is compared with none: it goes whole)
        self.last = None;
        self.notes.extend(self.conn.link.notes());
        Ok(())
    }

    /// _full: whether this panel gets its video in full range: as a colour check compares it,
    /// else as `[device] video_range` says for this model.
    fn full(&self) -> bool {
        let range = self
            .range
            .as_deref()
            .unwrap_or(&self.setup.video.video_range);
        full_range(range, self.conn.model)
    }

    /// set_range: the range a colour check compares now (None: `[device] video_range` again):
    /// the next frame begins a stream in it where it differs.
    pub fn set_range(&mut self, range: Option<String>) {
        if self.range.is_none() && range.is_some() {
            self.left = self.last.clone(); // (a colour check's picture does not stay)
        } else if range.is_none() {
            self.left = None;
        }
        self.range = range;
    }

    /// The range a colour check compares now.
    pub fn range(&self) -> Option<&str> {
        self.range.as_deref()
    }

    /// show: a frame into the stream, drawn for the time `planned` (seconds on the loop's
    /// clock): the parts of it that changed since the one before, of which the engine makes
    /// the picture and sends it a fixed lead later. A frame of another size begins a new
    /// stream; a hung decoder restarts the panel.
    pub fn show(&mut self, frame: std::rc::Rc<Image>, planned: Option<f64>) -> Result<()> {
        self.show_changed(frame, planned, None)
    }

    /// show, the frame differing from the one shown before only in `changed` (x0, y0, x1, y1;
    /// None: anywhere).
    pub fn show_changed(
        &mut self,
        frame: std::rc::Rc<Image>,
        planned: Option<f64>,
        changed: Option<&[(i64, i64, i64, i64)]>,
    ) -> Result<()> {
        match self.trouble() {
            Some(Trouble::Hung(depth)) => return Err(self.restart_panel(&depth)),
            Some(Trouble::Failed(why)) => {
                self.counters.usb_errors += 1;
                return Err(DeviceError(why));
            }
            None => {}
        }
        let frame = if frame.mode() == Mode::RGB {
            frame
        } else {
            std::rc::Rc::new(frame.convert(Mode::RGB)?)
        };
        let size = (frame.width() as i64, frame.height() as i64);
        if size.0 > i64::from(u16::MAX) || size.1 > i64::from(u16::MAX) {
            return Err(DeviceError(format!(
                "a frame of {}x{} is too large for the panel",
                size.0, size.1
            )));
        }
        let same = matches!(self.stream, Some((running, _)) if running == size);
        if !same || self.stream_full != self.full() {
            self.begin_stream(size)?;
        }
        self.follow_the_panel();
        let number = self.stream.map_or(0, |(_, number)| number);
        let whole = [[0, 0, size.0 as u16, size.1 as u16]];
        let mut boxed;
        let boxes: &[[u16; 4]] = match &self.last {
            Some(last) if last.size() == frame.size() => {
                let block = block_of(size).unwrap_or(1) as usize;
                let (before, now) = (last.as_bytes(), frame.as_bytes());
                boxed = match changed {
                    Some(areas) => changed_boxes_in(before, now, frame.size(), block, areas),
                    None => changed_boxes(before, now, frame.size(), block),
                };
                if changed.is_some() && std::env::var_os("LP_CHECK_CHANGED").is_some() {
                    // (a check while measuring: the areas said hold every change)
                    let whole = changed_boxes(before, now, frame.size(), block);
                    if whole != boxed {
                        self.notes
                            .push(format!("changed areas missed: {whole:?} {boxed:?}"));
                        boxed = whole;
                    }
                }
                &boxed
            }
            _ => &whole,
        };
        let record = frame_record(number, planned, frame.width(), frame.as_bytes(), boxes);
        self.conn.link.write_all(vec![record])?;
        self.stream = Some((size, number.wrapping_add(1)));
        self.last = Some(frame);
        self.notes.extend(self.conn.link.notes());
        Ok(())
    }

    /// What the driver and the engine noted for the log since this was last asked.
    pub fn notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// What the engine counted (pictures, blocks, bytes, waits, late ...).
    pub fn counts(&self) -> std::collections::HashMap<String, f64> {
        self.conn.link.counts()
    }

    /// close: the stream ended and the video stopped (VideoSession.stop): 123, the power-on
    /// rate, and the last frame left on the panel as a PNG (a frame too detailed for one:
    /// the video's last picture stays); then the panel let go. What the engine sent is said.
    pub fn close(&mut self) {
        let now = self.began.elapsed().as_secs_f64();
        self.keep_rate(now, true);
        if self.stream.take().is_some() {
            let _ = self.conn.link.end();
        }
        if self.trouble().is_none() {
            let link = &self.conn.link;
            let _ = link.command(CMD_STOP_STREAM, &[], &[], 2000);
            let _ = link.command(CMD_FRAME_RATE, &[POWER_ON_FPS], &[], 2000);
            let last = self.left.as_deref().or(self.last.as_deref()).map(to_native);
            if let Some(png) = last.and_then(|native| encode_frame(&native).ok()) {
                let length = (png.len() as u32).to_be_bytes();
                let _ = link.command(CMD_UPLOAD_PNG, &length, &png, 5000);
            }
        }
        self.last = None;
        self.conn.close();
        let counted = self.conn.link.counts();
        let of = |name: &str| counted.get(name).copied().unwrap_or(0.0);
        if of("blocks") > 0.0 {
            self.notes.push(format!(
                "video: {} blocks, {:.1} MB, waited {} times, deepest queue {}",
                of("blocks") as u64,
                of("bytes") / 1e6,
                of("waits") as u64,
                of("max_depth") as u64
            ));
        }
        if let Some(scenes) = self.scenes.as_ref().filter(|scenes| scenes.layers > 0) {
            let mut said = format!(
                "video: {} layers went to the engine, {:.1} MB",
                scenes.layers,
                scenes.bytes as f64 / 1e6
            );
            if scenes.cut > 0 {
                said += &format!(
                    "; {} of them cut there from pictures it keeps ({} grown there)",
                    scenes.cut, scenes.grew
                );
            }
            self.notes.push(said);
        }
        if let Some(said) = lateness_said(&counted) {
            self.notes.push(said);
        }
        if let Some(said) = encoding_said(&counted) {
            self.notes.push(said);
        }
    }
}

/// A TURZX panel shown single pictures (TurzxUsbDisplay), the engine having it: every frame
/// as a PNG to the panel's upper layer (about 9 a second on the 9.2"), or as a JPEG to the
/// layer under it (`device.still`; the 5.2" shows no PNG).
pub struct TurzxStills {
    setup: Setup,
    conn: Connection,
    /// the PNG layer was made transparent on this connection
    layer_clear: bool,
    brightness: Option<i64>,
    pub counters: Counters,
    notes: Vec<String>,
}

impl TurzxStills {
    pub fn open(setup: Setup) -> Result<TurzxStills> {
        let conn = Connection::open(&setup)?;
        Ok(TurzxStills {
            setup,
            conn,
            layer_clear: false,
            brightness: None,
            counters: Counters::default(),
            notes: Vec::new(),
        })
    }

    pub fn model(&self) -> Option<&'static PanelModel> {
        self.conn.model
    }

    /// describe: the panel, as the app names it (turzx_usb.py's describe).
    pub fn describe(&self) -> String {
        self.conn.describe()
    }

    /// How the pictures get there, for the log.
    pub fn way(&self) -> String {
        let place = self.conn.link.place();
        format!(", single pictures through the engine ({place})")
    }

    pub fn set_brightness(&mut self, percent: i64) -> Result<()> {
        self.brightness = Some(percent);
        self.conn
            .link
            .command(CMD_BRIGHTNESS, &[brightness_arg(percent)], &[], 2000)
            .map(|_| ())
    }

    fn send_png(&mut self, png: &[u8]) -> Result<()> {
        let length = (png.len() as u32).to_be_bytes();
        self.conn.link.command(CMD_UPLOAD_PNG, &length, png, 5000)?;
        self.counters.bytes += png.len() as u64;
        Ok(())
    }

    fn send_jpeg(&mut self, jpeg: &[u8]) -> Result<()> {
        if !self.layer_clear {
            // The PNG layer lies over the JPEG one and keeps what it showed last, across
            // reconnects too: an opaque picture there would hide every JPEG. So it is made
            // transparent once a connection, as the video mode does.
            let layer = transparent_layer(self.conn.native())?;
            self.send_png(&layer)?;
            self.layer_clear = true;
        }
        let length = (jpeg.len() as u32).to_be_bytes();
        self.conn
            .link
            .command(CMD_UPLOAD_JPEG, &length, jpeg, 5000)?;
        self.counters.bytes += jpeg.len() as u64;
        Ok(())
    }

    fn send(&mut self, data: &[u8], jpeg: bool) -> Result<()> {
        if jpeg {
            self.send_jpeg(data)
        } else {
            self.send_png(data)
        }
    }

    /// show: the frame as the panel lies, as a picture. A panel that stopped answering (a
    /// replug, standby or a session that crashed leaves the link out of step) is opened once
    /// more, which usually fixes it.
    pub fn show(&mut self, frame: &Image) -> Result<()> {
        let native = to_native(frame);
        let jpeg = still_format(&self.setup.still, self.conn.model) == "jpeg";
        let data = if jpeg {
            encode_jpeg(&native, JPEG_QUALITY, self.conn.model)?
        } else {
            encode_frame(&native)?
        };
        let Err(why) = self.send(&data, jpeg) else {
            return Ok(());
        };
        self.notes
            .push(format!("panel stopped answering ({why}); reconnecting"));
        self.counters.usb_errors += 1;
        self.conn.close();
        self.conn = Connection::open(&self.setup)?;
        self.layer_clear = false;
        if let Some(percent) = self.brightness {
            self.set_brightness(percent)?;
        }
        self.send(&data, jpeg)
    }

    pub fn notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    pub fn close(&mut self) {
        self.conn.close();
    }
}

/// A TURZX USB panel, in the mode config.toml and the panel allow (TurzxDisplay._driver).
pub enum Turzx {
    Video(Box<TurzxVideo>),
    Stills(Box<TurzxStills>),
}

impl Turzx {
    /// The panel opened: showing video where `[video] mode` says so ("auto": on a model it
    /// is proven on, with the standby clip's name set), else single pictures. What keeps
    /// "auto" from the video is noted.
    pub fn open(setup: Setup) -> Result<Turzx> {
        // (the bus is looked on for the model where none is named; with the tests' simulated
        // panel only where the tests make up the bus, LP_TEST_BUS, as the panel stands there)
        let bus = crate::rights::believed_var_os("LP_TEST_BUS");
        let looks = setup.test_link.is_none() || bus.is_some();
        let model = setup.model.or_else(|| {
            (looks && setup.video.mode == "auto")
                .then(|| usb::present_model(&setup.beside, 0))
                .flatten()
        });
        let (video, missing) = video_mode(&setup.video, model);
        if video {
            return TurzxVideo::open(setup).map(|panel| Turzx::Video(Box::new(panel)));
        }
        let mut panel = TurzxStills::open(setup)?;
        if !missing.is_empty() {
            panel
                .notes
                .push(format!("video mode off: {}", missing.join("; ")));
        }
        Ok(Turzx::Stills(Box::new(panel)))
    }

    pub fn model(&self) -> Option<&'static PanelModel> {
        match self {
            Turzx::Video(panel) => panel.model(),
            Turzx::Stills(panel) => panel.model(),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Turzx::Video(panel) => panel.describe(),
            Turzx::Stills(panel) => panel.describe(),
        }
    }

    /// How the pictures get there, for the log (after `describe`).
    pub fn way(&self) -> String {
        match self {
            Turzx::Video(panel) => panel.way(),
            Turzx::Stills(panel) => panel.way(),
        }
    }

    /// Whether the panel shows video: it is drawn for at `[video] fps`.
    pub fn streams(&self) -> bool {
        matches!(self, Turzx::Video(_))
    }

    pub fn show(&mut self, frame: std::rc::Rc<Image>, planned: Option<f64>) -> Result<()> {
        self.show_changed(frame, planned, None)
    }

    /// show, the frame differing from the one before only in `changed` (None: anywhere).
    pub fn show_changed(
        &mut self,
        frame: std::rc::Rc<Image>,
        planned: Option<f64>,
        changed: Option<&[(i64, i64, i64, i64)]>,
    ) -> Result<()> {
        match self {
            Turzx::Video(panel) => panel.show_changed(frame, planned, changed),
            Turzx::Stills(panel) => panel.show(&frame),
        }
    }

    /// Whether a frame may come as its layers (video through an engine that composes them).
    pub fn takes_scenes(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.takes_scenes())
    }

    /// Whether the engine has the layers of the piece of `key` from the frame before.
    pub fn knows_piece(&self, key: usize) -> bool {
        matches!(self, Turzx::Video(panel) if panel.knows_piece(key))
    }

    /// Whether frames go as their layers to an engine that cuts layers from pictures it keeps.
    pub fn cuts_views(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.cuts_views())
    }

    /// Whether frames go as their layers to an engine that makes lit rings itself.
    pub fn makes_rings(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.makes_rings())
    }

    /// Whether frames go as their layers to an engine that makes lit bars itself.
    pub fn makes_bars(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.makes_bars())
    }

    /// Whether frames go as their layers to an engine that lays a fan's pictures it makes
    /// itself.
    pub fn makes_fans(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.makes_fans())
    }

    /// Whether frames go as their layers to an engine that draws a light field up.
    pub fn draws_lights(&self) -> bool {
        matches!(self, Turzx::Video(panel) if panel.draws_lights())
    }

    /// The pixels of the frame that went last as its layers (video only: TurzxVideo::keep_last).
    pub fn keep_last(&mut self, frame: std::rc::Rc<Image>) {
        if let Turzx::Video(panel) = self {
            panel.keep_last(frame);
        }
    }

    /// The frame of layers the engine composed last (video only).
    pub fn shown(&self, timeout: std::time::Duration) -> Option<Image> {
        match self {
            Turzx::Video(panel) => panel.shown(timeout),
            Turzx::Stills(_) => None,
        }
    }

    /// show_scene: a frame as its layers (TurzxVideo::show_scene); video only.
    pub fn show_scene(
        &mut self,
        ground: &crate::scene::Ground<'_>,
        entries: Vec<crate::scene::Entry<'_>>,
        size: (i64, i64),
        planned: Option<f64>,
        half: bool,
    ) -> Result<()> {
        match self {
            Turzx::Video(panel) => panel.show_scene(ground, entries, size, planned, half),
            Turzx::Stills(_) => Err(DeviceError(
                "single pictures take no frames of layers".into(),
            )),
        }
    }

    /// set_range: the range a colour check compares (video only; single pictures have none).
    pub fn set_range(&mut self, range: Option<String>) {
        if let Turzx::Video(panel) = self {
            if panel.range() != range.as_deref() {
                panel.set_range(range);
            }
        }
    }

    pub fn set_brightness(&mut self, percent: i64) -> Result<()> {
        match self {
            Turzx::Video(panel) => panel.set_brightness(percent),
            Turzx::Stills(panel) => panel.set_brightness(percent),
        }
    }

    pub fn notes(&mut self) -> Vec<String> {
        match self {
            Turzx::Video(panel) => panel.notes(),
            Turzx::Stills(panel) => panel.notes(),
        }
    }

    pub fn counters(&self) -> Counters {
        match self {
            Turzx::Video(panel) => panel.counters,
            Turzx::Stills(panel) => panel.counters,
        }
    }

    /// The video's bit rate cap in force, Mbit/s (0: none, or no video).
    pub fn bit_rate(&self) -> f64 {
        match self {
            Turzx::Video(panel) => panel.bit_rate,
            Turzx::Stills(_) => 0.0,
        }
    }

    pub fn close(&mut self) {
        match self {
            Turzx::Video(panel) => panel.close(),
            Turzx::Stills(panel) => panel.close(),
        }
    }
}

/// encoding_said: what each frame took the engine on average (composing it from its layers,
/// its YUV, x264 or the graphics card's encoder), as a run ends; None from an older engine,
/// which counts none of it, or where it made no frame.
fn encoding_said(counted: &std::collections::HashMap<String, f64>) -> Option<String> {
    let of = |name: &str| counted.get(name).copied().unwrap_or(0.0);
    if !counted.contains_key("x264_ms") || of("frames") <= 0.0 {
        return None;
    }
    let encoder = if of("card") != 0.0 {
        "the graphics card's encoder"
    } else {
        "x264"
    };
    Some(format!(
        "video: the engine took {:.1} ms a frame: {:.1} composing it, {:.1} its YUV, \
         {:.1} {encoder}",
        of("encode_ms"),
        of("compose_ms"),
        of("yuv_ms"),
        of("x264_ms")
    ))
}

/// lateness_said: how many pictures the engine sent and how many of them late, and of those
/// how many were made after their time (the frame or its encoding, not the sender) and the
/// latest; an engine of before counts no causes. None where it sent none.
fn lateness_said(counted: &std::collections::HashMap<String, f64>) -> Option<String> {
    let of = |name: &str| counted.get(name).copied().unwrap_or(0.0).max(0.0);
    if of("pictures") <= 0.0 {
        return None;
    }
    let late = of("late") as u64;
    let mut said = format!(
        "video: the engine sent {} pictures, {late} of them late",
        of("pictures") as u64
    );
    if late > 0 && counted.contains_key("came_late") {
        said += &format!(
            " ({} made after their time; the latest {:.0} ms past it)",
            of("came_late") as u64,
            of("late_most_ms")
        );
    }
    Some(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_frame_that_changed() {
        let (w, h) = (64usize, 48usize);
        let before = vec![0u8; w * h * 3];
        assert!(changed_boxes(&before, &before, (w, h), 16).is_empty());
        let mut now = before.clone();
        now[(20 * w + 33) * 3 + 1] = 9; // (a pixel at 33, 20)
        assert_eq!(changed_boxes(&before, &now, (w, h), 16), [[32, 16, 48, 32]]);
        now[(35 * w + 40) * 3] = 1; // (and one below it, in the next band: one box)
        assert_eq!(changed_boxes(&before, &now, (w, h), 16), [[32, 16, 48, 48]]);
        now[2] = 7; // (and the first pixel: a box of its own)
        assert_eq!(
            changed_boxes(&before, &now, (w, h), 16),
            [[0, 0, 16, 16], [32, 16, 48, 48]]
        );
        now[(47 * w + 63) * 3 + 2] = 1; // (the last pixel widens the last band alone)
        assert_eq!(
            changed_boxes(&before, &now, (w, h), 16),
            [[0, 0, 16, 16], [32, 16, 48, 32], [32, 32, 64, 48]]
        );
        // (a frame not made of whole blocks: compared pixel by pixel)
        let (before, mut now) = (vec![0u8; 5 * 3 * 3], vec![0u8; 5 * 3 * 3]);
        now[(5 + 4) * 3] = 1;
        assert_eq!(changed_boxes(&before, &now, (5, 3), 1), [[4, 1, 5, 2]]);
    }

    #[test]
    fn the_parts_that_changed_compared_only_where_the_frame_could_change() {
        // (areas round every difference, overlapping and in any order: the boxes of the
        // whole frame's comparison)
        let (w, h) = (100usize, 70usize);
        let before: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let mut seed = 0x2545_f491_u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        for _ in 0..200 {
            let mut now = before.clone();
            let mut areas = Vec::new();
            for _ in 0..1 + next(4) {
                let (x0, y0) = (next(w), next(h));
                let (x1, y1) = (x0 + 1 + next(w - x0), y0 + 1 + next(h - y0));
                for _ in 0..next(6) {
                    let (x, y) = (x0 + next(x1 - x0), y0 + next(y1 - y0));
                    now[(y * w + x) * 3 + next(3)] ^= 0x55;
                }
                let grow = next(3) as i64;
                areas.push((
                    x0 as i64 - grow,
                    y0 as i64 - grow,
                    x1 as i64 + grow,
                    y1 as i64,
                ));
            }
            areas.reverse();
            for block in [1, 16] {
                let whole = changed_boxes(&before, &now, (w, h), block);
                assert_eq!(
                    changed_boxes_in(&before, &now, (w, h), block, &areas),
                    whole
                );
            }
        }
        assert!(changed_boxes_in(&before, &before, (w, h), 16, &[(-5, -5, 500, 500)]).is_empty());
        assert!(changed_boxes_in(&before, &before, (w, h), 16, &[]).is_empty());
    }

    #[test]
    fn a_restart_waits_for_the_panel_to_leave_and_to_come_back() {
        let mut restart = Restart::new();
        assert!(restart.wait(|_| true).is_ok()); // (none under way)
        assert!(restart.allowed());
        restart.begin(0x92);
        assert_eq!(restart.wait(|_| true).unwrap_err().0, RESTARTING); // still there
        assert_eq!(restart.wait(|_| false).unwrap_err().0, RESTARTING); // gone
        assert_eq!(restart.wait(|_| true).unwrap_err().0, RESTARTING); // back, settling
        restart.back = Some(restart.clock() - Restart::SETTLE_S);
        assert!(restart.wait(|_| true).is_ok());
        assert!(restart.pid.is_none());
        // (three in a row, then no more until five minutes without one)
        restart.begin(0x92);
        restart.begin(0x92);
        assert!(!restart.allowed());
        restart.last = restart.clock() - Restart::RESET_S - 1.0;
        assert!(restart.allowed());
        // (one that never comes back)
        restart.begin(0x92);
        restart.gone = Some(restart.clock() - Restart::RETURN_S);
        assert!(restart.wait(|_| false).unwrap_err().0.contains("replug"));
    }

    #[test]
    fn what_the_engine_is_asked_for() {
        let video = Video {
            mode: "on".into(),
            fps: 25,
            device_fps: 30,
            crf: 20,
            preset: "superfast".into(),
            keyframe_s: 2.0,
            maxrate: "auto".into(),
            profile: "auto".into(),
            engine_encoder: "auto".into(),
            local_clip: "clip".into(),
            video_range: "auto".into(),
            engine_layers: true,
        };
        let options = engine_options((1920, 480), &video, "turing-9.2-usb", false, 2.0, "x264");
        assert_eq!(
            options.join(" "),
            "--size 1920x480 --turn 270 --fps 25 --crf 20 --kbit 2000 --keyint 50 --preset \
             superfast --profile high --x264 no-deblock=1:subme=0:deadzone-inter=6:deadzone-intra=6 \
             --lead-ms 80"
        );
        let options = engine_options((480, 1920), &video, "", true, 1.5, "auto");
        assert!(options.join(" ").ends_with(
            "--profile baseline --x264 no-deblock=1:subme=0:deadzone-inter=6:deadzone-intra=6 \
             --encoder auto --full --lead-ms 80"
        ));
        assert_eq!(
            jpeg_width(crate::models::find_model("turing-9.2-usb"), 480),
            464
        );
        assert_eq!(jpeg_width(None, 480), 480);
        assert_eq!(brightness_arg(70), 71);
        assert_eq!(
            firmware_of(b"\x00\x00turzx_0001_0015\x00rest"),
            "turzx_0001_0015"
        );
    }

    #[test]
    fn the_log_says_why_the_engines_pictures_went_late() {
        // (as turzx_video.py's lateness_said said it)
        let counted = |pairs: &[(&str, f64)]| -> std::collections::HashMap<String, f64> {
            pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
        };
        let on_time = counted(&[
            ("pictures", 9286.0),
            ("late", 0.0),
            ("came_late", 0.0),
            ("late_most_ms", 0.0),
        ]);
        assert_eq!(
            lateness_said(&on_time).as_deref(),
            Some("video: the engine sent 9286 pictures, 0 of them late")
        );
        let late = counted(&[
            ("pictures", 3080.0),
            ("late", 1808.0),
            ("came_late", 12.0),
            ("late_most_ms", 12.6),
        ]);
        assert_eq!(
            lateness_said(&late).as_deref(),
            Some(
                "video: the engine sent 3080 pictures, 1808 of them late (12 made after their \
                 time; the latest 13 ms past it)"
            )
        );
        let before = counted(&[("pictures", 3080.0), ("late", 1808.0)]);
        assert_eq!(
            lateness_said(&before).as_deref(),
            Some("video: the engine sent 3080 pictures, 1808 of them late")
        );
        assert_eq!(lateness_said(&counted(&[])), None);
    }

    #[test]
    fn the_log_says_where_the_engines_time_for_a_frame_goes() {
        // (as turzx_video.py's encoding_said said it)
        let counted = |pairs: &[(&str, f64)]| -> std::collections::HashMap<String, f64> {
            pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
        };
        let base = [
            ("frames", 868.0),
            ("encode_ms", 7.401),
            ("compose_ms", 1.715),
            ("yuv_ms", 1.072),
            ("x264_ms", 4.613),
        ];
        let x264 = "video: the engine took 7.4 ms a frame: 1.7 composing it, 1.1 its YUV, 4.6 x264";
        assert_eq!(encoding_said(&counted(&base)).as_deref(), Some(x264));
        assert_eq!(
            encoding_said(&counted(&[("frames", 868.0), ("encode_ms", 7.4)])),
            None
        );
        let mut none = counted(&base);
        none.insert("frames".into(), 0.0);
        assert_eq!(encoding_said(&none), None);
        let mut card = counted(&base);
        card.insert("card".into(), 1.0);
        assert_eq!(
            encoding_said(&card).as_deref(),
            Some(
                "video: the engine took 7.4 ms a frame: 1.7 composing it, 1.1 its YUV, 4.6 the \
                 graphics card's encoder"
            )
        );
        card.insert("card".into(), 0.0);
        assert_eq!(encoding_said(&card).as_deref(), Some(x264));
    }

    #[test]
    fn the_engines_encoder_is_the_cards_where_proven_on_windows_and_x264_elsewhere() {
        // (as h264.py's engine_options chose it: "auto", the default, asks for the graphics
        // card's encoder on Windows where the engine proves it; "x264" never passes it)
        let proven = "x264 panel scenes cards proven";
        assert_eq!(engine_encoder("auto", proven, true), ("auto".into(), None));
        assert_eq!(engine_encoder("auto", proven, false), ("x264".into(), None));
        assert_eq!(
            engine_encoder("auto", "x264 panel cards", true),
            ("x264".into(), None)
        );
        assert_eq!(engine_encoder("x264", proven, true), ("x264".into(), None));
        assert_eq!(engine_encoder("card", proven, false), ("card".into(), None));
        let (encoder, note) = engine_encoder("card", "x264 panel", true);
        assert_eq!(encoder, "x264");
        assert!(note
            .unwrap()
            .contains("no graphics card's encoder (one of before)"));
    }

    #[test]
    fn auto_video_mode_needs_a_proven_panel_and_the_clip_name() {
        // (as turzx.py's video_mode and video_gaps: "auto" turns the video mode on only where
        // all is there and never makes up the clip name; "on" and "off" decide alone; the
        // panel decides before anything else. No ffmpeg: Libre Panel's engine encodes)
        let video = |mode: &str, clip: &str| Video {
            mode: mode.into(),
            fps: 25,
            device_fps: 30,
            crf: 20,
            preset: "superfast".into(),
            keyframe_s: 2.0,
            maxrate: "auto".into(),
            profile: "auto".into(),
            engine_encoder: "auto".into(),
            local_clip: clip.into(),
            video_range: "auto".into(),
            engine_layers: true,
        };
        let nine = crate::models::find_model("turing-9.2-usb");
        let eight = crate::models::find_model("turing-8.8-usb");
        let ready = video("auto", "usr/data/clip.h264");
        assert_eq!(video_mode(&ready, nine), (true, vec![]));
        assert_eq!(video_mode(&ready, None), (false, vec![])); // (no panel found: nothing to say)
        assert_eq!(
            video_mode(&ready, eight),
            (
                false,
                vec!["the video mode is not proven on the Turing 8.8\" yet".to_string()]
            )
        );
        let (on, why) = video_mode(&video("auto", ""), nine);
        assert!(!on && why.len() == 1 && why[0].contains("local_clip is not set"));
        assert_eq!(video_mode(&video("on", ""), eight), (true, vec![]));
        assert_eq!(video_mode(&video("off", "x"), nine), (false, vec![]));
        assert!(video_gaps("x", nine, true).is_empty());
        assert_eq!(video_gaps("", nine, true), ["clip"]);
        assert_eq!(video_gaps("", eight, true), ["model"]);
        assert_eq!(video_gaps("", eight, false), ["clip"]); // ("on" asks for no proof)
        assert_eq!(video_gaps("", None, true), ["clip"]); // (no panel yet: nothing to prove)
                                                          // (into the 9.2"'s framebuffer: a landscape frame a quarter turn, one on end upside
                                                          // down, as to_native turned them)
        assert_eq!(
            (rotation_of((1920, 480)), rotation_of((480, 1920))),
            (270, 180)
        );
    }

    #[test]
    fn the_transparent_layer_is_small_and_see_through() {
        let layer = transparent_layer((480, 1920)).unwrap();
        assert!(layer.len() < 10_000, "{} bytes", layer.len());
        assert_eq!(&layer[..8], b"\x89PNG\r\n\x1a\n");
    }
}

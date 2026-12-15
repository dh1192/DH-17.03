//! Turing rev. C serial panels (devices/turing_rev_c.py): 2.1" round, 5", 8" and 8.8" (V0.x).
//!
//! - Every message is padded to a multiple of 250 bytes (0x00; the bitmap start 0x2C); long
//!   data is cut into 249 bytes, each but the last followed by 0x00.
//! - A sleeping panel shows up with other USB ids (1a86:ca21, "CT21INCH", "USB7INCH",
//!   "CT88INCH"); opening its port wakes it, and it comes back as 0525:a4a7 or 1d6b:0121/0106
//!   ("20080411"), the 8" as 1d6b:a080 (no serial number).
//! - HELLO answers "chs_..." and the ROM version; the model comes from the config, the serial
//!   numbers "USB7INCH" and "CT88INCH", the answer "chs_8inch" (the 8"), or the first frame's
//!   size; else the 5".
//! - A whole frame: PRE_UPDATE_BITMAP, START_DISPLAY_BITMAP, DISPLAY_BITMAP, the pixels as BGRA
//!   in the panel's own orientation, a status read. A box: UPDATE_BITMAP, its rows (offset,
//!   width, pixels as BGRA, or BGR on the 2.1" and ROM 88 and older), EF 69, then a status
//!   query. A box whose data would end where the panel loses it goes out as two; a panel that
//!   asks for it again ("needReSend:1") gets the whole next frame.
//! - The 8" (the Nox Hummer case's screen, issue 76 on GitHub) goes as Hummer, its maker's
//!   program, drives it in its owner's USB captures: after STOP_MEDIA, 0x81 with 2 and the
//!   brightness at full (not Hummer's OPTIONS after them: it stores the panel's settings, and
//!   what a panel stores is tried on one first, docs/RELEASING.md; Hummer stores the same values
//!   at each of its starts); its framebuffer lies portrait (800 pixels a row, a
//!   landscape frame in it a quarter turn anticlockwise); a whole frame with the brightness
//!   before DISPLAY_BITMAP, whose header ends with the pixels' size, and sent twice; a row of
//!   one pixel in its short form (0x80 on the offset, no width).

use std::time::Duration;

use lp_pixels::{Image, Mode, Transpose};

use crate::base::{leave_place, place_taken, take_place, tf, DeviceError, Result};
use crate::driver::{Driver, Region};
use crate::link::Link;
use crate::models::{find_model, PanelModel, MODELS};
use crate::ports::FoundPort;
use crate::serial::PortInfo;
use crate::serial_panel::{Ctx, Family, SerialPanel};

const HELLO: [u8; 12] = [
    0x01, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xC5, 0xD3,
];
const SET_BRIGHTNESS: [u8; 10] = [0x7B, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
const STOP_VIDEO: [u8; 7] = [0x79, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01];
const STOP_MEDIA: [u8; 7] = [0x96, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01];
const QUERY_STATUS: [u8; 7] = [0xCF, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01];
const PRE_UPDATE_BITMAP: [u8; 7] = [0x86, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01];
const START_DISPLAY_BITMAP: [u8; 1] = [0x2C];
const UPDATE_BITMAP: [u8; 4] = [0xCC, 0xEF, 0x69, 0x00];
const STATUS_SIZE: usize = 1024;
const AWAKE_SERIAL: &str = "20080411";
/// The 8"'s awake id: its own, not a generic gadget's, and without a serial number.
const AWAKE_8: (u16, u16) = (0x1D6B, 0xA080);
const EIGHT: &str = "turing-8";
/// What Hummer sends the 8" after STOP_MEDIA, before the brightness, each time it opens it.
/// What it sets is not known (the family's other drivers never send 0x81).
const EIGHT_81: [u8; 11] = [0x81, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02];
const WAKE_TRIES: usize = 15;
const HELLO_TRIES: usize = 3;

fn display_bitmap(model: &str) -> Option<[u8; 6]> {
    Some(match model {
        "turing-2.1" => [0xC8, 0xEF, 0x69, 0x00, 0x0E, 0x10],
        "turing-5" => [0xC8, 0xEF, 0x69, 0x00, 0x17, 0x70],
        "turing-8.8" => [0xC8, 0xEF, 0x69, 0x00, 0x38, 0x40],
        // (with the padding's zero: 00 3E 80 00, the pixels' 4096000 bytes, as Hummer sends it)
        EIGHT => [0xC8, 0xEF, 0x69, 0x00, 0x3E, 0x80],
        _ => return None,
    })
}

/// SET_BRIGHTNESS to `level` (0-255).
fn brightness(level: u8) -> Vec<u8> {
    let mut message = SET_BRIGHTNESS.to_vec();
    message.push(level);
    message
}

/// padded: `message` padded to a multiple of 250 bytes.
pub fn padded(message: &[u8], fill: u8) -> Vec<u8> {
    let mut out = message.to_vec();
    let more = (250 - message.len() % 250) % 250;
    out.resize(message.len() + more, fill);
    out
}

/// cut: `data` in pieces of 249 bytes, each but the last followed by 0x00.
pub fn cut(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 249 + 1);
    for (n, piece) in data.chunks(249).enumerate() {
        if n > 0 {
            out.push(0);
        }
        out.extend_from_slice(piece);
    }
    out
}

pub fn bgra(image: &Image) -> Result<Vec<u8>> {
    let rgba;
    let image = if image.mode() == Mode::RGBA {
        image
    } else {
        rgba = image.convert(Mode::RGBA)?;
        &rgba
    };
    Ok(image
        .as_bytes()
        .chunks_exact(4)
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect())
}

pub fn bgr(image: &Image) -> Result<Vec<u8>> {
    let rgb;
    let image = if image.mode() == Mode::RGB {
        image
    } else {
        rgb = image.convert(Mode::RGB)?;
        &rgb
    };
    Ok(image
        .as_bytes()
        .chunks_exact(3)
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect())
}

/// halves: `image` at (x, y) as two boxes.
fn halves(image: &Image, x: i64, y: i64) -> Vec<(Image, i64, i64)> {
    let (w, h) = (image.width() as i64, image.height() as i64);
    if h > 1 {
        return vec![
            (image.crop(0, 0, w, h - 1), x, y),
            (image.crop(0, h - 1, w, h), x, y + h - 1),
        ];
    }
    vec![
        (image.crop(0, 0, w - 1, 1), x, y),
        (image.crop(w - 1, 0, w, 1), x + w - 1, y),
    ]
}

/// image.rotate(degrees, expand=True) for the quarter turns: Pillow transposes then.
fn rotated(image: &Image, degrees: u32) -> Image {
    match degrees {
        90 => image.transpose(Transpose::Rotate90),
        180 => image.transpose(Transpose::Rotate180),
        270 => image.transpose(Transpose::Rotate270),
        _ => image.clone(),
    }
}

pub fn is_asleep(info: &PortInfo) -> bool {
    info.vid.zip(info.pid) == Some((0x1A86, 0xCA21))
        || matches!(
            info.serial_number.as_deref(),
            Some("CT21INCH" | "USB7INCH" | "CT88INCH")
        )
}

pub fn is_awake(info: &PortInfo) -> bool {
    matches!(
        info.vid.zip(info.pid),
        Some((0x0525, 0xA4A7) | (0x1D6B, 0x0121) | (0x1D6B, 0x0106) | AWAKE_8)
    ) || info.serial_number.as_deref() == Some(AWAKE_SERIAL)
}

/// An awake port that is surely a panel of the family: by its serial number, or the 8"'s id.
fn sure(info: &PortInfo) -> bool {
    info.serial_number.as_deref() == Some(AWAKE_SERIAL) || info.vid.zip(info.pid) == Some(AWAKE_8)
}

fn printable(answer: &[u8]) -> String {
    // decode("ascii", "ignore"), kept where string.printable has it
    answer
        .iter()
        .filter(|b| b.is_ascii() && (b.is_ascii_graphic() || b" \t\n\r\x0b\x0c".contains(b)))
        .map(|b| char::from(*b))
        .collect()
}

/// Turing rev. C (RevCDisplay's protocol).
pub struct RevC {
    /// whether the model's size is known (else: from the first frame)
    pub sized: bool,
    pub rom: u32,
    pub count: u32,
    /// the panel lost a box: the next frame goes out whole
    pub resync: bool,
    /// the pauses between the asks (the tests leave them out)
    pub pauses: bool,
    /// the brightness last sent (0-255): the 8" gets it again before each whole frame
    level: u8,
    /// for the log: what the panel said of itself when it was opened
    said: Vec<String>,
}

impl RevC {
    pub fn new(configured: bool) -> RevC {
        RevC {
            sized: configured,
            rom: 87,
            count: 0,
            resync: false,
            pauses: true,
            level: 255,
            said: Vec::new(),
        }
    }

    fn pause(&self, seconds: f64) {
        if self.pauses {
            std::thread::sleep(Duration::from_secs_f64(seconds));
        }
    }

    fn command(ctx: &mut Ctx, message: &[u8], fill: u8, read: usize) -> Result<Vec<u8>> {
        ctx.write(&padded(message, fill))?;
        if read > 0 {
            ctx.read(read)
        } else {
            Ok(Vec::new())
        }
    }

    fn heard(&mut self, answer: &[u8]) {
        if printable(answer).contains("needReSend:1") && !self.resync {
            self.resync = true;
        }
    }

    fn tall(ctx: &Ctx) -> bool {
        ctx.model.is_some_and(|m| m.id == "turing-8.8")
    }

    fn eight(ctx: &Ctx) -> bool {
        ctx.model.is_some_and(|m| m.id == EIGHT)
    }

    /// Whether a frame in `orientation` lies as the framebuffer of a panel of the family but the
    /// 8.8" does: landscape on the 2.1" and the 5", portrait on the 8". Else it goes in a
    /// quarter turn anticlockwise.
    fn lies(ctx: &Ctx, orientation: &str) -> bool {
        (orientation == "landscape") != Self::eight(ctx)
    }

    fn full(&mut self, ctx: &mut Ctx, image: &Image) -> Result<()> {
        let model = ctx.model.ok_or_else(|| DeviceError("no model".into()))?;
        let orientation = ctx.orientation.unwrap_or("portrait");
        let image = if Self::tall(ctx) {
            rotated(image, if orientation == "landscape" { 270 } else { 180 })
        } else if Self::lies(ctx, orientation) {
            image.clone()
        } else {
            rotated(image, 90)
        };
        let eight = Self::eight(ctx);
        let size = ((model.native_width * model.native_width / 64) as u16).to_be_bytes();
        Self::command(ctx, &PRE_UPDATE_BITMAP, 0, 0)?;
        Self::command(ctx, &START_DISPLAY_BITMAP, 0x2C, 0)?;
        if eight {
            Self::command(ctx, &brightness(self.level), 0, 0)?; // (Hummer's, each time)
        }
        // (a model of another family has no DISPLAY_BITMAP: Python's KeyError)
        let mut display = display_bitmap(model.id)
            .ok_or_else(|| DeviceError(format!("'{}'", model.id)))?
            .to_vec();
        if !eight {
            display.extend_from_slice(&size);
        }
        let pixels = cut(&bgra(&image)?);
        // (Hummer sends the 8" each whole picture twice: the second right after the panel said
        // it took the first, with DISPLAY_BITMAP alone before it)
        for _ in 0..if eight { 2 } else { 1 } {
            Self::command(ctx, &display, 0, 0)?;
            Self::command(ctx, &pixels, 0, STATUS_SIZE)?;
        }
        let answer = Self::command(ctx, &QUERY_STATUS, 0, STATUS_SIZE)?;
        self.heard(&answer);
        Ok(())
    }

    fn rows(&self, ctx: &Ctx, image: &Image, x: i64, y: i64) -> Result<(Vec<u8>, Image)> {
        let model = ctx.model.ok_or_else(|| DeviceError("no model".into()))?;
        let (native_w, native_h) = (model.native_width, model.native_height);
        let orientation = ctx.orientation.unwrap_or("portrait");
        let (width, height) = model.size(orientation);
        let (mut x0, mut y0) = (x, y);
        let image = if Self::tall(ctx) {
            if orientation == "landscape" {
                let turned = rotated(image, 270);
                y0 = height - y - turned.width() as i64;
                turned
            } else {
                let turned = rotated(image, 180);
                x0 = height - y - turned.height() as i64;
                y0 = width - x - turned.width() as i64;
                turned
            }
        } else if !Self::lies(ctx, orientation) {
            let turned = rotated(image, 90);
            x0 = width - x - turned.height() as i64;
            turned
        } else {
            (x0, y0) = (y, x);
            image.clone()
        };
        let stride = if Self::tall(ctx) || Self::eight(ctx) {
            native_w
        } else {
            native_h
        };
        // (Hummer sends the 8" a row of one pixel as its offset with 0x80 on, and no width)
        let one = Self::eight(ctx) && image.width() == 1;
        let four = model.id != "turing-2.1" && self.rom > 88;
        let (pixels, size) = if four {
            (bgra(&image)?, 4)
        } else {
            (bgr(&image)?, 3)
        };
        let line = image.width() * size;
        let mut rows = Vec::with_capacity(image.height() * (line + 5));
        for h in 0..image.height() {
            let offset = (x0 + h as i64) * stride + y0;
            if one {
                rows.extend_from_slice(&(offset as u32 | 0x80_0000).to_be_bytes()[1..]);
            } else {
                rows.extend_from_slice(&(offset as u32).to_be_bytes()[1..]);
                rows.extend_from_slice(&(image.width() as u16).to_be_bytes());
            }
            rows.extend_from_slice(&pixels[h * line..(h + 1) * line]);
        }
        Ok((rows, image))
    }

    fn send_box(&mut self, ctx: &mut Ctx, image: &Image, x: i64, y: i64) -> Result<()> {
        let (rows, _) = self.rows(ctx, image, x, y)?;
        let data = if rows.len() > 250 {
            cut(&rows)
        } else {
            rows.clone()
        };
        if matches!(data.len() % 250, 0 | 248 | 249) {
            for (part, px, py) in halves(image, x, y) {
                self.send_box(ctx, &part, px, py)?;
            }
            return Ok(());
        }
        let mut head = UPDATE_BITMAP.to_vec();
        head.extend_from_slice(&((rows.len() + 2) as u32).to_be_bytes()[1..]);
        head.extend_from_slice(&[0, 0, 0]);
        head.extend_from_slice(&self.count.to_be_bytes());
        Self::command(ctx, &head, 0, 0)?;
        let mut body = data;
        body.extend_from_slice(&[0xEF, 0x69]);
        Self::command(ctx, &body, 0, 0)?;
        let answer = Self::command(ctx, &QUERY_STATUS, 0, STATUS_SIZE)?;
        self.heard(&answer);
        self.count += 1;
        Ok(())
    }
}

/// The log's line of what a panel on `port` answered to HELLO (its first 40 characters).
fn said_note(port: &str, text: &str) -> String {
    let text: String = text.chars().take(40).collect();
    format!("the panel on {port} calls itself {:?}", text.trim_end())
}

impl Family for RevC {
    fn notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.said)
    }

    fn family(&self) -> String {
        lp_i18n::t("Turing rev. C panel")
    }

    fn identify(
        &mut self,
        ctx: &mut Ctx,
        found: &FoundPort,
        _configured: bool,
    ) -> Result<&'static PanelModel> {
        let mut said = None;
        for attempt in 1..=HELLO_TRIES {
            ctx.drain_input();
            let mut answer = Self::command(ctx, &HELLO, 0, 23)?;
            if !answer.windows(4).any(|w| w == b"chs_") {
                answer.extend(ctx.read(64)?);
            }
            ctx.drain_input();
            let text = printable(&answer);
            if let Some(at) = text.find("chs_") {
                said = Some(text[at..].to_string());
                break;
            }
            if attempt < HELLO_TRIES {
                self.pause(0.5);
            }
        }
        let Some(text) = said else {
            return Err(DeviceError(tf(
                "the panel on {port} did not answer",
                &[("port", &found.device)],
            )));
        };
        // (for the log and the doctor: the panels of the family say their size in it, "chs_88inch"
        // for the 8.8", where the USB ids and the serial number may say another; issue 76 on
        // GitHub, a case's screen that calls itself CT21INCH)
        self.said.push(said_note(&found.device, &text));
        // the 8" says its size (its USB ids and serial number do not: issue 76 on GitHub)
        let model = match find_model(EIGHT) {
            Some(eight) if !self.sized && text.starts_with("chs_8inch.") => {
                self.sized = true;
                eight
            }
            _ => found.model,
        };
        // int(text.split(".")[2]), as Python's int() takes it
        self.rom = text
            .split('.')
            .nth(2)
            .and_then(|part| lp_py::int_of_str(part.trim()))
            .and_then(|rom| i64::try_from(&rom).ok())
            .filter(|rom| (80..=100).contains(rom))
            .map_or(87, |rom| rom as u32);
        Ok(model)
    }

    fn opened(&mut self, ctx: &mut Ctx) -> Result<()> {
        Self::command(ctx, &STOP_VIDEO, 0, 0)?;
        Self::command(ctx, &STOP_MEDIA, 0, STATUS_SIZE)?;
        if Self::eight(ctx) {
            // (then the brightness Libre Panel has comes)
            Self::command(ctx, &EIGHT_81, 0, 0)?;
            self.level = 255;
            Self::command(ctx, &brightness(self.level), 0, 0)?;
            // (Hummer's OPTIONS, 7D … FF 00 00 01 00, comes here in its captures: not sent, as
            // to the family's others, for it stores the panel's settings)
        }
        Ok(())
    }

    fn send_brightness(&mut self, ctx: &mut Ctx, percent: i64) -> Result<()> {
        self.level = (percent as f64 / 100.0 * 255.0) as u8;
        Self::command(ctx, &brightness(self.level), 0, 0)?;
        Ok(())
    }

    fn send_orientation(
        &mut self,
        _ctx: &mut Ctx,
        _orientation: &str,
        _width: i64,
        _height: i64,
    ) -> Result<()> {
        Ok(()) // turned in software (OPTIONS would store settings in the panel)
    }

    fn fit(
        &mut self,
        model: &mut Option<&'static PanelModel>,
        frame: &Image,
        region: Option<Region>,
    ) -> Option<Region> {
        if !self.sized {
            let size = (frame.width() as i64, frame.height() as i64);
            // (not the 8": it says what it is, and a frame goes to it otherwise than to these)
            if let Some(fits) = MODELS.iter().find(|m| {
                m.protocol == "serial-c"
                    && m.id != EIGHT
                    && (m.size("landscape") == size || m.size("portrait") == size)
            }) {
                *model = Some(fits);
            }
            self.sized = true;
        }
        if self.resync {
            None
        } else {
            region
        }
    }

    fn send_bitmap(
        &mut self,
        ctx: &mut Ctx,
        x0: i64,
        y0: i64,
        x1: i64,
        y1: i64,
        image: &Image,
    ) -> Result<()> {
        let model = ctx.model.ok_or_else(|| DeviceError("no model".into()))?;
        let (width, height) = model.size(ctx.orientation.unwrap_or("portrait"));
        if (x0, y0, x1, y1) == (0, 0, width - 1, height - 1) {
            self.resync = false;
            self.full(ctx, image)
        } else {
            self.send_box(ctx, image, x0, y0)
        }
    }
}

/// A Turing rev. C panel (RevCDisplay): `model` as config.toml names it, else from its serial
/// number or the first frame.
pub fn panel(
    model: Option<&'static PanelModel>,
    configured: bool,
    port: &str,
) -> SerialPanel<RevC> {
    let configured = configured && model.is_some();
    SerialPanel::new(
        RevC::new(configured),
        model.filter(|_| configured),
        configured,
        port,
    )
}

/// The awake rev. C ports (on `port`, if set), those surely a panel's first.
fn awake(ports: &[PortInfo], port: &str, configured: bool) -> Vec<PortInfo> {
    let mut found: Vec<PortInfo> = ports
        .iter()
        .filter(|p| {
            is_awake(p)
                && !(!port.is_empty() && p.device != port)
                && (configured || !port.is_empty() || sure(p))
        })
        .cloned()
        .collect();
    found.sort_by_key(|p| !sure(p));
    found
}

/// The ports no panel of this process has open.
fn free(ports: Vec<PortInfo>) -> Vec<PortInfo> {
    ports
        .into_iter()
        .filter(|p| !place_taken(&p.device))
        .collect()
}

/// RevCDisplay.open: an awake panel taken as it is, a sleeping one woken first (its serial
/// number may say the size), then asked what it is. `list` lists the ports, `opening` opens
/// one (pyserial's: the tests' simulated ones), `pause` waits.
pub fn open(
    panel: &mut SerialPanel<RevC>,
    port: &str,
    list: &dyn Fn() -> Vec<PortInfo>,
    opening: &mut dyn FnMut(&str) -> Result<Box<dyn Link>>,
) -> Result<()> {
    let configured = panel.family.sized;
    let mut ports = free(list());
    let mut model = panel.model();
    for info in &ports {
        let hint = match info.serial_number.as_deref() {
            Some("USB7INCH") => find_model("turing-5"),
            Some("CT88INCH") => find_model("turing-8.8"),
            _ => None,
        };
        if is_asleep(info) && hint.is_some() && !configured {
            model = hint;
            panel.family.sized = true;
        }
    }
    let mut port = port.to_string();
    let mut found = awake(&ports, &port, configured);
    if found.is_empty() {
        if let Some(info) = ports
            .iter()
            .find(|info| is_asleep(info) && !(!port.is_empty() && info.device != port))
            .cloned()
        {
            ports = wake(&info, list, opening, panel.family.pauses)?;
            port.clear(); // (the port named the sleeping panel; awake, it has another)
        }
        found = awake(&ports, &port, configured);
    }
    if found.is_empty() && port.is_empty() {
        return Err(DeviceError(tf(
            "no {panel} found on a serial port",
            &[("panel", &panel.family.family())],
        )));
    }
    let device = found.first().map_or(port.clone(), |p| p.device.clone());
    let model = model
        .or_else(|| find_model("turing-5"))
        .expect("the 5\" in the catalog");
    if !take_place(&device) {
        return Err(DeviceError(tf(
            "{port} is in use by another panel of Libre Panel",
            &[("port", &device)],
        )));
    }
    let link = match opening(&device) {
        Ok(link) => link,
        Err(e) => {
            leave_place(&device);
            return Err(DeviceError(tf(
                "cannot open {port}: {error}",
                &[
                    ("port", &device),
                    ("error", &crate::serial::SerialPort::cause(&e, &device)),
                ],
            )));
        }
    };
    let found = FoundPort {
        device: device.clone(),
        model,
        serial_number: Some(AWAKE_SERIAL.into()),
        candidates: Vec::new(),
    };
    panel.open_on(link, &found, device)
}

/// _wake: a sleeping panel's port opened until it comes back awake (up to 15 s).
fn wake(
    info: &PortInfo,
    list: &dyn Fn() -> Vec<PortInfo>,
    opening: &mut dyn FnMut(&str) -> Result<Box<dyn Link>>,
    pauses: bool,
) -> Result<Vec<PortInfo>> {
    let second = || {
        if pauses {
            std::thread::sleep(Duration::from_secs(1));
        }
    };
    for _ in 0..WAKE_TRIES {
        if let Ok(mut link) = opening(&info.device) {
            link.close();
        }
        let ports = free(list());
        if ports.iter().any(is_awake) {
            second(); // it answers a moment after it shows up
            return Ok(ports);
        }
        second();
    }
    Err(DeviceError(tf(
        "the panel on {port} did not wake up",
        &[("port", &info.device)],
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_panel_calls_itself_goes_to_the_log_once() {
        // (an 8.8" answers so; its first 40 characters, its blanks at the end left out)
        let note = said_note("COM4", "chs_88inch.dev1_rom1.88   ");
        assert_eq!(note, r#"the panel on COM4 calls itself "chs_88inch.dev1_rom1.88""#);
        let long = said_note("/dev/ttyACM0", &"x".repeat(60));
        assert_eq!(long.matches('x').count(), 40);
        let mut family = RevC::new(false);
        family.said.push(note.clone());
        assert_eq!(family.notes(), [note]);
        assert!(family.notes().is_empty());
    }

    // -- the 8" of issue 76 on GitHub, as its owner's USB captures of Hummer have it ----------

    use std::sync::{Arc, Mutex};

    /// A panel the test makes up: each write as it was written, and the answers the 8" gave
    /// Hummer (`hello` to HELLO; to STOP_MEDIA, a whole picture's pixels and QUERY_STATUS
    /// 1024 bytes each).
    #[derive(Clone)]
    struct Made {
        hello: &'static [u8],
        writes: Arc<Mutex<Vec<Vec<u8>>>>,
        input: Arc<Mutex<Vec<u8>>>,
    }

    impl Made {
        fn new(hello: &'static [u8]) -> Made {
            Made {
                hello,
                writes: Arc::default(),
                input: Arc::default(),
            }
        }

        /// What it was written since the last time.
        fn written(&self) -> Vec<Vec<u8>> {
            std::mem::take(&mut *self.writes.lock().unwrap())
        }
    }

    impl Link for Made {
        fn write(&mut self, data: &[u8]) -> Result<()> {
            self.writes.lock().unwrap().push(data.to_vec());
            let said: &[u8] = if data == padded(&HELLO, 0) {
                self.hello
            } else if data == padded(&STOP_MEDIA, 0) {
                b"media_stop"
            } else if data.len() == 4_112_500 {
                b"full_png_sucess"
            } else if data == padded(&QUERY_STATUS, 0) {
                b"needReSend:0|renderCnt:0"
            } else {
                return Ok(());
            };
            let mut input = self.input.lock().unwrap();
            input.extend_from_slice(said);
            if said != self.hello {
                let answered = input.len() + STATUS_SIZE - said.len();
                input.resize(answered, 0);
            }
            Ok(())
        }
        fn read(&mut self, size: usize) -> Result<Vec<u8>> {
            let mut input = self.input.lock().unwrap();
            let n = size.min(input.len());
            Ok(input.drain(..n).collect())
        }
        fn drain_input(&mut self) {
            self.input.lock().unwrap().clear();
        }
        fn close(&mut self) {}
    }

    fn port(device: &str, ids: (u16, u16), serial: Option<&str>) -> PortInfo {
        PortInfo {
            device: device.into(),
            vid: Some(ids.0),
            pid: Some(ids.1),
            serial_number: serial.map(str::to_string),
            description: "n/a".into(),
        }
    }

    /// The 8"'s two ports as Windows listed them for its owner, the panel on them opened
    /// unconfigured (`auto`): the ports it was opened on, and the panel.
    fn opened_8(made: &Made, place: &str) -> (Vec<String>, SerialPanel<RevC>) {
        let ports = vec![
            port(&format!("{place} asleep"), (0x1A86, 0xCA21), Some("CT21INCH")),
            port(&format!("{place} awake"), (0x1D6B, 0xA080), None),
        ];
        let mut panel = panel(None, false, "");
        panel.family.pauses = false;
        let mut on = Vec::new();
        let mut opening = |device: &str| -> Result<Box<dyn Link>> {
            on.push(device.to_string());
            Ok(Box::new(made.clone()))
        };
        open(&mut panel, "", &|| ports.clone(), &mut opening).unwrap();
        (on, panel)
    }

    /// The capture's messages, each padded to its 250 bytes.
    fn sent(messages: &[&[u8]]) -> Vec<Vec<u8>> {
        messages.iter().map(|m| padded(m, 0)).collect()
    }

    #[test]
    fn the_8_inch_is_taken_awake_and_opened_as_hummer_opens_it() {
        let made = Made::new(b"chs_8inch.dev1_rom1.90\0");
        let (on, panel) = opened_8(&made, "the 8-inch's port");
        // its own awake id, without a serial number: no waking through the sleeping port
        assert_eq!(on, ["the 8-inch's port awake"]);
        // it says what it is: CT21INCH and 1d6b:a080 do not
        assert_eq!(panel.model().map(|m| m.id), Some("turing-8"));
        assert_eq!(panel.family.rom, 90);
        // the opening as the capture has it, write by write: HELLO, STOP_VIDEO, STOP_MEDIA,
        // 81 with 02, the brightness at FF; not the OPTIONS after them (it stores settings)
        let opening = sent(&[
            &[0x01, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xC5, 0xD3],
            &[0x79, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01],
            &[0x96, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01],
            &[0x81, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02],
            &[0x7B, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xFF],
        ]);
        assert_eq!(made.written(), opening);
    }

    #[test]
    fn the_family_s_others_are_not_taken_for_the_8_inch() {
        // (the 8.8" says "chs_88inch"; the 8"'s answer names it only where no model is set)
        for (hello, configured, want) in [
            (&b"chs_88inch.dev1_rom1.90\0"[..], None, "turing-5"),
            (b"chs_5inch.dev1_rom1.87\0", None, "turing-5"),
            (b"chs_8inch.dev1_rom1.90\0", Some("turing-8.8"), "turing-8.8"),
        ] {
            let made = Made::new(hello);
            let model = configured.and_then(find_model);
            let mut panel = panel(model, model.is_some(), "");
            panel.family.pauses = false;
            let ports = [port("another rev. C port", (0x1D6B, 0x0121), Some("20080411"))];
            let mut opening = |_: &str| -> Result<Box<dyn Link>> { Ok(Box::new(made.clone())) };
            open(&mut panel, "", &|| ports.to_vec(), &mut opening).unwrap();
            assert_eq!(panel.model().map(|m| m.id), Some(want), "{hello:?}");
            // (none of the 8"'s opening)
            assert_eq!(made.written().len(), 3);
        }
        // a frame of the 8"'s size does not make a panel that said nothing of it the 8"
        let mut family = RevC::new(false);
        let mut model = find_model("turing-5");
        family.fit(&mut model, &Image::new(Mode::RGB, 1280, 800, &[0, 0, 0]), None);
        assert_eq!(model.map(|m| m.id), Some("turing-5"));
    }

    /// The pixels of a whole picture as the panel gets them, without the cut's separators.
    fn uncut(data: &[u8], size: usize) -> Vec<u8> {
        assert_eq!(data.len(), (size + (size - 1) / 249).div_ceil(250) * 250);
        assert!(data.iter().skip(249).step_by(250).all(|&b| b == 0));
        let pixels: Vec<u8> = data
            .chunks(250)
            .flat_map(|c| &c[..c.len().min(249)])
            .copied()
            .collect();
        assert!(pixels[size..].iter().all(|&b| b == 0));
        pixels[..size].to_vec()
    }

    #[test]
    fn a_whole_frame_goes_to_the_8_inch_as_hummer_sends_its_first() {
        let made = Made::new(b"chs_8inch.dev1_rom1.90\0");
        let (_, mut panel) = opened_8(&made, "the 8-inch's whole frames");
        made.written();
        panel.set_brightness(40).unwrap();
        // a landscape frame: its corners red (top left), green (top right), blue (bottom left)
        let mut data = vec![0u8; 1280 * 800 * 3];
        for (x, y, colour) in [(0, 0, [255, 0, 0]), (1279, 0, [0, 255, 0]), (0, 799, [0, 0, 255])] {
            let at = (y * 1280 + x) * 3;
            data[at..at + 3].copy_from_slice(&colour);
        }
        let frame = Image::from_bytes(Mode::RGB, 1280, 800, data).unwrap();
        panel.show(&frame, None).unwrap();
        let writes = made.written();
        let level = &[0x7B, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 102][..];
        // the brightness; PRE_UPDATE_BITMAP, START_DISPLAY_BITMAP, the brightness again;
        // DISPLAY_BITMAP and the pixels, twice; QUERY_STATUS
        let header = &[0xC8, 0xEF, 0x69, 0x00, 0x3E, 0x80][..];
        assert_eq!(writes.len(), 9);
        let mut first = sent(&[level, &[0x86, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01]]);
        first.push(vec![0x2C; 250]);
        first.extend(sent(&[level]));
        assert_eq!(writes[..4], first[..]);
        for at in [4, 6] {
            assert_eq!(writes[at], padded(header, 0));
            // its size: 00 3E 80 00, the pixels' 4096000 bytes, 800 x 1280 BGRA
            let size = u32::from_be_bytes(writes[at][3..7].try_into().unwrap()) as usize;
            assert_eq!(size, 800 * 1280 * 4);
            assert_eq!(writes[at + 1], writes[5]);
        }
        assert_eq!(writes[8], padded(&[0xCF, 0xEF, 0x69, 0x00, 0x00, 0x00, 0x01], 0));
        // the framebuffer 800 wide: the frame's top on its left edge, BGRA
        let pixels = uncut(&writes[5], 800 * 1280 * 4);
        let at = |col: usize, row: usize| &pixels[(row * 800 + col) * 4..(row * 800 + col + 1) * 4];
        assert_eq!(at(0, 1279), [0, 0, 255, 255]); // (red)
        assert_eq!(at(0, 0), [0, 255, 0, 255]); // (green)
        assert_eq!(at(799, 1279), [255, 0, 0, 255]); // (blue)
    }

    /// A box's rows: (offset, width, pixels); a width of None for a row of one pixel in its
    /// short form.
    fn rows_of(mut rows: &[u8]) -> Vec<(u32, Option<u16>, Vec<u8>)> {
        let mut out = Vec::new();
        while !rows.is_empty() {
            let offset = u32::from_be_bytes([0, rows[0], rows[1], rows[2]]);
            if offset & 0x80_0000 != 0 {
                out.push((offset & 0x7F_FFFF, None, rows[3..7].to_vec()));
                rows = &rows[7..];
            } else {
                let width = u16::from_be_bytes([rows[3], rows[4]]);
                let end = 5 + 4 * usize::from(width);
                out.push((offset, Some(width), rows[5..end].to_vec()));
                rows = &rows[end..];
            }
        }
        out
    }

    #[test]
    fn a_box_goes_to_the_8_inch_in_its_framebuffer_s_rows() {
        let made = Made::new(b"chs_8inch.dev1_rom1.90\0");
        let (_, mut panel) = opened_8(&made, "the 8-inch's boxes");
        let frame = Image::new(Mode::RGB, 1280, 800, &[10, 20, 30]);
        panel.show(&frame, None).unwrap();
        made.written();
        // 3 x 2 at (10, 20) of a landscape frame: 3 rows of 2 in the framebuffer, from row 1267
        // (1280 - 10 - 3), column 20; then 4 x 1 at (100, 50): 4 rows of one pixel each
        let three: Vec<_> = (1267..1270).map(|row| (row, 20, Some(2))).collect();
        let four: Vec<_> = (1176..1180).map(|row| (row, 50, None)).collect();
        for (count, (x0, y0, x1, y1), rows) in [
            (0u32, (10, 20, 13, 22), three),
            (1, (100, 50, 104, 51), four),
        ] {
            panel.show(&frame, Some((x0, y0, x1, y1))).unwrap();
            let writes = made.written();
            assert_eq!(writes.len(), 3, "the header, the rows, QUERY_STATUS");
            let (head, body) = (&writes[0], &writes[1]);
            assert_eq!(head[..4], [0xCC, 0xEF, 0x69, 0x00]);
            let length = u32::from_be_bytes([0, head[4], head[5], head[6]]) as usize;
            assert_eq!(head[7..14], [&[0, 0, 0][..], &count.to_be_bytes()].concat()[..]);
            assert_eq!(body[length - 2..length], [0xEF, 0x69]);
            let got = rows_of(&body[..length - 2]);
            let want: Vec<_> = rows
                .iter()
                .map(|&(row, col, width)| {
                    let n = usize::from(width.unwrap_or(1));
                    (row * 800 + col, width, [30, 20, 10, 255].repeat(n))
                })
                .collect();
            assert_eq!(got, want);
        }
    }
}

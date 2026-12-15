//! Libre Panel's native engine (stage 1 of docs/ROADMAP.md, "Next: a native engine").
//!
//! `libre-panel-engine encode ...` takes the frames Libre Panel draws on its stdin (wire.rs: the
//! parts of each that may have changed), makes the panel's YUV anew where they did (yuv.rs, byte
//! for byte as devices/yuv.py), encodes it with libx264 told which macroblocks stayed the same,
//! and writes the H.264 (Annex B) to its stdout, a picture for each frame as it is made. A new
//! bit rate goes into the running stream: no new encoder, no keyframe.
//!
//! `libre-panel-engine panel ...` does the same with a TURZX panel of its own (panel.rs): it
//! sends Libre Panel's commands and its own pictures to the panel, each picture on its time.
//!
//! Either takes a frame also as the order of layers Libre Panel drew, each sent once: the
//! engine composes it then (scene.rs), where it changed.

mod bar;
mod draw;
mod encoder;
mod fan;
mod globe;
mod heap;
// (the card's pictures as the panels take them: mf.rs's, on Windows; its tests everywhere)
#[cfg_attr(not(windows), allow(dead_code))]
mod h264;
mod link;
#[cfg(windows)]
mod mf;
mod panel;
mod ring;
mod scene;
#[rustfmt::skip]
mod tables;
mod transport;
mod turzx;
mod video;
mod wire;
mod x264;
mod yuv;

use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage: libre-panel-engine encode --size WxH --turn 0|180|270 --fps N --crf N \
--kbit N --keyint N [--preset P] [--profile P] [--full] [--x264 name=value:...] [--encoder x264|card|auto] \
[--dump-yuv PATH] [--dump-rgb PATH] [--stats]\n       libre-panel-engine panel --pid HEX [--ports N.N...] [--lead-ms N]\n       \
libre-panel-engine version";

pub(crate) struct Options {
    pub(crate) size: (usize, usize),
    pub(crate) turn: yuv::Turn,
    pub(crate) settings: x264::Settings,
    /// x264, the graphics card's encoder (mf.rs, Windows) where it opens, or the card's where it
    /// is proven with the panels (encoder.rs).
    pub(crate) encoder: encoder::Wanted,
    dump: Option<String>,
    /// Each frame's RGB as the YUV was made of it, whole (the tests': a frame of layers is
    /// composed as Libre Panel composes it).
    dump_rgb: Option<String>,
    stats: bool,
}

/// The options of `encode`, also those a panel's stream is opened with (panel.rs).
pub(crate) fn parse(args: &[String]) -> Result<Options, String> {
    let mut size = None;
    let mut turn = yuv::Turn::None;
    let (mut fps, mut crf, mut kbit, mut keyint) = (25u32, 20f32, 2000u32, 250u32);
    let (mut preset, mut profile) = ("superfast".to_string(), "high".to_string());
    let (mut full, mut extra, mut dump, mut stats) = (false, String::new(), None, false);
    let mut dump_rgb = None;
    let mut wanted = encoder::Wanted::X264;
    let mut i = 0;
    let value = |i: usize| {
        args.get(i + 1)
            .cloned()
            .ok_or_else(|| format!("{} wants a value", args[i]))
    };
    while i < args.len() {
        match args[i].as_str() {
            "--size" => {
                let text = value(i)?;
                let (w, h) = text.split_once('x').ok_or("--size is WxH")?;
                size = Some((
                    w.parse().map_err(|_| "--size")?,
                    h.parse().map_err(|_| "--size")?,
                ));
                i += 1;
            }
            "--turn" => {
                turn = yuv::Turn::of(value(i)?.parse().map_err(|_| "--turn")?)
                    .ok_or("--turn is 0, 180 or 270")?;
                i += 1;
            }
            "--fps" => {
                fps = value(i)?.parse().map_err(|_| "--fps")?;
                i += 1;
            }
            "--crf" => {
                crf = value(i)?.parse().map_err(|_| "--crf")?;
                i += 1;
            }
            "--kbit" => {
                kbit = value(i)?.parse().map_err(|_| "--kbit")?;
                i += 1;
            }
            "--keyint" => {
                keyint = value(i)?.parse().map_err(|_| "--keyint")?;
                i += 1;
            }
            "--preset" => {
                preset = value(i)?;
                i += 1;
            }
            "--profile" => {
                profile = value(i)?;
                i += 1;
            }
            "--x264" => {
                extra = value(i)?;
                i += 1;
            }
            "--encoder" => {
                wanted =
                    encoder::Wanted::parse(&value(i)?).ok_or("--encoder is x264, card or auto")?;
                i += 1;
            }
            "--dump-rgb" => {
                dump_rgb = Some(value(i)?);
                i += 1;
            }
            "--dump-yuv" => {
                dump = Some(value(i)?);
                i += 1;
            }
            "--full" => full = true,
            "--stats" => stats = true,
            other => return Err(format!("unknown option {other}")),
        }
        i += 1;
    }
    let size = size.ok_or("--size is wanted")?;
    let turned = if turn == yuv::Turn::Quarter {
        (size.1, size.0)
    } else {
        size
    };
    let settings = x264::Settings {
        width: turned.0,
        height: turned.1,
        fps,
        crf,
        kbit,
        keyint,
        preset,
        profile,
        full,
        extra,
    };
    Ok(Options {
        size,
        turn,
        settings,
        encoder: wanted,
        dump,
        dump_rgb,
        stats,
    })
}

fn encode(options: Options) -> Result<(), String> {
    let (width, height) = options.size;
    let (turn, full) = (options.turn, options.settings.full);
    let mut frame = if options.dump_rgb.is_some() {
        yuv::Yuv::keeping_rgb(width, height, turn, full)?
    } else {
        yuv::Yuv::new(width, height, turn, full)?
    };
    let mut scene = scene::Scene::new(width, height, frame.block);
    let mut encoder = encoder::Encoder::open(&options.settings, options.encoder)?;
    let (mb_cols, mb_rows) = frame.macroblocks();
    let mut mb = vec![0u8; mb_cols * mb_rows];
    let mut input = BufReader::with_capacity(1 << 20, io::stdin().lock());
    let mut output = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let mut dump = match &options.dump {
        Some(path) => Some(BufWriter::new(
            std::fs::File::create(path).map_err(|e| e.to_string())?,
        )),
        None => None,
    };
    let mut dump_rgb = match &options.dump_rgb {
        Some(path) => Some(BufWriter::new(
            std::fs::File::create(path).map_err(|e| e.to_string())?,
        )),
        None => None,
    };
    let (mut frames, mut made, mut spent_yuv, mut spent_x264) = (0u64, 0u64, 0f64, 0f64);
    let (mut spent_layers, mut spent_scenes) = (0f64, 0f64);
    loop {
        let record = wire::read(&mut input).map_err(|e| format!("the input: {e}"))?;
        match record {
            None => break,
            Some(wire::Record::Rate(kbit)) => encoder.rate(kbit)?,
            Some(wire::Record::Keyframe) => encoder.keyframe(),
            Some(
                wire::Record::Command(_)
                | wire::Record::Stream { .. }
                | wire::Record::End
                | wire::Record::Picture { .. }
                | wire::Record::Shown { .. },
            ) => return Err("a panel's record, but no panel here (see `panel`)".into()),
            Some(wire::Record::Ground { colour, picture }) => match colour {
                Some(rgb) => scene.ground_colour(rgb),
                None => scene.ground_picture(picture)?,
            },
            Some(wire::Record::Light { w, h, levels }) => scene.ground_light(w, h, &levels)?,
            Some(wire::Record::Layer {
                id,
                x,
                y,
                w,
                h,
                how,
                pixels,
            }) => {
                let began = Instant::now();
                let how = scene::How::of(how)
                    .ok_or_else(|| format!("layer {id} goes on in no way known ({how})"))?;
                scene.layer(id, scene::Layer::new(x, y, w, h, how, pixels)?);
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::RingBase {
                id,
                side,
                geometry,
                groove,
                lit,
            }) => scene.ring_base(id, ring::Base::new(side, &geometry, groove, lit)?),
            Some(wire::Record::BarBase {
                id,
                geometry,
                canvas,
                pills,
            }) => scene.bar_base(id, bar::Base::new(*geometry, canvas, *pills)?),
            Some(wire::Record::Source { id, w, h, pixels }) => scene.source(id, w, h, pixels)?,
            Some(wire::Record::Grown {
                id,
                w,
                h,
                from,
                shift,
                keep,
                rest,
            }) => scene.grown(id, (w, h), from, (shift, keep), &rest)?,
            Some(wire::Record::Globe { id, tables }) => scene.globe(id, tables),
            Some(wire::Record::Fill {
                id,
                x,
                y,
                w,
                h,
                rgba,
            }) => scene.fill(id, (x, y, w, h), rgba)?,
            Some(wire::Record::GlobeLayer {
                id,
                globe,
                map,
                air,
                step,
                x,
                y,
                mark,
            }) => {
                let began = Instant::now();
                scene.globe_layer(id, globe, (map, air, step), (x, y), mark)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::View {
                id,
                x,
                y,
                w,
                h,
                parts,
            }) => {
                let began = Instant::now();
                scene.view(id, (x, y, w, h), &parts)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::Laid {
                id,
                x,
                y,
                w,
                h,
                parts,
                kept,
            }) => {
                let began = Instant::now();
                scene.laid(id, (x, y, w, h), &parts, &kept)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::Rotor { id, rotor }) => scene.rotor(id, rotor),
            Some(wire::Record::Blades { id, rotor, blades }) => {
                let began = Instant::now();
                scene.blades(id, rotor, &blades)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::FanRing { id, spec }) => {
                let began = Instant::now();
                scene.fan_ring(id, &spec)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::Masked {
                id,
                w,
                h,
                ink,
                mask,
            }) => {
                let began = Instant::now();
                scene.masked(id, (w, h), ink, &mask)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::MaskedLayer {
                id,
                x,
                y,
                w,
                h,
                ink,
                mask,
            }) => {
                let began = Instant::now();
                scene.masked_layer(id, (x, y, w, h), ink, &mask)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::Bar {
                id,
                bar,
                x,
                y,
                light,
                paint,
                spans,
            }) => {
                let began = Instant::now();
                scene.bar((id, light), bar, (x, y), &paint, &spans)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(wire::Record::Ring {
                id,
                ring,
                x,
                y,
                frac,
            }) => {
                let began = Instant::now();
                scene.ring(id, ring, x, y, frac)?;
                spent_layers += began.elapsed().as_secs_f64();
            }
            Some(record @ (wire::Record::Frame { .. } | wire::Record::Scene { .. })) => {
                let began = Instant::now();
                let (number, boxes) = match record {
                    wire::Record::Frame { number, boxes, .. } => {
                        scene.frame_between(); // (the next frame of layers: composed whole)
                        (number, boxes)
                    }
                    wire::Record::Scene {
                        number,
                        half,
                        order,
                        ..
                    } => {
                        let composed = Instant::now();
                        let boxes = scene.frame(order, half)?;
                        spent_scenes += composed.elapsed().as_secs_f64();
                        (number, boxes)
                    }
                    _ => unreachable!("a frame"),
                };
                for (x0, y0, x1, y1, pixels) in &boxes {
                    frame.put(*x0, *y0, *x1, *y1, pixels)?;
                }
                made += frame.finish(&mut mb) as u64;
                let converted = Instant::now();
                if let Some(out) = dump.as_mut() {
                    for plane in [&frame.y, &frame.u, &frame.v] {
                        out.write_all(plane).map_err(|e| e.to_string())?;
                    }
                }
                if let Some(out) = dump_rgb.as_mut() {
                    out.write_all(frame.rgb()).map_err(|e| e.to_string())?;
                }
                let stride = frame.turned.0;
                let picture = encoder.encode(
                    &mut frame.y,
                    &mut frame.u,
                    &mut frame.v,
                    stride,
                    &mut mb,
                    number as i64,
                )?;
                if !picture.is_empty() {
                    output
                        .write_all(picture)
                        .map_err(|e| format!("the output: {e}"))?;
                    output.flush().map_err(|e| format!("the output: {e}"))?;
                }
                spent_yuv += (converted - began).as_secs_f64();
                spent_x264 += converted.elapsed().as_secs_f64();
                frames += 1;
            }
        }
    }
    for out in [dump, dump_rgb].into_iter().flatten() {
        let mut out = out;
        out.flush().map_err(|e| e.to_string())?;
    }
    if options.stats && frames > 0 {
        let per = |s: f64| s * 1000.0 / frames as f64;
        eprintln!(
            "{{\"frames\": {frames}, \"blocks_made\": {made}, \"yuv_ms\": {:.3}, \"x264_ms\": {:.3}, \
             \"layers_ms\": {:.3}, \"compose_ms\": {:.3}}}",
            per(spent_yuv),
            per(spent_x264),
            per(spent_layers),
            per(spent_scenes)
        );
    }
    Ok(())
}

/// x264 asks the kernel for transparent huge pages for its big buffers (Linux: madvise), and a
/// page of 2 MB counts whole once anything in it is touched: both panels' engines held some
/// 10 MB more for it, a frame no faster (measured: 69 MB instead of 79, a frame the same time,
/// as many pictures late). This process's memory comes in small pages, whatever is asked; where
/// the kernel has no huge pages (or no such switch) nothing changes.
#[cfg(target_os = "linux")]
fn small_pages() {
    let (on, unused): (libc::c_ulong, libc::c_ulong) = (1, 0);
    // SAFETY: PR_SET_THP_DISABLE takes the flag and three unused arguments, each unsigned long;
    // it touches nothing but the process's own setting (an old kernel answers EINVAL: ignored)
    unsafe {
        libc::prctl(libc::PR_SET_THP_DISABLE, on, unused, unused, unused);
    }
}

#[cfg(not(target_os = "linux"))]
fn small_pages() {}

/// With the highest rights on Windows (the app's, which started it), as the app's
/// lp_rights::at_start: a library asked for by its bare name is looked for only in the
/// engine's folder and Windows' system folder, never on PATH or in the current folder, which
/// programs without those rights may change; and no junction that such a program made is
/// followed (Windows' redirection trust: where this Windows has none, the start goes on, and
/// the standard error, which the app logs, says so). Without them as the system does.
#[cfg(windows)]
fn at_start() {
    use windows::Win32::System::LibraryLoader::{
        SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
    };
    use windows_sys::Win32::System::Threading::{
        ProcessRedirectionTrustPolicy, SetProcessMitigationPolicy,
    };
    // SAFETY: calls without arguments, and with flags only.
    unsafe {
        if windows_sys::Win32::UI::Shell::IsUserAnAdmin() == 0 {
            return;
        }
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
    // (PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY's flags: EnforceRedirectionTrust, the first)
    let enforce: u32 = 1;
    // SAFETY: the policy's structure (one DWORD of flags) and its size
    let done = unsafe {
        SetProcessMitigationPolicy(
            ProcessRedirectionTrustPolicy,
            std::ptr::from_ref(&enforce).cast(),
            size_of::<u32>(),
        )
    };
    if done == 0 {
        // SAFETY: a call without arguments
        let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        eprintln!(
            "libre-panel-engine: this Windows does not hold back junctions that programs \
             without administrator rights made (redirection trust: error {code})"
        );
    }
}

#[cfg(not(windows))]
fn at_start() {}

/// Large blocks kept for the next frame (heap.rs), on Windows.
#[global_allocator]
static HEAP: heap::Global = heap::Global::new(std::alloc::System);

fn main() -> ExitCode {
    at_start();
    heap::install(&HEAP);
    small_pages();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("version") => {
            // (Libre Panel reads what it can there: "panel", a panel of its own (stage 1b);
            // "scenes", frames of layers it composes (stage 2, scene.rs); "rings", a lit gauge's
            // ring it makes for each value (ring.rs); "views", layers it cuts from sources it
            // keeps, a graph's window from its strip (scene.rs's view); "globes", a turning
            // globe's picture it makes for each step (globe.rs); "cards", --encoder card: the
            // graphics card's encoder where it opens, else x264 (encoder.rs); "proven", --encoder
            // auto: the card's where it is proven with the panels, else x264; "fills", layers
            // all in one colour, a card's inside (scene.rs's Layer::filled); "laid", layers it
            // lays from sources it keeps, a fan's ring and rotor (scene.rs's laid); "grown",
            // sources it grows from those it keeps, a graph's strip (scene.rs's grown); "bars", a
            // lit bar's picture and glow it makes for each value (bar.rs); "fans", a fan's rotor
            // at each position and its ring it makes as sources (fan.rs); "masks", a source of a
            // mask and an ink, a text or a letter (scene.rs's masked); "shown", the frame of
            // layers it composed last, whole, for the app's picture of the panel (wire.rs's
            // kind 28); "light16", a light field it draws up for the ground from its points in
            // sixteenths, through a dither, and lays a frame's layers in front of (scene.rs's
            // ground_light, kind 9 with 3; "lights", before it, took whole levels))
            println!(
                "libre-panel-engine {} (x264 build {}; panel, scenes, rings, views, globes, cards, proven, fills, laid, grown, bars, fans, masks, shown, light16)",
                env!("CARGO_PKG_VERSION"),
                x264::build()
            );
            ExitCode::SUCCESS
        }
        Some("encode") => match parse(&args[1..]).and_then(encode) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("libre-panel-engine: {e}");
                ExitCode::FAILURE
            }
        },
        Some("panel") => match panel::parse(&args[1..]).and_then(panel::run) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("libre-panel-engine: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod small_pages_tests {
    #[test]
    fn the_engine_asks_for_small_pages() {
        super::small_pages();
        let unused: libc::c_ulong = 0;
        // SAFETY: PR_GET_THP_DISABLE reads the process's own setting (four unused arguments)
        let got = unsafe { libc::prctl(libc::PR_GET_THP_DISABLE, unused, unused, unused, unused) };
        assert_eq!(got, 1);
    }
}

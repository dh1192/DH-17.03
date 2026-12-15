//! command: `libre-panel tools`, the programs Libre Panel uses beside itself and where it
//! finds them, looked for as it looks for them when it runs: ffmpeg (videos, the screen, the
//! standby clip; the one config.toml names first), its engine (it drives the TURZX USB panels),
//! PresentMon (a game's frames) and PawnIO's installer (the sensors' driver: only the file that
//! was fetched), as JSON, each null where there is none. `tools clip OUT [--model ID]`: the
//! standby clip of a TURZX USB panel as the app makes it, with the ffmpeg it finds (how many
//! pictures went in, as JSON): what packaging/check_tools.py checks of what a download carries.

use std::path::{Path, PathBuf};

use lp_py::{Dict, Value};

use crate::home::Home;

/// The panel whose standby clip `tools clip` makes where none is named: one of the panels
/// it is written to most.
const CLIP_MODEL: &str = "turing-8.8-usb";

fn path_or_none(found: Option<PathBuf>) -> Value {
    found.map_or(Value::None, |path| Value::Str(path.display().to_string()))
}

fn json(told: Dict) -> String {
    let dumps = lp_py::json::Dumps {
        ensure_ascii: false,
        ..Default::default()
    };
    lp_py::json::dumps(&Value::Dict(told), &dumps)
}

/// found: where the app finds each of its programs.
fn found() -> Dict {
    let mut told = Dict::default();
    told.insert(
        "ffmpeg".into(),
        path_or_none(crate::player::find_ffmpeg().ok()),
    );
    told.insert(
        "engine".into(),
        path_or_none(lp_devices::engine::find_engine()),
    );
    told.insert(
        "presentmon".into(),
        path_or_none(lp_sensors::presentmon::find_presentmon("", &mut Vec::new())),
    );
    told.insert(
        "pawnio".into(),
        path_or_none(crate::system_setup::pawnio_installer()),
    );
    told
}

/// The programs a download carries that the app looks for when it runs, as `tools/SOURCES.txt`
/// names their files (packaging/fetch_tools.py, add_engine.py), and what the app calls each.
const CARRIED: [(&str, &str); 4] = [
    ("ffmpeg", "ffmpeg"),
    ("ffmpeg.exe", "ffmpeg"),
    ("libre-panel-engine", "engine"),
    ("libre-panel-engine.exe", "engine"),
];

/// download_lacks: where the app runs from one of its downloads, what of the programs it
/// carries the app does not find ("ffmpeg", "engine"; empty: all are there); None where it
/// does not run from a download (a build from source, pip), which carries nothing to miss.
/// `has_ffmpeg`: whether crate::player::find_ffmpeg found one, which the caller has asked
/// already (it finds the download's, or the one named in config.toml instead).
pub fn download_lacks(has_ffmpeg: bool) -> Option<Vec<&'static str>> {
    let folder = lp_devices::rights::program_folder()?;
    lacks_in(&folder, |kind| match kind {
        "ffmpeg" => has_ffmpeg,
        _ => lp_devices::engine::find_engine().is_some(),
    })
}

/// download_lacks of the program in `folder`, `found` saying whether the app finds a program.
/// A download is told by its layout: the app's files in `share/libre-panel` beside the program
/// and the list of what it carries in `tools/SOURCES.txt` beside it. pip's wheel has the same
/// list in its `tools` but leaves ffmpeg out, and its `share` is a folder further up; a build
/// from source has neither. A download that lost its whole `tools` folder, or a program copied
/// out of its folder alone, cannot be told from those.
fn lacks_in(folder: &Path, found: impl Fn(&str) -> bool) -> Option<Vec<&'static str>> {
    if !folder.join("share").join("libre-panel").is_dir() {
        return None;
    }
    let listed = std::fs::read_to_string(folder.join("tools").join("SOURCES.txt")).ok()?;
    // (the lines "SHA-256  file" at its end, as packaging/check_tools.py reads them)
    let files: Vec<&str> = (listed.lines())
        .filter_map(|line| line.split_once("  "))
        .filter(|(digest, _)| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|(_, file)| file.trim())
        .collect();
    let mut lacks = Vec::new();
    for (file, kind) in CARRIED {
        if files.contains(&file) && !lacks.contains(&kind) && !found(kind) {
            lacks.push(kind);
        }
    }
    Some(lacks)
}

/// follow_settings: the ffmpeg config.toml names, looked for first (where it can be read).
fn follow_settings() {
    let Ok(home) = Home::find() else { return };
    if let Ok(config) = lp_config::load_config(&home.config_file(), lp_config::platform()) {
        crate::player::follow_config(&config);
    }
}

pub fn command(args: &[String]) -> Result<i32, String> {
    follow_settings();
    match args {
        [] => {
            println!("{}", json(found()));
            Ok(0)
        }
        [what, out, rest @ ..] if what == "clip" => {
            let id = match rest {
                [] => CLIP_MODEL,
                [option, id] if option == "--model" => id,
                _ => return Err("tools clip: usage: tools clip OUT [--model ID]".into()),
            };
            let model = crate::start_screen::model_of(id)
                .ok_or_else(|| format!("tools clip: --model: {id} is no TURZX USB panel"))?;
            let home = Home::find()?;
            let env = lp_theme::Env {
                fonts_dir: home.fonts(),
            };
            let ffmpeg = crate::player::find_ffmpeg()?;
            let (clip, pictures) = crate::start_screen::standby_clip(&env, model, &ffmpeg)?;
            std::fs::write(Path::new(out), &clip).map_err(|e| format!("{out}: {e}"))?;
            let mut told = Dict::default();
            told.insert("model".into(), Value::from(model.id));
            told.insert("ffmpeg".into(), Value::Str(ffmpeg.display().to_string()));
            told.insert("pictures".into(), Value::int(pictures as i64));
            told.insert("bytes".into(), Value::int(clip.len() as i64));
            println!("{}", json(told));
            Ok(0)
        }
        _ => Err("tools: usage: tools | tools clip OUT [--model ID]".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// A program folder laid out as `name` says: the download's (`share/libre-panel` and
    /// `tools/SOURCES.txt` beside the program, listing `files`), pip's wheel's (its `share`
    /// further up) or a build's (neither).
    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let base = std::env::temp_dir().join(format!("lp-tools-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let program = base.join("bin");
        std::fs::create_dir_all(program.join("tools")).unwrap();
        let share = match name {
            "wheel" => base.join("share").join("libre-panel"),
            _ => program.join("share").join("libre-panel"),
        };
        if name != "build" {
            std::fs::create_dir_all(share).unwrap();
            let lines: Vec<String> = files.iter().map(|f| format!("{DIGEST}  {f}")).collect();
            let text = format!(
                "Programs that come with Libre Panel, in this folder.\n\nffmpeg.exe\n  taken \
                 from https://example.org\n\nSHA-256 of the files in this folder:\n{}\n",
                lines.join("\n")
            );
            std::fs::write(program.join("tools").join("SOURCES.txt"), text).unwrap();
        }
        program
    }

    #[test]
    fn a_download_lacks_what_it_carries_and_the_app_does_not_find() {
        let carried = ["ffmpeg.exe", "PresentMon.exe", "libre-panel-engine.exe"];
        let download = folder("download", &carried);
        assert_eq!(lacks_in(&download, |_| true), Some(vec![]));
        assert_eq!(
            lacks_in(&download, |kind| kind != "ffmpeg"),
            Some(vec!["ffmpeg"])
        );
        let neither = lacks_in(&download, |_| false);
        assert_eq!(neither, Some(vec!["ffmpeg", "engine"]));
        // (what it does not carry it cannot lack: the engine of a download of before)
        let older = folder("older", &["ffmpeg", "PresentMon.exe"]);
        assert_eq!(lacks_in(&older, |_| false), Some(vec!["ffmpeg"]));
        // pip's wheel lists ffmpeg but leaves it out; a build from source carries nothing
        let wheel = folder("wheel", &["ffmpeg", "libre-panel-engine"]);
        assert_eq!(lacks_in(&wheel, |_| false), None);
        assert_eq!(lacks_in(&folder("build", &[]), |_| false), None);
        for name in ["download", "older", "wheel", "build"] {
            let base = std::env::temp_dir().join(format!("lp-tools-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(base);
        }
    }
}

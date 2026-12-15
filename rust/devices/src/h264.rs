//! What devices/h264.py says of H.264 streams and of ffmpeg beyond the engine: the colour tags
//! every encoder is told, the stamp put into every stream's SPS, the slices of a stream, and
//! where ffmpeg is (find_ffmpeg).

use std::path::{Path, PathBuf};

/// The kinds of NAL unit that carry a picture's slice.
const NAL_SLICE: u8 = 1;
const NAL_IDR: u8 = 5;

/// Full-range YUV for a panel whose decoder shows every stream as full range: swscale converts
/// the turned frame with BT.601 into 0-255 (FULL_RANGE).
pub const FULL_RANGE: &str = "scale=out_range=full:out_color_matrix=bt601";

/// colour_tags: BT.601 said in full, in limited range or (`full`) full range.
pub fn colour_tags(full: bool) -> Vec<String> {
    let range = if full { "pc" } else { "tv" };
    [
        "-colorspace",
        "smpte170m",
        "-color_primaries",
        "smpte170m",
        "-color_trc",
        "smpte170m",
        "-color_range",
        range,
    ]
    .map(String::from)
    .to_vec()
}

/// stamp: the same stamped into every stream's SPS (its VUI) after the encoder.
pub fn stamp(full: bool) -> Vec<String> {
    vec![
        "-bsf:v".into(),
        format!(
            "h264_metadata=video_full_range_flag={}:colour_primaries=6\
             :transfer_characteristics=6:matrix_coefficients=6",
            u8::from(full)
        ),
    ]
}

/// nal_units: (offset, type) of every NAL unit in an Annex B stream.
pub fn nal_units(data: &[u8]) -> Vec<(usize, u8)> {
    let mut found = Vec::new();
    let mut pos = 0;
    while let Some(i) = data[pos..]
        .windows(3)
        .position(|w| w == [0, 0, 1])
        .map(|i| i + pos)
    {
        if i + 3 >= data.len() {
            break;
        }
        found.push((i + 3, data[i + 3] & 0x1F));
        pos = i + 3;
    }
    found
}

/// slice_count: the slices of a stream (a picture's or a keyframe's).
pub fn slice_count(data: &[u8]) -> usize {
    nal_units(data)
        .iter()
        .filter(|(_, kind)| matches!(*kind, NAL_SLICE | NAL_IDR))
        .count()
}

fn program_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// find_ffmpeg: the ffmpeg program: the one video.ffmpeg names (a path, or a program's bare
/// name looked for on the PATH), the one a download carries (its `tools` folder), PATH, or next
/// to Libre Panel. A named one that is not there is passed over for the others, and only where
/// none is found either is that the error (ffmpeg_named_missing says it all the same). With
/// the highest rights only one from a safe place (rights.rs): a named one elsewhere is passed
/// over for the others. The error says why there is none, as Python's DeviceError says it.
pub fn find_ffmpeg(configured: &str) -> Result<PathBuf, String> {
    find_ffmpeg_beside(configured, crate::rights::program_folder())
}

/// ffmpeg_named_missing: where video.ffmpeg names a program that is not there, find_ffmpeg's
/// sentence that says so, whether or not another ffmpeg plays the videos instead.
pub fn ffmpeg_named_missing(configured: &str) -> Option<String> {
    match named(configured)? {
        Named::Missing(path) => Some(not_found_at(&path)),
        Named::There(_) | Named::HeldBack => None,
    }
}

/// What video.ffmpeg names, looked at.
enum Named {
    /// there, and to be started
    There(PathBuf),
    /// there, but held back from administrator rights
    HeldBack,
    /// not there (as the person wrote it, `~` made their folder)
    Missing(PathBuf),
}

/// named: the program video.ffmpeg names; None where it names none. A bare name (no folder,
/// no `~`: the field's own placeholder "ffmpeg") is a program on the PATH, anything else a
/// path, as Path.expanduser reads it.
fn named(configured: &str) -> Option<Named> {
    if configured.is_empty() {
        return None;
    }
    if !configured.contains(['/', '\\']) && !configured.starts_with('~') {
        let mut passed = Vec::new();
        return Some(match crate::rights::which(configured, &mut passed) {
            Some(found) => Named::There(found),
            None if !passed.is_empty() => Named::HeldBack,
            None => Named::Missing(PathBuf::from(configured)),
        });
    }
    let path = expand_user(configured);
    if !path.is_file() {
        return Some(Named::Missing(path));
    }
    // (with the highest rights the path judged, its links followed, is the one started)
    Some(match crate::rights::checked(&path) {
        Some(judged) => Named::There(judged),
        None => Named::HeldBack,
    })
}

fn not_found_at(path: &Path) -> String {
    lp_i18n::t("ffmpeg not found at {path} (video.ffmpeg in config.toml)")
        .replace("{path}", &path.display().to_string())
}

/// find_ffmpeg of a program in the folder `beside`.
fn find_ffmpeg_beside(configured: &str, beside: Option<PathBuf>) -> Result<PathBuf, String> {
    let exe = program_name("ffmpeg");
    let mut held_back = false;
    let mut missing = None;
    match named(configured) {
        Some(Named::There(path)) => return Ok(path),
        Some(Named::HeldBack) => held_back = true,
        // (a path gone stale, or a name typed in, need not stop every video)
        Some(Named::Missing(path)) => missing = Some(path),
        None => {}
    }
    if let Some(own) = beside
        .as_ref()
        .map(|folder| folder.join("tools").join(&exe))
    {
        if own.is_file() {
            return Ok(own); // (first: the build the download was tested with)
        }
    }
    if let Some(found) = crate::rights::which("ffmpeg", &mut Vec::new()) {
        return Ok(found);
    }
    let next = beside.map(|folder| folder.join(&exe)).filter(|next| next.is_file());
    if let Some(judged) = next.and_then(|next| crate::rights::checked(&next)) {
        return Ok(judged);
    }
    Err(if let Some(path) = missing {
        not_found_at(&path)
    } else if held_back {
        lp_i18n::t(
            "with administrator rights Libre Panel does not start the ffmpeg in video.ffmpeg: \
             it lies in a folder that other programs may change",
        )
    } else {
        lp_i18n::t(
            "ffmpeg was not found: Libre Panel's downloads carry it; installed with pip, \
             install ffmpeg yourself or name the program in video.ffmpeg (config.toml)",
        )
    })
}

/// Path.expanduser: a leading ~ as the person's own folder.
fn expand_user(path: &str) -> PathBuf {
    let home = || {
        let named = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        std::env::var_os(named).map(PathBuf::from)
    };
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => match home() {
            Some(home) => home.join(rest.trim_start_matches(['/', '\\'])),
            None => PathBuf::from(path),
        },
        _ => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slices_of_a_stream_are_counted_as_h264_py_counts_them() {
        // SPS, PPS, IDR, then a slice; a start code at the very end is no unit
        let stream = [
            0, 0, 0, 1, 0x67, 9, 0, 0, 1, 0x68, 9, 0, 0, 1, 0x65, 9, 9, 0, 0, 1, 0x41, 0, 0, 1,
        ];
        let kinds: Vec<u8> = nal_units(&stream).iter().map(|(_, k)| *k).collect();
        assert_eq!(kinds, [7, 8, 5, 1]);
        assert_eq!(slice_count(&stream), 2);
    }

    #[test]
    fn the_ffmpeg_a_download_carries_comes_first_and_a_named_one_before_it() {
        // (as bundled.py found the programs of a download: its tools folder before PATH, the
        // one config.toml names before both, and a folder of that name is no program)
        let folder = std::env::temp_dir().join(format!("lp-ffmpeg-{}", std::process::id()));
        let tools = folder.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        let carried = tools.join(program_name("ffmpeg"));
        std::fs::write(&carried, b"").unwrap();
        let named = folder.join("my-ffmpeg");
        std::fs::write(&named, b"").unwrap();
        assert_eq!(
            find_ffmpeg_beside("", Some(folder.clone())),
            Ok(carried.clone())
        );
        let named_text = named.to_str().unwrap();
        // (with the highest rights, as on a Windows runner, one from a folder others may change
        // is held back for the next)
        // (and the one started is the path judged: rights::checked)
        let first = crate::rights::checked(&named).unwrap_or_else(|| carried.clone());
        assert_eq!(
            find_ffmpeg_beside(named_text, Some(folder.clone())),
            Ok(first)
        );
        std::fs::remove_file(&carried).unwrap();
        std::fs::create_dir(&carried).unwrap(); // (a folder in place of the program)
        assert_ne!(find_ffmpeg_beside("", Some(folder.clone())), Ok(carried));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_named_ffmpeg_that_is_not_there_is_passed_over_and_said_to_be_stale() {
        // (a path gone stale with the download's ffmpeg in place: the videos play with that
        // one, and the settings still learn that the name leads nowhere)
        let folder = std::env::temp_dir().join(format!("lp-ffmpeg-stale-{}", std::process::id()));
        let tools = folder.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        let carried = tools.join(program_name("ffmpeg"));
        std::fs::write(&carried, b"").unwrap();
        let gone = folder.join("gone");
        let gone_text = gone.to_str().unwrap();
        assert_eq!(
            find_ffmpeg_beside(gone_text, Some(folder.clone())),
            Ok(carried.clone())
        );
        let said = ffmpeg_named_missing(gone_text).expect("said to be stale");
        assert!(
            said.contains("ffmpeg not found at") && said.contains("gone"),
            "{said}"
        );
        // (with nothing else to be found, that is the error)
        std::fs::remove_file(&carried).unwrap();
        if crate::rights::which("ffmpeg", &mut Vec::new()).is_none() {
            assert_eq!(find_ffmpeg_beside(gone_text, Some(folder.clone())), Err(said));
        }
        assert_eq!(ffmpeg_named_missing(""), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_bare_name_is_a_program_on_the_path() {
        // (a program every system has on its PATH stands in for ffmpeg)
        let on_path = if cfg!(windows) { "cmd" } else { "sh" };
        let found = crate::rights::which(on_path, &mut Vec::new());
        if let Some(found) = found {
            assert_eq!(find_ffmpeg_beside(on_path, None), Ok(found));
            assert_eq!(ffmpeg_named_missing(on_path), None);
        }
        // a bare name nowhere: the others are looked for, and the name is said to be wrong
        let nowhere = format!("lp-no-ffmpeg-{}", std::process::id());
        let said = format!("ffmpeg not found at {nowhere} (video.ffmpeg in config.toml)");
        assert_eq!(ffmpeg_named_missing(&nowhere), Some(said.clone()));
        let instead = crate::rights::which("ffmpeg", &mut Vec::new());
        assert_eq!(find_ffmpeg_beside(&nowhere, None), instead.ok_or(said));
    }
}

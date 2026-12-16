//! The app's server (editor/server.py): the pages of the app and what they ask, on
//! 127.0.0.1 only, to a name of this server only and, but for the app's own files, with the
//! token of this run (access.rs). Each request on a thread of its own, HTTP/1.0 as Python's
//! http.server speaks it (http.rs).
//!
//! The routes this build has: the app's files, the fonts, the old editor's files and its
//! bookmark, the texts in the app's language, and the background app's state and controls.
//! A path it does not have answers "not found", after the token.

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lp_i18n::t;
use lp_py::{Dict, Value};
use lp_render::Snapshot;

use crate::access;
use crate::background::BackgroundApp;
use crate::home::Home;
use crate::http::{urlparse, Exchange, Url};
use crate::settings::{Answer, Settings};

/// the port the app's server takes where it is free
pub const PORT: u16 = 8765;
const MAX_JSON: u64 = 2 * 1024 * 1024;
/// a picture or a font added to a theme (editor/server.py's MAX_ASSET), and a video for an
/// image widget (MAX_VIDEO)
const MAX_ASSET: u64 = 10 * 1024 * 1024;
const MAX_VIDEO: u64 = 64 * 1024 * 1024;
/// what a theme takes as a file of its own: pictures, fonts and videos (ASSET_EXTENSIONS)
const ASSET_SUFFIXES: [&str; 12] = [
    ".gif", ".jpeg", ".jpg", ".m4v", ".mkv", ".mov", ".mp4", ".otf", ".png", ".ttf", ".webm",
    ".webp",
];
const VIDEO_SUFFIXES: [&str; 5] = [".m4v", ".mkv", ".mov", ".mp4", ".webm"];

/// Whether a theme's file is a video, by its name (as the renderer's is_video tells it).
fn is_video(rel: &str) -> bool {
    let lower = lp_py::lower(rel);
    VIDEO_SUFFIXES.iter().any(|suffix| lower.ends_with(suffix))
}
/// the tables of a language the app's pages read
const EDITOR_TABLES: [&str; 5] = ["messages", "fields", "widgets", "enums", "icons"];

fn say(message: &str) {
    crate::logs::say("libre_panel.editor.server", message);
}

/// What the server's requests share (EditorState, as far as this build has it).
pub struct State {
    home: Home,
    config_file: PathBuf,
    /// the running background app (`start`); none for a plain `libre-panel editor`
    controls: Weak<BackgroundApp>,
    began: Instant,
    /// when a page of the app last asked something, in seconds since the server began
    last_request: Mutex<Option<f64>>,
    /// how the server's own hub of sensors is asked (a server without a background app)
    live: Mutex<Option<std::sync::mpsc::Sender<Reply>>>,
    /// settings the panel loop takes in when it restarts
    restart: Arc<crate::settings::Restart>,
    /// the video experiment's run, made on first use (experiment.rs)
    experiment: Mutex<Option<Arc<crate::experiment::Experiment>>>,
    /// whom Start tells what is new (news.rs)
    news: crate::news::News,
    /// whether a newer version is out (updates.rs)
    updates: crate::updates::Updates,
    /// its download and install on a click (install.rs)
    install: crate::install::Install,
    /// the pictures of the themes kept (previews.rs)
    previews: crate::previews::Previews,
    /// the start screen's pictures and files kept (start_screen.rs)
    start_screen: crate::start_screen::Kept,
    /// the colour check and its A/B on a panel (colours.rs)
    colours: crate::colours::ColourCheck,
    /// the panel test (doctor.rs)
    doctor: crate::doctor::Session,
    /// the themes the community shares (community.rs)
    community: crate::community::Community,
    /// what Libre Panel costs the PC, Status → Diagnose (load.rs), made on first use
    load: Mutex<Option<Arc<crate::load::Sampler>>>,
    /// the port the server listens on (what the AI hooks call)
    port: u16,
}

impl State {
    /// The video experiment's run, made on first use: it writes the settings as the app does
    /// and reads every panel's numbers from the app's panel loop.
    fn experiment(&self) -> Option<Arc<crate::experiment::Experiment>> {
        let mut made = self.experiment.lock().ok()?;
        let run = made.get_or_insert_with(|| {
            Arc::new(crate::experiment::Experiment::new(
                crate::experiment::Context {
                    home: self.home.clone(),
                    config_file: self.config_file.clone(),
                    controls: self.controls.clone(),
                    restart: Arc::clone(&self.restart),
                },
            ))
        });
        Some(Arc::clone(run))
    }

    /// When a page of the app last asked something.
    pub fn last_request(&self) -> Option<f64> {
        self.last_request.lock().ok().and_then(|at| *at)
    }

    /// Now, and when a page of the app last asked something: both in seconds since the server
    /// began (light mode's clock, light.rs).
    pub fn asked_at(&self) -> (f64, Option<f64>) {
        (self.began.elapsed().as_secs_f64(), self.last_request())
    }

    /// forget_pictures: the app's pictures of the themes, of the start screen and of the
    /// community's themes go. They are drawn (and fetched) again when a page asks for them.
    pub fn forget_pictures(&self) {
        self.previews.forget();
        self.start_screen.forget();
        self.community.forget_previews();
    }
}

/// A part of a route's template: text as it is, `{name}` one part of the path, `{name+}`
/// the rest of it (one character or more), `{name*}` the rest, or nothing.
#[derive(Clone, Copy)]
enum Part {
    Text(&'static str),
    One,
    Rest,
    RestOrNothing,
}

fn parts_of(template: &'static str) -> Vec<Part> {
    let (mut parts, mut rest) = (Vec::new(), template);
    while let Some(open) = rest.find('{') {
        let close = rest[open..]
            .find('}')
            .map_or(rest.len(), |close| open + close);
        if open > 0 {
            parts.push(Part::Text(&rest[..open]));
        }
        parts.push(match rest[open..close].chars().last() {
            Some('+') => Part::Rest,
            Some('*') => Part::RestOrNothing,
            _ => Part::One,
        });
        rest = &rest[(close + 1).min(rest.len())..];
    }
    if !rest.is_empty() {
        parts.push(Part::Text(rest));
    }
    parts
}

/// pattern.fullmatch(path): what the template's names stand for, in their order.
fn matched<'a>(parts: &[Part], path: &'a str) -> Option<Vec<&'a str>> {
    let Some((part, later)) = parts.split_first() else {
        return path.is_empty().then(Vec::new);
    };
    if let Part::Text(text) = part {
        return matched(later, path.strip_prefix(text)?);
    }
    // (the longest first, as a pattern takes it)
    let ends = (0..=path.len())
        .rev()
        .filter(|end| path.is_char_boundary(*end));
    for end in ends {
        let taken = &path[..end];
        let fits = match part {
            Part::One => !taken.is_empty() && !taken.contains('/'),
            Part::Rest => !taken.is_empty(),
            _ => true,
        };
        if fits && !taken.contains('\n') {
            if let Some(mut found) = matched(later, &path[end..]) {
                found.insert(0, taken);
                return Some(found);
            }
        }
    }
    None
}

type Handle = fn(&State, &mut Exchange, &[&str], &Url);

/// One way into the server: the method, the path as a template, what to do.
struct Route {
    method: &'static str,
    template: &'static str,
    handle: Handle,
    /// the app's own files (code, no data): no token needed
    public: bool,
    /// an <img> asks for it and cannot send the header: the token may be in the query
    picture: bool,
    /// another program's notice: its own key stands for the token, checked by the route
    notice: bool,
}

const fn public(method: &'static str, template: &'static str, handle: Handle) -> Route {
    Route {
        method,
        template,
        handle,
        public: true,
        picture: false,
        notice: false,
    }
}

const fn private(method: &'static str, template: &'static str, handle: Handle) -> Route {
    Route {
        method,
        template,
        handle,
        public: false,
        picture: false,
        notice: false,
    }
}

const fn picture(method: &'static str, template: &'static str, handle: Handle) -> Route {
    Route {
        method,
        template,
        handle,
        public: false,
        picture: true,
        notice: false,
    }
}

const fn notice(method: &'static str, template: &'static str, handle: Handle) -> Route {
    Route {
        method,
        template,
        handle,
        public: false,
        picture: false,
        notice: true,
    }
}

const ROUTES: &[Route] = &[
    // -- the app: its page, modules, fonts, styles -----------------------------------------------
    public("GET", "/", |s, x, _, _| app_file(s, x, "index.html")),
    public("GET", "/index.html", |s, x, _, _| {
        app_file(s, x, "index.html")
    }),
    // a bookmark of the old editor leads to the app
    public("GET", "/classic", |_, x, _, _| x.redirect("/")),
    public("GET", "/classic/", |_, x, _, _| x.redirect("/")),
    public("GET", "/classic/index.html", |_, x, _, _| x.redirect("/")),
    public("GET", "/app/fonts/{name*}", |s, x, m, _| font(s, x, m[0])),
    public("GET", "/app/{name*}", |s, x, m, _| app_file(s, x, m[0])),
    public("GET", "/plugins/{page}/{name*}", |s, x, m, _| {
        let name = if m[1].is_empty() { "index.html" } else { m[1] };
        page_file(s, x, m[0], name);
    }),
    public("GET", "/static/{name*}", |s, x, m, _| {
        static_file(s, x, m[0])
    }),
    // -- reading -----------------------------------------------------------------------------------
    private("GET", "/api/themes", |s, x, _, _| {
        x.json(&theme_list(s), 200)
    }),
    private("GET", "/api/themes/{theme}/assets", |s, x, m, _| {
        assets(s, x, m[0])
    }),
    picture("GET", "/api/themes/{theme}/assets/{rel+}", |s, x, m, _| {
        asset_file(s, x, m[0], m[1])
    }),
    picture("GET", "/api/themes/{theme}/preview", |s, x, m, u| {
        theme_preview(s, x, m[0], u)
    }),
    private("GET", "/api/themes/{theme}/export", |s, x, m, _| {
        export_theme(s, x, m[0])
    }),
    private("GET", "/api/themes/{theme}/sizes", |s, x, m, _| {
        let env = lp_theme::Env {
            fonts_dir: s.home.fonts(),
        };
        match crate::previews::theme_sizes(m[0], &env, &s.home.places()) {
            Ok(told) => x.json(&told, 200),
            Err(crate::previews::Refused::Theme(_)) => not_found(x),
            Err(crate::previews::Refused::Drawing(why)) => failed(x, &why),
        }
    }),
    picture("GET", "/api/fan-look", |s, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let first = |name: &str, default: &str| {
            query
                .get(name)
                .and_then(|v| v.first())
                .map_or(default.to_string(), String::clone)
        };
        let (look, paint) = (first("look", "noctua-g2"), first("paint", "theme"));
        picture_answer(
            x,
            crate::drawings::fan_look(&look, &paint, &s.home.fonts()),
            "unknown look or colours",
        )
    }),
    picture("GET", "/api/symbols-look", |s, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let pack = query
            .get("pack")
            .and_then(|v| v.first())
            .map_or(lp_config::DEFAULT_SYMBOLS.to_string(), String::clone);
        let env = lp_theme::Env {
            fonts_dir: s.home.fonts(),
        };
        picture_answer(
            x,
            crate::drawings::symbols_look(&pack, &env),
            "unknown look",
        )
    }),
    private("GET", "/api/specs", |s, x, _, _| {
        let env = lp_theme::Env {
            fonts_dir: s.home.fonts(),
        };
        let specs = crate::specs::specs(&env, &s.home.places(), &s.home.settings);
        x.json(&specs, 200)
    }),
    private("GET", "/api/readings", |s, x, _, u| readings(s, x, u)),
    private("GET", "/api/settings", |s, x, _, _| {
        settings(s, x, |told| told.read())
    }),
    private("GET", "/api/pages", |s, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let panel = query.get("panel").and_then(|asked| asked.first());
        match settings_of(s).pages(panel.map(String::as_str)) {
            Ok(told) => x.json(&told, 200),
            Err(refused) => x.error(&refused.message, refused.status, ""),
        }
    }),
    private("GET", "/api/sequence", |s, x, _, _| {
        settings(s, x, |told| told.sequence())
    }),
    private("GET", "/api/news", |s, x, _, _| {
        x.json(&s.news.state(), 200)
    }),
    private("GET", "/api/update", |s, x, _, u| {
        let at_once = crate::http::parse_qs(&u.query).contains_key("now");
        x.json(&s.updates.state(check_updates(s), at_once), 200)
    }),
    private("GET", "/api/update/install", |s, x, _, _| {
        x.json(&Value::Dict(s.install.state()), 200)
    }),
    private("GET", "/api/system", |s, x, _, _| {
        settings(s, x, |told| told.system())
    }),
    private("GET", "/api/unlock", |s, x, _, _| {
        settings(s, x, |told| told.unlock())
    }),
    private("GET", "/api/report", |s, x, _, _| {
        settings(s, x, |told| told.report())
    }),
    private("GET", "/api/panel", |s, x, _, _| {
        settings(s, x, |told| told.panel())
    }),
    private("GET", "/api/clip", |s, x, _, _| {
        settings(s, x, |told| told.clip_question())
    }),
    private("GET", "/api/about", |s, x, _, _| {
        settings(s, x, |told| told.about())
    }),
    private("GET", "/api/scenes", |s, x, _, _| {
        settings(s, x, |told| told.scenes())
    }),
    private("GET", "/api/themes/{theme+}", |s, x, m, _| {
        get_theme(s, x, m[0])
    }),
    private("GET", "/api/sensors", |s, x, _, _| sensors(s, x)),
    private("GET", "/api/i18n", |s, x, _, _| {
        x.json(&Value::Dict(i18n(s)), 200)
    }),
    private("GET", "/api/app", |s, x, _, _| app_state(s, x)),
    private("GET", "/api/experiment", |s, x, _, _| {
        match s.experiment() {
            Some(run) => x.json(&run.state(), 200),
            None => failed(x, "the experiment is stuck"),
        }
    }),
    // (the tray icon's program and the app: its menu, what is chosen in it, its picture;
    // rust/desktop, tray.rs. The Python app has its icon in its own process)
    private("GET", "/api/tray", |s, x, _, _| {
        match s.controls.upgrade() {
            Some(app) => x.json(&crate::tray::state(&app), 200),
            None => x.error("this editor does not run the panel", 404, ""),
        }
    }),
    private("GET", "/api/tray/icon", |s, x, _, u| {
        tray_icon(s, x, &u.query)
    }),
    private("POST", "/api/across", |s, x, _, _| across_upload(s, x)),
    picture("GET", "/api/panels/photo", |s, x, _, _| panels_photo(s, x)),
    private("POST", "/api/history/picture", |s, x, _, _| {
        round_picture(s, x)
    }),
    private("POST", "/api/panels/send", |s, x, _, _| send_modules(s, x)),
    private("GET", "/api/load", |s, x, _, _| {
        let report = load_sampler(s).report();
        x.json(&report, 200);
    }),
    private("GET", "/api/doctor", |s, x, _, _| {
        x.json(&s.doctor.status(), 200)
    }),
    private("POST", "/api/doctor", |s, x, _, _| doctor_action(s, x)),
    // a panel as a monitor (mirror.rs)
    private("GET", "/api/mirror", |s, x, _, u| {
        mirror_state(s, x, &u.query)
    }),
    private("POST", "/api/mirror", |s, x, _, _| mirror_action(s, x)),
    // the app's Player (player.rs)
    private("GET", "/api/player", |s, x, _, _| player_state(s, x)),
    private("POST", "/api/player", |s, x, _, _| player_action(s, x)),
    picture("GET", "/api/player/picture", |s, x, _, u| {
        player_picture(s, x, &u.query);
    }),
    private("POST", "/api/player/media", |s, x, _, u| {
        player_upload(s, x, &u.query);
    }),
    // the themes the community shares: the list and the previews, from GitHub
    private("GET", "/api/community/themes", |s, x, _, _| {
        x.json(&s.community.themes(&s.home.places()), 200);
    }),
    picture(
        "GET",
        "/api/community/themes/{theme}/preview",
        |s, x, m, _| match s.community.preview(m[0]) {
            Some(png) => x.send(200, &png, "image/png", ""),
            None => x.error("not found", 404, ""),
        },
    ),
    picture("GET", "/api/community/themes/{theme}/look", |s, x, m, u| {
        community_look(s, x, m[0], &u.query);
    }),
    private("POST", "/api/community/install", |s, x, _, _| {
        community_install(s, x);
    }),
    private("POST", "/api/community/update", |s, x, _, _| {
        community_update(s, x);
    }),
    picture("GET", "/api/across/picture", |s, x, _, _| {
        across_picture(s, x)
    }),
    private("GET", "/api/colour-check", |s, x, _, u| {
        colour_check(s, x, &u.query)
    }),
    private("GET", "/api/start-screen", |s, x, _, u| {
        start_screen_state(s, x, &u.query)
    }),
    picture("GET", "/api/start-screen/picture", |s, x, _, u| {
        start_screen_picture(s, x, &u.query)
    }),
    picture("GET", "/api/start-screen/file", |s, x, _, u| {
        start_screen_file(s, x, &u.query)
    }),
    private("GET", "/api/hardware", |s, x, _, u| {
        // (`?refresh=1`, and `?refresh`: ask the computer for its parts' names again)
        let query = crate::http::parse_qs_blank(&u.query);
        let refresh = query
            .get("refresh")
            .and_then(|asked| asked.first())
            .is_some_and(|asked| asked != "0" && asked != "false");
        hardware_answer(s, x, refresh);
    }),
    private("GET", "/api/history", |s, x, _, u| history(s, x, u)),
    private("GET", "/api/plugins/pages", |s, x, _, _| {
        x.json(&crate::consoles::listed(&s.home.data), 200)
    }),
    // (a page may answer with a picture)
    picture("GET", "/api/plugins/{page}/{rest*}", |s, x, m, u| {
        page_api(s, x, "GET", m[0], m[1], u, None);
    }),
    // a notice from another program: with its own key instead of the token
    notice("POST", "/api/ai/hook", |s, x, _, u| ai_in(s, x, u, "hook")),
    notice("POST", "/api/ai/status", |s, x, _, u| {
        ai_in(s, x, u, "status")
    }),
    notice("GET", "/api/notify", |s, x, _, u| {
        outside_notice(s, x, u, false)
    }),
    notice("POST", "/api/notify", |s, x, _, u| {
        outside_notice(s, x, u, true)
    }),
    private("GET", "/api/notify-key", |s, x, _, _| {
        notify_key(s, x, false)
    }),
    private("POST", "/api/notify-key", |s, x, _, _| {
        notify_key(s, x, true)
    }),
    private(
        "GET",
        "/api/ai/setup",
        |s, x, _, _| match lp_config::load_config(&s.config_file, lp_config::platform()) {
            Ok(config) => x.json(&crate::ai::setup_state(&config, s.port), 200),
            Err(why) => x.error(&why.msg, 409, ""),
        },
    ),
    private("GET", "/api/ai/chrome-profiles", |_, x, _, _| {
        x.json(&crate::ai::chrome_profiles(), 200)
    }),
    private("GET", "/api/ai/agy/connect/status", |_, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let flow_id = crate::http::first(&query, "flow_id");
        match crate::ai::agy_connect_status(flow_id) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("GET", "/api/ai/profile/connect/status", |_, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let flow_id = crate::http::first(&query, "flow_id");
        match crate::ai::profile_connect_status(flow_id) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/setup", |s, x, _, _| {
        let config = match lp_config::load_config(&s.config_file, lp_config::platform()) {
            Ok(config) => config,
            Err(why) => return x.error(&why.msg, 409, ""),
        };
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::set_up(&config, &payload, s.port) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/connect/start", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_connect_start(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/connect/submit", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_connect_submit(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/connect/cancel", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_connect_cancel(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/slots/rename", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_slot_rename(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/slots/disconnect", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_slot_disconnect(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/agy/isolated", |s, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::agy_setup_isolated(&payload, &s.home.data) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/profile/connect/start", |s, x, _, _| {
        let config = match lp_config::load_config(&s.config_file, lp_config::platform()) {
            Ok(config) => config,
            Err(why) => return x.error(&why.msg, 409, ""),
        };
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::profile_connect_start(&config, &payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("POST", "/api/ai/profile/connect/cancel", |_, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::ai::profile_connect_cancel(&payload) {
            Ok(told) => x.json(&told, 200),
            Err(crate::ai::Refused::Said(why, status)) => x.error(&why, status, ""),
            Err(crate::ai::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    picture("GET", "/api/backup/file", |s, x, _, _| {
        // (the person's settings and own themes in one zip, to keep)
        let themes = lp_config::dirs::user_themes_dir();
        match crate::backup::make_backup(&s.config_file, &themes) {
            Ok(data) => {
                let at = crate::share::local_time(crate::clock::now());
                let name = format!(
                    "libre-panel-backup-{:04}-{:02}-{:02}.zip",
                    at[0], at[1], at[2]
                );
                x.send(200, &data, "application/zip", &name);
            }
            Err(crate::backup::Refused::Os(why) | crate::backup::Refused::Backup(why)) => {
                x.error(&why, 409, "");
            }
            Err(crate::backup::Refused::Failed(why)) => failed(x, &why),
        }
    }),
    private("GET", "/api/logs", |_, x, _, u| {
        let query = crate::http::parse_qs(&u.query);
        let level = query.get("level").and_then(|asked| asked.first());
        x.json(
            &crate::logs::state(level.map_or("DEBUG", String::as_str)),
            200,
        )
    }),
    picture("GET", "/api/logs/file", |_, x, _, _| {
        // (the whole log to keep, without the person's folders)
        let body = crate::logs::text(&lp_config::dirs::log_file(), None);
        x.send(
            200,
            body.as_bytes(),
            "text/plain; charset=utf-8",
            "libre-panel-log.txt",
        );
    }),
    // -- writing -----------------------------------------------------------------------------------
    private("POST", "/api/app", |s, x, _, _| app_action(s, x)),
    private("POST", "/api/experiment", |s, x, _, _| {
        experiment_action(s, x)
    }),
    private("POST", "/api/tray", |s, x, _, _| tray_action(s, x)),
    private("POST", "/api/colour-check", |s, x, _, _| {
        colour_check_action(s, x)
    }),
    private("POST", "/api/start-screen", |s, x, _, _| {
        start_screen_action(s, x)
    }),
    private("POST", "/api/settings", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.write(asked))
    }),
    private("POST", "/api/pages", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.set_page(asked))
    }),
    private("POST", "/api/sequence", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.set_sequence(asked))
    }),
    private("POST", "/api/news", |s, x, _, _| see_news(s, x)),
    private("POST", "/api/logs", |_, x, _, _| set_verbose(x)),
    private("POST", "/api/plugins/{page}/{rest*}", |s, x, m, u| {
        // (a page gets what it was sent, a JSON object, and the answer is its own)
        let Some(body) = x.read_json(MAX_JSON) else {
            return;
        };
        page_api(s, x, "POST", m[0], m[1], u, Some(&body));
    }),
    private("POST", "/api/backup", |s, x, _, _| restore_backup(s, x)),
    private("POST", "/api/hardware", |s, x, _, _| {
        let Some(payload) = x.read_json(MAX_JSON) else {
            return;
        };
        match crate::hardware::set_hardware(&payload, &s.config_file) {
            Ok(()) => hardware_answer(s, x, false),
            Err(why) => x.error(&why, 400, ""),
        }
    }),
    private("POST", "/api/language", |s, x, _, _| set_language(s, x)),
    private("POST", "/api/update", |s, x, _, _| update_later(s, x)),
    private("POST", "/api/update/install", |s, x, _, _| {
        update_install(s, x)
    }),
    private("POST", "/api/system", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.set_system(asked))
    }),
    private("POST", "/api/unlock", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.set_unlock(asked))
    }),
    private("POST", "/api/location", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.search_place(asked))
    }),
    private("POST", "/api/open", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.open_folder(asked))
    }),
    private("POST", "/api/scenes", |s, x, _, _| {
        settings_with(s, x, |told, asked| told.set_scene(asked))
    }),
    private("POST", "/api/themes/{theme}/assets", |s, x, m, u| {
        upload_asset(s, x, m[0], u)
    }),
    private("POST", "/api/themes/import", |s, x, _, u| {
        // (a theme named "import" saved: its body is JSON, an import's a zip)
        let json = x
            .header("Content-Type")
            .unwrap_or("")
            .starts_with("application/json");
        match json {
            true => save_theme(s, x, "import"),
            false => import_theme(s, x, u),
        }
    }),
    private("POST", "/api/render", |s, x, _, _| render(s, x)),
    private("POST", "/api/preset-previews", |s, x, _, _| {
        drawing(s, x, |payload, _, env, config| {
            let palette = match payload {
                Value::Dict(d) => d.get("palette").cloned().unwrap_or(Value::None),
                _ => Value::None,
            };
            let previews = crate::specs::preset_previews(&palette, &config.symbols, env)?;
            let mut told = Dict::default();
            told.insert("previews".into(), previews);
            Ok(Value::Dict(told))
        })
    }),
    private("POST", "/api/module-previews", |s, x, _, _| {
        drawing(s, x, |payload, _, env, config| {
            let get = |key: &str| match payload {
                Value::Dict(d) => Ok(d.get(key).cloned().unwrap_or(Value::None)),
                other => Err(crate::drawings::no_table(other)),
            };
            let previews = crate::drawings::module_previews(
                &get("palette")?,
                &get("style")?,
                &config.symbols,
                env,
            )?;
            let mut told = Dict::default();
            told.insert("previews".into(), previews);
            Ok(Value::Dict(told))
        })
    }),
    private("POST", "/api/templates", |s, x, _, _| {
        drawing(s, x, |payload, _, _, _| crate::drawings::templates(payload))
    }),
    private("POST", "/api/detach", |s, x, _, _| {
        drawing(s, x, |payload, state, env, _| {
            let base = match payload {
                Value::Dict(d) => d.get("base").cloned(),
                _ => None,
            };
            let root = base_folder(state, base.as_ref());
            crate::drawings::detach(payload, root.as_deref(), env)
        })
    }),
    private("POST", "/api/adapt", |s, x, _, _| {
        drawing(s, x, |payload, _, env, _| {
            crate::drawings::adapt(payload, env)
        })
    }),
    private("POST", "/api/themes/{theme}/version", |s, x, m, _| {
        edit(s, x, |payload, places, env| {
            crate::editing::make_version(m[0], payload, places, env)
        })
    }),
    private("POST", "/api/themes/{theme*}", |s, x, m, _| {
        save_theme(s, x, m[0])
    }),
];

fn settings_of(state: &State) -> Settings<'_> {
    Settings {
        home: &state.home,
        config_file: &state.config_file,
        controls: state.controls.upgrade(),
        restart: &state.restart,
    }
}

/// _settings: a route of the Settings (settings.rs): its answer, or why it is refused.
fn settings(state: &State, exchange: &mut Exchange, method: fn(&Settings) -> Answer<Value>) {
    match method(&settings_of(state)) {
        Ok(told) => exchange.json(&told, 200),
        Err(refused) => exchange.error(&refused.message, refused.status, ""),
    }
}

/// A route of the Settings that takes what the request says.
fn settings_with(
    state: &State,
    exchange: &mut Exchange,
    method: fn(&Settings, &Value) -> Answer<Value>,
) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    match method(&settings_of(state), &payload) {
        Ok(told) => exchange.json(&told, 200),
        Err(refused) => exchange.error(&refused.message, refused.status, ""),
    }
}

/// config.toml's check_updates; None where it cannot be read (nothing is asked).
fn check_updates(state: &State) -> Option<bool> {
    let config = lp_config::load_config(&state.config_file, lp_config::platform()).ok()?;
    config.check_updates
}

/// _update_later: `{"later": "0.7.0"}`: the card of that version was closed (updates.rs).
fn update_later(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let later = match &payload {
        Value::Dict(payload) => payload.get("later").and_then(Value::as_str).unwrap_or(""),
        _ => "",
    };
    match state.updates.later(later, check_updates(state)) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => exchange.error(&why, 400, ""),
    }
}

/// _update_install: `{"action": "download"}`: the newer version for this kind of install
/// fetched and checked; `{"action": "install"}`: put in place, and this app quits for it to
/// start (the Windows setup, the portable zip, the AppImage), or the folder of the download
/// shown (the Linux tarball). Answers as `GET /api/update/install` (install.rs).
fn update_install(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let action = match &payload {
        Value::Dict(payload) => payload.get("action").and_then(Value::as_str).unwrap_or(""),
        _ => "",
    };
    let answered = match action {
        "download" => {
            let update = state.updates.state(check_updates(state), false);
            let latest = match &update {
                Value::Dict(update) if update.get("newer").is_some_and(Value::truthy) => {
                    update.get("latest").and_then(Value::as_dict).cloned()
                }
                _ => None,
            };
            state.install.download(latest.as_ref())
        }
        "install" => {
            let controls = state.controls.clone();
            let quit: Option<Box<dyn FnOnce() + Send>> = controls.upgrade().map(|_| {
                Box::new(move || {
                    if let Some(app) = controls.upgrade() {
                        let _ = app.act("quit", &Value::None);
                    }
                }) as Box<dyn FnOnce() + Send>
            });
            state.install.install(quit)
        }
        _ => {
            return exchange.error(
                "expected {\"action\": \"download\" or \"install\"}",
                400,
                "",
            )
        }
    };
    match answered {
        Ok(told) => exchange.json(&Value::Dict(told), 200),
        Err(why) => exchange.error(&why, 409, ""),
    }
}

/// _see_news: `{"seen": "0.6"}`: the card of a release's news was closed (news.rs).
fn see_news(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let seen = match &payload {
        Value::Dict(payload) => payload.get("seen").and_then(Value::as_str).unwrap_or(""),
        _ => "",
    };
    match state.news.see(seen) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => exchange.error(&why, 400, ""),
    }
}

/// `/api/notify`: a notice from another program, only where `allow_notify` is on and with the
/// notify key (the header, or `?key=`); `text`, `title`, `seconds`, `icon` and `level` in the
/// address or, posted, as JSON.
fn outside_notice(state: &State, exchange: &mut Exchange, url: &Url, posted: bool) {
    let config = match lp_config::load_config(&state.config_file, lp_config::platform()) {
        Ok(config) => config,
        Err(why) => return exchange.error(&why.msg, 409, ""),
    };
    if !config.allow_notify {
        let why =
            t("Notices from other programs are switched off (Settings → Game mode and more).");
        return exchange.error(&why, 403, "");
    }
    let mut params: Dict = crate::http::parse_qs(&url.query)
        .into_iter()
        .filter_map(|(name, values)| Some((name, Value::Str(values.into_iter().next()?))))
        .collect();
    let given = match exchange.header(crate::notify::HEADER) {
        Some(header) if !header.is_empty() => header.to_string(),
        _ => params.get("key").map(Value::str).unwrap_or_default(),
    };
    params.shift_remove("key");
    if !access::matches(Some(&given), &crate::notify::read_key()) {
        return exchange.error(&t("The notify key is missing or wrong."), 403, "");
    }
    if posted && exchange.header("Content-Length").unwrap_or("0") != "0" {
        let Some(body) = exchange.read_json(MAX_JSON) else {
            return;
        };
        let Value::Dict(body) = body else {
            return exchange.error("expected {\"text\": \"...\"}", 400, "");
        };
        params.extend(body);
    }
    let toast = match crate::notify::notice(&params) {
        Ok(toast) => toast,
        Err(why) => return exchange.error(&why, 400, ""),
    };
    let delivery = match state.controls.upgrade() {
        Some(app) => app.notify(toast),
        None => lp_services::host::Delivery {
            shown: false,
            reason: lp_services::host::NO_PANEL.into(),
        },
    };
    let mut told = Dict::default();
    told.insert("shown".into(), Value::Bool(delivery.shown));
    told.insert("reason".into(), Value::Str(delivery.reason));
    exchange.json(&Value::Dict(told), 200);
}

/// `/api/notify-key`: for Settings, the notify key (`POST`: a new one), the address that shows
/// a notice and the command that does.
fn notify_key(state: &State, exchange: &mut Exchange, renew: bool) {
    let config = match lp_config::load_config(&state.config_file, lp_config::platform()) {
        Ok(config) => config,
        Err(why) => return exchange.error(&why.msg, 409, ""),
    };
    match crate::notify::key_state(&config, state.port, renew) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => failed(exchange, &why),
    }
}

/// `POST /api/ai/hook` and `/api/ai/status`: a hook event of Claude Code or Codex, or Claude
/// Code's status line, only while AI activity is on and with the AI key (`?key=` or the
/// header). The status line is answered with the line it shows.
fn ai_in(state: &State, exchange: &mut Exchange, url: &Url, kind: &str) {
    let query = crate::http::parse_qs(&url.query);
    let config = match lp_config::load_config(&state.config_file, lp_config::platform()) {
        Ok(config) => config,
        Err(why) => return exchange.error(&why.msg, 409, ""),
    };
    let given = match exchange.header(lp_services::agents_setup::HEADER) {
        Some(header) if !header.is_empty() => header.to_string(),
        _ => crate::http::first(&query, "key").to_string(),
    };
    let agent = crate::http::first(&query, "agent");
    let agent = match crate::ai::admitted(&config, Some(&given), agent) {
        Ok(agent) => agent,
        Err(crate::ai::Refused::Said(why, status)) => return exchange.error(&why, status, ""),
        Err(crate::ai::Refused::Failed(why)) => return failed(exchange, &why),
    };
    let max = lp_services::agents_setup::MAX_BODY as u64;
    let Some(body) = exchange.read_body(max, "request too large") else {
        return;
    };
    let data = match crate::ai::event(&body) {
        Ok(data) => data,
        Err(crate::ai::Refused::Said(why, status)) => return exchange.error(&why, status, ""),
        Err(crate::ai::Refused::Failed(why)) => return failed(exchange, &why),
    };
    let board = lp_services::agents::board();
    if kind == "hook" {
        board.hook(&agent, &data);
        return exchange.send(204, b"", "text/plain", "");
    }
    let line = board.status(&agent, &data);
    exchange.send(200, line.as_bytes(), "text/plain; charset=utf-8", "");
}

/// A file of a built-in page (its index.html, scripts and styles).
fn page_file(state: &State, exchange: &mut Exchange, page: &str, name: &str) {
    let known = crate::consoles::PAGES.iter().any(|p| p.id == page);
    let kind = match suffix(name).to_ascii_lowercase().as_str() {
        ".json" => Some("application/json"),
        ".jpg" => Some("image/jpeg"),
        ".webp" => Some("image/webp"),
        ".woff2" => Some("font/woff2"),
        ".ttf" => Some("font/ttf"),
        other => content_type(other),
    };
    // (a plugin's page: the files of its folder)
    let base = if known {
        Some(crate::consoles::folder(&state.home.data))
    } else {
        crate::plugins::pages()
            .into_iter()
            .find(|p| p.id == page)
            .map(|p| p.folder)
    };
    match kind
        .zip(base)
        .and_then(|(kind, base)| Some((file_in(&base, name)?, kind)))
    {
        Some((body, kind)) => exchange.send(200, &body, kind, ""),
        None => not_found(exchange),
    }
}

/// A request to a built-in page's own API.
fn page_api(
    state: &State,
    exchange: &mut Exchange,
    method: &str,
    page: &str,
    path: &str,
    url: &Url,
    body: Option<&Value>,
) {
    let query = crate::http::parse_qs(&url.query);
    let context = crate::consoles::Context {
        app: state.controls.upgrade(),
        config_file: &state.config_file,
        places: state.home.places(),
    };
    match crate::consoles::handle(page, method, path, &query, body, &context) {
        Some(crate::consoles::Answer::Json(status, data)) => exchange.json(&data, status),
        Some(crate::consoles::Answer::Bytes(data, kind)) => exchange.send(200, &data, &kind, ""),
        None => not_found(exchange),
    }
}

/// `POST /api/backup`: a backup (the zip's bytes) put in place: its config.toml and its
/// themes. Refused while Libre Panel runs with administrator rights: config.toml may name
/// programs it would start with them.
fn restore_backup(state: &State, exchange: &mut Exchange) {
    if crate::access::elevated() {
        let why = lp_i18n::t(
            "While Libre Panel runs with administrator rights, a backup is not restored here: \
             its config.toml may name programs that would be started with those rights.",
        );
        return exchange.error(&why, 403, "");
    }
    let Some(data) = exchange.read_body(crate::backup::MAX_TOTAL, "request too large") else {
        return;
    };
    let themes = lp_config::dirs::user_themes_dir();
    match crate::backup::restore_backup(&data, &state.config_file, &themes) {
        Ok(done) => {
            if let Some(app) = state.controls.upgrade() {
                app.follow_config(); // (the services take the restored settings)
            }
            exchange.json(&done, 200);
        }
        Err(crate::backup::Refused::Backup(why)) => exchange.error(&why, 400, ""),
        Err(crate::backup::Refused::Os(why)) => exchange.error(&why, 409, ""),
        Err(crate::backup::Refused::Failed(why)) => failed(exchange, &why),
    }
}

/// `GET /api/history?span=day` (week, month): what the memory kept, for History, whether the
/// memory service is switched on, and the span's energy and its cost where the power service
/// prices it.
fn history(state: &State, exchange: &mut Exchange, url: &Url) {
    let query = crate::http::parse_qs(&url.query);
    let span = crate::http::first(&query, "span");
    let span = if span.is_empty() { "day" } else { span };
    let config = match lp_config::load_config(&state.config_file, lp_config::platform()) {
        Ok(config) => config,
        Err(why) => return exchange.error(&why.msg, 409, ""),
    };
    let now = crate::clock::now();
    let path = crate::history::database(&config);
    let mut found = match crate::history::history(&path, span, now) {
        Ok(found) => found,
        Err(crate::history::Refused::Span(why)) => return exchange.error(why, 400, ""),
        Err(crate::history::Refused::Failed(why)) => return failed(exchange, &why),
    };
    let enabled = |name: &str| config.services.enabled.iter().any(|on| on == name);
    let power = match enabled("power") {
        true => {
            let summary = match found.get("summary") {
                Some(Value::Dict(d)) => d.clone(),
                _ => Dict::default(),
            };
            let none = lp_py::toml::Table::new();
            let options = config.services.options.get("power").unwrap_or(&none);
            crate::history::energy(&summary, options)
        }
        false => Value::None,
    };
    found.insert("memory".into(), Value::Bool(enabled("memory")));
    found.insert("power".into(), power);
    exchange.json(&Value::Dict(found), 200);
}

/// The Settings' hardware: the parts' names, the fans this computer reads now, their looks.
fn hardware_answer(state: &State, exchange: &mut Exchange, refresh: bool) {
    let readings = live_snapshot(state).map(|snapshot| snapshot.readings);
    let readings = readings.unwrap_or_default();
    match crate::hardware::hardware(&state.config_file, &readings, refresh) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => exchange.error(&why, 400, ""),
    }
}

/// `POST /api/logs {"verbose": true}`: every detail into the log until the app starts again,
/// or only what matters.
fn set_verbose(exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let on = match &payload {
        Value::Dict(d) => d.get("verbose"),
        _ => None,
    };
    let Some(Value::Bool(on)) = on else {
        return exchange.error("expected {\"verbose\": true or false}", 400, "");
    };
    crate::logs::set_verbose(*on);
    let mut told = Dict::default();
    told.insert("verbose".into(), Value::Bool(crate::logs::verbose()));
    exchange.json(&Value::Dict(told), 200);
}

/// `POST /api/language {"language": "de"}` (or "auto"): written into config.toml, and the
/// app speaks it at once.
fn set_language(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let setting = match &payload {
        Value::Dict(d) => match d.get("language") {
            Some(Value::Str(s)) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    };
    let known = |code: &str| code == "auto" || lp_i18n::LANGUAGES.iter().any(|(c, _)| *c == code);
    let Some(setting) = setting.filter(|code| known(code)) else {
        let codes: Vec<&str> = lp_i18n::LANGUAGES.iter().map(|(c, _)| *c).collect();
        let why = format!("language must be auto or one of {}", codes.join(", "));
        return exchange.error(&why, 400, "");
    };
    let written = lp_config::edit::set_config_value(
        "language",
        lp_py::toml::Toml::Str(setting.clone()),
        &state.config_file,
        lp_config::platform(),
    );
    if let Err(why) = written {
        return exchange.error(&why.msg, 400, "");
    }
    // (the panel and the pages follow at once)
    let code = lp_i18n::resolve(Some(&setting), lp_i18n::system_language_here);
    match lp_i18n::Language::load(&state.home.locale(), &code) {
        Ok(language) => lp_i18n::set_language(language),
        Err(why) => say(&format!("language {code}: {why}")),
    }
    exchange.json(&Value::Dict(i18n(state)), 200);
}

fn not_found(exchange: &mut Exchange) {
    exchange.error("not found", 404, "");
}

/// Path(name).suffix
pub(crate) fn suffix(name: &str) -> &str {
    let last = name.rsplit('/').next().unwrap_or(name);
    match last.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < last.len() => &last[dot..],
        _ => "",
    }
}

fn content_type(suffix: &str) -> Option<&'static str> {
    Some(match suffix {
        ".html" => "text/html; charset=utf-8",
        ".js" => "text/javascript; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".svg" => "image/svg+xml; charset=utf-8",
        ".png" => "image/png",
        _ => return None,
    })
}

fn name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// _APP_PATH: at most four folders and a file, each a name that does not begin with a dot.
fn app_path(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    let named = |part: &&str| {
        let bytes = part.as_bytes();
        bytes.first().is_some_and(|first| name_byte(*first))
            && bytes.iter().all(|byte| name_byte(*byte) || *byte == b'.')
    };
    parts.len() <= 5 && parts.iter().all(named)
}

/// A file inside `base` and nowhere else, read.
fn file_in(base: &Path, name: &str) -> Option<Vec<u8>> {
    let base = std::fs::canonicalize(base).ok()?;
    let file = std::fs::canonicalize(base.join(name)).ok()?;
    (file.starts_with(&base) && file.is_file()).then(|| std::fs::read(&file).ok())?
}

/// _app_file: a file of the app: its page, modules, styles and vendored libraries.
fn app_file(state: &State, exchange: &mut Exchange, name: &str) {
    let kind = match suffix(name).to_ascii_lowercase().as_str() {
        ".txt" => Some("text/plain; charset=utf-8"),
        other => content_type(other),
    };
    let found = kind
        .filter(|_| app_path(name) && !name.contains(".."))
        .and_then(|kind| {
            let base = state.home.data.join("editor").join("app");
            Some((file_in(&base, name)?, kind))
        });
    match found {
        Some((body, kind)) => exchange.send(200, &body, kind, ""),
        None => not_found(exchange),
    }
}

/// _static: a file of the old editor.
fn static_file(state: &State, exchange: &mut Exchange, name: &str) {
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && name.bytes().all(|byte| name_byte(byte) || byte == b'.');
    let file = state.home.data.join("editor").join("static").join(name);
    if !plain || !file.is_file() {
        return not_found(exchange);
    }
    match std::fs::read(&file) {
        Ok(body) => {
            let kind = content_type(suffix(name)).unwrap_or("application/octet-stream");
            exchange.send(200, &body, kind, "");
        }
        Err(_) => not_found(exchange),
    }
}

/// _font: the bundled fonts, for the app's own text (never from the network).
fn font(state: &State, exchange: &mut Exchange, name: &str) {
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let path = name.strip_suffix(".ttf").and_then(|stem| {
        env.builtin_font_path(&format!("{}{stem}", lp_theme::tables::BUILTIN_PREFIX))
    });
    match path.and_then(|path| std::fs::read(path).ok()) {
        Some(body) => exchange.send(200, &body, "font/ttf", ""),
        None => not_found(exchange),
    }
}

/// The asset files' kinds: pictures, fonts and videos.
fn asset_type(suffix: &str) -> Option<&'static str> {
    Some(match suffix {
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".ttf" => "font/ttf",
        ".otf" => "font/otf",
        ".mp4" | ".m4v" => "video/mp4",
        ".mov" => "video/quicktime",
        ".webm" => "video/webm",
        ".mkv" => "video/x-matroska",
        _ => return None,
    })
}

/// _theme_list: the installed themes with their names and panels, for lists and galleries:
/// read from each theme.json, without loading the theme.
fn theme_list(state: &State) -> Value {
    let mut themes = lp_theme::versions::list_themes(&state.home.places());
    for item in &mut themes {
        let folder = PathBuf::from(item.get("path").map(Value::str).unwrap_or_default());
        let text = std::fs::read(folder.join("theme.json")).ok();
        let text = text.and_then(|bytes| String::from_utf8(bytes).ok());
        let data = match text.and_then(|text| lp_py::json::loads(&text).ok()) {
            Some(Value::Dict(data)) => data,
            _ => Dict::default(),
        };
        let display = match data.get("display") {
            Some(Value::Dict(display)) => display.clone(),
            _ => Dict::default(),
        };
        let text = |value: Option<&Value>| match value {
            Some(Value::Str(text)) => Some(text.clone()),
            _ => None,
        };
        let name = text(data.get("name")).filter(|name| !lp_py::strip(name).is_empty());
        let id = item.get("id").cloned().unwrap_or(Value::None);
        item.insert("name".into(), name.map_or(id, Value::Str));
        let model = text(display.get("model")).map_or(Value::None, Value::Str);
        item.insert("model".into(), model);
        let collection = text(data.get("collection")).unwrap_or_default();
        item.insert("collection".into(), Value::Str(collection));
        // a card slot that leaves its cards to the person: Start offers the cards while the
        // theme is on the panel
        let slot = |widget: &Value| match widget {
            Value::Dict(w) => {
                let named = |key: &str, name: &str| matches!(w.get(key), Some(Value::Str(text)) if text == name);
                let items = w.get("items").filter(|items| items.truthy());
                let items = items.map(Value::str).unwrap_or_default();
                named("type", "module")
                    && named("module", "cards")
                    && lp_py::strip(&items).is_empty()
            }
            _ => false,
        };
        let cards = match data.get("widgets") {
            Some(Value::List(widgets)) => widgets.iter().any(slot),
            _ => false,
        };
        item.insert("cards".into(), Value::Bool(cards));
        // a picture widget that plays a video (its file, or one of its slides by name): such
        // a theme needs ffmpeg, else nothing shows in the video's place (Start says so)
        let plays = |widget: &Value| match widget {
            Value::Dict(w) => {
                let said = |key: &str| match w.get(key) {
                    Some(Value::Str(text)) => text.as_str(),
                    _ => "",
                };
                said("type") == "image"
                    && std::iter::once(said("src"))
                        .chain(lp_py::splitlines(said("slides")))
                        .any(|rel| is_video(lp_py::strip(rel)))
            }
            _ => false,
        };
        let video = match data.get("widgets") {
            Some(Value::List(widgets)) => widgets.iter().any(plays),
            _ => false,
        };
        item.insert("video".into(), Value::Bool(video));
        let whole = |key: &str| {
            let value = display.get(key);
            value
                .filter(|v| matches!(v, Value::Int(_) | Value::Bool(_)))
                .cloned()
        };
        let size = match (whole("width"), whole("height")) {
            (Some(width), Some(height)) => Value::List(vec![width, height]),
            _ => Value::None,
        };
        item.insert("size".into(), size);
    }
    Value::List(themes.into_iter().map(Value::Dict).collect())
}

/// The files under `folder`, each as its path from there.
fn files_under(folder: &Path, inside: &str, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = match inside.is_empty() {
            true => name,
            false => format!("{inside}/{name}"),
        };
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            files_under(&path, &rel, found);
        } else if path.is_file() {
            found.push(rel);
        }
    }
}

/// _assets: the pictures, fonts and videos in a theme's folder.
fn assets(state: &State, exchange: &mut Exchange, theme_id: &str) {
    let folder = match lp_theme::versions::find_theme(theme_id, &state.home.places()) {
        Ok(folder) => folder,
        Err(why) => return exchange.error(&why.msg, 404, ""),
    };
    let mut files = Vec::new();
    files_under(&folder, "", &mut files);
    files.retain(|file| asset_type(&suffix(file).to_lowercase()).is_some());
    files.sort_by(|a, b| a.chars().cmp(b.chars()));
    let files = files.into_iter().map(Value::Str).collect();
    exchange.json(&Value::List(files), 200);
}

/// _ASSET_NAME: the name of a file added to a theme, `^[A-Za-z0-9][A-Za-z0-9._-]{0,80}$`.
fn asset_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.len() <= 81
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// _upload_asset: `POST /api/themes/{theme}/assets?name=` with a picture, a font or a video
/// as the body, into the assets folder of a theme of the person's that is saved.
fn upload_asset(state: &State, exchange: &mut Exchange, theme_id: &str, url: &Url) {
    let query = crate::http::parse_qs(&url.query);
    let name = query
        .get("name")
        .and_then(|v| v.first())
        .cloned()
        .unwrap_or_default();
    if !lp_theme::model::valid_theme_name(theme_id) {
        return exchange.error("invalid theme name", 400, "");
    }
    let kind = suffix(&name).to_lowercase();
    if !asset_name(&name) || !ASSET_SUFFIXES.contains(&kind.as_str()) {
        let why = format!("asset must be one of: {}", ASSET_SUFFIXES.join(", "));
        return exchange.error(&why, 400, "");
    }
    let folder = state.home.places().user.join(theme_id);
    if !folder.join("theme.json").is_file() {
        return exchange.error("save the theme before adding images or fonts", 400, "");
    }
    let limit = match VIDEO_SUFFIXES.contains(&kind.as_str()) {
        true => MAX_VIDEO,
        false => MAX_ASSET,
    };
    let too_large = lp_i18n::t_format(
        "“{file}” is larger than {size} MB, the most a theme takes of such a file.",
        &[
            ("file", Value::Str(name.clone())),
            ("size", Value::int((limit / (1024 * 1024)) as i64)),
        ],
    )
    .unwrap_or_else(|why| why.msg);
    let Some(body) = exchange.read_body(limit, &too_large) else {
        return;
    };
    let assets = folder.join("assets");
    if let Err(why) =
        std::fs::create_dir_all(&assets).and_then(|()| std::fs::write(assets.join(&name), &body))
    {
        return failed(exchange, &why.to_string());
    }
    let mut told = Dict::default();
    told.insert("ok".into(), Value::Bool(true));
    told.insert("path".into(), Value::Str(format!("assets/{name}")));
    exchange.json(&Value::Dict(told), 200);
}

/// _asset_file: an image or font of a theme, for the library of pictures and their
/// previews.
fn asset_file(state: &State, exchange: &mut Exchange, theme_id: &str, rel: &str) {
    let rel = Value::Str(crate::http::unquote(rel));
    let file = lp_theme::versions::find_theme(theme_id, &state.home.places())
        .and_then(|folder| lp_theme::model::resolve_asset(&folder, &rel));
    let found = file.ok().and_then(|file| {
        let name = file.file_name()?.to_string_lossy().into_owned();
        let kind = asset_type(&suffix(&name).to_lowercase())?;
        let body = file.is_file().then(|| std::fs::read(&file).ok())??;
        Some((body, kind))
    });
    match found {
        Some((body, kind)) => exchange.send(200, &body, kind, ""),
        None => not_found(exchange),
    }
}

/// A writing route of the editor's (editing.rs) with the request's JSON.
fn edit(
    state: &State,
    exchange: &mut Exchange,
    route: impl FnOnce(
        &Value,
        &lp_theme::versions::Places,
        &lp_theme::Env,
    ) -> Result<Value, crate::editing::Refused>,
) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match route(&payload, &state.home.places(), &env) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) if why.status == 500 => failed(exchange, &why.message),
        Err(why) => exchange.error(&why.message, why.status, ""),
    }
}

/// handle_error: what Python's server does not catch is logged; here the request is answered
/// with it too (a 500 and the reason), so that the page says what failed rather than that
/// Libre Panel does not answer.
fn failed(exchange: &mut Exchange, why: &str) {
    say(&format!("editor: request failed: {why}"));
    exchange.error(why, 500, "");
}

/// _save: a theme saved into the person's themes folder.
fn save_theme(state: &State, exchange: &mut Exchange, theme_id: &str) {
    edit(state, exchange, |payload, places, env| {
        crate::editing::save(theme_id, payload, places, env)
    })
}

/// _base_folder: the folder of the theme a page names as the one whose pictures and fonts an
/// unsaved theme takes (None for a name that is none or a theme that is not there).
fn base_folder(state: &State, base: Option<&Value>) -> Option<PathBuf> {
    let Some(Value::Str(name)) = base else {
        return None;
    };
    if !lp_theme::model::valid_theme_name(name) {
        return None;
    }
    lp_theme::versions::find_theme(name, &state.home.places()).ok()
}

/// The config.toml's choices the editor's pictures show, as the panel does (its defaults where
/// it does not read).
fn chosen(state: &State) -> lp_config::Config {
    lp_config::load_config(&state.config_file, lp_config::platform())
        .unwrap_or_else(|_| lp_config::Config::new(None, lp_config::platform()))
}

/// A drawing route of the editor's (drawings.rs) with the request's JSON.
fn drawing(
    state: &State,
    exchange: &mut Exchange,
    route: impl FnOnce(
        &Value,
        &State,
        &lp_theme::Env,
        &lp_config::Config,
    ) -> Result<Value, crate::drawings::Refused>,
) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match route(&payload, state, &env, &chosen(state)) {
        Ok(told) => exchange.json(&told, 200),
        Err(crate::drawings::Refused::Said(why)) => exchange.error(&why, 400, ""),
        Err(crate::drawings::Refused::Failed(why)) => failed(exchange, &why),
    }
}

/// _render: Design's and Look's picture of the theme it is given (drawings.rs), live readings
/// over the demo's where it asks for them; else the panel's readings of the sensors the theme
/// names that the demo has no sample of (where the background app runs: no sources started
/// for it).
fn render(state: &State, exchange: &mut Exchange) {
    drawing(state, exchange, |payload, state, env, config| {
        let get = |key: &str| match payload {
            Value::Dict(d) => Ok(d.get(key).cloned().unwrap_or(Value::None)),
            other => Err(crate::drawings::no_table(other)),
        };
        let root = base_folder(state, Some(&get("base")?));
        let all = get("live")?.truthy();
        let live = match all {
            true => live_snapshot(state).map(std::sync::Arc::new),
            false => (state.controls.upgrade()).and_then(|app| app.latest()),
        };
        crate::drawings::render(
            &get("theme")?,
            root.as_deref(),
            config,
            live.as_deref(),
            all,
            &get("notice")?,
            &get("look")?,
            env,
        )
    })
}

/// A picture of the app's own (Settings' tiles): the PNG, "not found" for what there is not.
fn picture_answer(
    exchange: &mut Exchange,
    drawn: Result<Option<Vec<u8>>, crate::drawings::Refused>,
    unknown: &str,
) {
    match drawn {
        Ok(Some(png)) => exchange.send(200, &png, "image/png", ""),
        Ok(None) => exchange.error(unknown, 404, ""),
        Err(crate::drawings::Refused::Said(why)) => exchange.error(&why, 400, ""),
        Err(crate::drawings::Refused::Failed(why)) => failed(exchange, &why),
    }
}

/// What sharing a theme came to, as the server answers it.
fn refused(exchange: &mut Exchange, refused: crate::share::Refused) {
    use crate::share::Refused;
    match refused {
        Refused::Share(why) => exchange.error(&why, 400, ""),
        Refused::Theme(why) => exchange.error(&why, 404, ""),
        Refused::Os(why) => exchange.error(&why, 409, ""),
        Refused::Failed(why) => failed(exchange, &why),
    }
}

/// _export_theme: a theme as one .zip to give to someone (share.rs).
fn export_theme(state: &State, exchange: &mut Exchange, theme_id: &str) {
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match crate::share::export_theme(theme_id, &state.home.places(), &env) {
        Ok((data, filename)) => exchange.send(200, &data, "application/zip", &filename),
        Err(why) => refused(exchange, why),
    }
}

/// _import_theme: `POST /api/themes/import` with a shared theme's .zip as the body (`?name=`
/// the file's name): put in the person's themes folder under a name of its own, answered
/// with `{id, name, files}`.
fn import_theme(state: &State, exchange: &mut Exchange, url: &Url) {
    let too_large = lp_i18n::t_format(
        "The file is larger than {size} MB: a shared theme may be at most that.",
        &[(
            "size",
            Value::int((crate::share::MAX_ZIP / (1024 * 1024)) as i64),
        )],
    )
    .unwrap_or_else(|why| why.msg);
    let Some(data) = exchange.read_body(crate::share::MAX_ZIP, &too_large) else {
        return;
    };
    let query = crate::http::parse_qs(&url.query);
    let name = query
        .get("name")
        .and_then(|v| v.first())
        .cloned()
        .unwrap_or_default();
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let places = state.home.places();
    match crate::share::import_theme(&data, &places.user, &places, &env, &name, "") {
        Ok(done) => {
            let mut told = Dict::default();
            told.insert("id".into(), Value::Str(done.id));
            told.insert("name".into(), Value::Str(done.name));
            told.insert("files".into(), Value::int(done.files as i64));
            exchange.json(&Value::Dict(told), 200);
        }
        Err(why) => refused(exchange, why),
    }
}

/// _theme_preview: a saved theme as a picture (`?w=` its width), for lists of themes; with
/// `?size=WxH` as a panel of that size shows it (Design's sizes). The pictures are kept until
/// the theme or a choice changes.
fn theme_preview(state: &State, exchange: &mut Exchange, theme_id: &str, url: &Url) {
    let query = crate::http::parse_qs(&url.query);
    let first = |name: &str| query.get(name).and_then(|values| values.first()).cloned();
    let width = first("w").map_or(Some(480.into()), |w| lp_py::int_of_str(&w));
    let width = width.map_or(480, |w| {
        let w = w.clamp(64.into(), 1920.into());
        usize::try_from(w).unwrap_or(480)
    });
    let size = crate::previews::size_of(&first("size").unwrap_or_default());
    let places = state.home.places();
    let found = lp_theme::versions::find_theme(theme_id, &places)
        .ok()
        .and_then(|folder| {
            let file = folder.join(lp_theme::tables::THEME_FILENAME);
            let stamp = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
            Some((folder, stamp))
        });
    let Some((folder, stamp)) = found else {
        return not_found(exchange);
    };
    let config = lp_config::load_config(&state.config_file, lp_config::platform())
        .unwrap_or_else(|_| lp_config::Config::new(None, lp_config::platform()));
    let asked = crate::previews::Asked {
        folder: &folder,
        size,
        width,
        accent: crate::accent::accent_of(&config.accent),
        symbols: config.symbols.clone(),
        chosen: crate::previews::chosen_switches(&config, theme_id),
        cards: config.cards.clone(),
        card_opacity: config.card_opacity,
        light: config.light_colours,
    };
    // (and how amounts of data are said, as the language: the process's)
    let key = format!(
        "{theme_id}\0{stamp:?}\0{width}\0{}\0{}\0{:?}\0{:?}\0{:?}\0{}\0{size:?}\0{}\0{}",
        lp_i18n::language().code(),
        asked.symbols,
        asked.chosen,
        asked.accent,
        asked.cards,
        asked.card_opacity,
        asked.light,
        lp_i18n::data_in_mb(),
    );
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let gone = || exchange.client_gone();
    let drawn = state.previews.picture(&key, gone, || {
        crate::previews::theme_preview(&asked, &env, &places)
    });
    match drawn {
        None => {}
        Some(Ok(png)) => exchange.send(200, &png, "image/png", ""),
        Some(Err(crate::previews::Refused::Theme(why))) => exchange.error(&why, 404, ""),
        Some(Err(crate::previews::Refused::Drawing(why))) => failed(exchange, &why),
    }
}

/// _get_theme: a theme as its file has it, with what is to be said of it.
fn get_theme(state: &State, exchange: &mut Exchange, theme_id: &str) {
    let places = state.home.places();
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let loaded = lp_theme::versions::find_theme(theme_id, &places)
        .and_then(|folder| Ok((lp_theme::model::load_theme(&folder, &env)?, folder)));
    let (theme, folder) = match loaded {
        Ok(loaded) => loaded,
        Err(why) => return exchange.error(&why.msg, 404, ""),
    };
    let resolved = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let builtin = !resolved(&folder).starts_with(resolved(&places.user));
    let mut told = Dict::default();
    told.insert("id".into(), Value::Str(theme_id.to_string()));
    told.insert("builtin".into(), Value::Bool(builtin));
    told.insert("theme".into(), theme.to_dict());
    let warnings = theme.warnings.iter().cloned().map(Value::Str).collect();
    told.insert("warnings".into(), Value::List(warnings));
    exchange.json(&Value::Dict(told), 200);
}

/// Readings of sources that work on demand: a running panel has none of them until a theme
/// (or a service) shows one, so a sensor field offers them from here, whatever the live
/// readings say. (key, unit, label), as the sources give them.
const ON_DEMAND: [(&str, &str, &str); 44] = [
    ("audio.volume", "%", "Volume"),
    ("audio.muted", "", "Muted"),
    ("cpu.load", "%", "CPU load"),
    ("gpu.load", "%", "GPU load"),
    ("media.title", "", "Title"),
    ("media.artist", "", "Artist"),
    ("media.album", "", "Album"),
    ("media.source", "", "Player"),
    ("media.state", "", "Media"),
    ("media.playing", "", "Playing"),
    ("media.duration", "s", "Length"),
    ("media.position", "s", "Position"),
    ("media.progress", "", "Progress"),
    ("media.remaining", "s", "Remaining"),
    ("game.fps", "fps", "Frames per second"),
    ("game.frametime", "ms", "Frame time"),
    ("game.low", "fps", "1% low"),
    ("game.frametime_peak", "ms", "Frame time peak"),
    ("game.fps_avg", "fps", "Average FPS of the round"),
    ("game.fps_1low", "fps", "1% low of the round"),
    ("game.fps_01low", "fps", "0.1% low of the round"),
    (
        "game.frametime_avg",
        "ms",
        "Average frame time of the round",
    ),
    ("game.frametime_max", "ms", "Longest frame of the round"),
    ("game.limiter", "", "Limited by"),
    ("game.app", "", "Game"),
    ("game.name", "", "Game"),
    ("weather.rain.minutes", "min", "Rain starts or stops"),
    ("weather.rain.text", "", "Rain"),
    ("net.ping", "ms", "Ping"),
    ("net.ping.lost", "%", "Ping lost"),
    ("net.ping.host", "", "Ping host"),
    ("audio.mic.muted", "", "Microphone muted"),
    ("audio.mic.volume", "%", "Microphone level"),
    ("power.watts", "W", "Power"),
    ("power.today", "kWh", "Energy today"),
    ("power.month", "kWh", "Energy this month"),
    // (the currency of [services.power])
    ("power.today.cost", "€", "Cost today"),
    ("power.month.cost", "€", "Cost this month"),
    ("timer.left", "s", "Time left"),
    ("timer.text", "", "Time left"),
    ("timer.running", "", "Timer runs"),
    ("timer.share", "", "Time passed"),
    ("timer.phase", "", "Timer"),
    ("timer.rounds", "", "Rounds"),
];
/// Pictures a source or service has, for an image widget (`"src": "@media.cover"`). They are
/// no readings: they come marked `picture`, and a sensor field leaves them out.
const PICTURES: [(&str, &str); 3] = [
    ("media.cover", "Album cover"),
    ("media.app_icon", "Player icon"),
    ("game.logo", "Game logo"),
];

/// The local time of now, and its fold.
fn moment() -> (lp_render::Moment, bool) {
    let utc = lp_py::zones::Zone::utc();
    let zone = lp_py::zones::local().unwrap_or(&utc);
    lp_py::zones::fromtimestamp(zone, crate::clock::now())
        .unwrap_or((lp_render::Moment::date(1970, 1, 1), false))
}

type Reply = std::sync::mpsc::Sender<Option<Snapshot>>;

/// The readings of a server without a background app: a hub of its own, on a thread of its
/// own (the sources stay on one thread), asked for a snapshot. None where config.toml
/// cannot be read.
fn own_snapshot(state: &State) -> Option<Snapshot> {
    let mut asks = state.live.lock().ok()?;
    if asks.is_none() {
        let (ask, asked) = std::sync::mpsc::channel::<Reply>();
        let file = state.config_file.clone();
        let thread = std::thread::Builder::new().name("editor-sensors".into());
        let made = thread.spawn(move || {
            let mut hub: Option<crate::sensors::Hub> = None;
            for reply in asked {
                if hub.is_none() {
                    let config = lp_config::load_config(&file, lp_config::platform()).ok();
                    hub = config.map(|config| crate::sensors::Hub::of(&config, false).0);
                    if let Some(hub) = &mut hub {
                        let (now, fold) = moment();
                        hub.snapshot(now, fold); // (rates need a previous sample)
                    }
                }
                let (now, fold) = moment();
                let _ = reply.send(hub.as_mut().map(|hub| hub.snapshot(now, fold)));
            }
        });
        made.ok()?;
        *asks = Some(ask);
    }
    let (reply, answer) = std::sync::mpsc::channel();
    asks.as_ref()?.send(reply).ok()?;
    answer.recv().ok()?
}

/// live_snapshot: the readings for previews. In the background app they are the panel's own:
/// sources that drive hardware must not run twice in one process.
fn live_snapshot(state: &State) -> Option<Snapshot> {
    match state.controls.upgrade() {
        Some(app) => Some(
            app.latest()
                .map_or_else(Snapshot::default, |latest| (*latest).clone()),
        ),
        None => own_snapshot(state),
    }
}

/// The demo's snapshot of now.
fn demo_snapshot() -> Option<Snapshot> {
    let utc = lp_py::zones::Zone::utc();
    let zone = lp_py::zones::local().unwrap_or(&utc);
    let t = crate::clock::now();
    lp_services::demo::demo_snapshot(t, lp_services::demo::HISTORY_SAMPLES, zone).ok()
}

/// JSON has no NaN.
fn plain(value: &Value) -> Value {
    match value {
        Value::Float(number) if !number.is_finite() => Value::None,
        other => other.clone(),
    }
}

/// _readings: sensor values for the app's pickers (`?keys=a,b`; all without it) and the
/// recent history of some (`?history=a`): live where there are live ones, sample values
/// otherwise, each marked `sample`.
fn readings(state: &State, exchange: &mut Exchange, url: &Url) {
    let query = crate::http::parse_qs(&url.query);
    let Some(mut snapshot) = demo_snapshot() else {
        return exchange.error("no readings", 500, "");
    };
    let mut live = false;
    // the keys this computer gives; the rest are samples
    let mut measured = std::collections::HashSet::new();
    if let Some(current) = live_snapshot(state) {
        live = !current.readings.is_empty();
        measured = current.readings.keys().cloned().collect();
        let longer = std::sync::Arc::unwrap_or_clone(current.history)
            .into_iter()
            .filter(|(_, values)| values.len() > 1);
        std::sync::Arc::make_mut(&mut snapshot.history).extend(longer);
        snapshot.readings.extend(current.readings);
    }
    let listed = |name: &str| -> Vec<String> {
        let joined = query
            .get(name)
            .map(|values| values.join(","))
            .unwrap_or_default();
        joined.split(',').map(str::to_string).collect()
    };
    let wanted: Vec<String> = listed("keys")
        .into_iter()
        .filter(|key| !key.is_empty())
        .collect();
    let keys = match wanted.is_empty() {
        true => {
            let mut all: Vec<String> = snapshot.readings.keys().cloned().collect();
            all.sort_by(|a, b| a.chars().cmp(b.chars()));
            all
        }
        false => wanted.clone(),
    };
    let entry = |value: Value, unit: &str, label: &str, sample: bool| {
        let mut told = Dict::default();
        told.insert("value".into(), value);
        told.insert("unit".into(), Value::Str(unit.to_string()));
        told.insert("label".into(), Value::Str(label.to_string()));
        // a sample value: this computer gives none for the key (a fan it does not have), so
        // the panel shows nothing there
        told.insert("sample".into(), Value::Bool(sample));
        Value::Dict(told)
    };
    let mut found = Dict::default();
    for key in keys {
        if let Some(reading) = snapshot
            .readings
            .get(&key)
            .filter(|_| !key.starts_with('_'))
        {
            let sample = !measured.contains(&key);
            let told = entry(plain(&reading.value), &reading.unit, &reading.label, sample);
            found.insert(key, told);
        }
    }
    // the clock's own (a seconds run): always live
    let second = lp_render::snapshot::TIME_SECOND;
    if wanted.is_empty() || wanted.iter().any(|key| key == second) {
        let told = entry(snapshot.value(second), "s", "Seconds of the minute", false);
        found.insert(second.to_string(), told);
    }
    let mut history = Dict::default();
    for key in listed("history") {
        let values = snapshot
            .history
            .get(&key)
            .filter(|values| !key.is_empty() && !values.is_empty());
        if let Some(values) = values {
            let last = &values[values.len().saturating_sub(60)..];
            let rounded = last
                .iter()
                .map(|v| plain(&Value::Float(lp_py::round_digits(*v, 3))));
            history.insert(key, Value::List(rounded.collect()));
        }
    }
    let mut told = Dict::default();
    told.insert("live".into(), Value::Bool(live));
    told.insert("readings".into(), Value::Dict(found));
    told.insert("history".into(), Value::Dict(history));
    exchange.json(&Value::Dict(told), 200);
}

/// _sensors: every key a theme can show: those that work on demand, the demo's and the
/// panel's own (a source's unit and label come last, so they win), and the pictures.
fn sensors(state: &State, exchange: &mut Exchange) {
    let entry = |key: &str, unit: &str, label: &str| {
        let mut told = Dict::default();
        told.insert("key".into(), Value::Str(key.to_string()));
        told.insert("unit".into(), Value::Str(unit.to_string()));
        told.insert("label".into(), Value::Str(label.to_string()));
        told
    };
    let mut found: indexmap::IndexMap<String, Dict> = ON_DEMAND
        .iter()
        .map(|(key, unit, label)| ((*key).to_string(), entry(key, unit, label)))
        .collect();
    let mut readings = demo_snapshot()
        .map(|snapshot| snapshot.readings)
        .unwrap_or_default();
    // (live sensors are optional for the app)
    if let Some(current) = live_snapshot(state) {
        readings.extend(current.readings);
    }
    for (key, reading) in &readings {
        let mut told = entry(key, &reading.unit, &reading.label);
        // (the app lists a source's raw readings under it)
        if !reading.device.is_empty() {
            told.insert("device".into(), Value::Str(reading.device.clone()));
        }
        found.insert(key.clone(), told);
    }
    for (key, label) in PICTURES {
        let mut told = entry(key, "", label);
        told.insert("picture".into(), Value::Bool(true));
        found.insert(key.to_string(), told);
    }
    let mut keys: Vec<&String> = found.keys().collect();
    keys.sort_by(|a, b| a.chars().cmp(b.chars()));
    let listed = keys.into_iter().map(|key| Value::Dict(found[key].clone()));
    exchange.json(&Value::List(listed.collect()), 200);
}

/// _i18n: the app's language, config.toml's setting, the languages there are and the
/// tables of the language the pages read.
fn i18n(state: &State) -> Dict {
    let setting = lp_config::load_config(&state.config_file, lp_config::platform())
        .map_or_else(|_| "auto".to_string(), |config| config.language);
    let language = lp_i18n::language();
    let mut told = Dict::default();
    told.insert("language".into(), Value::Str(language.code().to_string()));
    told.insert("setting".into(), Value::Str(setting));
    let languages = lp_i18n::LANGUAGES.iter();
    let languages: Dict = languages
        .map(|(code, name)| ((*code).to_string(), Value::Str((*name).to_string())))
        .collect();
    told.insert("languages".into(), Value::Dict(languages));
    for (name, table) in language.catalog() {
        if EDITOR_TABLES.contains(&name.as_str()) {
            told.insert(name.clone(), table.clone());
        }
    }
    told
}

fn available(snapshot: Dict) -> Value {
    let mut told = Dict::default();
    told.insert("available".into(), Value::Bool(true));
    told.extend(snapshot);
    Value::Dict(told)
}

/// `GET /api/app`: the background app's state, if this server belongs to one.
fn app_state(state: &State, exchange: &mut Exchange) {
    match state.controls.upgrade() {
        Some(app) => exchange.json(&available(app.snapshot()), 200),
        None => {
            let mut told = Dict::default();
            told.insert("available".into(), Value::Bool(false));
            exchange.json(&Value::Dict(told), 200);
        }
    }
}

/// `POST /api/app`: `{"action": ..., "value": ...}`, one of the background app's controls;
/// its new state.
fn app_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Some(app) = state.controls.upgrade() else {
        return exchange.error("this editor does not run the panel", 404, "");
    };
    let action = match &payload {
        Value::Dict(payload) => match payload.get("action") {
            Some(Value::Str(action)) => Some((action.clone(), payload.get("value").cloned())),
            _ => None,
        },
        _ => None,
    };
    let Some((action, value)) = action else {
        return exchange.error("expected {\"action\": ...}", 400, "");
    };
    match app.act(&action, &value.unwrap_or(Value::None)) {
        Ok(snapshot) => exchange.json(&available(snapshot), 200),
        Err(why) => exchange.error(&why, 400, ""),
    }
}

/// `POST /api/experiment {"action": "start"}` or `"stop"`: the video experiment, begun on the
/// running app's panels, or ended, with the settings from before it back.
fn experiment_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Some(run) = state.experiment() else {
        return failed(exchange, "the experiment is stuck");
    };
    let action = match &payload {
        Value::Dict(payload) => payload
            .get("action")
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    };
    match action.as_deref() {
        Some("start") => {
            if state.controls.upgrade().is_none() {
                return exchange.error("the experiment needs the running app", 409, "");
            }
            if let Err(why) = run.start() {
                return exchange.error(&why, 409, "");
            }
        }
        Some("stop") => run.stop(),
        _ => return exchange.error("expected {\"action\": \"start\" or \"stop\"}", 400, ""),
    }
    exchange.json(&run.state(), 200);
}

/// _whole_of: a whole number of the query (`?panel=1`); 0 where it is none.
fn whole_of(query: &indexmap::IndexMap<String, Vec<String>>, name: &str) -> i64 {
    let raw = query
        .get(name)
        .and_then(|v| v.first())
        .map_or("", String::as_str);
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        raw.parse().unwrap_or(i64::MAX)
    } else {
        0
    }
}

/// _panel_at: panel `n` (0: the one [device] names, 1: the first of [[panels]] ...): its
/// device, and where its loop finds it on the bus (the models it is set beside, and how many
/// panels before it name the same); None past the last.
fn panel_at(config: &lp_config::Config, n: i64) -> Option<(lp_config::DeviceConfig, usize)> {
    let device = match n {
        0 => config.device.clone(),
        _ if n >= 1 && (n as usize) <= config.panels.len() => {
            config.for_panel(n as usize - 1)?.device
        }
        _ => return None,
    };
    let models: Vec<&str> = std::iter::once(config.device.model.as_str())
        .chain(
            config
                .panels
                .iter()
                .map(|panel| panel.device.model.as_str()),
        )
        .collect();
    let skip = models[..n as usize]
        .iter()
        .filter(|model| **model == device.model)
        .count();
    Some((device, skip))
}

/// The config and panel `n` of it (None where either is not there).
fn start_screen_place(state: &State, n: i64) -> Option<(lp_config::DeviceConfig, usize)> {
    let config = lp_config::load_config(&state.config_file, lp_config::platform()).ok()?;
    panel_at(&config, n)
}

/// _mounted: how panel `n`'s own screens stand on `model` (the TURZX USB panel they are made
/// for): "portrait" for a bar on end, as its picture stands (`screen_way`).
fn mounted(state: &State, n: i64, model: &lp_devices::models::PanelModel) -> &'static str {
    match start_screen_place(state, n) {
        Some((device, _)) => screen_way(&device, Some(model)),
        None => "landscape",
    }
}

/// The way a panel's own screens are drawn on `model`, as its picture stands
/// (DeviceConfig::picture_way: across the way it is mounted where `rotate` turns it a quarter;
/// "" as on its side): they are turned into the panel's way as its frames are.
fn screen_way(
    device: &lp_config::DeviceConfig,
    model: Option<&lp_devices::models::PanelModel>,
) -> &'static str {
    match device.picture_way(model) {
        "portrait" => "portrait",
        _ => "landscape",
    }
}

/// `GET /api/start-screen?panel=n`: the TURZX USB panels whose boot logo and standby clip
/// Libre Panel makes, and the one at hand: as config.toml names it, else as found on the USB
/// bus where it is (_start_screen).
fn start_screen_state(state: &State, exchange: &mut Exchange, query: &str) {
    let asked = crate::http::parse_qs(query);
    let n = whole_of(&asked, "panel");
    let place = start_screen_place(state, n);
    let (configured, beside, skip) = match &place {
        Some((device, skip)) => (device.model.clone(), device.beside.clone(), *skip),
        None => (String::new(), Vec::new(), 0), // (DeviceConfig(), FIRST)
    };
    let configured = crate::start_screen::model_of(&configured);
    let model = configured.or_else(|| {
        lp_devices::usb::present_model(&beside, skip)
            .and_then(|found| crate::start_screen::model_of(found.id))
    });
    let way = match &place {
        Some((device, _)) => screen_way(device, model),
        None => "landscape",
    };
    let model = model.map(|model| model.id);
    let told = crate::start_screen::Told {
        panel: n,
        orientation: way,
        model,
        runs_panel: state.controls.upgrade().is_some(),
    };
    exchange.json(&crate::start_screen::state(&told), 200);
}

/// What `?model=...&what=logo|clip&design=...` name: the panel, what of it and the look.
fn start_screen_asked(
    asked: &indexmap::IndexMap<String, Vec<String>>,
) -> Option<(
    &'static lp_devices::models::PanelModel,
    String,
    &'static str,
)> {
    let first = |key: &str| asked.get(key).and_then(|v| v.first()).cloned();
    let model = crate::start_screen::model_of(&first("model").unwrap_or_default());
    let what = first("what").unwrap_or_else(|| "logo".into());
    let design = crate::start_screen::design_of(&first("design").unwrap_or_default());
    match (model, design) {
        (Some(model), Some(design)) if what == "logo" || what == "clip" => {
            Some((model, what, design))
        }
        _ => None,
    }
}

/// `GET /api/start-screen/picture?model=...&what=logo|clip&w=960&design=...`: the boot logo
/// (PNG) or the standby clip (an animated WebP) in a look as the app shows them.
fn start_screen_picture(state: &State, exchange: &mut Exchange, query: &str) {
    let asked = crate::http::parse_qs(query);
    let Some((model, what, design)) = start_screen_asked(&asked) else {
        return exchange.error("unknown panel, picture or look", 404, "");
    };
    let width = asked
        .get("w")
        .and_then(|v| v.first())
        .map_or(Some(960), |w| w.trim().parse::<i64>().ok())
        .map_or(960, |w| w.clamp(120, 1920));
    let way = mounted(state, whole_of(&asked, "panel"), model);
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match state
        .start_screen
        .preview(&env, model, &what, width, way, design)
    {
        Ok(picture) => {
            let kind = crate::start_screen::picture_type(&picture);
            exchange.send(200, &picture, kind, "")
        }
        Err(why) => exchange.error(&why, 500, ""),
    }
}

/// `GET /api/start-screen/file?model=...&what=logo|clip&design=...&panel=n`: the boot logo's
/// JPEG or the standby clip (H.264) as the panel takes them, to keep: the clip in the range
/// of values panel `n` gets its video in, both turned round where it is mounted upside down.
fn start_screen_file(state: &State, exchange: &mut Exchange, query: &str) {
    let asked = crate::http::parse_qs(query);
    let Some((model, what, design)) = start_screen_asked(&asked) else {
        return exchange.error("unknown panel, file or look", 404, "");
    };
    let n = whole_of(&asked, "panel");
    let place = start_screen_place(state, n);
    let video_range = place
        .as_ref()
        .map_or("auto", |(device, _)| device.video_range.as_str());
    let full = lp_devices::turzx::full_range(video_range, Some(model));
    let way = match &place {
        Some((device, _)) => screen_way(device, Some(model)),
        None => "landscape",
    };
    // (as start_screen_action writes them: turned as rotate turns the panel's picture)
    let turn = place.as_ref().map_or(0, |(device, _)| device.rotate);
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match state
        .start_screen
        .file(&env, model, &what, way, turn, design, full)
    {
        Ok(data) => {
            let (name, kind) = match what.as_str() {
                "logo" => ("boot.jpg", "image/jpeg"),
                _ => ("standby.h264", "application/octet-stream"),
            };
            exchange.send(200, &data, kind, &format!("{}-{name}", model.id))
        }
        Err(why) => exchange.error(&why, 409, ""),
    }
}

/// The settings folder: the one config.toml is in.
fn settings_folder(state: &State) -> PathBuf {
    state
        .config_file
        .parent()
        .map_or_else(lp_config::dirs::config_dir, Path::to_path_buf)
}

/// `POST /api/across` with a picture's file: the picture across all panels that are placed
/// (arrangement.rs), kept in the settings folder without its metadata, and named in
/// config.toml (`across`).
fn across_upload(state: &State, exchange: &mut Exchange) {
    let Some(data) = exchange.read_body(crate::arrangement::MAX_BYTES as u64, "request too large")
    else {
        return;
    };
    let folder = settings_folder(state);
    let name = match crate::arrangement::save_picture(&data, &folder) {
        Ok(Ok(name)) => name,
        Ok(Err(refused)) => return exchange.error(&refused, 400, ""),
        Err(why) => return exchange.error(&why, 409, ""),
    };
    let change =
        lp_config::edit::Change::Value("across".into(), lp_py::toml::Toml::Str(name.clone()));
    if let Err(why) =
        lp_config::edit::edit_config(&[change], &state.config_file, lp_config::platform())
    {
        return exchange.error(&why.msg, 409, "");
    }
    if let Some(app) = state.controls.upgrade() {
        app.follow_config();
    }
    let stamp = crate::arrangement::stamp_of(&folder.join(&name)).unwrap_or(0);
    let mut told = lp_py::Dict::default();
    told.insert("across".into(), Value::Str(name));
    told.insert("stamp".into(), Value::Int(stamp.into()));
    exchange.json(&Value::Dict(told), 200);
}

/// `GET /api/across/picture`: the picture across the panels, small, for the app.
fn across_picture(state: &State, exchange: &mut Exchange) {
    let across = lp_config::load_config(&state.config_file, lp_config::platform())
        .map(|config| config.across)
        .unwrap_or_default();
    let path = crate::arrangement::across_path(&across, &settings_folder(state));
    let Some((picture, _)) = crate::arrangement::load(path.as_deref()) else {
        return exchange.error("no picture across the panels", 404, "");
    };
    let small = picture
        .thumbnail((1200.0, 1200.0), lp_pixels::Filter::Bicubic, Some(2.0))
        .map_err(|e| e.0)
        .and_then(|small| lp_decode::save_jpeg(&small, 85).map_err(|e| e.to_string()));
    match small {
        Ok(jpeg) => exchange.send(200, &jpeg, "image/jpeg", ""),
        Err(why) => exchange.error(&why, 500, ""),
    }
}

/// `GET /api/panels/photo`: one picture of all panels that are on, where they stand
/// (Settings → Panels), each with what it shows now, to keep or share.
fn panels_photo(state: &State, exchange: &mut Exchange) {
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let app = state.controls.upgrade();
    match crate::photos::panels(app.as_deref(), &state.config_file, &env) {
        Ok((png, name)) => exchange.send(200, &png, "image/png", &name),
        Err((status, why)) => exchange.error(&why, status, ""),
    }
}

/// `POST /api/history/picture {"id": 1760000000123}`: the report of that round (Status →
/// History) as the panel shows it, in a picture of the panel, kept in the person's Pictures
/// folder (in `Libre Panel`), which then opens: `{"file", "folder", "opened"}`.
fn round_picture(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let ident = match &payload {
        Value::Dict(payload) => match payload.get("id") {
            Some(Value::Int(ident)) => Some(i64::try_from(ident).unwrap_or(i64::MAX)),
            _ => None,
        },
        _ => None,
    };
    let Some(ident) = ident else {
        return exchange.error(
            "expected {\"id\": 1760000000123}, a round of /api/history",
            400,
            "",
        );
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let app = state.controls.upgrade();
    let places = state.home.places();
    match crate::photos::round_picture(app.as_deref(), &state.config_file, &places, &env, ident) {
        Ok(told) => exchange.json(&Value::Dict(told), 200),
        Err((status, why)) => exchange.error(&why, status, ""),
    }
}

/// `POST /api/panels/send {"panel": 2, "modules": [...]}`: modules of the theme in Design sent
/// to the theme another panel shows (distribute.rs), a copy of its own first where that is
/// built in.
fn send_modules(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let (number, modules) = match &payload {
        Value::Dict(payload) => (payload.get("panel"), payload.get("modules")),
        _ => (None, None),
    };
    let (Some(Value::Int(number)), Some(Value::List(modules))) = (number, modules) else {
        return exchange.error("expected {\"panel\": 2, \"modules\": [...]}", 400, "");
    };
    if !(1..=32).contains(&modules.len()) || !modules.iter().all(|m| m.as_dict().is_some()) {
        return exchange.error("modules: 1 to 32 of them", 400, "");
    }
    let number = i64::try_from(number).unwrap_or(i64::MAX);
    let settings = settings_of(state);
    let seen = match (&settings.controls, usize::try_from(number - 2)) {
        (Some(app), Ok(n)) => app.panel.beside_theme(n),
        _ => String::new(),
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match crate::distribute::send(modules, number, &seen, &settings, &env) {
        Ok(told) => exchange.json(&Value::Dict(told), 200),
        Err(why) => exchange.error(&why, 409, ""),
    }
}

/// `POST /api/doctor`: `{"action": "start"}`, `{"action": "answer", "answer": {...}}` or
/// `{"action": "cancel"}`; answers the test's state (`GET /api/doctor`).
fn doctor_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let action = match &payload {
        Value::Dict(payload) => payload.get("action").and_then(Value::as_str),
        _ => None,
    };
    let session = &state.doctor;
    let done = match action {
        Some("start") => {
            let settings = settings_of(state);
            let devices = settings.report().ok().and_then(|report| {
                report
                    .as_dict()
                    .and_then(|report| report.get("text"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            let sampler = load_sampler(state);
            session.start(crate::doctor::Start {
                app: state.controls.upgrade(),
                config_file: state.config_file.clone(),
                devices,
                load: Some(Box::new(move || sampler.text(crate::load::WINDOW_S + 1.0))),
            })
        }
        Some("answer") => {
            let answer = match &payload {
                Value::Dict(payload) => payload.get("answer"),
                _ => None,
            };
            session.answer(answer)
        }
        Some("cancel") => Ok(session.cancel()),
        _ => {
            return exchange.error(
                "expected {\"action\": \"start\", \"answer\" or \"cancel\"}",
                400,
                "",
            )
        }
    };
    match done {
        Ok(told) => exchange.json(&told, 200),
        Err(crate::doctor::Refused(why)) => exchange.error(&why, 409, ""),
    }
}

/// `?model=turing-12.3-usb`: a theme the community shares as it would show on that panel,
/// adapted where it is made for another size (community.rs); nothing installed.
fn community_look(state: &State, exchange: &mut Exchange, theme_id: &str, query: &str) {
    let asked = crate::http::parse_qs(query);
    let model = asked
        .get("model")
        .and_then(|values| values.first())
        .cloned()
        .unwrap_or_default();
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let places = state.home.places();
    match state.community.look_on(theme_id, &model, &places, &env) {
        Ok(png) => exchange.send(200, &png, "image/png", ""),
        Err((status, why)) => exchange.error(&why, status, ""),
    }
}

/// `{"id": "aurora"}`: a theme the community shares, downloaded, checked against the list's
/// SHA-256 and put in the person's themes folder; with `"model"`, one made for another size
/// adapted to that panel.
fn community_install(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let found = match &payload {
        Value::Dict(payload) => match payload.get("id") {
            Some(Value::Str(id)) => Some((id.clone(), payload.get("model").cloned())),
            _ => None,
        },
        _ => None,
    };
    let Some((id, model)) = found else {
        return exchange.error(
            "expected {\"id\": \"<the id of a theme in the community list>\"}",
            400,
            "",
        );
    };
    let model = match model {
        Some(model) if model.truthy() => match model {
            Value::Str(model) => model,
            _ => return exchange.error("\"model\" is the id of a panel model", 400, ""),
        },
        _ => String::new(),
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let places = state.home.places();
    match state.community.install(&id, &model, &places, &env) {
        Ok(told) => exchange.json(&Value::Dict(told), 200),
        Err((status, why)) => exchange.error(&why, status, ""),
    }
}

/// `{"id": "aurora"}`: a theme the community shares, installed among the person's themes in an
/// older version, put in its place in the version listed (community.rs: checked as an install
/// is, in the same folder).
fn community_update(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let id = match &payload {
        Value::Dict(payload) => payload.get("id").and_then(Value::as_str),
        _ => None,
    };
    let Some(id) = id else {
        return exchange.error(
            "expected {\"id\": \"<the id of a theme in the community list>\"}",
            400,
            "",
        );
    };
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    match state.community.update(id, &state.home.places(), &env) {
        Ok(told) => exchange.json(&Value::Dict(told), 200),
        Err((status, why)) => exchange.error(&why, status, ""),
    }
}

/// What Libre Panel costs this PC (load.rs), made on first use: it samples only while asked.
fn load_sampler(state: &State) -> Arc<crate::load::Sampler> {
    let mut kept = state
        .load
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(sampler) = kept.as_ref() {
        return Arc::clone(sampler);
    }
    let settings = state.home.settings.clone();
    let controls = state.controls.clone();
    let sampler = crate::load::Sampler::new(crate::load::Ways {
        window: Box::new(move || crate::window::window_pid(&settings)),
        lhm: Box::new(move || controls.upgrade().and_then(|app| app.panel.lhm_status())),
    });
    *kept = Some(Arc::clone(&sampler));
    sampler
}

/// _panel_frame: the size of panel `number`'s frames (1 the first), as config.toml and the
/// panel say; None where its model is not known.
fn panel_frame(state: &State, number: i64) -> Option<(i64, i64)> {
    let config = lp_config::load_config(&state.config_file, lp_config::platform()).ok()?;
    let config = if number <= 1 {
        config
    } else {
        let index = usize::try_from(number - 2).ok()?;
        if index >= config.panels.len() || !config.panels[index].on {
            return None;
        }
        config.for_panel(index)?
    };
    let reported = if number <= 1 {
        state
            .controls
            .upgrade()
            .and_then(|app| app.panel.told(0).into_iter().next().flatten())
            .map(|told| told.model)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let model = lp_devices::models::find_model(&config.device.model)
        .or_else(|| lp_devices::models::find_model(&reported))?;
    // (as the picture stands: across the panel where rotate turns it a quarter)
    Some(config.device.picture_size(model))
}

/// `GET /api/mirror`: what a panel can show as a monitor here (the monitors; with
/// `?windows=1` the windows too), what it shows now, the panels, and whether the running app
/// is there to show it.
fn mirror_state(state: &State, exchange: &mut Exchange, query: &str) {
    let place = crate::capture::platform();
    let asked = crate::http::parse_qs(query);
    let listed = asked
        .get("windows")
        .and_then(|values| values.first())
        .is_some_and(|value| value == "1");
    let size = panel_frame(state, 1);
    let mut told = Dict::default();
    told.insert(
        "available".into(),
        Value::Bool(state.controls.upgrade().is_some()),
    );
    told.insert("platform".into(), Value::from(place));
    let monitors = crate::capture::monitors(place)
        .iter()
        .map(|m| m.value())
        .collect();
    told.insert("monitors".into(), Value::List(monitors));
    let windows = if listed {
        Value::List(
            crate::capture::windows(place)
                .iter()
                .map(|w| w.value())
                .collect(),
        )
    } else {
        Value::None
    };
    told.insert("windows".into(), windows);
    told.insert("showing".into(), crate::mirror::status());
    told.insert("panels".into(), player_panels(state));
    let words = |all: &[&str]| Value::List(all.iter().map(|w| Value::from(*w)).collect());
    told.insert("fits".into(), words(&crate::mirror::FITS));
    told.insert(
        "size".into(),
        size.map_or(Value::None, |(w, h)| {
            Value::List(vec![Value::int(w), Value::int(h)])
        }),
    );
    let mut extend = crate::extend::state(size, place);
    for (key, value) in crate::extend::setup_state() {
        extend.insert(key, value);
    }
    told.insert("extend".into(), Value::Dict(extend));
    exchange.json(&Value::Dict(told), 200);
}

/// `POST /api/mirror`: `{"action": "show", "source": {...}, "panels": [1]}` shows it on those
/// panels as a monitor; `{"action": "stop"}` the themes again; `{"action": "setup"}` the
/// panel's own monitor (Windows: the driver, its size). The answer is `GET /api/mirror`'s.
fn mirror_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Value::Dict(payload) = payload else {
        return exchange.error("expected {\"action\": ...}", 400, "");
    };
    match payload.get("action").and_then(Value::as_str) {
        Some("show") => {
            if state.controls.upgrade().is_none() {
                let said = lp_i18n::t("a panel shows the screen in the running app");
                return exchange.error(&said, 409, "");
            }
            let panels: Option<Vec<i64>> = match payload.get("panels") {
                None => Some(vec![1]),
                Some(Value::List(panels)) => panels
                    .iter()
                    .map(|n| match n {
                        Value::Int(n) => i64::try_from(n).ok(),
                        _ => None,
                    })
                    .collect(),
                Some(_) => None,
            };
            let Some(panels) = panels else {
                return exchange.error("panels: expected [1, ...]", 400, "");
            };
            let shown = crate::mirror::source_of(payload.get("source")).and_then(|source| {
                let size = panels.iter().min().and_then(|n| panel_frame(state, *n));
                crate::mirror::show(source, &panels, size)
            });
            if let Err(crate::mirror::MirrorError(why)) = shown {
                return exchange.error(&why, 400, "");
            }
        }
        Some("stop") => crate::mirror::stop(),
        Some("setup") => {
            let Some(size) = panel_frame(state, 1) else {
                let said =
                    lp_i18n::t("the panel's size is not known: choose its model in Settings");
                return exchange.error(&said, 400, "");
            };
            crate::extend::start_setup(size);
        }
        _ => return exchange.error("action: show, stop or setup", 400, ""),
    }
    mirror_state(state, exchange, "");
}

/// a file for the Player, written as it comes
const MAX_MEDIA: i128 = 32 << 30;
const PLAYER_ACTIONS: [&str; 11] = [
    "play", "pause", "resume", "toggle", "next", "previous", "seek", "set", "stop", "remove",
    "folder",
];

/// The panels to play on: `{number, name}`, 1 the first, then [[panels]] that are on.
fn player_panels(state: &State) -> Value {
    let entry = |number: i64, name: String| {
        let mut told = lp_py::Dict::default();
        told.insert("number".into(), Value::int(number));
        told.insert("name".into(), Value::Str(name));
        Value::Dict(told)
    };
    let Ok(config) = lp_config::load_config(&state.config_file, lp_config::platform()) else {
        return Value::List(vec![entry(1, String::new())]);
    };
    let told = state
        .controls
        .upgrade()
        .and_then(|app| app.panel.told(0).into_iter().next().flatten())
        .map(|told| told.model)
        .unwrap_or_default();
    let model = lp_devices::models::find_model(&config.device.model)
        .or_else(|| lp_devices::models::find_model(&told));
    let mut panels = vec![entry(1, model.map_or(String::new(), |m| m.label()))];
    for (n, panel) in config.panels.iter().enumerate() {
        if panel.on {
            let beside = lp_devices::models::find_model(&panel.device.model);
            panels.push(entry(
                n as i64 + 2,
                beside.map_or(String::new(), |m| m.label()),
            ));
        }
    }
    Value::List(panels)
}

/// `GET /api/player`: the library, what plays, the panels it can play on, and whether the
/// running app is there to play them.
fn player_state(state: &State, exchange: &mut Exchange) {
    let place = crate::player::folder();
    let mut told = lp_py::Dict::default();
    told.insert(
        "available".into(),
        Value::Bool(state.controls.upgrade().is_some()),
    );
    told.insert(
        "folder".into(),
        Value::Str(place.to_string_lossy().into_owned()),
    );
    told.insert("library".into(), crate::player::library_value(&place));
    told.insert("playing".into(), crate::player::status());
    told.insert("panels".into(), player_panels(state));
    told.insert("ffmpeg".into(), Value::Bool(crate::player::has_ffmpeg()));
    let words = |all: &[&str]| Value::List(all.iter().map(|w| Value::from(*w)).collect());
    told.insert("fits".into(), words(&crate::player::FITS));
    told.insert("loops".into(), words(&crate::player::LOOPS));
    exchange.json(&Value::Dict(told), 200);
}

/// `GET /api/player/picture?name=...&w=320`: a picture of a file of the library.
fn player_picture(_state: &State, exchange: &mut Exchange, query: &str) {
    let asked = crate::http::parse_qs(query);
    let first = |key: &str| asked.get(key).and_then(|values| values.first()).cloned();
    let name = first("name").unwrap_or_default();
    let width = match first("w") {
        None => Some(320),
        Some(w) => lp_py::int_of_str(&w).map(|w| i64::try_from(w).unwrap_or(i64::MAX)),
    };
    let Some(width) = width else {
        return exchange.error("w: expected a whole number", 400, "");
    };
    match crate::player::thumbnail(&name, width, &crate::player::folder()) {
        Some(jpeg) => exchange.send(200, &jpeg, "image/jpeg", ""),
        None => exchange.error(&lp_i18n::t("no picture of it"), 404, ""),
    }
}

/// `POST /api/player {"action": ...}`: play, pause, resume, toggle, next, previous, seek,
/// set, stop; remove a file; open the folder. The answer is `GET /api/player`'s.
fn player_action(state: &State, exchange: &mut Exchange) {
    use crate::player;
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Value::Dict(payload) = payload else {
        return exchange.error("expected {\"action\": ...}", 400, "");
    };
    let get = |key: &str| payload.get(key).cloned().unwrap_or(Value::None);
    let place = player::folder();
    let action = payload.get("action").and_then(Value::as_str).unwrap_or("");
    let done = match action {
        "play" => {
            if state.controls.upgrade().is_none() {
                let said = lp_i18n::t("the Player plays on the panels of the running app");
                return exchange.error(&said, 409, "");
            }
            let names: Option<Vec<String>> = match payload.get("names") {
                Some(Value::List(names)) => names
                    .iter()
                    .map(|n| n.as_str().map(str::to_string))
                    .collect(),
                _ => None,
            };
            let Some(names) = names else {
                return exchange.error("names: expected [\"file.mp4\", ...]", 400, "");
            };
            let panels: Option<Vec<i64>> = match payload.get("panels") {
                None => Some(vec![1]),
                Some(Value::List(panels)) => panels
                    .iter()
                    .map(|n| match n {
                        Value::Int(n) => Some(i64::try_from(n).unwrap_or(i64::MAX)),
                        _ => None,
                    })
                    .collect(),
                Some(_) => None,
            };
            let Some(panels) = panels else {
                return exchange.error("panels: expected [1, ...]", 400, "");
            };
            let start = payload.get("start").and_then(Value::as_str);
            let fit = payload.get("fit").cloned().unwrap_or(Value::from("cover"));
            let looping = payload.get("loop").cloned().unwrap_or(Value::from("all"));
            let shuffle = payload.get("shuffle").is_some_and(Value::truthy);
            let picture_s = payload
                .get("picture_s")
                .cloned()
                .unwrap_or(Value::Float(player::PICTURE_S));
            player::play(
                &player::Asked {
                    names: &names,
                    panels: &panels,
                    start,
                    fit: &fit,
                    looping: &looping,
                    shuffle,
                    picture_s: &picture_s,
                },
                &place,
            )
        }
        "pause" => {
            player::pause();
            Ok(())
        }
        "resume" => {
            player::resume();
            Ok(())
        }
        "toggle" => {
            player::toggle();
            Ok(())
        }
        "next" => {
            player::next_item();
            Ok(())
        }
        "previous" => {
            player::previous_item();
            Ok(())
        }
        "stop" => {
            player::stop();
            Ok(())
        }
        "seek" => match payload.get("seconds") {
            Some(seconds @ (Value::Int(_) | Value::Float(_))) => {
                player::seek(seconds.to_f64().unwrap_or(0.0));
                Ok(())
            }
            _ => return exchange.error("seconds: expected a number", 400, ""),
        },
        "set" => player::configure(
            &get("fit"),
            &get("loop"),
            &get("shuffle"),
            &get("picture_s"),
        ),
        "remove" => player::remove(&get("name"), &place),
        "folder" => {
            let _ = std::fs::create_dir_all(&place);
            let _ = crate::settings::open_path(&place);
            Ok(())
        }
        _ => {
            let said = format!("action: one of {}", PLAYER_ACTIONS.join(", "));
            return exchange.error(&said, 400, "");
        }
    };
    match done {
        Ok(()) => player_state(state, exchange),
        Err(player::PlayerError(why)) => exchange.error(&why, 400, ""),
    }
}

/// `POST /api/player/media?name=clip.mp4` with the file: into the library, written as it
/// comes (a video of gigabytes too) and put in place once it is whole.
fn player_upload(state: &State, exchange: &mut Exchange, query: &str) {
    use crate::player;
    let asked = crate::http::parse_qs(query);
    let name = asked
        .get("name")
        .and_then(|values| values.first())
        .cloned()
        .unwrap_or_default();
    if !player::valid_name(&name) {
        let shown: String = name.chars().take(80).collect();
        let said = lp_i18n::t("{name}: a video or a picture with a name of its own")
            .replace("{name}", &shown);
        return exchange.error(&said, 400, "");
    }
    let length = exchange.length_given();
    if !(0..=MAX_MEDIA).contains(&length) {
        let said =
            lp_i18n::t("a file of {gb} GB at most").replace("{gb}", &(MAX_MEDIA >> 30).to_string());
        return exchange.error(&said, 413, "");
    }
    let place = player::folder();
    let part = place.join(format!(".{name}.part"));
    let written = (|| -> Result<Option<String>, String> {
        std::fs::create_dir_all(&place).map_err(|e| e.to_string())?;
        let free = crate::osinfo::usage(&place.to_string_lossy()).map(|usage| usage.free);
        if free.is_some_and(|free| free < (length + (64 << 20)) as f64) {
            return Ok(Some(lp_i18n::t("not enough room on the disk for it")));
        }
        let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        exchange
            .copy_body(length as u64, &mut out)
            .map_err(|e| e.to_string())?;
        drop(out);
        std::fs::rename(&part, place.join(&name)).map_err(|e| e.to_string())?;
        Ok(None)
    })();
    match written {
        Ok(None) => {}
        Ok(Some(full)) => return exchange.error(&full, 507, ""),
        Err(why) => {
            let _ = std::fs::remove_file(&part);
            return exchange.error(&why, 409, "");
        }
    }
    if player::info(&place.join(&name)).is_none() {
        let _ = std::fs::remove_file(place.join(&name));
        let said =
            lp_i18n::t("{name} is no video or picture that can be played").replace("{name}", &name);
        return exchange.error(&said, 400, "");
    }
    crate::logs::log(
        crate::logs::Level::Info,
        "libre_panel.editor.server",
        &format!("player: {name} added ({} MB)", length >> 20),
    );
    player_state(state, exchange);
}

/// int(text) as Python reads a whole number: blanks around it, a sign, digits with single
/// underscores between them.
fn py_int(text: &str) -> Option<num_bigint::BigInt> {
    let text = text.trim();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let plain = !digits.is_empty()
        && !digits.starts_with('_')
        && !digits.ends_with('_')
        && !digits.contains("__")
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
    plain.then(|| text.replace('_', "").parse().ok()).flatten()
}

/// `GET /api/colour-check?panel=1`: what panel `n` (1 the first) runs, the range it gets its
/// video in, and the range's A/B (colours.rs).
fn colour_check(state: &State, exchange: &mut Exchange, query: &str) {
    let asked = crate::http::parse_qs(query);
    let raw = asked
        .get("panel")
        .and_then(|v| v.first())
        .map_or("1", String::as_str);
    let Some(number) = py_int(raw) else {
        return exchange.error("panel: expected a whole number", 400, "");
    };
    match state.colours.state(&Value::Int(number)) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => exchange.error(&why.message, why.status, ""),
    }
}

/// `POST /api/colour-check {"action": "range" | "stop", "panel": n}`: the test picture shown
/// on panel `n` in limited and in full range in turn, for the eye (the running app only), or
/// that ended.
fn colour_check_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let (action, number) = match &payload {
        Value::Dict(payload) => (
            payload.get("action").cloned(),
            payload
                .get("panel")
                .cloned()
                .unwrap_or(Value::Int(1.into())),
        ),
        _ => (None, Value::Int(1.into())),
    };
    let runner = &state.colours;
    let done = match &action {
        Some(Value::Str(a)) if a == "range" => runner.start_range(&number),
        Some(Value::Str(a)) if a == "stop" => {
            runner.stop_show();
            Ok(())
        }
        _ => return exchange.error("expected {\"action\": \"range\" or \"stop\"}", 400, ""),
    };
    // (a panel that is no whole number: the first's state)
    let shown = match number {
        Value::Int(_) | Value::Bool(_) => number,
        _ => Value::Int(1.into()),
    };
    match done.and_then(|()| runner.state(&shown)) {
        Ok(told) => exchange.json(&told, 200),
        Err(why) => exchange.error(&why.message, why.status, ""),
    }
}

/// _panel_s: whether the start screen just written (its `model`) is panel `n`'s: the only
/// panel's is; beside others it is that panel's model, as set or as found on the bus where it
/// is.
fn panel_s(config: &lp_config::Config, n: i64, written: &lp_py::Dict) -> bool {
    if n == 0 && config.panels.is_empty() {
        return true;
    }
    let Some((device, skip)) = panel_at(config, n) else {
        return false;
    };
    let model = if device.model != "auto" {
        device.model.clone()
    } else {
        lp_devices::usb::present_model(&device.beside, skip)
            .map_or(String::new(), |found| found.id.to_string())
    };
    !model.is_empty() && written.get("model") == Some(&Value::Str(model))
}

/// _name_clip: the standby clip just written named as what panel `n` plays in the video mode:
/// in [device] video for the first, in its own [[panels]] video for another.
fn name_clip(state: &State, n: i64) -> Result<(), String> {
    use lp_py::toml::Toml;
    let clip = crate::start_screen::STANDBY_CLIP;
    if n == 0 {
        let changes = [
            lp_config::edit::Change::Value("video.local_clip".into(), Toml::Str(clip.into())),
            lp_config::edit::Change::Value("video.clip_asked".into(), Toml::Bool(true)),
        ];
        return lp_config::edit::edit_config(&changes, &state.config_file, lp_config::platform())
            .map_err(|why| why.msg);
    }
    let settings = settings_of(state);
    let read = settings.read().map_err(|why| why.message)?;
    let item = |value: Option<&Value>, key: &str| match value {
        Some(Value::Dict(dict)) => dict.get(key).cloned(),
        _ => None,
    };
    let Some(Value::List(mut panels)) = item(item(Some(&read), "config").as_ref(), "panels") else {
        return Err("no panels in the settings".into());
    };
    if let Some(Value::Dict(panel)) = panels.get_mut(n as usize - 1) {
        let mut video = match panel.get("video") {
            Some(Value::Dict(video)) => video.clone(),
            _ => lp_py::Dict::default(),
        };
        video.insert("local_clip".into(), Value::Str(clip.into()));
        video.insert("clip_asked".into(), Value::Bool(true));
        panel.insert("video".into(), Value::Dict(video));
    }
    let mut set = lp_py::Dict::default();
    set.insert("panels".into(), Value::List(panels));
    let mut payload = lp_py::Dict::default();
    payload.insert("set".into(), Value::Dict(set));
    settings
        .write(&Value::Dict(payload))
        .map(drop)
        .map_err(|why| why.message)
}

/// `POST /api/start-screen {"action": "state" | "logo" | "remove-logo" | "clip", "model",
/// "panel", "design"}`: what is on panel `n`, or its boot logo or standby clip written or
/// taken away. The panels' themes are paused first (and stay paused) (_start_screen_action).
fn start_screen_action(state: &State, exchange: &mut Exchange) {
    use crate::start_screen as screen;
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Value::Dict(payload) = payload else {
        return exchange.error(
            "expected {\"action\": \"state\", \"logo\", \"remove-logo\" or \"clip\"}",
            400,
            "",
        );
    };
    let action = match payload.get("action") {
        Some(Value::Str(action))
            if ["state", "logo", "remove-logo", "clip"].contains(&action.as_str()) =>
        {
            action.clone()
        }
        _ => {
            return exchange.error(
                "expected {\"action\": \"state\", \"logo\", \"remove-logo\" or \"clip\"}",
                400,
                "",
            )
        }
    };
    let mut model = None;
    if let Some(asked) = payload.get("model").filter(|asked| asked.truthy()) {
        let id = lp_py::format::str_of(asked);
        match screen::model_of(&id) {
            Some(found) => model = Some(found),
            None => {
                let said = format!("{} is no TURZX USB panel", lp_py::repr(&id));
                return exchange.error(&said, 400, "");
            }
        }
    }
    let design = match payload.get("design").filter(|asked| asked.truthy()) {
        None => lp_render::boot::DEFAULT,
        Some(asked) => {
            let found = match asked {
                Value::Str(name) => screen::design_of(name),
                _ => None,
            };
            match found {
                Some(design) => design,
                None => {
                    let said = format!(
                        "{} is no look of the start screen",
                        lp_py::format::repr_of(asked)
                    );
                    return exchange.error(&said, 400, "");
                }
            }
        }
    };
    let n = match payload.get("panel") {
        None => 0,
        Some(Value::Int(n)) => i64::try_from(n.clone()).unwrap_or(i64::MAX),
        Some(_) => return exchange.error("panel: expected a whole number", 400, ""),
    };
    let config = match lp_config::load_config(&state.config_file, lp_config::platform()) {
        Ok(config) => config,
        Err(why) => return exchange.error(&why.msg, 409, ""),
    };
    let Some((device, skip)) = panel_at(&config, n) else {
        let shown = match payload.get("panel") {
            Some(Value::Int(n)) => n.to_string(),
            _ => n.to_string(),
        };
        return exchange.error(&format!("panel {shown}: there is no such panel"), 400, "");
    };
    // (drawn as the panel's picture stands, on the panel it is for, else the one on the bus,
    // and turned as rotate turns its frames)
    let way = || {
        let shown = model.or_else(|| {
            lp_devices::usb::present_model(&device.beside, skip)
                .and_then(|found| screen::model_of(found.id))
        });
        screen_way(&device, shown)
    };
    let turn = device.rotate;
    // (a model that has not been tried: its owner agreed in the app, told what may happen)
    let untested = matches!(payload.get("untested"), Some(Value::Bool(true)));
    if ["logo", "clip"].contains(&action.as_str())
        && model.is_some()
        && !screen::writes_on(model, untested)
    {
        // (nothing is written to this model: said before the themes are paused for it)
        let mut told = lp_py::Dict::default();
        told.insert("error".into(), Value::Str(screen::writes_off()));
        told.insert("paused".into(), Value::Bool(false));
        return exchange.json(&Value::Dict(told), 409);
    }
    let mut paused = false;
    if let Some(app) = state.controls.upgrade() {
        let _ = app.act("pause", &Value::None); // (the panels are free for this, and stay so)
        paused = true;
    }
    let env = lp_theme::Env {
        fonts_dir: state.home.fonts(),
    };
    let place = screen::Where {
        beside: &device.beside,
        skip,
    };
    let done = match action.as_str() {
        "state" => screen::panel_state(model, &place),
        "logo" => screen::write_logo(&env, model, way(), turn, &place, design, untested),
        "remove-logo" => screen::remove_logo(model, &place),
        _ => screen::write_clip(
            &env,
            device.brightness,
            model,
            way(),
            turn,
            &place,
            design,
            &device.video_range,
            untested,
        )
        .and_then(|written| {
            // the video mode names the clip it plays: the panel's own, where it went there
            if device.video.local_clip.is_empty() && panel_s(&config, n, &written) {
                name_clip(state, n)?;
            }
            Ok(written)
        }),
    };
    match done {
        Ok(mut result) => {
            crate::logs::log(
                crate::logs::Level::Info,
                "libre_panel.editor.server",
                &format!(
                    "start screen: {action} done: {}",
                    lp_py::format::repr_of(&Value::Dict(result.clone()))
                ),
            );
            result.insert("paused".into(), Value::Bool(paused));
            exchange.json(&Value::Dict(result), 200);
        }
        Err(why) => {
            crate::logs::log(
                crate::logs::Level::Warning,
                "libre_panel.editor.server",
                &format!("start screen: {action} failed: {why}"),
            );
            let mut told = lp_py::Dict::default();
            told.insert("error".into(), Value::Str(why));
            told.insert("paused".into(), Value::Bool(paused));
            exchange.json(&Value::Dict(told), 409);
        }
    }
}

/// `GET /api/tray/icon?state=showing&size=32`: the app's icon with the dot for how the panel is
/// doing, as a PNG (branding.logo).
fn tray_icon(state: &State, exchange: &mut Exchange, query: &str) {
    if state.controls.upgrade().is_none() {
        return exchange.error("this editor does not run the panel", 404, "");
    }
    let asked = crate::http::parse_qs_blank(query);
    let first = |key: &str| asked.get(key).and_then(|values| values.first()).cloned();
    let size = first("size").and_then(|size| size.parse::<usize>().ok());
    let size = size.filter(|size| (16..=256).contains(size)).unwrap_or(64);
    let status = first("state").unwrap_or_default();
    let png = lp_render::branding::logo(size, Some(&status))
        .map_err(|why| why.0)
        .and_then(|picture| {
            lp_devices::png::encode_with(&picture, lp_devices::png::Compression::new(6))
                .map_err(|why| why.to_string())
        });
    match png {
        Ok(png) => exchange.send(200, &png, "image/png", ""),
        Err(why) => exchange.error(&why, 500, ""),
    }
}

/// `POST /api/tray {"id": ...}`: an item of the tray's menu chosen; done in the background.
fn tray_action(state: &State, exchange: &mut Exchange) {
    let Some(payload) = exchange.read_json(MAX_JSON) else {
        return;
    };
    let Some(app) = state.controls.upgrade() else {
        return exchange.error("this editor does not run the panel", 404, "");
    };
    match payload {
        Value::Dict(payload) => match payload.get("id") {
            Some(Value::Str(id)) => {
                crate::tray::act(app, id.clone());
                exchange.json(&Value::Dict(Dict::default()), 200);
            }
            _ => exchange.error("expected {\"id\": ...}", 400, ""),
        },
        _ => exchange.error("expected {\"id\": ...}", 400, ""),
    }
}

/// _serve: answer a request: only to a name of this server and only with the token, but for
/// the app's own files. The token is asked for first, also for a path that is no route: only
/// those who may use the server learn what is there.
fn serve(state: &State, token: &str, hosts: &[String; 2], exchange: &mut Exchange) {
    // only the names this server listens under are answered (a web page that reaches it
    // through a name of its own gets nothing), and a browser's request only from a page of
    // the app itself
    let host = exchange.header("Host").unwrap_or("").to_string();
    if !hosts.contains(&host) {
        return exchange.error("forbidden host", 403, "");
    }
    if let Some(origin) = exchange.header("Origin") {
        if !hosts.iter().any(|host| origin == format!("http://{host}")) {
            return exchange.error("forbidden origin", 403, "");
        }
    }
    let url = urlparse(&exchange.target);
    let found = ROUTES.iter().find_map(|route| {
        (route.method == exchange.method).then_some(())?;
        Some((route, matched(&parts_of(route.template), &url.path)?))
    });
    let open = found
        .as_ref()
        .is_some_and(|(route, _)| route.public || route.notice);
    if !open {
        let mut given = exchange.header(access::HEADER).map(str::to_string);
        if given.is_none() && found.as_ref().is_some_and(|(route, _)| route.picture) {
            let query = crate::http::parse_qs(&url.query);
            given = Some(crate::http::first(&query, access::NAME).to_string());
        }
        if !access::matches(given.as_deref(), token) {
            let said = t(
                "Access token missing or wrong. Open Libre Panel from its window or its \
                          tray icon, or with the address that libre-panel editor prints.",
            );
            return exchange.error(&said, 403, "token");
        }
    }
    let Some((route, names)) = found else {
        return not_found(exchange);
    };
    if !open {
        // a page of this run of the app asks
        if let Ok(mut last) = state.last_request.lock() {
            *last = Some(state.began.elapsed().as_secs_f64());
        }
    }
    (route.handle)(state, exchange, &names, &url);
    exchange.discard_body(); // (a route that answers without asking for its body)
}

/// A request's connection kept from the programs this process starts while answering it, as
/// Python's sockets are (PEP 446): Windows hands a new process every handle that may be
/// inherited, and the plugin host, started inside the first request that needs it, would hold
/// the connection open after the answer, the browser waiting for its end. (Linux: Rust takes
/// it with SOCK_CLOEXEC already.)
fn own_socket(stream: &TcpStream) {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT};
        // SAFETY: the stream's own socket, a handle while the stream lives.
        let done = unsafe {
            SetHandleInformation(stream.as_raw_socket() as HANDLE, HANDLE_FLAG_INHERIT, 0)
        };
        if done == 0 {
            let why = std::io::Error::last_os_error();
            trace(|| format!("a connection's socket stays inheritable: {why}"));
        }
    }
    #[cfg(not(windows))]
    let _ = stream;
}

/// What the server does with a request, on the standard error, where
/// LIBRE_PANEL_PLUGIN_TRACE is set (the tests set it: where a request is not answered in a
/// test, its output shows how far the server got).
fn trace(what: impl FnOnce() -> String) {
    if std::env::var_os("LIBRE_PANEL_PLUGIN_TRACE").is_some_and(|v| !v.is_empty()) {
        eprintln!("libre-panel: server: {}", what());
    }
}

fn handle(stream: TcpStream, state: &State, token: &str, hosts: &[String; 2]) {
    let began = Instant::now();
    let _ = stream.set_nonblocking(false);
    let software = format!("LibrePanelEditor/{}", lp_py::VERSION);
    let Some(mut exchange) = Exchange::read(stream, &software) else {
        trace(|| {
            format!(
                "a request not read ({:.1} s)",
                began.elapsed().as_secs_f64()
            )
        });
        return;
    };
    let asked = format!(
        "{} {}",
        exchange.method,
        exchange.target.split('?').next().unwrap_or("")
    );
    trace(|| format!("{asked}: read in {:.1} s", began.elapsed().as_secs_f64()));
    match exchange.method.as_str() {
        "GET" | "POST" => {
            // (a request that fails where nothing foresaw it is answered with why, and logged:
            // the other requests and the app go on)
            let served = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                serve(state, token, hosts, &mut exchange)
            }));
            match served {
                Err(panicked) => {
                    let why = panicked
                        .downcast_ref::<&str>()
                        .map(|why| why.to_string())
                        .or_else(|| panicked.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "an unexpected failure".into());
                    if exchange.answered.is_none() {
                        failed(&mut exchange, &format!("{asked}: {why}"));
                    } else {
                        say(&format!("editor: request failed: {asked}: {why}"));
                    }
                }
                // (a route that came back without an answer, where Python's leaves the
                // request unanswered too: whoever still waits for one is told so, rather
                // than left with a connection closed without a word)
                Ok(()) if exchange.answered.is_none() && !exchange.client_gone() => {
                    failed(&mut exchange, &format!("{asked}: no answer was made"));
                }
                Ok(()) => {}
            }
        }
        other => {
            let said = format!("Unsupported method ({})", lp_py::repr(other));
            exchange.send_error(501, Some(&said), None);
        }
    }
    let status = exchange.answered;
    trace(|| {
        format!(
            "{asked}: answered {status:?} in {:.1} s",
            began.elapsed().as_secs_f64()
        )
    });
    drop(exchange);
    trace(|| format!("{asked}: closed in {:.1} s", began.elapsed().as_secs_f64()));
}

/// The app's server: made (its port taken), then serving on a thread of its own until it
/// is shut down.
pub struct EditorServer {
    pub port: u16,
    /// what a request must carry (access.rs); made with the server
    pub token: String,
    pub state: Arc<State>,
    listener: Option<TcpListener>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EditorServer {
    /// make_server: the server on `port` (0: any free one), not yet serving. Its token is
    /// new, unless given.
    pub fn make(
        port: u16,
        home: Home,
        config_file: PathBuf,
        controls: Weak<BackgroundApp>,
        token: Option<String>,
    ) -> std::io::Result<EditorServer> {
        let listener = bind_alone(port)?;
        let token = match token {
            Some(token) => token,
            None => access::new_token()?,
        };
        let news = crate::news::News::new(&config_file);
        let updates = crate::updates::Updates::new(&config_file);
        let colours = crate::colours::ColourCheck::new(config_file.clone(), controls.clone());
        let port = listener.local_addr()?.port();
        Ok(EditorServer {
            port,
            token,
            state: Arc::new(State {
                port,
                home,
                config_file,
                controls,
                began: Instant::now(),
                last_request: Mutex::new(None),
                live: Mutex::new(None),
                restart: Arc::default(),
                experiment: Mutex::new(None),
                news,
                updates,
                install: crate::install::Install::new(),
                previews: crate::previews::Previews::default(),
                start_screen: crate::start_screen::Kept::default(),
                colours,
                doctor: crate::doctor::Session::default(),
                community: crate::community::Community::default(),
                load: Mutex::new(None),
            }),
            listener: Some(listener),
            stop: Arc::default(),
            thread: None,
        })
    }

    /// The server on `port`, or on any free one where that is taken.
    pub fn make_near(
        port: u16,
        home: &Home,
        config_file: &Path,
        controls: &Weak<BackgroundApp>,
    ) -> std::io::Result<EditorServer> {
        let make = |port| {
            EditorServer::make(
                port,
                home.clone(),
                config_file.to_path_buf(),
                controls.clone(),
                None,
            )
        };
        make(port).or_else(|_| make(0))
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// `url` with the token: the way into the app for the person who started Libre Panel (a
    /// terminal may show it; a log never does).
    pub fn address(&self) -> String {
        access::with_token(&self.url(), Some(&self.token))
    }

    /// serve_forever, on a thread of the server's own.
    pub fn serve(&mut self) -> std::io::Result<()> {
        let Some(listener) = self.listener.take() else {
            return Ok(());
        };
        listener.set_nonblocking(true)?;
        let (state, token, stop) = (
            Arc::clone(&self.state),
            self.token.clone(),
            Arc::clone(&self.stop),
        );
        let hosts = [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ];
        let thread = std::thread::Builder::new().name("editor".into());
        self.thread = Some(thread.spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        own_socket(&stream);
                        let (state, token, hosts) =
                            (Arc::clone(&state), token.clone(), hosts.clone());
                        let request = std::thread::Builder::new().name("editor-request".into());
                        let _ = request.spawn(move || handle(stream, &state, &token, &hosts));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(15)),
                }
            }
        })?);
        Ok(())
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        // (the app ends: a panel showing the colour check's picture shows its theme)
        self.state.colours.close();
    }
}

/// `libre-panel editor`: the server until `stop` is set; its address, with the token, on
/// the standard output.
pub fn serve_until(
    port: u16,
    home: &Home,
    config_file: &Path,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut server = EditorServer::make_near(port, home, config_file, &Weak::new())
        .map_err(|why| format!("the app's server did not start: {why}"))?;
    println!(
        "Libre Panel theme editor running at {}  (Ctrl+C to stop)",
        server.address()
    );
    (server.serve()).map_err(|why| format!("the app's server did not start: {why}"))?;
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
    server.shutdown();
    say("the app's server stopped");
    Ok(())
}

/// The server's port on this computer's own address, this server's alone: on Windows another
/// program's socket with SO_REUSEADDR could otherwise be bound to it too and take requests,
/// the token with them (SO_EXCLUSIVEADDRUSE, as editor/server.py held it); elsewhere as std
/// binds it (a port in use is refused).
fn bind_alone(port: u16) -> std::io::Result<TcpListener> {
    #[cfg(windows)]
    {
        use std::os::windows::io::FromRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            bind, closesocket, listen, setsockopt, WSAGetLastError, WSASocketW, WSAStartup,
            AF_INET, INVALID_SOCKET, IN_ADDR, IN_ADDR_0, IPPROTO_TCP, SOCKADDR, SOCKADDR_IN,
            SOCK_STREAM, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, WSADATA, WSA_FLAG_NO_HANDLE_INHERIT,
            WSA_FLAG_OVERLAPPED,
        };
        let failed = || std::io::Error::from_raw_os_error(unsafe { WSAGetLastError() });
        // SAFETY: Winsock started (counted: as often as std starts it), a socket of this
        // call's own, its address and option given as the calls take them; closed where it
        // is not handed to the listener.
        unsafe {
            let mut data: WSADATA = std::mem::zeroed();
            let started = WSAStartup(0x0202, &mut data);
            if started != 0 {
                return Err(std::io::Error::from_raw_os_error(started));
            }
            let flags = WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT;
            let socket = WSASocketW(
                i32::from(AF_INET),
                SOCK_STREAM,
                IPPROTO_TCP,
                std::ptr::null(),
                0,
                flags,
            );
            if socket == INVALID_SOCKET {
                return Err(failed());
            }
            let on: i32 = 1;
            let address = SOCKADDR_IN {
                sin_family: AF_INET,
                sin_port: port.to_be(),
                sin_addr: IN_ADDR {
                    S_un: IN_ADDR_0 {
                        S_addr: u32::from(Ipv4Addr::LOCALHOST).to_be(),
                    },
                },
                sin_zero: [0; 8],
            };
            let size = std::mem::size_of::<SOCKADDR_IN>() as i32;
            let option = (&on as *const i32).cast::<u8>();
            if setsockopt(socket, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, option, 4) != 0
                || bind(
                    socket,
                    (&address as *const SOCKADDR_IN).cast::<SOCKADDR>(),
                    size,
                ) != 0
                || listen(socket, 128) != 0
            {
                let why = failed();
                closesocket(socket);
                return Err(why);
            }
            Ok(TcpListener::from_raw_socket(socket as u64))
        }
    }
    #[cfg(not(windows))]
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_takes_what_its_pattern_takes() {
        let of = |template: &'static str, path: &str| {
            matched(&parts_of(template), path).map(|found| found.join("|"))
        };
        assert_eq!(of("/", "/").as_deref(), Some(""));
        assert_eq!(of("/", "/x"), None);
        assert_eq!(of("/app/{name*}", "/app/").as_deref(), Some(""));
        assert_eq!(of("/app/{name*}", "/app/a/b.js").as_deref(), Some("a/b.js"));
        assert_eq!(of("/app/{name*}", "/app"), None);
        assert_eq!(
            of(
                "/api/themes/{theme}/assets/{rel+}",
                "/api/themes/a/assets/b/c"
            )
            .as_deref(),
            Some("a|b/c")
        );
        assert_eq!(
            of("/api/themes/{theme}/assets/{rel+}", "/api/themes/a/assets/"),
            None
        );
        assert_eq!(
            of("/api/themes/{theme}/sizes", "/api/themes/a/b/sizes"),
            None
        );
        assert_eq!(
            of("/api/themes/{theme+}", "/api/themes/a/b").as_deref(),
            Some("a/b")
        );
        assert_eq!(
            of("/api/plugins/{page}/{rest*}", "/api/plugins/p/").as_deref(),
            Some("p|")
        );
        assert!(app_path("views/design/main.js") && app_path("a/b/c/d/e.js"));
        // (a file added to a theme: one name in its assets folder, never a path)
        assert!(asset_name("logo.png") && asset_name("A_b-c.2.mp4") && asset_name(&"x".repeat(81)));
        for name in [
            "",
            ".png",
            "-a.png",
            "a/b.png",
            "a b.png",
            "ä.png",
            "..",
            &"x".repeat(82),
        ] {
            assert!(!asset_name(name), "{name}");
        }
        assert_eq!(
            of("/api/themes/{theme}/assets", "/api/themes/a/assets").as_deref(),
            Some("a")
        );
        assert!(
            !app_path("a/b/c/d/e/f.js")
                && !app_path(".hidden")
                && !app_path("a//b")
                && !app_path("")
        );
        assert_eq!(
            (
                suffix("a/b.tar.GZ"),
                suffix(".x"),
                suffix("a."),
                suffix("a.b/c")
            ),
            (".GZ", "", "", "")
        );
    }

    #[test]
    fn the_port_is_this_servers_alone() {
        let held = bind_alone(0).unwrap();
        let port = held.local_addr().unwrap().port();
        // (another bind of the port is refused; on Windows even with SO_REUSEADDR)
        assert!(bind_alone(port).is_err());
        #[cfg(windows)]
        {
            use windows_sys::Win32::Networking::WinSock::{
                bind, closesocket, setsockopt, socket, AF_INET, IN_ADDR, IN_ADDR_0, IPPROTO_TCP,
                SOCKADDR, SOCKADDR_IN, SOCK_STREAM, SOL_SOCKET, SO_REUSEADDR,
            };
            // SAFETY: a socket of the test's own, closed at its end.
            unsafe {
                let other = socket(i32::from(AF_INET), SOCK_STREAM, IPPROTO_TCP);
                let on: i32 = 1;
                setsockopt(
                    other,
                    SOL_SOCKET,
                    SO_REUSEADDR,
                    (&on as *const i32).cast(),
                    4,
                );
                let address = SOCKADDR_IN {
                    sin_family: AF_INET,
                    sin_port: port.to_be(),
                    sin_addr: IN_ADDR {
                        S_un: IN_ADDR_0 {
                            S_addr: u32::from(Ipv4Addr::LOCALHOST).to_be(),
                        },
                    },
                    sin_zero: [0; 8],
                };
                let size = std::mem::size_of::<SOCKADDR_IN>() as i32;
                let bound = bind(
                    other,
                    (&address as *const SOCKADDR_IN).cast::<SOCKADDR>(),
                    size,
                );
                closesocket(other);
                assert_ne!(bound, 0, "another socket took the port");
            }
        }
        // the server answers on it
        let mut asked = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let (mut answering, _) = held.accept().unwrap();
        use std::io::{Read, Write};
        asked.write_all(b"x").unwrap();
        let mut got = [0u8; 1];
        answering.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"x");
    }
}

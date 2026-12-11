//! nostalRE for the Steam Deck: one process runs rAthena's three servers and the game, as the iOS app does
//! (ios/host/src/main.rs, which this follows step by step).
//!
//! Each server is an ELF shared object (deck/servers/build-servers.sh) with its own hidden copy of rAthena's
//! globals, run here on its own thread; the game (nostalRE's client) runs on the main thread with the handheld
//! profile on (deck/patches/0001: the iOS UI, touch HUD, console scheme), so the Deck plays exactly as the phone.
//!
//! Folders (XDG):
//! - the game folder: `$NOSTALRE_GAME`, else `~/nostalre/game` (data.grf, official_data.grf, System/, BGM/,
//!   DATA.INI, data/)
//! - `$XDG_DATA_HOME/nostalRE/` (~/.local/share/nostalRE): the working directory of servers and game, as iOS's
//!   `Library/Application Support/nostalRE`: config.json, host-state.json, `conf`, `db`, `npc` (links into the
//!   install's read-only `server/`), `save/ragnarok.db` (the save: the same `player` account as iOS, so a database
//!   copied from the phone plays here), `log/` (rAthena's own logs), `logs/` (client.log, the servers' logs,
//!   stdio.log; the last launch's as *.prev.log), `env.txt` (optional KEY=VALUE lines), `solo.json` (optional)
//! - the install (`~/nostalre/app`): bin/nostalre-deck, bin/hud/ (the iOS HUD's art), lib/*.so, server/
//!
//! `nostalre-deck export [file]` / `nostalre-deck import <file>`: the save out and in (save.rs).

use std::ffi::{CString, c_char, c_int};
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;

// the iOS host's portable modules, used as they are
#[path = "../../../ios/host/src/account.rs"]
mod account;
#[path = "../../../ios/host/src/chars.rs"]
mod chars;
#[path = "../../../ios/host/src/compare.rs"]
mod compare;
// mH-3: the gear sets, per character, in the save's database
#[path = "../../../ios/host/src/loadouts.rs"]
mod loadouts;
#[path = "../../../ios/host/src/query.rs"]
mod query;
// d28: Settings → Save data (export to ~/nostalRE-saves, import the newest save there)
#[path = "../../../ios/host/src/save_data.rs"]
mod save_data;
#[path = "../../../ios/host/src/cloud_save.rs"]
mod cloud_save;
#[path = "../../../ios/host/src/device.rs"]
mod device;
#[path = "../../../ios/host/src/walk.rs"]
mod walk;

mod keyboard;
mod lifecycle;
mod pad;
mod save;

unsafe extern "C" {
    fn nostalre_login_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_char_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_map_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_login_running() -> c_int;
    fn nostalre_char_running() -> c_int;
    fn nostalre_map_running() -> c_int;
}

type ServerMain = unsafe extern "C" fn(c_int, *mut *mut c_char, *const c_char) -> c_int;
type ServerRunning = unsafe extern "C" fn() -> c_int;

struct Server {
    name: &'static str,
    port: u16,
    main: ServerMain,
    running: ServerRunning,
    timeout: Duration,
}

const SERVERS: [Server; 3] = [
    Server {
        name: "login-server",
        port: 6900,
        main: nostalre_login_main,
        running: nostalre_login_running,
        timeout: Duration::from_secs(60),
    },
    Server {
        name: "char-server",
        port: 6121,
        main: nostalre_char_main,
        running: nostalre_char_running,
        timeout: Duration::from_secs(60),
    },
    Server {
        name: "map-server",
        port: 5121,
        main: nostalre_map_main,
        running: nostalre_map_running,
        timeout: Duration::from_secs(600),
    },
];

/// rAthena's thread stack (its script engine and pathfinding recurse): as on iOS
const SERVER_STACK: usize = 16 << 20;

/// The Deck's screen
const SCREEN: (f64, f64) = (1280.0, 800.0);
/// Screen pixels per iPhone point (7" 1280x800 is 216 ppi, an iPhone point 1/153"; the OLED Deck 1.33): touch
/// targets the size they are on the phone (platform::set_pixels_per_point)
const PIXELS_PER_POINT: f32 = 1.35;
/// The UI units the HUD wants at least (ios/host/src/screen.rs MIN_UNITS)
const MIN_UNITS: (f64, f64) = (1100.0, 580.0);
/// The desktop build's UI scale steps (graphic_options.rs UI_SCALE_OPTIONS off iOS); 100% at 1280x800 draws a
/// unit 0.117 mm, as 225% does on a 6.9" iPhone
const STEPS: [f64; 6] = [75.0, 100.0, 125.0, 150.0, 175.0, 200.0];

pub(crate) struct Dirs {
    pub install: PathBuf,
    pub game: PathBuf,
    pub logs: PathBuf,
    pub support: PathBuf,
    pub save: PathBuf,
}

fn main() {
    let dirs = dirs();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("export") => std::process::exit(save::export(&dirs, args.get(1).map(PathBuf::from))),
        Some("import") => std::process::exit(save::import(&dirs, args.get(1).map(PathBuf::from))),
        Some("--help" | "-h") => {
            println!("nostalre-deck [export [file] | import <file>]");
            return;
        }
        _ => {}
    }
    let _ = fs::create_dir_all(&dirs.logs);
    rotate_logs(&dirs.logs);
    if std::env::var_os("NOSTALRE_STDIO").is_none() {
        redirect_stdio(&dirs.logs.join("stdio.log"));
    }
    init_logging(&dirs.logs.join("client.log"));
    install_panic_hook();
    tracing::info!(
        "nostalRE Deck host {} starting; install {}, game {}, support {}",
        env!("CARGO_PKG_VERSION"),
        dirs.install.display(),
        dirs.game.display(),
        dirs.support.display()
    );

    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    // SIGTERM/SIGINT/SIGHUP (Steam's "Exit game", a logout) go to lifecycle's thread, which saves first: blocked
    // here, before any thread starts, so every thread inherits the mask
    lifecycle::block_signals();

    load_env_file(&dirs.support.join("env.txt"));
    if let Err(e) = stage(&dirs) {
        tracing::error!("staging the save folder failed: {e}");
    }
    // SAFETY: no other thread runs yet
    unsafe {
        std::env::set_var("RA_KEEP_CWD", "1");
        std::env::set_var("RA_SQLITE_DIR", &dirs.save);
        if std::env::var_os("NOSTALRE_TOUCH_CONTROLS").is_none() {
            std::env::set_var("NOSTALRE_TOUCH_CONTROLS", "1");
        }
    }
    if let Err(e) = std::env::set_current_dir(&dirs.support) {
        tracing::error!("cannot enter {}: {e}", dirs.support.display());
    }
    // d28: a save the player confirmed importing goes in before anything opens the database
    save_data::apply_pending(&dirs.save);
    // d28: Settings → Save data: exports to ~/nostalRE-saves; Import takes the newest save there (d31: set up before
    // the cloud save's launch check, which copies the save as Export does)
    save_data::init(dirs.save.clone(), saves_dir(), "~/nostalRE-saves".to_string(), pick_newest, lifecycle::save_and_quit, None);
    // d31: the cloud save (when it is on): the cloud's newer save in, or this one up, before the servers start
    cloud_save::init(dirs.support.clone(), dirs.save.clone(), saves_dir(), "Deck", lifecycle::save_and_quit);
    cloud_save::check_local_save();
    cloud_save::at_launch();
    // the handheld profile: iOS's UI (NOSTALRE_HANDHELD=0: the desktop UI, for comparing)
    // kbm: else config.json's classic_interface (Classic: the desktop UI). No mouse & keyboard mode here: the Deck's
    // mouse is its touchscreen or trackpad, a finger as before
    let handheld = nostalre_client::interface_handheld(&dirs.support.join("config.json"));
    nostalre_client::platform::set_handheld(handheld);
    nostalre_client::platform::set_pixels_per_point(
        std::env::var("NOSTALRE_PIXELS_PER_POINT").ok().and_then(|v| v.parse().ok()).unwrap_or(PIXELS_PER_POINT),
    );
    tracing::info!("handheld profile: {handheld}");

    let player = match account::ensure(&dirs.save.join("ragnarok.db")) {
        Ok(account) => {
            tracing::info!(
                "player account '{}' (id {}, group {}){}",
                account.name,
                account.id,
                account.group,
                if account.created { ", created now" } else { "" }
            );
            Some(account)
        }
        Err(e) => {
            tracing::error!("the player account: {e}");
            None
        }
    };
    let state_path = dirs.support.join("host-state.json");
    let mut state: serde_json::Value = fs::read_to_string(&state_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));

    // the automatic login, as iOS: solo.json when there is one, else the player's account; NOSTALRE_NO_SOLO=1
    // (env.txt) shows the login screen instead
    let solo_file = fs::read_to_string(dirs.support.join("solo.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let no_solo = std::env::var("NOSTALRE_NO_SOLO").is_ok_and(|v| v == "1");
    let auto_login = !no_solo && (solo_file.is_some() || player.is_some());
    let first_character = match &player {
        Some(p) if !no_solo
            && solo_file.is_none()
            && state.get("first_character").is_none()
            && std::env::var("NOSTALRE_DEFAULT_CHAR").is_ok_and(|v| v == "1") =>
        {
            match account::character_count(&dirs.save.join("ragnarok.db"), p.id) {
                Ok(0) => true,
                Ok(_) => false,
                Err(e) => {
                    tracing::error!("counting the player's characters: {e}");
                    false
                }
            }
        }
        _ => false,
    };

    let mut ready = false;
    if std::env::var_os("NOSTALRE_NO_SERVERS").is_none() {
        let logs = dirs.logs.clone();
        let support = dirs.support.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("servers".into())
            .spawn(move || {
                let ready = start_servers(&support, &logs);
                let _ = ready_tx.send(ready);
            })
            .expect("the servers' supervisor thread");
        lifecycle::install();
        if auto_login {
            let started = Instant::now();
            match ready_rx.recv_timeout(SOLO_WAIT) {
                Ok(r) => {
                    ready = r;
                    tracing::info!(
                        "servers ready: {ready} after {:.1}s, starting the game",
                        started.elapsed().as_secs_f32()
                    )
                }
                Err(_) => tracing::warn!("servers not ready in {SOLO_WAIT:?}: starting the game anyway"),
            }
        }
    } else {
        tracing::warn!("NOSTALRE_NO_SERVERS set: the in-process servers are not started");
    }

    let mut enter_char = None;
    if first_character && ready && let Some(p) = &player {
        let name = std::env::var("NOSTALRE_CHAR_NAME").unwrap_or_else(|_| capitalized(&p.name));
        let started = Instant::now();
        match chars::create(&p.name, &p.password, &name) {
            Ok(char_id) => {
                tracing::info!(
                    "first character '{name}' (char {char_id}) made through the char server in {:.2}s",
                    started.elapsed().as_secs_f32()
                );
                state["first_character"] = serde_json::json!(char_id);
                enter_char = Some(char_id);
            }
            Err(e) => tracing::error!("making the first character '{name}': {e}"),
        }
    }

    let solo = if no_solo {
        None
    } else if let Some(solo) = solo_file {
        tracing::info!("solo.json: logging in and entering the game directly");
        Some(solo)
    } else {
        player.as_ref().map(|p| {
            serde_json::json!({ "username": p.name, "password": p.password, "char_id": enter_char })
        })
    };
    if let Err(e) = write_config(&dirs, solo, &mut state) {
        tracing::error!("writing config.json failed: {e}");
    }
    if let Ok(text) = serde_json::to_string_pretty(&state) {
        let _ = fs::write(&state_path, text);
    }

    tracing::info!("starting the game");
    // Exit Game: save, stop the servers, end the process (as iOS)
    nostalre_client::set_exit_hook(lifecycle::save_and_quit);
    // pA2: a save when the window loses focus
    nostalre_client::set_focus_lost_hook(lifecycle::save_on_focus_lost);
    // d26: gear comparison: the map server's hypothetical equip
    nostalre_client::set_compare_hook(compare::hook());
    nostalre_client::set_loadout_hooks(loadouts::hooks(dirs.save.join("ragnarok.db")));
    // d27: the target's matchup, the stat preview
    nostalre_client::set_query_hooks(query::hooks());
    nostalre_client::set_save_hooks(save_data::hooks());
    device::init();
    // d31: Settings › Gameplay › Cloud save; the save may change from here on
    nostalre_client::set_cloud_hooks(cloud_save::hooks());
    // d36: the move lab's direction walk (used only with NOSTALRE_MOVE_PROTO=1)
    nostalre_client::set_walk_dir_hook(walk::hook);
    cloud_save::session_started();
    // rs: Play online: the servers here always run (started above); on a remote server the cloud save pauses
    nostalre_client::set_remote_hooks(nostalre_client::RemoteHooks {
        changed: cloud_save::set_remote,
        local_servers: || nostalre_client::LocalServers::Up,
        start_local: || {},
    });
    // d29: photo mode's photos into ~/Pictures/nostalRE
    nostalre_client::set_photo_hook(save_photo);
    // controllers (gilrs: Steam Input's virtual pad) and their rumble
    nostalre_client::set_pad_source(pad::poll);
    nostalre_client::set_haptics(pad::rumble);
    // d30: the Deck's controls are a controller: the game starts in controller mode (a finger still switches)
    nostalre_client::set_start_in_controller_mode();
    pad::log_launch_context();
    // where iOS shows its keyboard: Steam's
    nostalre_client::platform::set_keyboard_hook(keyboard::changed);
    nostalre_client::run(EventLoop::new().expect("winit event loop"));
    tracing::info!("the game ended");
    // the window closed (or the event loop ended): the same save and stop as Exit Game, waited for here
    lifecycle::save_and_stop("window closed");
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn dirs() -> Dirs {
    let install = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"));
    let support = std::env::var_os("NOSTALRE_SUPPORT").map(PathBuf::from).unwrap_or_else(|| data_home.join("nostalRE"));
    let game = std::env::var_os("NOSTALRE_GAME").map(PathBuf::from).unwrap_or_else(|| home().join("nostalre/game"));
    Dirs {
        install,
        game,
        logs: support.join("logs"),
        save: support.join("save"),
        support,
    }
}

fn rotate_logs(logs: &Path) {
    let Ok(entries) = fs::read_dir(logs) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".log")
            && !stem.ends_with(".prev")
        {
            let _ = fs::rename(&path, logs.join(format!("{stem}.prev.log")));
        }
    }
}

fn redirect_stdio(path: &Path) {
    use std::os::fd::AsRawFd;
    if let Ok(file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        unsafe {
            libc::dup2(file.as_raw_fd(), 1);
            libc::dup2(file.as_raw_fd(), 2);
        }
    }
}

fn init_logging(path: &Path) {
    let Ok(file) = fs::File::create(path) else { return };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,winit=error,wgpu_core=warn,wgpu_hal=warn,naga=warn")),
        )
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init()
        .ok();
}

fn install_panic_hook() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        report(info);
    }));
}

fn load_env_file(path: &Path) {
    let Ok(text) = fs::read_to_string(path) else { return };
    for (key, value) in text.lines().filter_map(|line| line.trim().split_once('=')) {
        if key.trim().starts_with('#') {
            continue;
        }
        tracing::info!("env.txt: {}={}", key.trim(), value.trim());
        // SAFETY: before any thread of ours starts
        unsafe { std::env::set_var(key.trim(), value.trim()) };
    }
}

/// The servers' working directory: conf/db/npc linked into the install (made again each launch), a writable
/// database copied once, rAthena's log folder
fn stage(dirs: &Dirs) -> std::io::Result<()> {
    fs::create_dir_all(&dirs.support)?;
    fs::create_dir_all(&dirs.save)?;
    fs::create_dir_all(dirs.support.join("log"))?;
    let server = dirs.install.join("server");
    for name in ["conf", "db", "npc"] {
        let link = dirs.support.join(name);
        if let Ok(meta) = fs::symlink_metadata(&link) {
            if meta.file_type().is_symlink() || meta.is_file() {
                fs::remove_file(&link)?;
            } else {
                fs::remove_dir_all(&link)?;
            }
        }
        std::os::unix::fs::symlink(server.join(name), &link)?;
    }
    let db = dirs.save.join("ragnarok.db");
    if !db.exists() {
        fs::copy(server.join("ragnarok.db"), &db)?;
        tracing::info!("new database {}", db.display());
    }
    Ok(())
}

/// The game folder's archives in the order the game reads them (as iOS and Android)
fn archives(game: &Path) -> Vec<PathBuf> {
    let mut numbered: Vec<(u32, String)> = fs::read_to_string(game.join("DATA.INI"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            Some((key.trim().parse().ok()?, value.trim().to_string()))
        })
        .filter(|(_, name)| !name.is_empty())
        .collect();
    numbered.sort_by_key(|(order, _)| *order);
    let mut names: Vec<String> = numbered.into_iter().map(|(_, name)| name).collect();
    if names.is_empty() {
        names.push("data.grf".into());
    }
    if game.join("official_data.grf").is_file()
        && !names.iter().any(|n| n.eq_ignore_ascii_case("official_data.grf"))
    {
        names.push("official_data.grf".into());
    }
    names.into_iter().map(|name| game.join(name)).collect()
}

/// The UI scale for the Deck's screen, as screen.rs picks one for a phone: the largest step that leaves the HUD
/// its MIN_UNITS
fn default_scale() -> f64 {
    let fits = 100.0 * (SCREEN.0 / MIN_UNITS.0).min(SCREEN.1 / MIN_UNITS.1);
    STEPS.into_iter().filter(|step| *step <= fits).last().unwrap_or(STEPS[0])
}

/// config.json as the iOS host writes it: what the game saved stays; the game files, the local login server, the
/// automatic login, fullscreen 1280x800 and (unless the player chose one) the UI scale are set
fn write_config(dirs: &Dirs, solo: Option<serde_json::Value>, state: &mut serde_json::Value) -> std::io::Result<()> {
    use serde_json::{Value, json};
    let path = dirs.support.join("config.json");
    let mut config: Value = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let archives = archives(&dirs.game);
    for archive in &archives {
        if !archive.is_file() {
            tracing::warn!("{} is missing: copy the kRO client folder into {}", archive.display(), dirs.game.display());
        }
    }
    let map = config.as_object_mut().expect("an object");
    map.insert(
        "grf_paths".into(),
        Value::Array(archives.iter().map(|p| Value::String(p.display().to_string())).collect()),
    );
    map.insert("bgm_path".into(), Value::String(dirs.game.join("BGM").display().to_string()));
    map.insert("install_dir".into(), Value::String(dirs.game.display().to_string()));
    map.insert(
        "data_dir".into(),
        match loose_files(dirs) {
            Some(mirror) => Value::String(mirror.display().to_string()),
            None => Value::Null,
        },
    );
    let windowed = std::env::var("NOSTALRE_WINDOWED").is_ok_and(|v| v == "1");
    map.insert("fullscreen".into(), Value::Bool(!windowed));
    map.insert("screen_width".into(), json!(SCREEN.0 as u32));
    map.insert("screen_height".into(), json!(SCREEN.1 as u32));
    match std::env::var("NOSTALRE_UI_SCALE").ok().and_then(|v| v.parse::<f64>().ok()) {
        Some(forced) => {
            tracing::info!("UI scale: {forced}% (NOSTALRE_UI_SCALE)");
            map.insert("dpi_scale".into(), json!(forced));
        }
        None => {
            // screen.rs apply: the host's default unless the player picked another in Settings
            let scale = default_scale();
            let written = state.get("dpi_scale").and_then(Value::as_f64);
            let current = map.get("dpi_scale").and_then(Value::as_f64);
            let ours = match (current, written) {
                (None, _) => true,
                (Some(c), Some(w)) => c == w,
                (Some(_), None) => false,
            };
            if ours {
                map.insert("dpi_scale".into(), json!(scale));
                state["dpi_scale"] = json!(scale);
                tracing::info!("UI scale: {scale}% (the Deck's default)");
            } else {
                tracing::info!("UI scale: the player's {}% kept", current.unwrap_or_default());
            }
        }
    }
    if std::env::var("NOSTALRE_MUTE").is_ok_and(|v| v == "1") {
        map.insert("bgm_enabled".into(), Value::Bool(false));
        map.insert("sfx_enabled".into(), Value::Bool(false));
        tracing::info!("NOSTALRE_MUTE: music and sound effects off");
    }
    map.insert(
        "login_servers".into(),
        json!([{ "name": "PlayRO", "host": "127.0.0.1", "port": 6900 }]),
    );
    let auto_login = solo.is_some();
    match solo {
        Some(solo) => {
            map.insert("solo".into(), solo);
        }
        None => {
            map.remove("solo");
        }
    }
    let text = serde_json::to_string_pretty(&config).expect("json");
    let mut file = fs::File::create(&path)?;
    file.write_all(text.as_bytes())?;
    tracing::info!("config.json: grf_paths {:?}, automatic login {auto_login}", archives);
    Ok(())
}

/// The game folder's loose data/ files under their decoded names (as iOS's loose_files); d48: then the install's own
/// extra data (`extra-data/data`: the Classic Payon maps, their minimaps and table rows). A name already linked keeps
/// its first file.
fn loose_files(dirs: &Dirs) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = [dirs.game.join("data"), dirs.install.join("extra-data/data")]
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    if roots.is_empty() {
        return None;
    }
    let mirror = dirs.support.join("loose-data");
    let _ = fs::remove_dir_all(&mirror);
    for loose in roots {
        let mut linked = 0;
        let mut stack = vec![loose.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let Ok(relative) = path.strip_prefix(&loose) else { continue };
                let decoded = loose_names::decoded(&relative.to_string_lossy());
                let link = mirror.join(&decoded);
                if let Some(parent) = link.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if std::os::unix::fs::symlink(&path, &link).is_ok() {
                    linked += 1;
                }
            }
        }
        tracing::info!("loose data files: {linked} from {} linked under their decoded names", loose.display());
    }
    Some(mirror)
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

const SOLO_WAIT: Duration = Duration::from_secs(30);
const MAP_CONNECT_WAIT: Duration = Duration::from_secs(120);

/// Each server's main returned (its final save done): login, char, map, as `SERVERS`
pub(crate) static SERVER_ENDED: [std::sync::atomic::AtomicBool; 3] =
    [const { std::sync::atomic::AtomicBool::new(false) }; 3];
/// The servers were started (the shutdown waits on them only then)
pub(crate) static SERVERS_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn start_servers(support: &Path, logs: &Path) -> bool {
    // a port taken (phase 1's separate servers still running) would make rAthena exit() the whole process
    for server in &SERVERS {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, server.port);
        if let Err(e) = TcpListener::bind(addr) {
            tracing::error!(
                "port {} for the {} is taken ({e}): the in-process servers are not started",
                server.port,
                server.name
            );
            return false;
        }
    }
    SERVERS_STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    for (index, server) in SERVERS.iter().enumerate() {
        let started = Instant::now();
        let exe = support.join(server.name);
        let log = logs.join(format!("{}.log", server.name));
        let name = server.name;
        let main = server.main;
        let thread = std::thread::Builder::new()
            .name(server.name.into())
            .stack_size(SERVER_STACK)
            .spawn(move || {
                let arg0 = CString::new(exe.display().to_string()).expect("path");
                let log = CString::new(log.display().to_string()).expect("path");
                let arg0 = arg0.into_raw();
                let argv = Box::leak(Box::new([arg0, std::ptr::null_mut()]));
                let status = unsafe { main(1, argv.as_mut_ptr(), log.as_ptr()) };
                SERVER_ENDED[index].store(true, std::sync::atomic::Ordering::SeqCst);
                // pA4: 0 is a normal stop (the exit, a shutdown)
                if status == 0 {
                    tracing::info!("{name} stopped with status 0");
                } else {
                    tracing::warn!("{name} stopped with status {status}");
                }
            })
            .expect("a server thread");
        tracing::info!("{} started", server.name);
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, server.port);
        loop {
            if TcpStream::connect_timeout(&addr.into(), Duration::from_millis(200)).is_ok() {
                tracing::info!(
                    "{} listens on {} after {:.1}s (main loop running: {})",
                    server.name,
                    server.port,
                    started.elapsed().as_secs_f32(),
                    unsafe { (server.running)() } != 0
                );
                break;
            }
            if thread.is_finished() {
                tracing::error!("{} ended before opening port {}", server.name, server.port);
                return false;
            }
            if started.elapsed() > server.timeout {
                tracing::error!("{} did not open port {} in {:?}", server.name, server.port, server.timeout);
                return false;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    tracing::info!("all three servers listen");
    let started = Instant::now();
    let map_log = logs.join("map-server.log");
    while started.elapsed() < MAP_CONNECT_WAIT {
        if fs::read_to_string(&map_log).is_ok_and(|text| text.contains("connected to char-server")) {
            tracing::info!(
                "map-server connected to char-server {:.1}s after its port opened: servers ready",
                started.elapsed().as_secs_f32()
            );
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    tracing::error!("map-server not connected to char-server in {MAP_CONNECT_WAIT:?}");
    false
}

/// d28: where exports go and imports come from
fn saves_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("nostalRE-saves")
}

/// d28: the Deck's Import save: the newest .db in ~/nostalRE-saves (no file picker in Game Mode)
fn pick_newest() {
    match save_data::newest_in(&saves_dir()) {
        Some(path) => save_data::picked(&path),
        None => save_data::failed("Import: put a save (.db) in ~/nostalRE-saves first."),
    }
}

/// d29: photo mode: ~/Pictures/nostalRE/nostalRE-<date>-<time>.png
fn save_photo(png: Vec<u8>) -> Result<String, String> {
    let dir = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Pictures/nostalRE");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    };
    let path = dir.join(format!("nostalRE-{stamp}.png"));
    fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(format!("~/Pictures/nostalRE/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or("")))
}

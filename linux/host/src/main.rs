//! PlayRO for Linux x86_64 (docs/modern/ai.md): the Steam Deck (SteamOS 3) and Linux PCs, as one AppImage. One
//! process runs rAthena's three servers and the game, as the iOS app, the Mac, Windows and the Deck build
//! (deck/host, which this grew from) do.
//!
//! Each server is an ELF shared object (deck/servers/build-servers.sh) with its own hidden copy of rAthena's globals,
//! run here on its own thread; the game (nostalRE's client) runs on the main thread with the handheld profile on (the
//! iOS UI, touch HUD, console scheme).
//!
//! Two ways to run, picked at launch (`steam_deck`, `game_mode`):
//! - a Steam Deck (DMI Valve Jupiter / Galileo, or Steam's SteamDeck=1) or any gamescope session (Game Mode): as the
//!   Deck build: full screen 1280x800, touch targets at their phone size (1.35 pixels a point), the game starts in
//!   controller mode, a text field opens Steam's on-screen keyboard;
//! - a Linux PC's desktop: as Windows: a 1600x900 window first, the UI scale follows the window, the mouse's left
//!   button is a finger (the touch HUD by mouse).
//!
//! Folders (XDG; the same as the Deck build, so a Deck that played the Deck build keeps its save and settings):
//! - the AppImage (mounted read-only while it runs): usr/bin/PlayRO, usr/bin/hud/ (the iOS HUD's art), usr/lib/*.so,
//!   usr/share/playro/{server (conf, db, npc, the empty ragnarok.db), english/data, extra-data/data}
//! - `$XDG_DATA_HOME/nostalRE/` (~/.local/share/nostalRE, `$NOSTALRE_SUPPORT`): the working directory of servers and
//!   game: config.json, host-state.json, `conf`, `db`, `npc` (links into the AppImage's server/, made again each
//!   launch), `save/ragnarok.db` (the save: the same `player` account as iOS, the Mac, Windows and the Deck, so a
//!   database copied from any of them plays here), `log/` (rAthena's), `logs/` (client.log, the servers' logs,
//!   stdio.log; the last launch's as *.prev.log), `env.txt` (optional KEY=VALUE lines), `solo.json` (optional),
//!   `game-path.txt` (`--game-dir`), `loose-data/`
//! - the game files (data.grf, official_data.grf, System/, BGM/, DATA.INI, data/, DATA-VERSION): game_files.rs
//!
//! `NOSTALRE_SERVER_TEST=1`: the servers alone, no window (linux/build.sh test, in a container): the game files and
//! their version found, the servers started, a character made through them, saved and stopped, PASS or FAIL logged.

use std::ffi::{CString, c_char, c_int};
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;

// the iOS host's portable modules, used as they are (as the Mac, Windows and the Deck do)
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
// Settings → Save data: export to ~/nostalRE-saves, import the newest save there (no file picker in Game Mode)
#[path = "../../../ios/host/src/save_data.rs"]
mod save_data;
// cloud save: off unless <support>/cloud.json turns it on (a friend's copy has none)
#[path = "../../../ios/host/src/cloud_save.rs"]
mod cloud_save;
#[path = "../../../ios/host/src/device.rs"]
mod device;
#[path = "../../../ios/host/src/walk.rs"]
mod walk;
// gd: the shared game-data package's version and where it is found
#[path = "../../../ios/host/src/data_version.rs"]
mod data_version;
mod game_files;
// the Deck build's Linux modules: saving on signals and before sleep, gilrs pads (Steam Input's virtual pad first),
// Steam's on-screen keyboard
#[path = "../../../deck/host/src/keyboard.rs"]
mod keyboard;
#[path = "../../../deck/host/src/lifecycle.rs"]
mod lifecycle;
#[path = "../../../deck/host/src/pad.rs"]
mod pad;
// the Mac's mouse-as-finger (nothing in it is macOS's)
#[path = "../../../mac/host/src/touch.rs"]
mod touch;
mod screen;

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

/// The Mac's and Windows' ports (not iOS's 6900/6121/5121, which a Linux PC's own rAthena may hold; a clash makes
/// rAthena exit() the whole process). The AppImage's conf/import sets them (linux/build.sh).
pub const LOGIN_PORT: u16 = 26900;
pub const CHAR_PORT: u16 = 26121;
pub const MAP_PORT: u16 = 25121;

const SERVERS: [Server; 3] = [
    Server {
        name: "login-server",
        port: LOGIN_PORT,
        main: nostalre_login_main,
        running: nostalre_login_running,
        timeout: Duration::from_secs(60),
    },
    Server {
        name: "char-server",
        port: CHAR_PORT,
        main: nostalre_char_main,
        running: nostalre_char_running,
        timeout: Duration::from_secs(60),
    },
    Server {
        name: "map-server",
        port: MAP_PORT,
        main: nostalre_map_main,
        running: nostalre_map_running,
        timeout: Duration::from_secs(600),
    },
];

/// rAthena's thread stack (its script engine and pathfinding recurse): as on iOS
const SERVER_STACK: usize = 16 << 20;

/// The Deck's screen
const DECK_SCREEN: (f64, f64) = (1280.0, 800.0);
/// Screen pixels per iPhone point on the Deck (7" 1280x800 is 216 ppi, an iPhone point 1/153"): touch targets the
/// size they are on the phone (deck/host)
const DECK_PIXELS_PER_POINT: f32 = 1.35;
/// A PC's first window (logical pixels), as Windows
const WINDOW: (f64, f64) = (1600.0, 900.0);

pub(crate) struct Dirs {
    /// Where usr/share/playro's files are (server/, english/, extra-data/)
    pub install: PathBuf,
    /// The AppImage's root (AppRun, usr/), or the folder above bin/ for a plain install
    pub install_root: PathBuf,
    pub game: PathBuf,
    pub logs: PathBuf,
    pub support: PathBuf,
    pub save: PathBuf,
}

/// How this launch plays (see the module's head)
#[derive(Clone, Copy, Debug)]
struct Mode {
    deck: bool,
    game_mode: bool,
    steam: bool,
}

impl Mode {
    fn detect() -> Mode {
        let env_on = |k: &str| std::env::var(k).is_ok_and(|v| v == "1");
        let dmi = |f: &str| fs::read_to_string(format!("/sys/devices/virtual/dmi/id/{f}")).unwrap_or_default().trim().to_string();
        let deck = match std::env::var("NOSTALRE_DECK").ok().as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => env_on("SteamDeck") || (dmi("sys_vendor") == "Valve" && matches!(dmi("product_name").as_str(), "Jupiter" | "Galileo")),
        };
        let game_mode = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.eq_ignore_ascii_case("gamescope"))
            || std::env::var("GAMESCOPE_WAYLAND_DISPLAY").is_ok_and(|v| !v.is_empty())
            || env_on("SteamGamepadUI");
        let steam = std::env::var("SteamGameId").is_ok_and(|v| !v.is_empty()) || env_on("SteamClientLaunch");
        Mode { deck, game_mode, steam }
    }

    /// Full screen, controller first, Steam's keyboard: the Deck's way
    fn handheld_screen(self) -> bool {
        self.deck || self.game_mode
    }
}

fn main() {
    let mut dirs = dirs();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--game-dir") => {
            let Some(dir) = args.get(1) else {
                eprintln!("usage: PlayRO --game-dir <folder with the game files>");
                std::process::exit(2);
            };
            std::process::exit(if game_files::remember(&dirs.support, Path::new(dir)) { 0 } else { 1 });
        }
        Some("--help" | "-h") => {
            println!(
                "PlayRO {} for Linux\n\n  PlayRO                     play\n  PlayRO --game-dir <folder>  \
                 remember where the game files are (the PlayRO folder from PlayRO-gamedata-g<N>.zip)\n\n\
                 Saves and logs: {}",
                build_name(),
                dirs.support.display()
            );
            return;
        }
        _ => {}
    }
    let server_test = std::env::var("NOSTALRE_SERVER_TEST").is_ok_and(|v| v == "1");
    let _ = fs::create_dir_all(&dirs.logs);
    rotate_logs(&dirs.logs);
    if std::env::var_os("NOSTALRE_STDIO").is_none() && !server_test {
        redirect_stdio(&dirs.logs.join("stdio.log"));
    }
    init_logging(&dirs.logs.join("client.log"));
    install_panic_hook();
    let mode = Mode::detect();
    tracing::info!(
        "PlayRO Linux host {} ({}) starting; AppImage {}, install {}, support {}; {mode:?}",
        build_name(),
        env!("CARGO_PKG_VERSION"),
        std::env::var("APPIMAGE").unwrap_or_else(|_| "-".into()),
        dirs.install.display(),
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
    // gd: the game files (a separate download): found and new enough, or the window says what to download
    let game_ok = game_files::resolve(&mut dirs, &home());
    if server_test {
        tracing::info!("server test: game files {} ({})", if game_ok { "ok" } else { "MISSING or too old" }, dirs.game.display());
    }
    // SAFETY: no other thread runs yet
    unsafe {
        std::env::set_var("RA_KEEP_CWD", "1");
        std::env::set_var("RA_SQLITE_DIR", &dirs.save);
        std::env::set_var("NOSTALRE_LOGIN_PORT", LOGIN_PORT.to_string());
        std::env::set_var("NOSTALRE_CHAR_PORT", CHAR_PORT.to_string());
        if std::env::var_os("NOSTALRE_TOUCH_CONTROLS").is_none() {
            std::env::set_var("NOSTALRE_TOUCH_CONTROLS", "1");
        }
    }
    if let Err(e) = std::env::set_current_dir(&dirs.support) {
        tracing::error!("cannot enter {}: {e}", dirs.support.display());
    }
    // a save the player confirmed importing goes in before anything opens the database
    save_data::apply_pending(&dirs.save);
    // Settings → Save data: exports to ~/nostalRE-saves; Import takes the newest save there
    save_data::init(dirs.save.clone(), saves_dir(), "~/nostalRE-saves".to_string(), pick_newest, lifecycle::save_and_quit, None);
    cloud_save::init(
        dirs.support.clone(),
        dirs.save.clone(),
        saves_dir(),
        if mode.deck { "Deck" } else { "Linux" },
        lifecycle::save_and_quit,
    );
    cloud_save::check_local_save();
    cloud_save::at_launch();
    // the handheld profile: iOS's UI (NOSTALRE_HANDHELD=0: the desktop UI, for comparing)
    // kbm: else Settings › Display › Interface as config.json keeps it (Classic: the desktop UI)
    let handheld = nostalre_client::interface_handheld(&dirs.support.join("config.json"));
    nostalre_client::platform::set_handheld(handheld);
    // kbm: a desktop's mouse and keyboard (Settings › Controls › Mouse & keyboard, Automatic starts in it); not the
    // Deck's way (Game Mode's touchscreen arrives as a mouse there: it stays a finger)
    nostalre_client::platform::set_desktop_input(!mode.handheld_screen());
    let ppp = std::env::var("NOSTALRE_PIXELS_PER_POINT")
        .ok()
        .and_then(|v| v.parse().ok())
        .or(mode.handheld_screen().then_some(DECK_PIXELS_PER_POINT));
    if let Some(ppp) = ppp {
        nostalre_client::platform::set_pixels_per_point(ppp);
    }
    tracing::info!("handheld profile: {handheld}, pixels per point {ppp:?}");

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

    // the automatic login, as the Mac and Windows: solo.json when there is one, else the player's account;
    // NOSTALRE_NO_SOLO=1 (env.txt) shows the login screen instead. A fresh save lands on character select
    let solo_file = fs::read_to_string(dirs.support.join("solo.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let no_solo = std::env::var("NOSTALRE_NO_SOLO").is_ok_and(|v| v == "1");
    let auto_login = !no_solo && (solo_file.is_some() || player.is_some());

    lifecycle::install();
    if server_test {
        let started = Instant::now();
        let ready = start_servers(&dirs.support, &dirs.logs);
        tracing::info!("server test: ready {ready} after {:.1}s", started.elapsed().as_secs_f32());
        let mut made = None;
        if ready && let Some(p) = &player {
            let name = std::env::var("NOSTALRE_CHAR_NAME").unwrap_or_else(|_| "Linuxtest".into());
            match chars::create(&p.name, &p.password, &name) {
                Ok(id) => {
                    tracing::info!("server test: character '{name}' (char {id}) made through login + char server");
                    made = Some(id);
                }
                Err(e) => tracing::error!("server test: making character '{name}': {e}"),
            }
            std::thread::sleep(Duration::from_secs(3));
        }
        lifecycle::save_and_stop("server test");
        let ended = SERVER_ENDED.iter().filter(|e| e.load(std::sync::atomic::Ordering::SeqCst)).count();
        tracing::info!(
            "server test: {} ({ended} of 3 servers stopped, game files {}, {:.1}s)",
            if game_ok && ready && ended == 3 && made.is_some() { "PASS" } else { "FAIL" },
            if game_ok { "ok" } else { "missing or too old" },
            started.elapsed().as_secs_f32()
        );
        lifecycle::end_process();
    }
    if !game_ok {
        // the window shows the "Game files needed" / "too old" sheet (game_files.rs) and Quit: nothing to serve
        tracing::warn!("no usable game files: the servers are not started");
    } else if std::env::var_os("NOSTALRE_NO_SERVERS").is_none() {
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
        if auto_login {
            let started = Instant::now();
            match ready_rx.recv_timeout(SOLO_WAIT) {
                Ok(ready) => tracing::info!(
                    "servers ready: {ready} after {:.1}s, starting the game",
                    started.elapsed().as_secs_f32()
                ),
                Err(_) => tracing::warn!("servers not ready in {SOLO_WAIT:?}: starting the game anyway"),
            }
        }
    } else {
        tracing::warn!("NOSTALRE_NO_SERVERS set: the in-process servers are not started");
    }

    let solo = if no_solo || !game_ok {
        None
    } else if let Some(solo) = solo_file {
        tracing::info!("solo.json: logging in and entering the game directly");
        Some(solo)
    } else {
        player.as_ref().map(|p| serde_json::json!({ "username": p.name, "password": p.password, "char_id": null }))
    };
    if let Err(e) = write_config(&dirs, game_ok, mode, solo, &mut state) {
        tracing::error!("writing config.json failed: {e}");
    }
    if let Ok(text) = serde_json::to_string_pretty(&state) {
        let _ = fs::write(&state_path, text);
    }

    tracing::info!("starting the game");
    // Exit Game: save, stop the servers, end the process (as iOS)
    nostalre_client::set_exit_hook(lifecycle::save_and_quit);
    // a save when the window loses focus
    nostalre_client::set_focus_lost_hook(lifecycle::save_on_focus_lost);
    // gear comparison: the map server's hypothetical equip
    nostalre_client::set_compare_hook(compare::hook());
    nostalre_client::set_loadout_hooks(loadouts::hooks(dirs.save.join("ragnarok.db")));
    // the target's matchup, the stat preview, auto-loot
    nostalre_client::set_query_hooks(query::hooks());
    nostalre_client::set_save_hooks(save_data::hooks());
    device::init();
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
    // photo mode's photos into ~/Pictures/PlayRO
    nostalre_client::set_photo_hook(save_photo);
    // controllers (gilrs: Steam Input's virtual pad first, else any pad the kernel knows) and their rumble
    nostalre_client::set_pad_source(pad::poll);
    nostalre_client::set_haptics(pad::rumble);
    pad::log_launch_context();
    if mode.handheld_screen() {
        // the Deck's controls are a controller: the game starts in controller mode (a finger still switches)
        nostalre_client::set_start_in_controller_mode();
    } else {
        // the UI scale follows the window (resized, full screen) until the player picks one in Settings
        nostalre_client::platform::set_auto_ui_scale(screen::auto_ui_scale);
    }
    if mode.deck || mode.game_mode || mode.steam {
        // where iOS shows its keyboard: Steam's (steam://open/keyboard)
        nostalre_client::platform::set_keyboard_hook(keyboard::changed);
    }
    // the mouse as a finger (touch HUD, taps, the stick, long-press; Game Mode's touchscreen when gamescope makes it a
    // mouse); NOSTALRE_MOUSE_TOUCH=0: a plain mouse
    if std::env::var("NOSTALRE_MOUSE_TOUCH").map_or(true, |v| v != "0") {
        nostalre_client::set_event_filter(touch::filter);
        tracing::info!("mouse: the left button is a finger");
    }
    nostalre_client::run(EventLoop::new().expect("winit event loop"));
    tracing::info!("the game ended");
    // the window closed (or the event loop ended): the same save and stop as Exit Game, waited for here
    lifecycle::save_and_stop("window closed");
    lifecycle::end_process();
}

fn build_name() -> &'static str {
    option_env!("PLAYRO_BUILD").filter(|b| !b.is_empty()).unwrap_or("dev")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn dirs() -> Dirs {
    // <root>/usr/bin/PlayRO → <root> (the AppImage's mount, or an extracted squashfs-root)
    let install_root = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent()?.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let install = install_root.join("usr/share/playro");
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"));
    // the Deck build's folder: a Deck that played it keeps its save, settings and cloud link
    let support = std::env::var_os("NOSTALRE_SUPPORT").map(PathBuf::from).unwrap_or_else(|| data_home.join("nostalRE"));
    Dirs {
        game: install.join("game"),
        install,
        install_root,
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

/// The servers' working directory: conf/db/npc linked into the AppImage (made again each launch: the AppImage's
/// mount point changes every run), a writable database copied once, rAthena's log folder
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

/// The game folder's archives in the order the game reads them (as iOS, Android, the Mac and Windows)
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
    if game.join("official_data.grf").is_file() && !names.iter().any(|n| n.eq_ignore_ascii_case("official_data.grf")) {
        names.push("official_data.grf".into());
    }
    names.into_iter().map(|name| game.join(name)).collect()
}

/// config.json as the Deck build and Windows write it: what the game saved stays; the game files (none when they are
/// missing or too old: the window then shows game_files.rs's sheet), the local login server, the automatic login;
/// the screen as `mode` says; the UI scale unless the player chose one
fn write_config(
    dirs: &Dirs,
    game_ok: bool,
    mode: Mode,
    solo: Option<serde_json::Value>,
    state: &mut serde_json::Value,
) -> std::io::Result<()> {
    use serde_json::{Value, json};
    let path = dirs.support.join("config.json");
    let mut config: Value = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let archives = if game_ok { archives(&dirs.game) } else { Vec::new() };
    for archive in &archives {
        if !archive.is_file() {
            tracing::warn!("{} is missing", archive.display());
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
        match game_ok.then(|| loose_files(dirs)).flatten() {
            Some(mirror) => Value::String(mirror.display().to_string()),
            None => Value::Null,
        },
    );
    let windowed = std::env::var("NOSTALRE_WINDOWED").is_ok_and(|v| v == "1");
    let points = if mode.handheld_screen() {
        // the Deck build's screen: full screen 1280x800 (gamescope scales it to a docked TV)
        map.insert("fullscreen".into(), Value::Bool(!windowed));
        map.insert("screen_width".into(), json!(DECK_SCREEN.0 as u32));
        map.insert("screen_height".into(), json!(DECK_SCREEN.1 as u32));
        DECK_SCREEN
    } else {
        // a PC: a window the first time (the game keeps the size it was left at, and Settings' full screen)
        if std::env::var("NOSTALRE_FULLSCREEN").is_ok_and(|v| v == "1") {
            map.insert("fullscreen".into(), Value::Bool(true));
        } else if windowed || !state.get("linux_window_set").is_some_and(|v| v.as_bool() == Some(true)) {
            map.insert("fullscreen".into(), Value::Bool(false));
        }
        if let Some((w, h)) = std::env::var("NOSTALRE_WINDOW")
            .ok()
            .and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))))
        {
            map.insert("screen_width".into(), json!(w));
            map.insert("screen_height".into(), json!(h));
        } else if !state.get("linux_window_set").is_some_and(|v| v.as_bool() == Some(true)) {
            map.insert("screen_width".into(), json!(WINDOW.0 as u32));
            map.insert("screen_height".into(), json!(WINDOW.1 as u32));
            state["linux_window_set"] = json!(true);
        }
        (
            map.get("screen_width").and_then(Value::as_f64).unwrap_or(WINDOW.0),
            map.get("screen_height").and_then(Value::as_f64).unwrap_or(WINDOW.1),
        )
    };
    match std::env::var("NOSTALRE_UI_SCALE").ok().and_then(|v| v.parse::<f64>().ok()) {
        Some(forced) => {
            tracing::info!("UI scale: {forced}% (NOSTALRE_UI_SCALE)");
            map.insert("dpi_scale".into(), json!(forced));
        }
        None => {
            let scale = screen::default_scale(points.0, points.1);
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
                tracing::info!("UI scale: {scale}% for {:.0}x{:.0}", points.0, points.1);
                screen::set_auto(Some(scale), dirs.support.join("host-state.json"));
            } else {
                tracing::info!("UI scale: the player's {}% kept", current.unwrap_or_default());
                screen::set_auto(None, dirs.support.join("host-state.json"));
            }
        }
    }
    if std::env::var("NOSTALRE_MUTE").is_ok_and(|v| v == "1") {
        map.insert("bgm_enabled".into(), Value::Bool(false));
        map.insert("sfx_enabled".into(), Value::Bool(false));
        tracing::info!("NOSTALRE_MUTE: music and sound effects off");
    }
    map.insert("login_servers".into(), json!([{ "name": "PlayRO", "host": "127.0.0.1", "port": LOGIN_PORT }]));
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

/// The loose data/ files under their decoded names (as iOS's loose_files): the game folder's own first, then the
/// English translation (english/data) and the extra data (extra-data/data, Classic Payon's maps) the AppImage
/// carries. Links, made again each launch (the AppImage's mount point changes every run); a name already linked keeps
/// its first file.
fn loose_files(dirs: &Dirs) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = [dirs.game.join("data"), dirs.install.join("english/data"), dirs.install.join("extra-data/data")]
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    if roots.is_empty() {
        return None;
    }
    let started = Instant::now();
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
                if fs::symlink_metadata(&link).is_ok() {
                    continue;
                }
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
    tracing::info!("loose data made in {:.1}s", started.elapsed().as_secs_f32());
    Some(mirror)
}

const SOLO_WAIT: Duration = Duration::from_secs(30);
const MAP_CONNECT_WAIT: Duration = Duration::from_secs(120);

/// Each server's main returned (its final save done): login, char, map, as `SERVERS`
pub(crate) static SERVER_ENDED: [std::sync::atomic::AtomicBool; 3] =
    [const { std::sync::atomic::AtomicBool::new(false) }; 3];
/// The servers were started (the shutdown waits on them only then)
pub(crate) static SERVERS_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn start_servers(support: &Path, logs: &Path) -> bool {
    // a port taken (another PlayRO running) would make rAthena exit() the whole process
    for server in &SERVERS {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, server.port);
        if let Err(e) = TcpListener::bind(addr) {
            tracing::error!(
                "port {} for the {} is taken ({e}): the in-process servers are not started (another PlayRO running?)",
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
                let arg0 = CString::new(exe.display().to_string()).expect("path").into_raw();
                let log = CString::new(log.display().to_string()).expect("path");
                let argv = Box::leak(Box::new([arg0, std::ptr::null_mut()]));
                let status = unsafe { main(1, argv.as_mut_ptr(), log.as_ptr()) };
                SERVER_ENDED[index].store(true, std::sync::atomic::Ordering::SeqCst);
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

/// Where exports go and imports come from (as the Deck build)
fn saves_dir() -> PathBuf {
    std::env::var_os("NOSTALRE_SAVES").map(PathBuf::from).unwrap_or_else(|| home().join("nostalRE-saves"))
}

/// Import save: the newest .db in ~/nostalRE-saves (no file picker in Game Mode; as the Deck build)
fn pick_newest() {
    match save_data::newest_in(&saves_dir()) {
        Some(path) => save_data::picked(&path),
        None => save_data::failed("Import: put a save (.db) in ~/nostalRE-saves first."),
    }
}

/// Photo mode: ~/Pictures/PlayRO/PlayRO-<date>-<time>.png
fn save_photo(png: Vec<u8>) -> Result<String, String> {
    let dir = home().join("Pictures/PlayRO");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{:04}{:02}{:02}-{:02}{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    };
    let path = dir.join(format!("PlayRO-{stamp}.png"));
    fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(format!("~/Pictures/PlayRO/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or("")))
}

//! PlayRO for Windows: one process runs rAthena's three servers and the game, as the Mac (mac/host, which this follows
//! step by step), the iOS app (ios/host) and the Steam Deck (deck/host) do.
//!
//! Each server is a DLL (windows/servers/build-servers.sh) with its own copy of rAthena's globals, run here on its own
//! thread; the game (nostalRE's client) runs on the main thread with the handheld profile on (the iOS UI, touch HUD,
//! console scheme), so Windows plays exactly as the phone and the Mac. A mouse press is a finger (the Mac's touch.rs),
//! a controller (the Mac's pad.rs, gilrs over XInput) switches to controller mode, the keyboard types and plays as on
//! a desktop. A touchscreen's own touches reach the game as touches.
//!
//! Folders:
//! - the install (the folder PlayRO.exe is in, unzipped from PlayRO-<build>-windows.zip): PlayRO.exe,
//!   libnostalre-*.dll, hud/ (the iOS HUD's art), server/ (conf, db, npc, the empty ragnarok.db), english/data,
//!   extra-data/data; from gd on the game files are a separate download (PlayRO-gamedata-g<N>.zip), found by
//!   game_files.rs (an old install's game\ still works)
//! - `%APPDATA%\nostalRE\` (`$NOSTALRE_SUPPORT`): the working directory of servers and game, as the Mac's
//!   `~/Library/Application Support/nostalRE`: config.json, host-state.json, `conf`, `db`, `npc` (junctions into the
//!   install's `server\`), `save\ragnarok.db` (the save: the same `player` account as iOS, the Mac and the Deck, so a
//!   database copied from any of them plays here), `log\` (rAthena's), `logs\` (client.log, the servers' logs; the
//!   last launch's as *.prev.log), `env.txt` (optional KEY=VALUE lines), `solo.json` (optional), `loose-data\`
//! - the game folder (data.grf, official_data.grf, System\, BGM\, DATA.INI, data\, DATA-VERSION): game_files.rs

#![windows_subsystem = "windows"]

use std::ffi::{CString, c_char, c_int};
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;

// the iOS host's portable modules, used as they are (as the Mac and the Deck do)
#[path = "../../../ios/host/src/account.rs"]
mod account;
// the server test's character, made through the login and char servers' own protocol (NOSTALRE_SERVER_TEST)
#[path = "../../../ios/host/src/chars.rs"]
mod chars;
#[path = "../../../ios/host/src/compare.rs"]
mod compare;
// mH-3: the gear sets, per character, in the save's database
#[path = "../../../ios/host/src/loadouts.rs"]
mod loadouts;
#[path = "../../../ios/host/src/query.rs"]
mod query;
// Settings → Save data (export to %USERPROFILE%\nostalRE-saves, import through a file dialog)
#[path = "../../../ios/host/src/save_data.rs"]
mod save_data;
#[path = "../../../ios/host/src/device.rs"]
mod device;
// cloud save: off unless <support>\cloud.json turns it on (a friend's copy has none)
#[path = "../../../ios/host/src/cloud_save.rs"]
mod cloud_save;
#[path = "../../../ios/host/src/walk.rs"]
mod walk;
// gd: the shared game-data package's version and where it is found
#[path = "../../../ios/host/src/data_version.rs"]
mod data_version;
mod game_files;
// the Mac's controller (gilrs) and mouse-as-finger modules: nothing in them is macOS's
#[path = "../../../mac/host/src/pad.rs"]
mod pad;
#[path = "../../../mac/host/src/touch.rs"]
mod touch;

mod lifecycle;
// the laptop battery in the menu header (device.rs)
mod power;
mod screen;

unsafe extern "C" {
    fn nostalre_login_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_char_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_map_main(argc: c_int, argv: *mut *mut c_char, log_path: *const c_char) -> c_int;
    fn nostalre_login_running() -> c_int;
    fn nostalre_char_running() -> c_int;
    fn nostalre_map_running() -> c_int;
    /// windows/servers/win_env.c: an environment variable the servers' C runtime (UCRT getenv) sees
    fn nostalre_setenv(name: *const c_char, value: *const c_char) -> c_int;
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

/// The Mac's ports (not iOS's 6900/6121/5121, which some other RO server on a friend's PC may hold; a clash makes
/// rAthena exit() the whole process). The install's conf/import sets them (windows/build.sh); NOSTALRE_LOGIN_PORT /
/// NOSTALRE_CHAR_PORT carry them as on the Mac.
pub const LOGIN_PORT: u16 = 26900;
pub const CHAR_PORT: u16 = 26121;
pub const MAP_PORT: u16 = 25121;

/// NOSTALRE_PORT_OFFSET moves all three ports (a second copy of the game); 0 by default
pub fn port(base: u16) -> u16 {
    static OFFSET: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    base + *OFFSET.get_or_init(|| std::env::var("NOSTALRE_PORT_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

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

/// rAthena's thread stack (its script engine and pathfinding recurse): as on iOS and the Mac
const SERVER_STACK: usize = 16 << 20;

pub(crate) struct Dirs {
    pub install: PathBuf,
    pub game: PathBuf,
    pub logs: PathBuf,
    pub support: PathBuf,
    pub save: PathBuf,
}

fn main() {
    // the screen's real pixels from here on (winit asks the same when it opens its window)
    screen::dpi_aware();
    let mut dirs = dirs();
    let _ = fs::create_dir_all(&dirs.logs);
    rotate_logs(&dirs.logs);
    init_logging(&dirs.logs.join("client.log"));
    install_panic_hook();
    tracing::info!(
        "PlayRO Windows host {} starting; install {}, support {}",
        env!("CARGO_PKG_VERSION"),
        dirs.install.display(),
        dirs.support.display()
    );

    load_env_file(&dirs.support.join("env.txt"));
    if let Err(e) = stage(&dirs) {
        tracing::error!("staging the save folder failed: {e}");
    }
    // NOSTALRE_SERVER_TEST=1: the servers alone, no window (a test under Wine on the Mac, where no game window may
    // open): start them, wait for ready, save and stop them in order, log the result, end
    let server_test = std::env::var("NOSTALRE_SERVER_TEST").is_ok_and(|v| v == "1");
    // gd: the game files (a separate download): found, new enough, or the "Game files needed" box
    let game_ok = game_files::resolve(&mut dirs, server_test);
    if server_test {
        tracing::info!("server test: game files {} ({})", if game_ok { "ok" } else { "MISSING or too old" }, dirs.game.display());
    } else if !game_ok {
        lifecycle::end_process();
    }
    // SAFETY: no other thread runs yet
    unsafe {
        std::env::set_var("NOSTALRE_LOGIN_PORT", port(LOGIN_PORT).to_string());
        std::env::set_var("NOSTALRE_CHAR_PORT", port(CHAR_PORT).to_string());
        if std::env::var_os("NOSTALRE_TOUCH_CONTROLS").is_none() {
            std::env::set_var("NOSTALRE_TOUCH_CONTROLS", "1");
        }
        // wgpu: Direct3D 12 (every Windows 10/11 GPU driver has it; Vulkan's are less even). WGPU_BACKEND in env.txt
        // picks another (vulkan, gl)
        if std::env::var_os("WGPU_BACKEND").is_none() {
            std::env::set_var("WGPU_BACKEND", "dx12");
        }
    }
    // what the servers' C runtime reads (core.cpp RA_KEEP_CWD, sql_sqlite.cpp RA_SQLITE_DIR)
    server_env("RA_KEEP_CWD", "1");
    server_env("RA_SQLITE_DIR", &dirs.save.display().to_string());
    if let Err(e) = std::env::set_current_dir(&dirs.support) {
        tracing::error!("cannot enter {}: {e}", dirs.support.display());
    }
    // a save the player confirmed importing goes in before anything opens the database
    save_data::apply_pending(&dirs.save);
    // the cloud save (only when <support>\cloud.json turns it on), before the servers start
    save_data::init(dirs.save.clone(), saves_dir(), shown(&saves_dir()), pick_save, lifecycle::save_and_quit, Some(reveal_export));
    cloud_save::init(dirs.support.clone(), dirs.save.clone(), saves_dir(), "Windows", lifecycle::save_and_quit);
    cloud_save::check_local_save();
    cloud_save::at_launch();
    // the handheld profile: iOS's UI (NOSTALRE_HANDHELD=0: the desktop UI, for comparing)
    // kbm: else Settings › Display › Interface as config.json keeps it (Classic: the desktop UI); a desktop's mouse
    // and keyboard (Settings › Controls › Mouse & keyboard, Automatic starts in it; a touchscreen's finger: touch)
    let handheld = nostalre_client::interface_handheld(&dirs.support.join("config.json"));
    nostalre_client::platform::set_handheld(handheld);
    nostalre_client::platform::set_desktop_input(true);
    if let Some(ppp) = std::env::var("NOSTALRE_PIXELS_PER_POINT").ok().and_then(|v| v.parse().ok()) {
        nostalre_client::platform::set_pixels_per_point(ppp);
    }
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

    // the automatic login, as the Mac: solo.json when there is one, else the player's account; NOSTALRE_NO_SOLO=1
    // (env.txt) shows the login screen instead. As the Mac, no placeholder character: a fresh save lands on
    // character select, where New Character makes the first one
    let solo_file = fs::read_to_string(dirs.support.join("solo.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let no_solo = std::env::var("NOSTALRE_NO_SOLO").is_ok_and(|v| v == "1");
    let auto_login = !no_solo && (solo_file.is_some() || player.is_some());

    if server_test {
        let started = Instant::now();
        let ready = start_servers(&dirs.logs);
        tracing::info!("server test: ready {ready} after {:.1}s", started.elapsed().as_secs_f32());
        let mut made = None;
        if ready && let Some(p) = &player {
            let name = std::env::var("NOSTALRE_CHAR_NAME").unwrap_or_else(|_| "Wintest".into());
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
            "server test: {} ({ended} of 3 servers stopped, {:.1}s)",
            if ready && ended == 3 && made.is_some() { "PASS" } else { "FAIL" },
            started.elapsed().as_secs_f32()
        );
        lifecycle::end_process();
    }
    if std::env::var_os("NOSTALRE_NO_SERVERS").is_none() {
        let logs = dirs.logs.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("servers".into())
            .spawn(move || {
                let ready = start_servers(&logs);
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

    let solo = if no_solo {
        None
    } else if let Some(solo) = solo_file {
        tracing::info!("solo.json: logging in and entering the game directly");
        Some(solo)
    } else {
        player.as_ref().map(|p| serde_json::json!({ "username": p.name, "password": p.password, "char_id": null }))
    };
    if let Err(e) = write_config(&dirs, solo, &mut state) {
        tracing::error!("writing config.json failed: {e}");
    }
    if let Ok(text) = serde_json::to_string_pretty(&state) {
        let _ = fs::write(&state_path, text);
    }

    tracing::info!("starting the game");
    // Exit Game: save, stop the servers, end the process (as iOS and the Mac)
    nostalre_client::set_exit_hook(lifecycle::save_and_quit);
    nostalre_client::set_frame_rate_hook(|hz| {
        tracing::debug!("frames: host received target rate {hz} fps");
    });
    // a save when the window loses focus (Alt+Tab, minimized)
    nostalre_client::set_focus_lost_hook(lifecycle::save_on_focus_lost);
    // gear comparison: the map server's hypothetical equip
    nostalre_client::set_compare_hook(compare::hook());
    nostalre_client::set_loadout_hooks(loadouts::hooks(dirs.save.join("ragnarok.db")));
    // the target's matchup, the stat preview, auto-loot
    nostalre_client::set_query_hooks(query::hooks());
    // Settings → Save data: exports to %USERPROFILE%\nostalRE-saves (shown in Explorer); Import asks for a file
    nostalre_client::set_save_hooks(save_data::hooks());
    device::init();
    nostalre_client::set_cloud_hooks(cloud_save::hooks());
    // d36: the move lab's direction walk (used only with NOSTALRE_MOVE_PROTO=1)
    nostalre_client::set_walk_dir_hook(walk::hook);
    cloud_save::session_started();
    // the UI scale follows the window (resized, full screen) until the player picks one in Settings
    nostalre_client::platform::set_auto_ui_scale(screen::auto_ui_scale);
    // photo mode's photos into %USERPROFILE%\Pictures\PlayRO
    nostalre_client::set_photo_hook(save_photo);
    // controllers (gilrs over XInput) and their rumble
    nostalre_client::set_pad_source(pad::poll);
    nostalre_client::set_haptics(pad::rumble);
    // the mouse as a finger (touch HUD, taps, the stick, long-press); NOSTALRE_MOUSE_TOUCH=0: a plain mouse
    if std::env::var("NOSTALRE_MOUSE_TOUCH").map_or(true, |v| v != "0") {
        nostalre_client::set_event_filter(touch::filter);
        tracing::info!("mouse: the left button is a finger");
    }
    let event_loop = EventLoop::new().expect("winit event loop");
    nostalre_client::run(event_loop);
    tracing::info!("the game ended");
    // the window closed (the X, Alt+F4) or the event loop ended: the same save and stop as Exit Game
    lifecycle::save_and_stop("window closed");
    tracing::info!("window closed: ending the process");
    lifecycle::end_process();
}

/// An environment variable for the servers' C runtime (and for Rust's, the same value)
fn server_env(name: &str, value: &str) {
    // SAFETY: no other thread runs yet
    unsafe { std::env::set_var(name, value) };
    let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) else { return };
    if unsafe { nostalre_setenv(n.as_ptr(), v.as_ptr()) } != 0 {
        tracing::error!("could not set {name} for the servers");
    }
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn dirs() -> Dirs {
    // ...\PlayRO\PlayRO.exe → ...\PlayRO
    let install = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let support = std::env::var_os("NOSTALRE_SUPPORT").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home().join("AppData").join("Roaming")).join("nostalRE")
    });
    // game_files::resolve finds the real one
    let game = install.join("game");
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
            let prev = logs.join(format!("{stem}.prev.log"));
            let _ = fs::remove_file(&prev);
            let _ = fs::rename(&path, prev);
        }
    }
}

fn init_logging(path: &Path) {
    let Ok(file) = fs::File::create(path) else { return };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("info,winit=error,wgpu_core=warn,wgpu_hal=warn,naga=warn")
            }),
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

/// The servers' working directory: conf/db/npc as junctions into the install's server\ (made again each launch, so a
/// moved or updated install is followed; a junction needs no administrator, unlike a symbolic link; a copy when the
/// folder is on a drive that cannot hold one), a writable database copied once, rAthena's log folder
fn stage(dirs: &Dirs) -> std::io::Result<()> {
    fs::create_dir_all(&dirs.support)?;
    fs::create_dir_all(&dirs.save)?;
    fs::create_dir_all(dirs.support.join("log"))?;
    let server = dirs.install.join("server");
    for name in ["conf", "db", "npc"] {
        let link = dirs.support.join(name);
        remove_any(&link)?;
        if name == "conf" && port(0) != 0 {
            stage_conf_offset(&server.join("conf"), &link)?;
            continue;
        }
        if let Err(e) = junction(&server.join(name), &link) {
            tracing::warn!("{name}: no junction ({e}): copying {}", server.join(name).display());
            copy_tree(&server.join(name), &link)?;
        }
    }
    let db = dirs.save.join("ragnarok.db");
    if !db.exists() {
        fs::copy(server.join("ragnarok.db"), &db)?;
        tracing::info!("new database {}", db.display());
    }
    Ok(())
}

/// A junction, a link, a file or a folder (a junction's own entry only, never what it points at)
fn remove_any(path: &Path) -> std::io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(path) else { return Ok(()) };
    // std counts a junction (a mount point) as a symbolic link: remove_dir drops the link itself, not its target
    if meta.file_type().is_symlink() {
        return fs::remove_dir(path).or_else(|_| fs::remove_file(path));
    }
    if meta.is_file() {
        return fs::remove_file(path);
    }
    fs::remove_dir_all(path)
}

/// `link` as a directory junction to `target` (cmd's mklink /J, run without a console window)
fn junction(target: &Path, link: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(target)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() && link.join(".").exists() {
        Ok(())
    } else {
        Err(std::io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// NOSTALRE_PORT_OFFSET: conf/ as a copy with the offset ports last in import/login|char|map_conf.txt (rAthena takes
/// a key's last value)
fn stage_conf_offset(from: &Path, to: &Path) -> std::io::Result<()> {
    copy_tree(from, to)?;
    let import = to.join("import");
    for (file, ports) in [
        ("login_conf.txt", format!("login_port: {}\n", port(LOGIN_PORT))),
        ("char_conf.txt", format!("login_port: {}\nchar_port: {}\n", port(LOGIN_PORT), port(CHAR_PORT))),
        ("map_conf.txt", format!("char_port: {}\nmap_port: {}\n", port(CHAR_PORT), port(MAP_PORT))),
    ] {
        let path = import.join(file);
        let text = fs::read_to_string(&path).unwrap_or_default();
        fs::write(&path, format!("{text}\n// PlayRO host: NOSTALRE_PORT_OFFSET {}\n{ports}", port(0)))?;
    }
    tracing::info!("conf: ports moved by {} ({}/{}/{})", port(0), port(LOGIN_PORT), port(CHAR_PORT), port(MAP_PORT));
    Ok(())
}

/// A plain message box (the game cannot start without what it says)
pub(crate) fn alert(text: &str) {
    if std::env::var("NOSTALRE_SERVER_TEST").is_ok_and(|v| v == "1") {
        tracing::error!("(message box not shown in the server test) {text}");
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("PlayRO"));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

/// The game folder's archives in the order the game reads them (as iOS, Android and the Mac)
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

/// The window the game opens first (logical pixels): 1600x900, or less on a smaller screen
const WINDOW: (f64, f64) = (1600.0, 900.0);

/// config.json as the Mac host writes it: what the game saved stays; the game files, the local login server, the
/// automatic login are set; a window size and the UI scale for it (unless the player chose one) the first time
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
            tracing::warn!("{} is missing", archive.display());
        }
    }
    let main_screen = screen::main_display();
    tracing::info!(
        "main display: {:.0}x{:.0} (work area, logical) at {}x",
        main_screen.width,
        main_screen.height,
        main_screen.backing
    );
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
    // a window the first time (the game keeps the size it was left at, and Settings' full screen)
    if std::env::var("NOSTALRE_FULLSCREEN").is_ok_and(|v| v == "1") {
        map.insert("fullscreen".into(), Value::Bool(true));
    } else if std::env::var("NOSTALRE_WINDOWED").is_ok_and(|v| v == "1") || !map.contains_key("fullscreen") {
        map.insert("fullscreen".into(), Value::Bool(false));
    }
    if let Some((w, h)) = std::env::var("NOSTALRE_WINDOW")
        .ok()
        .and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))))
    {
        map.insert("screen_width".into(), json!(w));
        map.insert("screen_height".into(), json!(h));
    } else if !state.get("window_set").is_some_and(|v| v.as_bool() == Some(true)) {
        let (w, h) = first_window(main_screen.width, main_screen.height);
        map.insert("screen_width".into(), json!(w));
        map.insert("screen_height".into(), json!(h));
        state["window_set"] = json!(true);
    }
    // the UI scale for the window (or the screen when fullscreen), as screen.rs picks one for a phone
    let fullscreen = map.get("fullscreen").and_then(Value::as_bool).unwrap_or(false);
    let points = if fullscreen {
        (main_screen.width, main_screen.height)
    } else {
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
            let scale = screen::default_scale(points.0 * main_screen.backing, points.1 * main_screen.backing);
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
                tracing::info!("UI scale: {scale}% for {:.0}x{:.0} (follows the window)", points.0, points.1);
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
    map.insert("login_servers".into(), json!([{ "name": "PlayRO", "host": "127.0.0.1", "port": port(LOGIN_PORT) }]));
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

/// The first window on a work area of `w` x `h` (logical): WINDOW, or the work area less a margin, 16:9 kept
fn first_window(w: f64, h: f64) -> (u32, u32) {
    let fit = ((w - 80.0) / WINDOW.0).min((h - 80.0) / WINDOW.1).min(1.0).max(0.5);
    ((WINDOW.0 * fit).round() as u32, (WINDOW.1 * fit).round() as u32)
}

/// The loose data\ files under their decoded names (as the Mac's loose_files): the game folder's own first, then the
/// English translation (english\data) and the extra data (extra-data\data, Classic Payon's maps) the zip carries.
/// Windows makes hard links (no administrator needed) on the same drive, copies on another. Made again only when the
/// install or its files change (loose-data\.made names them)
fn loose_files(dirs: &Dirs) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = [dirs.game.join("data"), dirs.install.join("english").join("data"), dirs.install.join("extra-data").join("data")]
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    if roots.is_empty() {
        return None;
    }
    let mirror = dirs.support.join("loose-data");
    let stamp = {
        let exe = std::env::current_exe().ok().and_then(|e| fs::metadata(e).ok()?.modified().ok());
        format!("{roots:?} {exe:?}")
    };
    if fs::read_to_string(mirror.join(".made")).is_ok_and(|made| made == stamp) {
        tracing::info!("loose data files: {} as made before", mirror.display());
        return Some(mirror);
    }
    let started = Instant::now();
    let _ = fs::remove_dir_all(&mirror);
    for loose in roots {
        let (mut linked, mut copied) = (0, 0);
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
                let decoded = loose_names::decoded(&relative.to_string_lossy().replace('\\', "/"));
                let link = mirror.join(&decoded);
                if link.exists() {
                    continue;
                }
                if let Some(parent) = link.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if fs::hard_link(&path, &link).is_ok() {
                    linked += 1;
                } else if fs::copy(&path, &link).is_ok() {
                    copied += 1;
                }
            }
        }
        tracing::info!("loose data files: {linked} linked, {copied} copied from {}", loose.display());
    }
    let _ = fs::write(mirror.join(".made"), stamp);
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

fn start_servers(logs: &Path) -> bool {
    // a port taken (another PlayRO running) would make rAthena exit() the whole process
    for server in &SERVERS {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port(server.port));
        if let Err(e) = TcpListener::bind(addr) {
            tracing::error!(
                "port {} for the {} is taken ({e}): the in-process servers are not started",
                port(server.port),
                server.name
            );
            alert(&format!(
                "PlayRO is already running (port {} is in use).\n\nClose the other PlayRO window first.",
                port(server.port)
            ));
            return false;
        }
    }
    SERVERS_STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    for (index, server) in SERVERS.iter().enumerate() {
        let started = Instant::now();
        let name = server.name;
        let main = server.main;
        let thread = std::thread::Builder::new()
            .name(server.name.into())
            .stack_size(SERVER_STACK)
            .spawn(move || {
                // relative to the working directory (the support folder): the C runtime's fopen takes the ANSI code
                // page, which a user name outside it (an accent, Cyrillic, CJK) would not survive as an absolute path
                let arg0 = CString::new(name).expect("name").into_raw();
                let log = CString::new(format!("logs\\{name}.log")).expect("path");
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
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port(server.port));
        loop {
            if TcpStream::connect_timeout(&addr.into(), Duration::from_millis(200)).is_ok() {
                tracing::info!(
                    "{} listens on {} after {:.1}s (main loop running: {})",
                    server.name,
                    port(server.port),
                    started.elapsed().as_secs_f32(),
                    unsafe { (server.running)() } != 0
                );
                break;
            }
            if thread.is_finished() {
                tracing::error!("{} ended before opening port {}", server.name, port(server.port));
                return false;
            }
            if started.elapsed() > server.timeout {
                tracing::error!("{} did not open port {} in {:?}", server.name, port(server.port), server.timeout);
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

/// Where exports go (as the Mac and the Deck: ~/nostalRE-saves, here %USERPROFILE%\nostalRE-saves)
fn saves_dir() -> PathBuf {
    std::env::var_os("NOSTALRE_SAVES").map(PathBuf::from).unwrap_or_else(|| home().join("nostalRE-saves"))
}

/// A folder as the player reads it: %USERPROFILE%\... under the home folder
fn shown(path: &Path) -> String {
    match path.strip_prefix(home()) {
        Ok(rest) => format!("%USERPROFILE%\\{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Import save: Windows' own Open dialog (through PowerShell, its own process, no console window), opened in
/// %USERPROFILE%\nostalRE-saves
fn pick_save() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // tests: the file the dialog would return (a test run has no hand for the dialog)
    if let Some(file) = std::env::var_os("NOSTALRE_IMPORT_FILE") {
        save_data::picked(Path::new(&file));
        return;
    }
    let dir = saves_dir();
    let _ = fs::create_dir_all(&dir);
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title = 'Import a PlayRO save (.db)'; $d.Filter = 'PlayRO save (*.db)|*.db|All files (*.*)|*.*'; \
         $d.InitialDirectory = '{}'; if ($d.ShowDialog() -eq 'OK') {{ [Console]::OutputEncoding = [Text.Encoding]::UTF8; $d.FileName }}",
        dir.display().to_string().replace('\'', "''")
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(out) if out.status.success() => {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if path.is_empty() {
                save_data::failed("Import cancelled.");
            } else {
                save_data::picked(Path::new(&path));
            }
        }
        Ok(_) => save_data::failed("Import: the file dialog failed."),
        Err(e) => save_data::failed(&format!("Import: the file dialog failed ({e}).")),
    }
}

/// After an export: the file shown in Explorer
fn reveal_export(path: &Path) {
    let mut arg = std::ffi::OsString::from("/select,");
    arg.push(path.as_os_str());
    let _ = std::process::Command::new("explorer").arg(arg).spawn();
}

/// Photo mode: %USERPROFILE%\Pictures\PlayRO\PlayRO-<date>-<time>.png
fn save_photo(png: Vec<u8>) -> Result<String, String> {
    let dir = home().join("Pictures").join("PlayRO");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    };
    let path = dir.join(format!("PlayRO-{stamp}.png"));
    fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(format!("Pictures\\PlayRO\\{}", path.file_name().and_then(|n| n.to_str()).unwrap_or("")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn first_windows() {
        // a 1920x1080 screen's work area (taskbar off): 1600x900; a 1366x768 laptop: smaller, 16:9
        assert_eq!(super::first_window(1920.0, 1032.0), (1600, 900));
        let (w, h) = super::first_window(1366.0, 728.0);
        assert!(w <= 1286 && h <= 648 && (w as f64 / h as f64 - 16.0 / 9.0).abs() < 0.01, "{w}x{h}");
    }
}

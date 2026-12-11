//! PlayRO for macOS: one process runs rAthena's three servers and the game, as the iOS app (ios/host) and the Steam
//! Deck (deck/host, which this follows step by step) do.
//!
//! Each server is a dylib (mac/servers/build-servers.sh) with its own hidden copy of rAthena's globals, run here on
//! its own thread; the game (nostalRE's client) runs on the main thread with the handheld profile on (the iOS UI,
//! touch HUD, console scheme), so the Mac plays exactly as the phone. A mouse press is a finger (touch.rs), a
//! controller (pad.rs, gilrs) switches to controller mode, the keyboard types and plays as on a desktop.
//!
//! Folders:
//! - the bundle (`PlayRO.app/Contents`): MacOS/PlayRO, MacOS/hud (the iOS HUD's art), Frameworks/*.dylib,
//!   Resources/server (conf, db, npc, the empty ragnarok.db)
//! - `~/Library/Application Support/nostalRE/` (`$NOSTALRE_SUPPORT`): the working directory of servers and game, as
//!   iOS's `Library/Application Support/nostalRE`: config.json, host-state.json, `conf`, `db`, `npc` (links into the
//!   bundle's `server/`), `save/ragnarok.db` (the save: the same `player` account as iOS and the Deck, so a database
//!   copied from either plays here), `log/` (rAthena's), `logs/` (client.log, the servers' logs, stdio.log; the last
//!   launch's as *.prev.log), `env.txt` (optional KEY=VALUE lines), `solo.json` (optional), `game/` (below)
//! - the game folder: `$NOSTALRE_GAME`, else `<support>/game` (data.grf, official_data.grf, System/, BGM/, DATA.INI,
//!   data/). When it has no data.grf, the first launch fills it with APFS clones (no disk used, the originals
//!   untouched) of the kRO client folder `$NOSTALRE_GAME_SRC` (default: the project's data/client, baked in by
//!   mac/build.sh as PLAYRO_GAME_SRC), with official_data.grf from its parent
//!   folder; mac/build.sh game does the same from a terminal.

use std::ffi::{CString, c_char, c_int};
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;

// the iOS host's portable modules, used as they are (as the Deck does)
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
// Settings → Save data (export to ~/nostalRE-saves, import through a file dialog)
#[path = "../../../ios/host/src/save_data.rs"]
mod save_data;
#[path = "../../../ios/host/src/device.rs"]
mod device;
#[path = "../../../ios/host/src/cloud_save.rs"]
mod cloud_save;
// rs: Remember password (the Keychain)
#[path = "../../../ios/host/src/keychain.rs"]
mod keychain;
#[path = "../../../ios/host/src/walk.rs"]
mod walk;

mod lifecycle;
mod pad;
mod screen;
mod shot;
mod test_input;
mod touch;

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

/// The Mac's ports: not iOS's 6900/6121/5121, which an iOS simulator app on the same Mac holds (and a clash makes
/// rAthena exit() the whole process). The bundle's conf/import sets them (mac/build.sh), chars.rs reads them from
/// NOSTALRE_LOGIN_PORT / NOSTALRE_CHAR_PORT.
pub const LOGIN_PORT: u16 = 26900;
pub const CHAR_PORT: u16 = 26121;
pub const MAP_PORT: u16 = 25121;

/// d36: NOSTALRE_PORT_OFFSET (the move lab app: 1000) moves all three ports, so a second copy of the app (its own
/// bundle conf with the same offset) never meets the first's servers; 0 by default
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

/// rAthena's thread stack (its script engine and pathfinding recurse): as on iOS
const SERVER_STACK: usize = 16 << 20;

pub(crate) struct Dirs {
    pub install: PathBuf,
    pub game: PathBuf,
    pub logs: PathBuf,
    pub support: PathBuf,
    pub save: PathBuf,
}

fn main() {
    let dirs = dirs();
    let _ = fs::create_dir_all(&dirs.logs);
    rotate_logs(&dirs.logs);
    if std::env::var_os("NOSTALRE_STDIO").is_none() {
        redirect_stdio(&dirs.logs.join("stdio.log"));
    }
    init_logging(&dirs.logs.join("client.log"));
    install_panic_hook();
    tracing::info!(
        "PlayRO Mac host {} starting; bundle {}, game {}, support {}",
        env!("CARGO_PKG_VERSION"),
        dirs.install.display(),
        dirs.game.display(),
        dirs.support.display()
    );

    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    // SIGTERM/SIGINT/SIGHUP go to lifecycle's thread, which saves first: blocked here, before any thread starts, so
    // every thread inherits the mask
    lifecycle::block_signals();

    load_env_file(&dirs.support.join("env.txt"));
    if let Err(e) = stage(&dirs) {
        tracing::error!("staging the save folder failed: {e}");
    }
    ensure_game(&dirs);
    // SAFETY: no other thread runs yet
    unsafe {
        std::env::set_var("RA_KEEP_CWD", "1");
        std::env::set_var("RA_SQLITE_DIR", &dirs.save);
        std::env::set_var("NOSTALRE_LOGIN_PORT", port(LOGIN_PORT).to_string());
        std::env::set_var("NOSTALRE_CHAR_PORT", port(CHAR_PORT).to_string());
        if std::env::var_os("NOSTALRE_TOUCH_CONTROLS").is_none() {
            std::env::set_var("NOSTALRE_TOUCH_CONTROLS", "1");
        }
    }
    if let Err(e) = std::env::set_current_dir(&dirs.support) {
        tracing::error!("cannot enter {}: {e}", dirs.support.display());
    }
    // a save the player confirmed importing goes in before anything opens the database
    save_data::apply_pending(&dirs.save);
    // d31: the cloud save (when it is on), before the servers start; save_data set up first (its copy is Export's)
    save_data::init(dirs.save.clone(), saves_dir(), shown(&saves_dir()), pick_save, lifecycle::save_and_quit, Some(reveal_export));
    cloud_save::init(dirs.support.clone(), dirs.save.clone(), saves_dir(), "Mac", lifecycle::save_and_quit);
    cloud_save::check_local_save();
    cloud_save::at_launch();
    // the handheld profile: iOS's UI (NOSTALRE_HANDHELD=0: the desktop UI, for comparing)
    // kbm: else Settings › Display › Interface as config.json keeps it (Classic: the desktop UI); a desktop's mouse
    // and keyboard (Settings › Controls › Mouse & keyboard, Automatic starts in it)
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

    // the automatic login, as iOS: solo.json when there is one, else the player's account; NOSTALRE_NO_SOLO=1
    // (env.txt) shows the login screen instead
    let solo_file = fs::read_to_string(dirs.support.join("solo.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let no_solo = std::env::var("NOSTALRE_NO_SOLO").is_ok_and(|v| v == "1");
    let auto_login = !no_solo && (solo_file.is_some() || player.is_some());
    let first_character = match &player {
        Some(p)
            if !no_solo
                && solo_file.is_none()
                && state.get("first_character").is_none()
                // the Mac makes no placeholder `Player` (playtest, 1 Nov): a fresh save lands on character select,
                // where the game's own New Character makes the first one; NOSTALRE_DEFAULT_CHAR=1 makes it as iOS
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
        lifecycle::install(dirs.support.join("shots"));
        if std::env::var("NOSTALRE_TEST_INPUT").is_ok_and(|v| v == "1") {
            test_input::install(dirs.support.clone());
        }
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
    // gear comparison: the map server's hypothetical equip
    nostalre_client::set_compare_hook(compare::hook());
    nostalre_client::set_loadout_hooks(loadouts::hooks(dirs.save.join("ragnarok.db")));
    // the target's matchup, the stat preview, auto-loot
    nostalre_client::set_query_hooks(query::hooks());
    // Settings → Save data: exports to ~/nostalRE-saves (shown in Finder); Import asks for a file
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
    nostalre_client::set_secret_hooks(keychain::hooks());
    // the UI scale follows the window (resized, full screen) until the player picks one in Settings
    nostalre_client::platform::set_auto_ui_scale(screen::auto_ui_scale);
    // photo mode's photos into ~/Pictures/PlayRO
    nostalre_client::set_photo_hook(save_photo);
    // controllers (gilrs) and their rumble
    nostalre_client::set_pad_source(pad::poll);
    nostalre_client::set_haptics(pad::rumble);
    // the mouse as a finger (touch HUD, taps, the stick, long-press); NOSTALRE_MOUSE_TOUCH=0: a plain mouse
    if std::env::var("NOSTALRE_MOUSE_TOUCH").map_or(true, |v| v != "0") {
        nostalre_client::set_event_filter(touch::filter);
        tracing::info!("mouse: the left button is a finger");
    }
    let event_loop = EventLoop::new().expect("winit event loop");
    // Quit (Cmd+Q) saves first
    lifecycle::hook_quit();
    nostalre_client::run(event_loop);
    tracing::info!("the game ended");
    // the window closed (or the event loop ended): the same save and stop as Exit Game, waited for here
    lifecycle::save_and_stop("window closed");
    tracing::info!("window closed: ending the process");
    lifecycle::end_process();
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn dirs() -> Dirs {
    // PlayRO.app/Contents/MacOS/PlayRO → PlayRO.app/Contents
    let install = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.canonicalize().ok())
        .and_then(|exe| exe.parent()?.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let support = std::env::var_os("NOSTALRE_SUPPORT")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("Library/Application Support/nostalRE"));
    let game = std::env::var_os("NOSTALRE_GAME").map(PathBuf::from).unwrap_or_else(|| support.join("game"));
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

/// The servers' working directory: conf/db/npc linked into the bundle (made again each launch, so a moved or
/// updated app is followed), a writable database copied once, rAthena's log folder
fn stage(dirs: &Dirs) -> std::io::Result<()> {
    fs::create_dir_all(&dirs.support)?;
    fs::create_dir_all(&dirs.save)?;
    fs::create_dir_all(dirs.support.join("log"))?;
    let server = dirs.install.join("Resources/server");
    for name in ["conf", "db", "npc"] {
        let link = dirs.support.join(name);
        if let Ok(meta) = fs::symlink_metadata(&link) {
            if meta.file_type().is_symlink() || meta.is_file() {
                fs::remove_file(&link)?;
            } else {
                fs::remove_dir_all(&link)?;
            }
        }
        // d37c: with NOSTALRE_PORT_OFFSET (the move lab) conf/ is a folder of links with the three port files of
        // import/ written here, so the servers listen where the host looks. A plain link gave the bundle's ports
        // (26900...) while the host waited on 28900... and the lab never logged in
        if name == "conf" && port(0) != 0 {
            stage_conf_offset(&server.join("conf"), &link)?;
            continue;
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

/// d37c: `to` as links to `from`'s entries, except import/login|char|map_conf.txt: copies with the offset ports last
/// (rAthena takes a key's last value)
fn stage_conf_offset(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "import" {
            let import = to.join("import");
            fs::create_dir_all(&import)?;
            for file in fs::read_dir(entry.path())? {
                let file = file?;
                let fname = file.file_name();
                let ports = match fname.to_str() {
                    Some("login_conf.txt") => format!("login_port: {}\n", port(LOGIN_PORT)),
                    Some("char_conf.txt") => format!("login_port: {}\nchar_port: {}\n", port(LOGIN_PORT), port(CHAR_PORT)),
                    Some("map_conf.txt") => format!("char_port: {}\nmap_port: {}\n", port(CHAR_PORT), port(MAP_PORT)),
                    _ => {
                        std::os::unix::fs::symlink(file.path(), import.join(&fname))?;
                        continue;
                    }
                };
                let text = fs::read_to_string(file.path())?;
                fs::write(import.join(&fname), format!("{text}\n// PlayRO host: NOSTALRE_PORT_OFFSET {}\n{ports}", port(0)))?;
            }
        } else {
            std::os::unix::fs::symlink(entry.path(), to.join(&name))?;
        }
    }
    tracing::info!("conf: ports moved by {} ({}/{}/{})", port(0), port(LOGIN_PORT), port(CHAR_PORT), port(MAP_PORT));
    Ok(())
}

/// The kRO client folder the game folder is cloned from
fn game_source() -> PathBuf {
    std::env::var_os("NOSTALRE_GAME_SRC")
        .map(PathBuf::from)
        .or_else(|| option_env!("PLAYRO_GAME_SRC").map(Into::into)) // mac/build.sh: the project's data/client
        .unwrap_or_default()
}

/// A game folder without data.grf is filled with APFS clones (`cp -c`: copy-on-write, no space used) of the kRO
/// client folder; the originals are only read
fn ensure_game(dirs: &Dirs) {
    if dirs.game.join("data.grf").is_file() || std::env::var_os("NOSTALRE_GAME").is_some() {
        return;
    }
    let src = game_source();
    if !src.join("data.grf").is_file() {
        tracing::error!(
            "no game files: {} has no data.grf, nor {} (set NOSTALRE_GAME or NOSTALRE_GAME_SRC)",
            dirs.game.display(),
            src.display()
        );
        alert(&format!(
            "PlayRO needs the kRO client files (data.grf, official_data.grf, BGM, System).\n\nCopy them into {}.",
            dirs.game.display()
        ));
        return;
    }
    let started = Instant::now();
    let _ = fs::create_dir_all(&dirs.game);
    let mut items: Vec<PathBuf> = ["data.grf", "DATA.INI", "BGM", "System", "data"]
        .iter()
        .map(|n| src.join(n))
        .filter(|p| p.exists())
        .collect();
    if let Some(parent) = src.parent()
        && !src.join("official_data.grf").exists()
        && parent.join("official_data.grf").is_file()
    {
        items.push(parent.join("official_data.grf"));
    }
    for item in items {
        let status = std::process::Command::new("/bin/cp").arg("-c").arg("-R").arg(&item).arg(&dirs.game).status();
        tracing::info!("game folder: cloned {} ({:?})", item.display(), status.map(|s| s.success()));
    }
    tracing::info!("game folder {} made in {:.1}s", dirs.game.display(), started.elapsed().as_secs_f32());
}

/// A plain dialog (osascript, its own process): the game cannot start without it
fn alert(text: &str) {
    let script = format!("display alert \"PlayRO\" message \"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let _ = std::process::Command::new("/usr/bin/osascript").arg("-e").arg(script).status();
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
    if game.join("official_data.grf").is_file() && !names.iter().any(|n| n.eq_ignore_ascii_case("official_data.grf")) {
        names.push("official_data.grf".into());
    }
    names.into_iter().map(|name| game.join(name)).collect()
}

/// The window the game opens first (points): 1920x1080, or less on a smaller screen
const WINDOW: (f64, f64) = (1920.0, 1080.0);

/// config.json as the iOS host writes it: what the game saved stays; the game files, the local login server, the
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
            tracing::warn!("{} is missing: copy the kRO client folder into {}", archive.display(), dirs.game.display());
        }
    }
    let main_screen = screen::main_display();
    tracing::info!(
        "main display: {:.0}x{:.0} points at {}x",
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
    // a window the first time (the game keeps the size it was left at, and Settings' / the green button's fullscreen)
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
        let w = WINDOW.0.min((main_screen.width - 80.0).max(800.0)).round();
        let h = WINDOW.1.min((main_screen.height - 120.0).max(500.0)).round();
        map.insert("screen_width".into(), json!(w as u32));
        map.insert("screen_height".into(), json!(h as u32));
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
                tracing::info!("UI scale: {scale}% for {:.0}x{:.0} points (the Mac's default; follows the window)", points.0, points.1);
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

/// The loose data/ files under their decoded names (as iOS's loose_files): the game folder's own first, then the
/// English translation the app carries (Contents/Resources/english/data: ios/scripts/build-english.sh's import, the
/// files iOS and the Deck put in their game folder's data/), so map, item, NPC and skill names read in English.
/// A name already linked keeps its first file.
fn loose_files(dirs: &Dirs) -> Option<PathBuf> {
    let roots: Vec<PathBuf> = [
        dirs.game.join("data"),
        dirs.install.join("Resources/english/data"),
        // d48: the app's own extra data (the Classic Payon maps, their minimaps and table rows)
        dirs.install.join("Resources/extra-data/data"),
    ]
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
    // a port taken (another PlayRO running) would make rAthena exit() the whole process
    for server in &SERVERS {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port(server.port));
        if let Err(e) = TcpListener::bind(addr) {
            tracing::error!(
                "port {} for the {} is taken ({e}): the in-process servers are not started",
                port(server.port),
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

/// Where exports go (as the Deck: outside the TCC-guarded Documents/Downloads, so no permission prompt)
fn saves_dir() -> PathBuf {
    std::env::var_os("NOSTALRE_SAVES").map(PathBuf::from).unwrap_or_else(|| home().join("nostalRE-saves"))
}

/// A folder as the player reads it: ~/... under the home folder
fn shown(path: &Path) -> String {
    match path.strip_prefix(home()) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Import save: a file dialog (osascript's `choose file`, its own process), opened in ~/nostalRE-saves
fn pick_save() {
    // tests: the file the dialog would return (a test run has no hand for the dialog)
    if let Some(file) = std::env::var_os("NOSTALRE_IMPORT_FILE") {
        save_data::picked(Path::new(&file));
        return;
    }
    let dir = saves_dir();
    let _ = fs::create_dir_all(&dir);
    let script = format!(
        "activate\nPOSIX path of (choose file with prompt \"Import a PlayRO save (.db)\" default location (POSIX file \"{}\"))",
        dir.display().to_string().replace('"', "\\\"")
    );
    match std::process::Command::new("/usr/bin/osascript").arg("-e").arg(script).output() {
        Ok(out) if out.status.success() => {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if path.is_empty() {
                save_data::failed("Import: no file chosen.");
            } else {
                save_data::picked(Path::new(&path));
            }
        }
        Ok(_) => save_data::failed("Import cancelled."),
        Err(e) => save_data::failed(&format!("Import: the file dialog failed ({e}).")),
    }
}

/// After an export: the file shown in Finder
fn reveal_export(path: &Path) {
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(path).status();
}

/// Photo mode: ~/Pictures/PlayRO/PlayRO-<date>-<time>.png
fn save_photo(png: Vec<u8>) -> Result<String, String> {
    let dir = home().join("Pictures/PlayRO");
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
    Ok(format!("~/Pictures/PlayRO/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or("")))
}

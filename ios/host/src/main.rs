//! nostalRE for iOS: one app process runs rAthena's three servers and the game.
//!
//! iOS gives an app no child processes (Android's launcher starts login/char/map as separate executables), so each
//! server is a framework built from server (ios/scripts/build-servers.sh) with its own hidden copy of
//! rAthena's globals, run here on its own thread. The game (nostalRE's client) then runs on the main thread, as
//! UIKit requires, through `nostalre_client::run`.
//!
//! The app container:
//! - `Documents/nostalRE/`: the player's game folder (data.grf, official_data.grf, System/, BGM/, DATA.INI),
//!   copied in through Finder/Files (UIFileSharingEnabled)
//! - `Documents/nostalRE-logs/`: client.log, login-server.log, char-server.log, map-server.log, stdio.log (anything
//!   written to the process's stdout/stderr); the previous launch's as *.prev.log
//! - `Documents/env.txt` (optional): KEY=VALUE lines set before anything starts (RUST_LOG, WGPU_BACKEND...)
//! - `Library/Application Support/nostalRE/`: the working directory of servers and game: config.json, `conf`,
//!   `db`, `npc` (links into the app bundle's read-only `server/`), `save/ragnarok.db` (the servers' SQLite database,
//!   first copied from the bundle), `log/` (rAthena's own log files), `solo.json` (optional: the automatic login
//!   with a character to enter; without it the player's account, made on first launch (account.rs), logs in to
//!   character select)

use std::ffi::{CString, c_char, c_int};
use std::fs;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;

mod account;
mod chars;
mod cloud_save;
mod walk;
mod compare;
// mH-3: the gear sets, per character, in the save's database
mod loadouts;
mod query;
mod save_data;
mod save_picker;
mod photos;
mod lifecycle;
mod pad;
mod phone_haptics;
mod screen;
mod frame_rate;
mod tv;
mod tv_pad;
mod device;
// rs: Play online (the servers on demand, the cloud save paused)
mod remote;
// rs: Remember password (the Keychain)
mod keychain;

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
    /// how long its port may take to open (the map server loads every NPC script first)
    timeout: Duration,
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

/// ti: NOSTALRE_PORT_OFFSET (env.txt) moves all three ports, on the simulator only (a device build always uses
/// 6900/6121/5121): ios/scripts/sim/run.sh gives each parallel simulator slot its own offset (slot N: 10000+N*100), so
/// several simulators on one Mac (one loopback) each run their own servers and never log in to another's (d50).
/// The servers learn the ports from copies of conf/import's three port files (stage_conf_offset, as mac/host's d37c)
fn port(base: u16) -> u16 {
    base + port_offset()
}

fn port_offset() -> u16 {
    static OFFSET: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        if cfg!(target_abi = "sim") {
            std::env::var("NOSTALRE_PORT_OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
        } else {
            0
        }
    })
}

const LOGIN_PORT: u16 = 6900;
const CHAR_PORT: u16 = 6121;
const MAP_PORT: u16 = 5121;

/// rAthena's thread stack: its script engine and pathfinding recurse, the default 512 KiB of a secondary thread
/// is far from Linux's 8 MiB main thread it was written for
const SERVER_STACK: usize = 16 << 20;

struct Dirs {
    bundle: PathBuf,
    documents: PathBuf,
    game: PathBuf,
    logs: PathBuf,
    support: PathBuf,
    save: PathBuf,
}

fn main() {
    let dirs = dirs();
    let _ = fs::create_dir_all(&dirs.logs);
    rotate_logs(&dirs.logs);
    redirect_stdio(&dirs.logs.join("stdio.log"));
    init_logging(&dirs.logs.join("client.log"));
    install_panic_hook();
    tracing::info!(
        "nostalRE iOS host {} starting; bundle {}, documents {}, support {}",
        env!("CARGO_PKG_VERSION"),
        dirs.bundle.display(),
        dirs.documents.display(),
        dirs.support.display()
    );

    // a write to a socket the other side closed fails with EPIPE instead of killing the app (the servers'
    // own handlers are off in this build, RA_EMBEDDED); Rust's runtime already does this, made explicit here
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };

    load_env_file(&dirs.documents.join("env.txt"));
    if let Err(e) = stage(&dirs) {
        tracing::error!("staging the app container failed: {e}");
    }
    // SAFETY: no other thread runs yet (the servers and the game start below)
    unsafe {
        std::env::set_var("RA_KEEP_CWD", "1");
        std::env::set_var("RA_SQLITE_DIR", &dirs.save);
        if std::env::var_os("NOSTALRE_TOUCH_CONTROLS").is_none() {
            // the game's touch controls are compiled in for Android only; the variable turns them on elsewhere
            std::env::set_var("NOSTALRE_TOUCH_CONTROLS", "1");
        }
        // ti: chars.rs makes the first character through these (moved on a simulator slot only)
        std::env::set_var("NOSTALRE_LOGIN_PORT", port(LOGIN_PORT).to_string());
        std::env::set_var("NOSTALRE_CHAR_PORT", port(CHAR_PORT).to_string());
    }
    if let Err(e) = std::env::set_current_dir(&dirs.support) {
        tracing::error!("cannot enter {}: {e}", dirs.support.display());
    }
    log_free_space(&dirs.documents);
    // rs: the game was left on a remote server (Play online): it opens on its Connect screen and this device's servers
    // start only when the player picks Single player (remote.rs); a sim's solo.json or NOSTALRE_NO_SERVERS keep theirs
    remote::init(dirs.support.clone(), dirs.logs.clone());
    let remote_launch = remote::resume_remote(&dirs.support)
        && !dirs.support.join("solo.json").exists()
        && std::env::var_os("NOSTALRE_NO_SERVERS").is_none();
    if remote_launch {
        tracing::info!("play online: the last session was on a remote server: no servers started until Single player");
    }
    // d28: a save the player confirmed importing goes in before anything opens the database
    save_data::apply_pending(&dirs.save);
    // d28: Settings → Save data: exports to Documents/nostalRE-saves (the Files app), imports through the picker
    // (d31: set up before the cloud save's launch check, which copies the save as Export does)
    save_data::init(
        dirs.save.clone(),
        dirs.documents.join("nostalRE-saves"),
        "Files > On My iPhone > PlayRO > nostalRE-saves".to_string(),
        save_picker::pick,
        lifecycle::save_and_quit,
        // d29: no iCloud capability on the signing profile (a wildcard App ID): the export picker sends the copy on
        Some(save_picker::export),
    );
    // d31: the cloud save (when it is on): the cloud's newer save in, or this one up, before the servers start
    cloud_save::init(
        dirs.support.clone(),
        dirs.save.clone(),
        dirs.documents.join("nostalRE-saves"),
        "iPhone",
        lifecycle::save_and_quit,
    );
    cloud_save::check_local_save();
    // rs: a launch on a remote server checks the cloud when Single player starts the servers
    if !remote_launch {
        cloud_save::at_launch();
    }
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
    let screen = screen::main_screen();
    match &screen {
        Some(s) => tracing::info!(
            "screen: {}x{} pixels, {} pixels a point ({}x{} points)",
            s.width,
            s.height,
            s.scale,
            s.width / s.scale,
            s.height / s.scale
        ),
        None => tracing::warn!("screen: UIScreen did not answer"),
    }
    let state_path = dirs.support.join("host-state.json");
    let mut state: serde_json::Value = fs::read_to_string(&state_path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));

    // the automatic login: solo.json when there is one (a character to enter: run-sim.sh writes it), else the
    // player's account (Android's hub does the same with its account); NOSTALRE_NO_SOLO=1 (env.txt) shows the
    // login screen instead
    let solo_file = fs::read_to_string(dirs.support.join("solo.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let no_solo = std::env::var("NOSTALRE_NO_SOLO").is_ok_and(|v| v == "1");
    let auto_login = !no_solo && (solo_file.is_some() || player.is_some());
    // fe: a first launch lands in the game's New Character (the player names and dresses the first character), as the
    // Mac, Android and Windows; NOSTALRE_DEFAULT_CHAR=1 makes a placeholder "Player" through the char server instead,
    // as builds before fe did. A save with characters is never touched (character_count below)
    let first_character = match &player {
        Some(p) if !no_solo
            && !remote_launch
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
    // d50: another app's in-app servers hold the ports (two simulators share the Mac's loopback: one test run's client
    // logged in to another simulator's servers and played on its save): never connect to them. The game starts
    // without a login and with an address nothing listens on, so its login screen says it cannot connect
    let blocked = std::env::var_os("NOSTALRE_NO_SERVERS").is_none() && ports_taken().is_some();
    if blocked {
        tracing::error!(
            "the in-app servers' ports are held by another app ({}): not starting them, and not connecting to it",
            ports_taken().unwrap_or_default()
        );
    } else if remote_launch {
        // rs: started by remote.rs's start_local (Single player)
    } else if std::env::var_os("NOSTALRE_NO_SERVERS").is_none() {
        let logs = dirs.logs.clone();
        let support = dirs.support.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        remote::note_starting();
        std::thread::Builder::new()
            .name("servers".into())
            .spawn(move || {
                let ready = start_servers(&support, &logs);
                remote::note_started(ready);
                let _ = ready_tx.send(ready);
            })
            .expect("the servers' supervisor thread");
        lifecycle::install();
        // an automatic login logs in at once: the char server must have registered with the login server by then
        // (else "no char-server online"). Bounded, as the main thread must reach UIKit soon (launch watchdog).
        if auto_login {
            let started = Instant::now();
            match ready_rx.recv_timeout(solo_wait()) {
                Ok(r) => {
                    ready = r;
                    tracing::info!(
                        "servers ready: {ready} after {:.1}s, starting the game",
                        started.elapsed().as_secs_f32()
                    )
                }
                Err(_) => tracing::warn!("servers not ready in {:?}: starting the game anyway", solo_wait()),
            }
        }
    } else {
        tracing::warn!("NOSTALRE_NO_SERVERS set: the in-app servers are not started");
    }

    let mut enter_char = None;
    // mA-2 quick resume: iOS ended the app in the background while a character played: straight back in with it
    // (the reconnect within a session is d29's); one launch only, the background sets it again
    if let Some(p) = &player {
        let db = dirs.save.join("ragnarok.db");
        lifecycle::set_resume_paths(db.clone(), state_path.clone(), p.id);
        if let Some(id) = state.as_object_mut().and_then(|m| m.remove("resume_char")).and_then(|v| v.as_i64()) {
            let quick = std::env::var("NOSTALRE_QUICK_RESUME").map_or(true, |v| v != "0");
            if quick && solo_file.is_none() && !no_solo && !blocked && !remote_launch && account::has_character(&db, p.id, id).unwrap_or(false) {
                tracing::info!("quick resume: entering char {id} directly (it was playing when the app left the screen)");
                enter_char = u32::try_from(id).ok();
            } else {
                tracing::info!("quick resume: char {id} not entered (solo.json, no automatic login or not the player's)");
            }
        }
    }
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

    let solo = if no_solo || blocked {
        None
    } else if let Some(solo) = solo_file {
        tracing::info!("solo.json: logging in and entering the game directly");
        Some(solo)
    } else {
        player.as_ref().map(|p| {
            serde_json::json!({ "username": p.name, "password": p.password, "char_id": enter_char })
        })
    };
    if let Err(e) = write_config(&dirs, solo, screen.as_ref(), &mut state, blocked) {
        tracing::error!("writing config.json failed: {e}");
    }
    if let Ok(text) = serde_json::to_string_pretty(&state) {
        let _ = fs::write(&state_path, text);
    }

    tracing::info!("starting the game");
    // Exit Game: save, stop the servers, end the app (an iOS app's run loop cannot end on its own)
    nostalre_client::set_exit_hook(lifecycle::save_and_quit);
    // mA-4: 120 fps on a ProMotion iPhone (Settings › Display › Frame rate: 60 saves battery)
    nostalre_client::set_promotion(screen::promotion());
    // hf: the rate the game draws at, asked of the screen (a display link's preferredFrameRateRange)
    nostalre_client::set_frame_rate_hook(frame_rate::request);
    // d26: gear comparison: the map server's hypothetical equip
    nostalre_client::set_compare_hook(compare::hook());
    nostalre_client::set_loadout_hooks(loadouts::hooks(dirs.save.join("ragnarok.db")));
    nostalre_client::set_save_hooks(save_data::hooks());
    // d31: Settings › Gameplay › Cloud save; the save may change from here on
    nostalre_client::set_cloud_hooks(cloud_save::hooks());
    // d36: the move lab's direction walk (used only with NOSTALRE_MOVE_PROTO=1)
    nostalre_client::set_walk_dir_hook(walk::hook);
    // rs: on a remote launch the cloud's session starts with the servers (remote.rs)
    if !remote_launch {
        cloud_save::session_started();
    }
    // rs: Play online: character select's Connect screen, the servers on demand
    nostalre_client::set_remote_hooks(remote::hooks());
    nostalre_client::set_secret_hooks(keychain::hooks());
    // d29: photo mode's photos into Photos
    nostalre_client::set_photo_hook(photos::save);
    // d27: the target's matchup, the stat preview
    nostalre_client::set_query_hooks(query::hooks());
    // d18: game controllers (GCController), read by the client each frame
    nostalre_client::set_pad_source(pad::poll);
    // d21: its rumble (CoreHaptics through GCController.haptics)
    nostalre_client::set_haptics(pad::rumble);
    // mG: the phone's own taps in touch play (Settings › Gameplay › Haptics)
    nostalre_client::set_phone_haptics(phone_haptics::tap);
    // d22: TV mode (the external display's scene, the phone's overlay)
    tv::init();
    nostalre_client::set_tv(tv::state, tv::overlay, tv::tap);
    nostalre_client::set_tv_cast(tv::cast);
    device::init();
    nostalre_client::run(EventLoop::new().expect("winit event loop"));
    tracing::info!("the game ended");
}

fn dirs() -> Dirs {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let bundle = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let documents = home.join("Documents");
    let support = home.join("Library/Application Support/nostalRE");
    Dirs {
        bundle,
        game: documents.join("nostalRE"),
        logs: documents.join("nostalRE-logs"),
        save: support.join("save"),
        documents,
        support,
    }
}

/// The last launch's logs stay as *.prev.log, this launch's start empty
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

/// The process's stdout and stderr (printf from the servers outside their logs, Rust panics) into a file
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
                // winit's iOS backend warns on every frame the game requests from about_to_wait
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,winit=error")),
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
        tracing::info!("env.txt: {}={}", key.trim(), value.trim());
        // SAFETY: before any thread of ours starts
        unsafe { std::env::set_var(key.trim(), value.trim()) };
    }
}

/// The servers' working directory: conf/db/npc linked into the bundle (it moves with every install, so the
/// links are made again each launch), a writable database copied once, rAthena's log folder.
fn stage(dirs: &Dirs) -> std::io::Result<()> {
    fs::create_dir_all(&dirs.support)?;
    fs::create_dir_all(&dirs.save)?;
    fs::create_dir_all(dirs.support.join("log"))?;
    fs::create_dir_all(&dirs.game)?;
    let server = dirs.bundle.join("server");
    for name in ["conf", "db", "npc"] {
        let link = dirs.support.join(name);
        if let Ok(meta) = fs::symlink_metadata(&link) {
            if meta.file_type().is_symlink() || meta.is_file() {
                fs::remove_file(&link)?;
            } else {
                fs::remove_dir_all(&link)?;
            }
        }
        // ti: a simulator slot's offset ports: conf/ a folder of links with the three port files written here
        if name == "conf" && port_offset() != 0 {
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

/// ti (mac/host's d37c): `to` as links to `from`'s entries, except import/login|char|map_conf.txt: copies with the
/// offset ports last (rAthena takes a key's last value)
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
                    Some("char_conf.txt") => {
                        format!("login_port: {}\nchar_port: {}\n", port(LOGIN_PORT), port(CHAR_PORT))
                    }
                    Some("map_conf.txt") => format!("char_port: {}\nmap_port: {}\n", port(CHAR_PORT), port(MAP_PORT)),
                    _ => {
                        std::os::unix::fs::symlink(file.path(), import.join(&fname))?;
                        continue;
                    }
                };
                let text = fs::read_to_string(file.path())?;
                fs::write(
                    import.join(&fname),
                    format!("{text}\n// PlayRO iOS host (simulator): NOSTALRE_PORT_OFFSET {}\n{ports}", port_offset()),
                )?;
            }
        } else {
            std::os::unix::fs::symlink(entry.path(), to.join(&name))?;
        }
    }
    tracing::info!(
        "conf: ports moved by {} ({}/{}/{}; simulator only)",
        port_offset(),
        port(LOGIN_PORT),
        port(CHAR_PORT),
        port(MAP_PORT)
    );
    Ok(())
}

/// The game folder's archives in the order the game reads them, as the Android launcher does (GameDir.archives):
/// DATA.INI's (data.grf without one), then official_data.grf when the folder has it and DATA.INI does not name it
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

/// config.json as the Android launcher writes it (NativeGame.prepare): what the game saved stays, the game files,
/// the local login server, the automatic login and (screen.rs) the UI scale are set
fn write_config(
    dirs: &Dirs,
    solo: Option<serde_json::Value>,
    screen: Option<&screen::Screen>,
    state: &mut serde_json::Value,
    blocked: bool,
) -> std::io::Result<()> {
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
            tracing::warn!(
                "{} is missing: copy the kRO client folder into Documents/nostalRE",
                archive.display()
            );
        }
    }
    let map = config.as_object_mut().expect("an object");
    map.insert(
        "grf_paths".into(),
        Value::Array(archives.iter().map(|p| Value::String(p.display().to_string())).collect()),
    );
    map.insert("bgm_path".into(), Value::String(dirs.game.join("BGM").display().to_string()));
    map.insert("install_dir".into(), Value::String(dirs.game.display().to_string()));
    // the loose data/ files (the English translation): a mirror under their decoded names, as Android's
    map.insert(
        "data_dir".into(),
        match loose_files(dirs) {
            Some(mirror) => Value::String(mirror.display().to_string()),
            None => Value::Null,
        },
    );
    // an iOS window fills its scene: without this the game asks winit for a 1024x768-point window (its desktop
    // default), which winit makes, off-centre and larger than the phone's screen
    map.insert("fullscreen".into(), Value::Bool(true));
    // NOSTALRE_UI_SCALE (env.txt, percent) forces a scale (comparing candidates); else the screen's default unless
    // the player chose one
    match std::env::var("NOSTALRE_UI_SCALE").ok().and_then(|v| v.parse::<f64>().ok()) {
        Some(forced) => {
            tracing::info!("UI scale: {forced}% (NOSTALRE_UI_SCALE)");
            map.insert("dpi_scale".into(), json!(forced));
        }
        None => {
            let scale = screen.map_or(250.0, screen::default_scale);
            screen::apply(map, scale, state);
        }
    }
    if let (Some(s), Some(dpi)) = (screen, map.get("dpi_scale").and_then(Value::as_f64)) {
        let units = dpi / 100.0;
        let (w, h) = screen::drawn_size(s);
        tracing::info!(
            "UI scale {dpi}%: the game draws on {w}x{h} pixels (the screen less the side insets), {:.0}x{:.0} units, \
             a unit {:.2} points",
            w / units,
            h / units,
            units / s.scale
        );
    }
    // NOSTALRE_MUTE=1 (env.txt; run-sim.sh sets it for every automated simulator run): no music, no sound effects
    if std::env::var("NOSTALRE_MUTE").is_ok_and(|v| v == "1") {
        map.insert("bgm_enabled".into(), Value::Bool(false));
        map.insert("sfx_enabled".into(), Value::Bool(false));
        tracing::info!("NOSTALRE_MUTE: music and sound effects off");
    }
    // d50: port 9 (discard: nothing listens) when another app holds ours, so the client cannot reach its servers
    let port = if blocked { 9 } else { port(LOGIN_PORT) };
    map.insert(
        "login_servers".into(),
        json!([{ "name": "PlayRO", "host": "127.0.0.1", "port": port }]),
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

/// The game folder's loose data/ files (Documents/nostalRE/data: the English text upstream's
/// scripts/import-english.py writes) as the game wants them, as Android's NativeGame.looseFiles does: their names are
/// CP949 bytes spelled as Latin-1 (the importer keeps the translation's spelling), the game looks for the Korean
/// itself, so it gets a mirror of symlinks under the decoded names, made again each launch (removed files go too)
/// d48: then the bundle's own extra data (`extra-data/data`: the Classic Payon maps, their minimaps and table rows,
/// ios/scripts/package.sh); a name the game folder already has keeps the game folder's file.
fn loose_files(dirs: &Dirs) -> Option<PathBuf> {
    let bundled = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("extra-data/data")));
    let roots: Vec<PathBuf> = [Some(dirs.game.join("data")), bundled]
        .into_iter()
        .flatten()
        .filter(|p| p.is_dir())
        .collect();
    if roots.is_empty() {
        return None;
    }
    let mirror = dirs.support.join("loose-data");
    let _ = fs::remove_dir_all(&mirror);
    let compose = std::env::var("NOSTALRE_LOOSE_COMPOSE").map_or(true, |v| v != "0");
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
                // composed first (loose-names: a copy made by devicectl stores "À" as "A" + U+0300, evidence d5);
                // NOSTALRE_LOOSE_COMPOSE=0 skips that, as the d5 build did (reproducing its Korean buttons)
                let relative = relative.to_string_lossy();
                let decoded = if compose {
                    loose_names::decoded(&relative)
                } else {
                    loose_names::decoded_as_given(&relative)
                };
                let link = mirror.join(&decoded);
                if let Some(parent) = link.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if std::os::unix::fs::symlink(&path, &link).is_ok() {
                    linked += 1;
                }
            }
        }
        tracing::info!(
            "loose data files: {linked} from {} linked under their decoded names (composed first: {compose})",
            loose.display()
        );
    }
    Some(mirror)
}

/// "player" -> "Player": the first character's default name
fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
}

/// The space left for the game folder (it needs about 4.5 GB), in the log so a copy can be checked first
fn log_free_space(dir: &Path) {
    let Ok(path) = CString::new(dir.display().to_string()) else { return };
    let mut stat: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(path.as_ptr(), &mut stat) } == 0 {
        let free = stat.f_bavail as u64 * stat.f_bsize as u64;
        let total = stat.f_blocks as u64 * stat.f_bsize as u64;
        tracing::info!(
            "free space: {:.1} GB of {:.1} GB",
            free as f64 / 1e9,
            total as f64 / 1e9
        );
    }
}

/// How long the game waits for the servers before an automatic login
const SOLO_WAIT: Duration = Duration::from_secs(15);

/// ti: NOSTALRE_SERVERS_WAIT (env.txt, seconds; simulator builds only) waits longer for the servers before the
/// automatic login: ios/scripts/sim/run.sh sets it, as a cold or busy slot's map server took 20-60 s to load its
/// NPC scripts and the game gave up selecting the character first ("No map server up yet"). A device keeps 15 s
/// (the launch watchdog)
fn solo_wait() -> Duration {
    let secs = if cfg!(target_abi = "sim") {
        std::env::var("NOSTALRE_SERVERS_WAIT").ok().and_then(|v| v.parse().ok())
    } else {
        None
    };
    secs.map_or(SOLO_WAIT, Duration::from_secs)
}
/// How long the map server may take to log in to the char server after its port opened
const MAP_CONNECT_WAIT: Duration = Duration::from_secs(120);

/// login, then char, then map: each started once the one before listens (char logs in to login, map to char).
/// True once the map server logged in to the char server (its log says so: then char is registered with login too).
/// Each server's main returned (its final save done): login, char, map, as `SERVERS` (Exit Game waits on them)
pub(crate) static SERVER_ENDED: [std::sync::atomic::AtomicBool; 3] =
    [const { std::sync::atomic::AtomicBool::new(false) }; 3];

/// d50: "<port> for the <server>: <error>" when one of the servers' ports cannot be bound (another app holds it)
fn ports_taken() -> Option<String> {
    for server in &SERVERS {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port(server.port));
        if let Err(e) = TcpListener::bind(addr) {
            return Some(format!("{} for the {}: {e}", port(server.port), server.name));
        }
    }
    None
}

pub(crate) fn start_servers(support: &Path, logs: &Path) -> bool {
    // a port taken (another copy on the simulator's host, which shares its network) would make rAthena exit()
    // the whole app when it fails to bind
    if let Some(taken) = ports_taken() {
        tracing::error!("port {taken} is taken: the in-app servers are not started");
        return false;
    }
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
                // rAthena keeps pointers into argv (SERVER_NAME): leaked, it lives as long as the server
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

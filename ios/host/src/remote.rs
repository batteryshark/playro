//! rs: Play online on the iOS host (the client's `nostalre_client::RemoteHooks`). Character select's Play online logs
//! the game in to another rAthena server (someone else's, or a PlayRO home server: docs/HOME-SERVER.md); then:
//!
//! - the cloud save pauses (cloud_save::set_remote: this save up if it changed, the lock let go) and carries on at
//!   Single player;
//! - a launch after the game was left on a remote server (config.json `remote_resume`, the client's) starts none of
//!   this device's servers: the game opens on its Connect screen, and Single player starts them then (`start_local`:
//!   the cloud's launch check first, the servers, the background save's observers, the cloud's session), as a normal
//!   launch does before the game;
//! - Exit Game with the servers never started just ends the app (lifecycle::save_and_quit).
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use nostalre_client::LocalServers;

const NOT_STARTED: u8 = 0;
const STARTING: u8 = 1;
const UP: u8 = 2;
const FAILED: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(NOT_STARTED);
/// The working directory and the logs folder, for a start on demand
static DIRS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

/// The servers were started by the launch (normally) or later by Single player
pub fn note_started(up: bool) {
    STATE.store(if up { UP } else { FAILED }, Ordering::SeqCst);
}

/// The launch starts the servers now (they are coming up)
pub fn note_starting() {
    STATE.store(STARTING, Ordering::SeqCst);
}

/// True once this launch or Single player started the servers (Exit Game then saves and stops them)
pub fn servers_started() -> bool {
    STATE.load(Ordering::SeqCst) != NOT_STARTED
}

/// config.json's `remote_resume` (the client sets it while the game is on a remote server)
pub fn resume_remote(support: &std::path::Path) -> bool {
    std::fs::read_to_string(support.join("config.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("remote_resume").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// Where `start_local` starts the servers (main, once)
pub fn init(support: PathBuf, logs: PathBuf) {
    let _ = DIRS.set((support, logs));
}

fn local_servers() -> LocalServers {
    match STATE.load(Ordering::SeqCst) {
        NOT_STARTED => LocalServers::NotStarted,
        STARTING => LocalServers::Starting,
        UP => LocalServers::Up,
        _ => LocalServers::Failed,
    }
}

fn changed(on: bool) {
    tracing::info!("play online: {}", if on { "the game is on a remote server" } else { "the game is back on this device's servers" });
    crate::cloud_save::set_remote(on);
}

/// Single player after a launch on a remote server: the cloud's launch check, then the three servers, on a thread
fn start_local() {
    if STATE.compare_exchange(NOT_STARTED, STARTING, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let Some((support, logs)) = DIRS.get().cloned() else {
        STATE.store(FAILED, Ordering::SeqCst);
        return;
    };
    std::thread::Builder::new()
        .name("servers".into())
        .spawn(move || {
            tracing::info!("play online: single player: starting this device's servers");
            // as a normal launch, before the servers open the save: a newer cloud save in, or this one up
            crate::cloud_save::at_launch();
            let up = crate::start_servers(&support, &logs);
            note_started(up);
            if up {
                crate::lifecycle::install();
                crate::cloud_save::session_started();
            }
            tracing::info!("play online: this device's servers {}", if up { "are up" } else { "did not start" });
        })
        .expect("the servers' supervisor thread");
}

pub fn hooks() -> nostalre_client::RemoteHooks {
    nostalre_client::RemoteHooks { changed, local_servers, start_local }
}

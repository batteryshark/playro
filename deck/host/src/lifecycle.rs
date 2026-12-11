//! Saving before the game can be lost, the Deck's twin of ios/host/src/lifecycle.rs:
//! - Exit Game (the client's exit hook), the window closed, SIGTERM/SIGINT/SIGHUP (Steam's "Exit game" sends
//!   SIGTERM, a logout SIGHUP): the map server saves every online character (map_save.cpp
//!   nostalre_map_save_all), then the map, char and login servers stop in that order (each saves as it stops);
//! - sleep: logind's PrepareForSleep(true), held back by a delay inhibitor taken at start, so the save reaches the
//!   database before the Deck suspends (a suspended Deck can run out of battery or be powered off); the inhibitor
//!   is taken again on resume;
//! - between those, the map server's own autosave, every 60 s on the Deck (conf/import/map_conf.txt, install.sh).
//!
//! Each step is logged with its time.

use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn nostalre_map_save_all() -> u32;
    fn nostalre_map_saved(count: *mut c_int) -> u32;
    fn nostalre_login_shutdown();
    fn nostalre_char_shutdown();
    fn nostalre_map_shutdown();
}

/// How long the map server may take to send the characters before the servers stop anyway (as iOS)
const EXIT_SAVE_WAIT: Duration = Duration::from_secs(2);
/// ...and each server to stop after it was asked (its own final save included)
const EXIT_STOP_WAIT: Duration = Duration::from_secs(3);
/// Between the map server's stop and the char server's: the char server writes what the map server sent last
const EXIT_WRITE_GRACE: Duration = Duration::from_millis(500);
/// Sleep: the map server's send, then the char server's write (as iOS's background save)
const SLEEP_SAVE_WAIT: Duration = Duration::from_secs(4);
const SLEEP_WRITE_GRACE: Duration = Duration::from_millis(1500);

/// The stop runs once, whichever way out comes first
static STOPPING: AtomicBool = AtomicBool::new(false);

/// Asks the map server to save every online character and waits for it (at most `wait`): whether it did
fn save_now(reason: &str, wait: Duration) -> bool {
    let started = Instant::now();
    let ticket = unsafe { nostalre_map_save_all() };
    tracing::info!("{reason}: the map server saves the online characters (request {ticket})");
    let mut count: c_int = 0;
    while unsafe { nostalre_map_saved(&mut count) } < ticket {
        if started.elapsed() > wait {
            tracing::warn!("{reason}: no save of request {ticket} in {wait:?}");
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    tracing::info!(
        "{reason}: map server sent {count} character(s) to the char server {:.0} ms after request {ticket}",
        started.elapsed().as_secs_f64() * 1000.0
    );
    note_saved();
    true
}

/// The local time's hour and minute
fn local_hm() -> Option<(u8, u8)> {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    (!unsafe { libc::localtime_r(&now, &mut tm) }.is_null()).then_some((tm.tm_hour as u8, tm.tm_min as u8))
}

/// pA2: a forced save reached the database now: "last saved hh:mm" (local time) for the UI
pub(crate) fn note_saved() {
    if let Some((h, m)) = local_hm() {
        nostalre_client::save_status::note_saved(h, m);
    }
}

/// d56b (mA-3 as on iOS): the cloud save took a copy now (the shared ios/host/src/cloud_save.rs `synced` calls it):
/// the HUD's "Synced" toast
pub(crate) fn note_synced() {
    if let Some((h, m)) = local_hm() {
        nostalre_client::save_status::note_synced(h, m);
    }
}

/// d57g (nc's note_sync_failed, which the shared ios/host/src/cloud_save.rs calls): an upload to the cloud save
/// failed now: a chat line and a small toast, as on iOS
pub(crate) fn note_sync_failed(why: &str) {
    if let Some((h, m)) = local_hm() {
        nostalre_client::save_status::note_sync_failed(h, m, why);
    }
}

/// pA2: the window lost focus (minimized, another app in front; the client's focus-lost hook, at most every 30 s):
/// the save on its own thread, then the cloud copy (when it is on and changed)
pub fn save_on_focus_lost() {
    if STOPPING.load(Ordering::SeqCst) || !crate::SERVERS_STARTED.load(Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("focus-save".into()).spawn(|| {
        if save_now("focus lost", FOCUS_SAVE_WAIT) {
            std::thread::sleep(FOCUS_WRITE_GRACE);
            crate::cloud_save::flush("focus lost");
        }
    });
}

/// pA2: the focus-lost save's wait for the map server, and the char server's write after it (as iOS's background)
const FOCUS_SAVE_WAIT: Duration = Duration::from_secs(8);
const FOCUS_WRITE_GRACE: Duration = Duration::from_millis(1500);

/// The save, then the servers stopped in order (map, char, login), on the calling thread. Once per process.
pub fn save_and_stop(reason: &str) {
    // d29: the servers stop on purpose: the client does not try to reconnect
    nostalre_client::set_quitting();
    if STOPPING.swap(true, Ordering::SeqCst) {
        return;
    }
    if !crate::SERVERS_STARTED.load(Ordering::SeqCst) {
        return;
    }
    let started = Instant::now();
    save_now(reason, EXIT_SAVE_WAIT);
    let stop = |name: &str, shutdown: unsafe extern "C" fn(), index: usize| {
        let asked = Instant::now();
        unsafe { shutdown() };
        while !crate::SERVER_ENDED[index].load(Ordering::SeqCst) {
            if asked.elapsed() > EXIT_STOP_WAIT {
                tracing::warn!("{reason}: {name} still running {EXIT_STOP_WAIT:?} after being asked to stop");
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        tracing::info!("{reason}: {name} stopped in {:.0} ms", asked.elapsed().as_secs_f64() * 1000.0);
    };
    stop("map-server", nostalre_map_shutdown, 2);
    std::thread::sleep(EXIT_WRITE_GRACE);
    stop("char-server", nostalre_char_shutdown, 1);
    stop("login-server", nostalre_login_shutdown, 0);
    tracing::info!("{reason}: servers stopped {:.0} ms after the request", started.elapsed().as_secs_f64() * 1000.0);
    // d31: the final copy up to the cloud (when it is on), the lock let go
    crate::cloud_save::finish();
}

/// Exit Game (the client's exit hook): on its own thread, the save and stop, then the process ends
pub fn save_and_quit() {
    std::thread::Builder::new()
        .name("exit-game".into())
        .spawn(|| {
            save_and_stop("exit game");
            tracing::info!("exit: quitting");
            end_process();
        })
        .expect("a thread");
}

/// pA5: the process ends right after the save, the servers' stop and the cloud flush: `_exit`, not `exit`. exit() ran
/// the atexit teardown (Mesa's EGL display among it) while the render loop was still drawing: the panic in wgpu's
/// GLES backend ~2 s after a SIGTERM (d38-d39 checks). As mac/host/src/lifecycle.rs's end_process: everything worth
/// keeping is written by then (the database by the servers, the log unbuffered).
pub fn end_process() -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    unsafe { libc::_exit(0) }
}

const SIGNALS: [c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

fn signal_set() -> libc::sigset_t {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for s in SIGNALS {
            libc::sigaddset(&mut set, s);
        }
        set
    }
}

/// Blocks SIGTERM/SIGINT/SIGHUP in the calling thread (main, before any other starts: every thread inherits it);
/// `install` waits for them on a thread of its own
pub fn block_signals() {
    let set = signal_set();
    unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut()) };
}

/// The signal thread and the sleep watcher, for the rest of the process
pub fn install() {
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(|| {
            let set = signal_set();
            let mut sig: c_int = 0;
            if unsafe { libc::sigwait(&set, &mut sig) } != 0 {
                return;
            }
            tracing::info!("signal {sig}: saving and stopping");
            save_and_stop("signal");
            end_process();
        })
        .expect("a thread");
    std::thread::Builder::new()
        .name("sleep-watch".into())
        .spawn(|| {
            if let Err(e) = watch_sleep() {
                tracing::warn!("sleep: logind not watched ({e}): only the autosave covers a suspend");
            }
        })
        .expect("a thread");
    tracing::info!("saving on exit, on signals and before sleep: installed");
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Manager {
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<zbus::zvariant::OwnedFd>;
    #[zbus(signal)]
    fn prepare_for_sleep(&self, start: bool) -> zbus::Result<()>;
}

/// logind's delay inhibitor: held until the save before sleep is done
fn inhibit(manager: &ManagerProxyBlocking) -> Option<zbus::zvariant::OwnedFd> {
    match manager.inhibit("sleep", "nostalRE", "Saving the game before sleep", "delay") {
        Ok(fd) => Some(fd),
        Err(e) => {
            tracing::warn!("sleep: no delay inhibitor ({e}): the save may not finish before the Deck sleeps");
            None
        }
    }
}

fn watch_sleep() -> zbus::Result<()> {
    let connection = zbus::blocking::Connection::system()?;
    let manager = ManagerProxyBlocking::new(&connection)?;
    let signals = manager.receive_prepare_for_sleep()?;
    let mut lock = inhibit(&manager);
    tracing::info!("sleep: watching logind's PrepareForSleep (delay inhibitor held: {})", lock.is_some());
    for signal in signals {
        let Ok(args) = signal.args() else { continue };
        if args.start {
            let started = Instant::now();
            if !STOPPING.load(Ordering::SeqCst) && crate::SERVERS_STARTED.load(Ordering::SeqCst) {
                save_now("sleep", SLEEP_SAVE_WAIT);
                std::thread::sleep(SLEEP_WRITE_GRACE);
                // d31: the save up to the cloud before the Deck sleeps (when it is on and changed)
                crate::cloud_save::flush("sleep");
            }
            tracing::info!(
                "sleep: save done {:.0} ms after PrepareForSleep; letting the Deck sleep",
                started.elapsed().as_secs_f64() * 1000.0
            );
            lock = None;
        } else {
            tracing::info!("sleep: resumed");
            // d31: the cloud save's lock again (let go before sleep)
            crate::cloud_save::resume("awake");
            if lock.is_none() {
                lock = inhibit(&manager);
            }
        }
    }
    drop(lock);
    Ok(())
}

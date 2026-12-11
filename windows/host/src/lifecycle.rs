//! Saving before the game can be lost, the Windows twin of mac/host/src/lifecycle.rs:
//! - Exit Game (the client's exit hook) and the window closed (its X, Alt+F4): the map server saves every online
//!   character (map_save.cpp nostalre_map_save_all), then the map, char and login servers stop in that order (each
//!   saves as it stops);
//! - the window losing focus (Alt+Tab, minimized): a save on its own thread, as on the Mac;
//! - between those, the map server's own autosave, every 60 s (conf/import/map_conf.txt, windows/build.sh). It also
//!   covers what Windows ends without asking: a log-off or shutdown with the game open, Task Manager's End task.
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
/// failed now (`why` in a few words): a chat line and a small toast, as on iOS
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

/// The process ends right after the save and the servers' stop: TerminateProcess, not exit(). exit() (and
/// ExitProcess) would run the server DLLs' C++ static destructors and DLL detach while other threads (the render loop,
/// a server that did not stop in time) may still use them: the Mac's crashes 112811 and 112506. Everything worth
/// keeping is already written: the database by the servers, the log lines unbuffered.
pub fn end_process() -> ! {
    use std::io::Write;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    unsafe {
        TerminateProcess(GetCurrentProcess(), 0);
    }
    // not reached
    std::process::abort()
}

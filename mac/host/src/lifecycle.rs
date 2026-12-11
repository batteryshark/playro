//! Saving before the game can be lost, the Mac's twin of deck/host/src/lifecycle.rs:
//! - Exit Game (the client's exit hook), the window closed, Quit (Cmd+Q: the app delegate's
//!   applicationShouldTerminate:, hook_quit), SIGTERM/SIGINT/SIGHUP (a logout, `kill`): the map server saves
//!   every online character (map_save.cpp nostalre_map_save_all), then the map, char and login servers stop in that
//!   order (each saves as it stops);
//! - between those, the map server's own autosave, every 60 s (conf/import/map_conf.txt, mac/build.sh). A sleeping
//!   Mac keeps the process (and the game) frozen as it was.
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

/// The process ends right after the save and the servers' stop: `_exit`, not `exit`. exit() would run the C++ static
/// destructors of the server dylibs and the client's thread-local teardown while other threads (the render loop, a
/// server that did not stop in time) may still use them: crash 112811 (the char server's regex used after exit()
/// freed it) and 112506 (a log line after the main thread's thread-locals were gone). Everything worth keeping is
/// already written: the database by the servers, the log lines unbuffered.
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
    let mut set = signal_set();
    // SIGUSR1: a test screenshot (shot.rs), waited for on a thread of its own too
    unsafe {
        libc::sigaddset(&mut set, libc::SIGUSR1);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut())
    };
}

/// The signal thread and the test screenshots' (into `shots`), for the rest of the process
pub fn install(shots: std::path::PathBuf) {
    std::thread::Builder::new()
        .name("screenshots".into())
        .spawn(move || {
            let set = unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGUSR1);
                set
            };
            loop {
                let mut sig: c_int = 0;
                if unsafe { libc::sigwait(&set, &mut sig) } != 0 {
                    return;
                }
                match crate::shot::take(&shots) {
                    Ok(path) => tracing::info!("screenshot: {}", path.display()),
                    Err(e) => tracing::warn!("screenshot: {e}"),
                }
            }
        })
        .expect("a thread");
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
    tracing::info!("saving on exit, on Quit and on signals: installed");
}

/// Quit (Cmd+Q, the Dock's Quit, a logout): AppKit asks the app delegate `applicationShouldTerminate:` before it
/// ends the process with exit(). winit's delegate (WinitApplicationDelegate, declared by `EventLoop::new`) does not
/// answer it, so it is added here. It cancels AppKit's terminate and closes the game's window instead, so Quit takes
/// the window-close path: the client saves its config and leaves its loop, main saves and stops the servers and ends
/// the process (`end_process`). Without a window it saves and ends the process here.
pub fn hook_quit() {
    use std::ffi::{CString, c_char, c_void};
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn class_addMethod(cls: *mut c_void, sel: *const c_void, imp: *const c_void, types: *const c_char) -> bool;
        fn objc_msgSend();
    }
    fn sel(name: &str) -> *const c_void {
        let c = CString::new(name).expect("name");
        unsafe { sel_registerName(c.as_ptr()) }
    }
    extern "C" fn should_terminate(_this: *mut c_void, _sel: *const c_void, _sender: *mut c_void) -> usize {
        unsafe {
            let send_id = std::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void>(
                objc_msgSend as *const (),
            );
            let send_count = std::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, *const c_void) -> usize>(
                objc_msgSend as *const (),
            );
            let send_index = std::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> *mut c_void>(
                objc_msgSend as *const (),
            );
            let send_obj = std::mem::transmute::<_, unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void)>(
                objc_msgSend as *const (),
            );
            let app = send_id(objc_getClass(c"NSApplication".as_ptr()), sel("sharedApplication"));
            let windows = send_id(app, sel("windows"));
            let mut closed = 0;
            for i in 0..send_count(windows, sel("count")) {
                let w = send_index(windows, sel("objectAtIndex:"), i);
                // the game's window (winit's WinitWindow), visible
                if send_count(w, sel("isVisible")) & 0xff != 0 {
                    send_obj(w, sel("performClose:"), std::ptr::null_mut());
                    closed += 1;
                }
            }
            if closed > 0 {
                tracing::info!("quit: the window closes (the window-close path saves and stops)");
                return 0; // NSTerminateCancel
            }
        }
        save_and_stop("quit");
        tracing::info!("quit: no window: saved, ending the process");
        end_process();
    }
    let class = CString::new("WinitApplicationDelegate").expect("name");
    let types = CString::new("Q@:@").expect("types");
    unsafe {
        let cls = objc_getClass(class.as_ptr());
        if cls.is_null() {
            tracing::warn!("quit: no WinitApplicationDelegate class: Cmd+Q is not saved (the autosave covers it)");
            return;
        }
        let added = class_addMethod(cls, sel("applicationShouldTerminate:"), should_terminate as *const c_void, types.as_ptr());
        tracing::info!("quit: applicationShouldTerminate: added to winit's delegate: {added}");
    }
}

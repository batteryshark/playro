//! Saving when the app leaves the screen: iOS suspends a backgrounded app and may end it without a word (memory, a
//! swipe in the app switcher), which would lose what the player did since the map server's last autosave. On
//! UIApplicationWillResignActive (the app switcher opening, the Home gesture starting) and again on
//! UIApplicationDidEnterBackground the host asks the map server to save every online character (map_save.cpp: on
//! the map server's own thread, within 100 ms), the second inside a UIKit background task, so iOS lets the save
//! finish first. Each step is logged with its time.

use std::ffi::{CString, c_int};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

unsafe extern "C" {
    fn nostalre_map_save_all() -> u32;
    fn nostalre_map_saved(count: *mut c_int) -> u32;
    fn nostalre_login_shutdown();
    fn nostalre_char_shutdown();
    fn nostalre_map_shutdown();
}

/// Exit Game (d14): how long the map server may take to send the characters before the servers stop anyway
const EXIT_SAVE_WAIT: Duration = Duration::from_secs(2);
/// ...and each server to stop after it was asked (its own final save included)
const EXIT_STOP_WAIT: Duration = Duration::from_secs(3);
/// Between the map server's stop and the char server's: the char server writes what the map server sent last
const EXIT_WRITE_GRACE: Duration = Duration::from_millis(500);

/// Exit Game (d14; the client's exit hook, `nostalre_client::set_exit_hook`): on its own thread, the same save as
/// on leaving the screen, waited for (at most `EXIT_SAVE_WAIT`), then the map, char and login servers stopped in
/// that order (each saves as it stops), then the process ends. Each step is logged.
pub fn save_and_quit() {
    // d29: the servers stop on purpose: the client does not try to reconnect
    nostalre_client::set_quitting();
    clear_resume_point();
    // d25: Exit Game: the backlight back first (main thread)
    crate::tv::restore_now("exit game");
    // rs: a launch on a remote server that never started this device's servers: nothing of theirs to save or stop
    if !crate::remote::servers_started() {
        tracing::info!("exit: this device's servers were never started (Play online): quitting");
        std::process::exit(0);
    }
    std::thread::Builder::new()
        .name("exit-game".into())
        .spawn(|| {
            let started = Instant::now();
            let ticket = unsafe { nostalre_map_save_all() };
            tracing::info!("exit: the map server saves the online characters (request {ticket})");
            let mut count: c_int = 0;
            while unsafe { nostalre_map_saved(&mut count) } < ticket {
                if started.elapsed() > EXIT_SAVE_WAIT {
                    tracing::warn!("exit: no save of request {ticket} in {EXIT_SAVE_WAIT:?}; stopping the servers anyway");
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            if unsafe { nostalre_map_saved(&mut count) } >= ticket {
                tracing::info!(
                    "exit: map server sent {count} character(s) to the char server {:.0} ms after request {ticket}",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
            // a server has stopped when its main returned (after its own final save), not when its loop ended
            let stop = |name: &str, shutdown: unsafe extern "C" fn(), index: usize| {
                let asked = Instant::now();
                unsafe { shutdown() };
                while !crate::SERVER_ENDED[index].load(Ordering::SeqCst) {
                    if asked.elapsed() > EXIT_STOP_WAIT {
                        tracing::warn!("exit: {name} still running {EXIT_STOP_WAIT:?} after being asked to stop");
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                tracing::info!("exit: {name} stopped in {:.0} ms", asked.elapsed().as_secs_f64() * 1000.0);
            };
            stop("map-server", nostalre_map_shutdown, 2);
            std::thread::sleep(EXIT_WRITE_GRACE);
            stop("char-server", nostalre_char_shutdown, 1);
            stop("login-server", nostalre_login_shutdown, 0);
            // d31: the final copy up to the cloud (when it is on), the lock let go
            crate::cloud_save::finish();
            tracing::info!("exit: quitting the app {:.0} ms after Exit Game", started.elapsed().as_secs_f64() * 1000.0);
            std::process::exit(0);
        })
        .expect("a thread");
}

/// mA-2 quick resume: the database, host-state.json and the player's account (main sets them at launch)
static RESUME: OnceLock<(PathBuf, PathBuf, i64)> = OnceLock::new();

pub(crate) fn set_resume_paths(db: PathBuf, state: PathBuf, account_id: i64) {
    let _ = RESUME.set((db, state, account_id));
}

/// mA-2: host-state.json's `resume_char` set to `char_id` (None: removed)
fn write_resume_char(char_id: Option<i64>, why: &str) {
    let Some((_, state_path, _)) = RESUME.get() else { return };
    let mut state: serde_json::Value = std::fs::read_to_string(state_path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    let old = state.get("resume_char").and_then(|v| v.as_i64());
    if old == char_id {
        return;
    }
    match char_id {
        Some(id) => state["resume_char"] = serde_json::json!(id),
        None => {
            state.as_object_mut().map(|m| m.remove("resume_char"));
        }
    }
    if let Ok(text) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(state_path, text);
    }
    match char_id {
        Some(id) => tracing::info!("quick resume: {why}: the next launch enters char {id} directly"),
        None => tracing::info!("quick resume: {why}: the next launch shows character select"),
    }
}

/// mA-2: after the background save: the character in the game now is the one a launch after iOS ended the app
/// enters directly (no character select); at character select, none
fn note_resume_point() {
    let Some((db, _, account)) = RESUME.get() else { return };
    match crate::account::online_character(db, *account) {
        Ok(id) => write_resume_char(id, "in the background"),
        Err(e) => tracing::warn!("quick resume: reading the character in play: {e}"),
    }
}

/// mA-2: Exit Game: a deliberate end, the next launch shows character select as before
fn clear_resume_point() {
    write_resume_char(None, "exit game");
}

/// The local time's hour and minute
pub(crate) fn local_hm() -> Option<(u8, u8)> {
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

/// mA-3: the cloud save took a copy now (nc: a chat line)
pub(crate) fn note_synced() {
    if let Some((h, m)) = local_hm() {
        nostalre_client::save_status::note_synced(h, m);
    }
}

/// nc: an upload to the cloud save failed now (`why` in a few words): a chat line and a small toast
pub(crate) fn note_sync_failed(why: &str) {
    if let Some((h, m)) = local_hm() {
        nostalre_client::save_status::note_sync_failed(h, m, why);
    }
}

/// UIBackgroundTaskInvalid
const INVALID_TASK: usize = 0;
/// How long the map server may take to send the characters (its loop turns every few ms to a second)
const SAVE_WAIT: Duration = Duration::from_secs(8);
/// After the map server sent them: the char server writes them to the database as they arrive
const WRITE_GRACE: Duration = Duration::from_millis(1500);

static TASK: AtomicUsize = AtomicUsize::new(INVALID_TASK);

fn ns_string(text: &str) -> *mut AnyObject {
    let text = CString::new(text).expect("no NUL");
    unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
}

fn end_task() {
    let task = TASK.swap(INVALID_TASK, Ordering::SeqCst);
    if task != INVALID_TASK {
        // endBackgroundTask: may be called from any thread
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let _: () = msg_send![app, endBackgroundTask: task];
        }
    }
}

/// Waits (on its own thread) for the map server to carry out save request `ticket`, logging the time it took; ends
/// the background task after the char server's write grace, if `end` (the background save)
fn await_save(ticket: u32, reason: &'static str, end: bool) {
    std::thread::Builder::new()
        .name("background-save".into())
        .spawn(move || {
            let started = Instant::now();
            let mut count: c_int = 0;
            while unsafe { nostalre_map_saved(&mut count) } < ticket {
                if started.elapsed() > SAVE_WAIT {
                    tracing::warn!("{reason}: the map server did not save request {ticket} in {SAVE_WAIT:?}");
                    if end {
                        end_task();
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            tracing::info!(
                "{reason}: map server sent {count} character(s) to the char server {:.0} ms after request {ticket}",
                started.elapsed().as_secs_f64() * 1000.0
            );
            if !end {
                note_saved();
            }
            if end {
                std::thread::sleep(WRITE_GRACE);
                note_saved();
                note_resume_point();
                // d31: the save up to the cloud (when it is on and changed) inside the background time
                crate::cloud_save::flush("background");
                end_task();
                tracing::info!(
                    "background save done ({:.0} ms after request {ticket})",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        })
        .expect("a thread");
}

/// On the main thread, when the app is about to lose the screen (the app switcher, a notification pulled down, the
/// Home gesture starting): the save starts then, before the background
fn will_resign_active() {
    // d22: TV mode's dark phone: the backlight back as the player had it before the app leaves the screen
    crate::tv::restore_now("resign active");
    let ticket = unsafe { nostalre_map_save_all() };
    tracing::info!("inactive: the map server saves the online characters (request {ticket})");
    await_save(ticket, "inactive", false);
}

/// d31: the app is in front again (after the background, a notification pulled down): the cloud save carries on
fn became_active() {
    crate::cloud_save::resume("in front again");
}

/// On the main thread (the notification's), when the app went to the background
fn entered_background() {
    // d25: the phone's backlight back (TV mode's dark phone) before anything else
    crate::tv::restore_now("background");
    let expired = RcBlock::new(|| {
        tracing::warn!("background time ran out before the save finished");
        end_task();
    });
    let task: usize = unsafe {
        let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
        msg_send![app, beginBackgroundTaskWithExpirationHandler: &*expired]
    };
    if task == INVALID_TASK {
        tracing::warn!("in the background: iOS gave no background time (UIBackgroundTaskInvalid)");
    }
    TASK.store(task, Ordering::SeqCst);
    let ticket = unsafe { nostalre_map_save_all() };
    tracing::info!("in the background: the map server saves the online characters (request {ticket}, task {task})");
    await_save(ticket, "background", true);
}

pub(crate) fn observe(center: *mut AnyObject, name: &str, handler: fn()) {
    let block = RcBlock::new(move |_notification: *mut AnyObject| handler());
    unsafe {
        let name = ns_string(name);
        let observer: *mut AnyObject = msg_send![
            center,
            addObserverForName: name,
            object: std::ptr::null_mut::<AnyObject>(),
            queue: std::ptr::null_mut::<AnyObject>(),
            usingBlock: &*block
        ];
        // the registration lasts as long as the app: its token is kept
        let _: *mut AnyObject = msg_send![observer, retain];
    }
}

/// Observes UIApplicationWillResignActive and UIApplicationDidEnterBackground for the rest of the process (main
/// thread, before the game)
pub fn install() {
    unsafe {
        let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
        observe(center, "UIApplicationWillResignActiveNotification", will_resign_active);
        observe(center, "UIApplicationDidEnterBackgroundNotification", entered_background);
        // d31: back in front: the cloud save's lock again
        observe(center, "UIApplicationDidBecomeActiveNotification", became_active);
    }
    tracing::info!("saving on leaving the screen: observers installed (resign active, background)");
}

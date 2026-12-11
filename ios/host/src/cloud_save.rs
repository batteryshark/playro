//! d31: Cloud save, optional (Settings > Gameplay > Cloud save, Off by default). One save on the player's own server
//! (cloud/README.md: HTTPS to a playro_cloud.py the player runs) followed across the iPhone, the
//! Mac and the Deck. Shared by path by the three hosts, as save_data.rs.
//!
//! - At launch, before the servers (`at_launch`): the server's meta. Only the cloud changed since this device's last
//!   sync: its save is downloaded and put in place (this device's kept as ragnarok.db.before-cloud-<stamp>). Only
//!   this device changed: its save goes up. The server is empty: this device's save seeds it. Both changed, or the
//!   save is in use on another device (a fresh lock): asked in the game (`question` / `answer`, the client's confirm).
//!   The game UI does not exist before the servers start, so a save chosen there loads at the next launch (Import's
//!   way: the game saves and closes, the next launch puts it in place), this device's kept as a backup.
//! - While playing (`session_started`): the lock's heartbeat every 2 minutes, the save up every 5 minutes when it
//!   changed; up at once when the app goes to the background or the Deck sleeps (`flush`), and at Exit Game after the
//!   servers stopped (`finish`, which also lets the lock go).
//! - Offline: the game plays this device's save, marked dirty; it syncs when the server answers again.
//! - The save sent is Export's consistent copy (`VACUUM INTO`, save_data::snapshot); a download is checked (sha256, an
//!   rAthena database) before it goes anywhere.
//! - The server, token and device name come from Settings, or from cloud-save*.txt in the exports folder (url=, token=,
//!   device= lines; read once at launch, then renamed cloud-save.txt.used): the iPhone's keyboard cannot paste.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::save_data;

/// The lock's heartbeat, the periodic upload
const HEARTBEAT: Duration = Duration::from_secs(120);
const UPLOAD_EVERY: Duration = Duration::from_secs(300);

/// UPLOAD_EVERY, or NOSTALRE_CLOUD_UPLOAD_SECS (tests: the d35 soak uploads every 30 s)
fn upload_every() -> Duration {
    std::env::var("NOSTALRE_CLOUD_UPLOAD_SECS").ok().and_then(|v| v.parse().ok()).map_or(UPLOAD_EVERY, Duration::from_secs)
}
/// At launch the main thread waits at most this for the server (iOS's launch watchdog)
const CONNECT: Duration = Duration::from_secs(4);
const TRANSFER: Duration = Duration::from_secs(30);
/// Backups of this device's save kept when a cloud save replaced it
const KEEP_BACKUPS: usize = 5;

struct Setup {
    support: PathBuf,
    save: PathBuf,
    exports: PathBuf,
    default_device: &'static str,
    /// Exit Game's save and quit (a chosen cloud save loads at the next launch)
    quit: fn(),
}

/// What cloud.json keeps (Application Support / the support folder, never Documents)
#[derive(Clone, Default)]
struct State {
    enabled: bool,
    url: String,
    token: String,
    device: String,
    /// The cloud version this device's save matches (None: never synced here)
    last_version: Option<u64>,
    /// The sha256 of the copy sent or received then
    last_sha: Option<String>,
    /// This device may have changes the cloud lacks (set while playing, cleared by a final upload or a download)
    dirty: bool,
    status: String,
}

#[derive(Clone, Debug, Default)]
struct Meta {
    version: u64,
    sha256: Option<String>,
    updated_at: Option<i64>,
    device: Option<String>,
    lock_device: Option<String>,
    lock_fresh: bool,
    lock_age: i64,
}

#[derive(Debug)]
enum NetErr {
    /// No answer (offline, the network down, a timeout)
    Offline(String),
    /// The server's refusal: 401 token, 409 version, 423 locked (with its meta)
    Status(u16, Option<Meta>),
    Bad(String),
}

#[derive(Clone, Copy, Debug)]
enum Ask {
    /// Both changed: use the cloud's?
    Conflict,
    /// In use on another device: take over?
    TakeOver,
    /// First enable over a cloud that has a save: replace this device's?
    Replace,
    /// Sync now found a newer cloud save and nothing changed here: load it?
    LoadNewer,
    /// d35: something the player must know (a save that failed its check was replaced); either answer just closes it
    Notice,
}

static SETUP: OnceLock<Setup> = OnceLock::new();
static STATE: Mutex<Option<State>> = Mutex::new(None);
static QUESTIONS: Mutex<VecDeque<(u32, String)>> = Mutex::new(VecDeque::new());
static ASKED: Mutex<Vec<(u32, Ask, Meta)>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
/// This session holds the server's lock
static LOCK_HELD: AtomicBool = AtomicBool::new(false);
/// The player chose not to take over (or a takeover elsewhere): this session does not sync
static STANDING_DOWN: AtomicBool = AtomicBool::new(false);
/// A cloud save waits for the next launch: nothing more goes up from this session
static SUPPRESS: AtomicBool = AtomicBool::new(false);
/// The game is running (the servers started)
static SESSION: AtomicBool = AtomicBool::new(false);
/// This device's save had changes at launch that the cloud lacked
static CHANGED_AT_LAUNCH: AtomicBool = AtomicBool::new(false);
/// One sync at a time
static BUSY: Mutex<()> = Mutex::new(());
/// rs: the game plays on a remote server (Play online): nothing syncs, the lock is let go
static REMOTE: AtomicBool = AtomicBool::new(false);

/// rs: Play online: on a remote server the cloud save pauses (this device's save is the single-player one and does
/// not change there): the save up if it changed and the lock let go, so another device can play; back to single
/// player, the lock again and the cloud compared, as after the background
pub fn set_remote(on: bool) {
    if REMOTE.swap(on, Ordering::SeqCst) == on {
        return;
    }
    if on {
        tracing::info!("cloud: playing on a remote server: paused");
        std::thread::Builder::new().name("cloud-remote".into()).spawn(|| flush_now("playing on a remote server")).ok();
    } else {
        tracing::info!("cloud: back to single player: carrying on");
        resume("back to single player");
    }
}

/// Once, before `at_launch`: where things are, the device's default name, Exit Game
pub fn init(support: PathBuf, save: PathBuf, exports: PathBuf, default_device: &'static str, quit: fn()) {
    let _ = SETUP.set(Setup { support, save, exports, default_device, quit });
    let mut st = load();
    if st.device.is_empty() {
        st.device = default_device.to_string();
    }
    st.status = if st.enabled { "Checking…".into() } else { "Off".into() };
    *STATE.lock().unwrap() = Some(st);
    import_file();
}

/// The client's hooks (Settings › Gameplay › Cloud save, the questions)
pub fn hooks() -> nostalre_client::CloudHooks {
    nostalre_client::CloudHooks { settings, set, sync_now, status, question, answer }
}

fn state() -> State {
    STATE.lock().unwrap().clone().unwrap_or_default()
}

fn update(f: impl FnOnce(&mut State)) {
    let mut g = STATE.lock().unwrap();
    if let Some(st) = g.as_mut() {
        f(st);
        save(st);
    }
}

fn set_status(text: impl Into<String>) {
    let text = text.into();
    tracing::info!("cloud: {text}");
    update(|st| st.status = text);
}

fn path() -> Option<PathBuf> {
    SETUP.get().map(|s| s.support.join("cloud.json"))
}

fn load() -> State {
    let v: Value = path().and_then(|p| fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    State {
        enabled: v["enabled"].as_bool().unwrap_or(false),
        url: v["url"].as_str().unwrap_or("").to_string(),
        token: v["token"].as_str().unwrap_or("").to_string(),
        device: v["device"].as_str().unwrap_or("").to_string(),
        last_version: v["last_version"].as_u64(),
        last_sha: v["last_sha"].as_str().map(str::to_string),
        dirty: v["dirty"].as_bool().unwrap_or(false),
        status: String::new(),
    }
}

fn save(st: &State) {
    let Some(p) = path() else { return };
    let v = json!({
        "enabled": st.enabled, "url": st.url, "token": st.token, "device": st.device,
        "last_version": st.last_version, "last_sha": st.last_sha, "dirty": st.dirty,
    });
    let tmp = p.with_extension("json.tmp");
    if fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap_or_default()).is_ok() {
        let _ = fs::rename(&tmp, &p);
    }
}

/// cloud-save*.txt in the exports folder (cloud-save.txt, cloud-save-phone.txt...): its url / token / device go into
/// the settings, then it is renamed cloud-save.txt.used (d32: any such name; the first by name when there are several)
fn import_file() {
    let Some(s) = SETUP.get() else { return };
    let mut found: Vec<PathBuf> = fs::read_dir(&s.exports)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("cloud-save") && n.ends_with(".txt")))
        .collect();
    found.sort();
    let Some(file) = found.into_iter().next() else { return };
    let Ok(text) = fs::read_to_string(&file) else { return };
    let mut got = Vec::new();
    update(|st| {
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim().to_string();
            match k.trim() {
                "url" if !v.is_empty() => (st.url, got) = (v, [got.clone(), vec!["server"]].concat()),
                "token" if !v.is_empty() => (st.token, got) = (v, [got.clone(), vec!["token"]].concat()),
                "device" if !v.is_empty() => (st.device, got) = (v, [got.clone(), vec!["device name"]].concat()),
                _ => {}
            }
        }
    });
    let _ = fs::rename(&file, s.exports.join("cloud-save.txt.used"));
    tracing::info!("cloud: {} read from {} ({})", got.join(", "), file.display(), if state().enabled { "on" } else { "Cloud save is off" });
    save_data::message(format!("Cloud save: the {} came from cloud-save.txt.", got.join(" and ")));
}

// ---- the server ----

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(CONNECT).timeout(TRANSFER).build()
}

fn base(st: &State) -> String {
    st.url.trim().trim_end_matches('/').to_string()
}

fn meta_of(v: &Value) -> Meta {
    let lock = &v["lock"];
    Meta {
        version: v["version"].as_u64().unwrap_or(0),
        sha256: v["sha256"].as_str().map(str::to_string),
        updated_at: v["updated_at"].as_i64(),
        device: v["device"].as_str().map(str::to_string),
        lock_device: lock["device"].as_str().map(str::to_string),
        lock_fresh: lock["fresh"].as_bool().unwrap_or(false),
        lock_age: v["now"].as_i64().unwrap_or(0) - lock["heartbeat"].as_i64().unwrap_or(0),
    }
}

fn net(result: Result<ureq::Response, ureq::Error>) -> Result<ureq::Response, NetErr> {
    match result {
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(code, r)) => {
            let v: Value = r.into_json().unwrap_or(json!({}));
            let meta = v.get("meta").map(meta_of);
            Err(NetErr::Status(code, meta))
        }
        Err(ureq::Error::Transport(t)) => Err(NetErr::Offline(t.to_string())),
    }
}

fn get_meta(st: &State) -> Result<Meta, NetErr> {
    let r = net(agent().get(&format!("{}/v1/meta", base(st))).set("Authorization", &format!("Bearer {}", st.token)).call())?;
    let v: Value = r.into_json().map_err(|e| NetErr::Bad(e.to_string()))?;
    Ok(meta_of(&v))
}

fn download(st: &State, version: u64) -> Result<Vec<u8>, NetErr> {
    let r = net(agent()
        .get(&format!("{}/v1/save?version={version}", base(st)))
        .set("Authorization", &format!("Bearer {}", st.token))
        .call())?;
    let want = r.header("X-Sha256").map(str::to_string);
    let mut blob = Vec::new();
    std::io::Read::read_to_end(&mut r.into_reader(), &mut blob).map_err(|e| NetErr::Offline(e.to_string()))?;
    let got = sha(&blob);
    if want.as_deref() != Some(got.as_str()) {
        return Err(NetErr::Bad("the download did not match its sha256".into()));
    }
    Ok(blob)
}

fn upload(st: &State, if_match: u64, blob: &[u8]) -> Result<Meta, NetErr> {
    let r = net(agent()
        .put(&format!("{}/v1/save", base(st)))
        .set("Authorization", &format!("Bearer {}", st.token))
        .set("If-Match", &if_match.to_string())
        .set("X-Device", &st.device)
        .set("X-Sha256", &sha(blob))
        .send_bytes(blob))?;
    let v: Value = r.into_json().map_err(|e| NetErr::Bad(e.to_string()))?;
    Ok(meta_of(&v))
}

fn take_lock(st: &State, takeover: bool) -> Result<Meta, NetErr> {
    let r = net(agent()
        .post(&format!("{}/v1/lock", base(st)))
        .set("Authorization", &format!("Bearer {}", st.token))
        .send_json(json!({ "device": st.device, "takeover": takeover })))?;
    let v: Value = r.into_json().map_err(|e| NetErr::Bad(e.to_string()))?;
    Ok(meta_of(&v))
}

fn release_lock(st: &State) {
    let url = format!("{}/v1/lock?device={}", base(st), urlencode(&st.device));
    let _ = agent().delete(&url).set("Authorization", &format!("Bearer {}", st.token)).call();
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn sha(blob: &[u8]) -> String {
    Sha256::digest(blob).iter().map(|b| format!("{b:02x}")).collect()
}

/// d35: a copy that failed its integrity check is never uploaded
fn snap_status(e: &str) -> String {
    if e.starts_with("Save check failed") {
        tracing::error!("cloud: {e}");
        "Save check failed, not uploaded".into()
    } else {
        format!("Cannot copy the save: {e}")
    }
}

fn why(e: &NetErr) -> String {
    match e {
        NetErr::Status(422, _) => "Save check failed on the server, not uploaded".into(),
        NetErr::Offline(_) => "Offline: playing this device's save; it syncs later".into(),
        NetErr::Status(401, _) => "The server refused the token".into(),
        NetErr::Status(code, _) => format!("The server said {code}"),
        NetErr::Bad(e) => format!("Sync failed: {e}"),
    }
}

/// "Deck, 12:30" for a question
fn whence(m: &Meta) -> String {
    let device = m.device.clone().unwrap_or_else(|| "another device".into());
    match m.updated_at {
        Some(t) => format!("{device}, {}", clock(t)),
        None => device,
    }
}

fn clock(unix: i64) -> String {
    unsafe {
        let t = unix as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

fn now_clock() -> String {
    clock(unsafe { libc::time(std::ptr::null_mut()) } as i64)
}

// ---- this device's save ----

/// A consistent copy of the save as bytes (`live`: the servers are running: the map server saves first)
fn snapshot(live: bool) -> Result<Vec<u8>, String> {
    let s = SETUP.get().ok_or("not set up")?;
    let tmp = s.save.join("ragnarok.db.cloud-snapshot");
    let _ = fs::remove_file(&tmp);
    save_data::snapshot(&tmp, live)?;
    let blob = fs::read(&tmp).map_err(|e| e.to_string());
    let _ = fs::remove_file(&tmp);
    blob
}

/// This device's save changed since its last sync (only when it may have: the dirty mark, then the copy's sha)
fn local_changed(st: &State) -> Result<(bool, Option<Vec<u8>>), String> {
    if !st.dirty && st.last_sha.is_some() {
        return Ok((false, None));
    }
    let blob = snapshot(false)?;
    let changed = st.last_sha.as_deref() != Some(sha(&blob).as_str());
    Ok((changed, Some(blob)))
}

fn synced(meta: &Meta, blob_sha: String, clean: bool) {
    let v = meta.version;
    // mA-3: the HUD's "Synced" toast
    crate::lifecycle::note_synced();
    update(|st| {
        st.last_version = Some(v);
        st.last_sha = Some(blob_sha);
        if clean {
            st.dirty = false;
        }
    });
}

/// The cloud's save checked and written beside this device's (`name`), its sha
fn fetch_to(st: &State, version: u64, name: &str) -> Result<(PathBuf, String), String> {
    let s = SETUP.get().ok_or("not set up")?;
    let blob = download(st, version).map_err(|e| why(&e))?;
    let to = s.save.join(name);
    fs::write(&to, &blob).map_err(|e| e.to_string())?;
    if let Err(e) = save_data::describe_file(&to) {
        let _ = fs::remove_file(&to);
        return Err(e);
    }
    // d35: a cloud save that fails its check never goes in
    if let Err(e) = save_data::integrity(&to) {
        let _ = fs::remove_file(&to);
        tracing::error!("cloud: version {version} failed its check: {e}");
        return Err("the cloud save failed its check".into());
    }
    Ok((to, sha(&blob)))
}

/// Old before-cloud backups beyond KEEP_BACKUPS go
fn prune_backups(save: &Path) {
    let mut olds: Vec<PathBuf> = fs::read_dir(save)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("ragnarok.db.before-cloud-") && !n.ends_with("-wal") && !n.ends_with("-shm")))
        .collect();
    olds.sort();
    while olds.len() > KEEP_BACKUPS {
        let p = olds.remove(0);
        for ext in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{ext}", p.display()));
        }
    }
}

// ---- launch ----

/// d35: at launch, before the servers and the cloud's check: the save must pass `PRAGMA integrity_check`. One that
/// fails is set aside (ragnarok.db.corrupt-<stamp>) and the newest good save takes its place: the newest local backup
/// that passes (before-cloud / before-import copies, exports), or the cloud's newest version that passes, whichever is
/// newer; the game then says which. Without any good save the original stays (the servers may still read some of it).
pub fn check_local_save() {
    let Some(s) = SETUP.get() else { return };
    let db = s.save.join("ragnarok.db");
    if !db.is_file() {
        return;
    }
    let started = Instant::now();
    let bad = match save_data::integrity(&db) {
        Ok(()) => {
            tracing::info!("save check: ok ({:.0} ms)", started.elapsed().as_secs_f64() * 1000.0);
            return;
        }
        Err(e) => e,
    };
    tracing::error!("save check: the save failed its integrity check: {bad}");
    let mtime = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
    // local candidates, newest first
    let mut local: Vec<PathBuf> = Vec::new();
    for dir in [&s.save, &s.exports] {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(n) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let backup = n.starts_with("ragnarok.db.before-") && !n.ends_with("-wal") && !n.ends_with("-shm");
            let export = n.starts_with("nostalRE-save-") && n.ends_with(".db");
            if backup || export {
                local.push(p);
            }
        }
    }
    local.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    let good_local = local.into_iter().find(|p| save_data::integrity(p).is_ok() && save_data::describe_file(p).is_ok());
    // the cloud's newest version that passes (when Cloud save is on and the server answers)
    let st = state();
    let mut good_cloud: Option<(Meta, PathBuf, String)> = None;
    if st.enabled && !st.url.trim().is_empty() && !st.token.trim().is_empty()
        && let Ok(r) = net(agent().get(&format!("{}/v1/versions", base(&st))).set("Authorization", &format!("Bearer {}", st.token)).call())
        && let Ok(Value::Array(versions)) = r.into_json::<Value>()
    {
        for v in versions {
            let meta = meta_of(&v);
            if meta.version == 0 {
                continue;
            }
            if let Ok((file, h)) = fetch_to(&st, meta.version, "ragnarok.db.cloud-recover") {
                good_cloud = Some((meta, file, h));
                break;
            }
        }
    }
    let local_time = good_local.as_deref().map_or(i64::MIN, mtime);
    let use_cloud = good_cloud.as_ref().is_some_and(|(m, ..)| m.updated_at.unwrap_or(0) >= local_time);
    let (file, said) = if use_cloud {
        let (meta, file, h) = good_cloud.unwrap();
        synced(&meta, h, true);
        let said = format!("the cloud save v{} ({})", meta.version, whence(&meta));
        (file, said)
    } else if let Some(p) = good_local {
        if let Some((_, f, _)) = &good_cloud {
            let _ = fs::remove_file(f);
        }
        let to = s.save.join("ragnarok.db.recovering");
        if let Err(e) = fs::copy(&p, &to) {
            tracing::error!("save check: cannot copy {}: {e}", p.display());
            return;
        }
        update(|st| st.dirty = true);
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("a backup").to_string();
        (to, format!("this device's backup {name}"))
    } else {
        tracing::error!("save check: no good backup here or in the cloud: the save stays as it is");
        ask(Ask::Notice, Meta::default(), "Your save failed its check and no good backup was found. The game opens with it as it is; export it from Settings before playing on.".into());
        return;
    };
    let kept = save_data::install(&s.save, &file, "corrupt");
    tracing::warn!("save check: {said} put in place; the failed save kept as {kept}");
    set_status(format!("Recovered from {said}"));
    ask(Ask::Notice, Meta::default(), format!("Your save failed its check, so it was set aside ({kept}). Loaded {said} instead."));
}

/// At launch, before the servers start (main thread; a few seconds at most when the server is slow)
pub fn at_launch() {
    let _busy = BUSY.lock().unwrap();
    let st = state();
    if !st.enabled {
        return;
    }
    if st.url.trim().is_empty() || st.token.trim().is_empty() {
        set_status("Enter the server and token");
        return;
    }
    let started = Instant::now();
    let meta = match get_meta(&st) {
        Ok(m) => m,
        Err(e) => {
            set_status(why(&e));
            CHANGED_AT_LAUNCH.store(st.dirty, Ordering::SeqCst);
            return;
        }
    };
    tracing::info!("cloud: server at version {} ({}), this device last synced {:?}, dirty {}", meta.version, whence(&meta), st.last_version, st.dirty);
    let (changed, blob) = match local_changed(&st) {
        Ok(x) => x,
        Err(e) => {
            set_status(snap_status(&e));
            return;
        }
    };
    CHANGED_AT_LAUNCH.store(changed, Ordering::SeqCst);
    // in use on another device: asked in the game, nothing synced before the answer
    if meta.lock_fresh && meta.lock_device.as_deref() != Some(st.device.as_str()) {
        let other = meta.lock_device.clone().unwrap_or_default();
        set_status(format!("In use on {other}: not syncing"));
        let mins = (meta.lock_age / 60).max(0);
        ask(Ask::TakeOver, meta.clone(), format!(
            "Your save is in use on {other} (last seen {}). Take over here? Cancel: play this device's save without syncing this time.",
            if mins < 1 { "just now".to_string() } else { format!("{mins} min ago") }
        ));
        return;
    }
    match take_lock(&st, false) {
        Ok(_) => LOCK_HELD.store(true, Ordering::SeqCst),
        Err(e) => {
            set_status(why(&e));
            return;
        }
    }
    reconcile_at_launch(&st, &meta, changed, blob);
    tracing::info!("cloud: launch check in {:.1}s", started.elapsed().as_secs_f32());
}

fn reconcile_at_launch(st: &State, meta: &Meta, changed: bool, blob: Option<Vec<u8>>) {
    let s = SETUP.get().unwrap();
    let blob = || blob.clone().map_or_else(|| snapshot(false), Ok);
    if meta.version == 0 {
        // an empty server: this device's save seeds it
        match blob().and_then(|b| upload(st, 0, &b).map(|m| (m, sha(&b))).map_err(|e| why(&e))) {
            Ok((m, h)) => {
                synced(&m, h, true);
                set_status(format!("Uploaded this save (v{}) {}", m.version, now_clock()));
            }
            Err(e) => set_status(e),
        }
        return;
    }
    match st.last_version {
        None => {
            // turned on before it ever synced (cloud-save.txt, or offline then): whose save is it to be?
            set_status("Waiting for your answer");
            ask(Ask::Replace, meta.clone(), replace_text(meta));
        }
        Some(last) if last == meta.version => {
            if changed {
                match blob().and_then(|b| upload(st, last, &b).map(|m| (m, sha(&b))).map_err(|e| why(&e))) {
                    Ok((m, h)) => {
                        synced(&m, h, true);
                        set_status(format!("Uploaded (v{}) {}", m.version, now_clock()));
                    }
                    Err(e) => set_status(e),
                }
            } else {
                set_status(format!("Up to date (v{}) {}", meta.version, now_clock()));
            }
        }
        Some(last) if meta.version > last && !changed => {
            // only the cloud changed: it goes in now, this device's kept
            match fetch_to(st, meta.version, "ragnarok.db.cloud-download") {
                Ok((file, h)) => {
                    let keep = save_data::install(&s.save, &file, "before-cloud");
                    prune_backups(&s.save);
                    synced(meta, h, true);
                    set_status(format!("Loaded the cloud save from {} (v{})", whence(meta), meta.version));
                    tracing::info!("cloud: this device's save kept as {keep}");
                }
                Err(e) => set_status(format!("Download failed: {e}")),
            }
        }
        Some(_) => {
            set_status("Waiting for your answer");
            ask(Ask::Conflict, meta.clone(), conflict_text(meta));
        }
    }
}

fn device_here() -> String {
    state().device
}

fn conflict_text(m: &Meta) -> String {
    format!(
        "Your save changed on this {} and in the cloud ({}). Use the cloud save? OK: this device's save is kept as a backup, and the game closes to load it. Cancel: this save goes to the cloud; the cloud's stays in its history.",
        device_here(),
        whence(m)
    )
}

fn replace_text(m: &Meta) -> String {
    format!(
        "The cloud already has a save ({}). Replace this {}'s save with it? OK: this save is kept as a backup, and the game closes to load it. Cancel: this save goes to the cloud; the cloud's stays in its history.",
        whence(m),
        device_here()
    )
}

fn ask(kind: Ask, meta: Meta, text: String) {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    tracing::info!("cloud: asking ({kind:?}): {text}");
    ASKED.lock().unwrap().push((id, kind, meta));
    QUESTIONS.lock().unwrap().push_back((id, text));
}

fn question() -> Option<(u32, String)> {
    QUESTIONS.lock().unwrap().pop_front()
}

fn answer(id: u32, yes: bool) {
    let Some((_, kind, meta)) = ({
        let mut asked = ASKED.lock().unwrap();
        asked.iter().position(|(i, ..)| *i == id).map(|p| asked.remove(p))
    }) else {
        return;
    };
    tracing::info!("cloud: answer to {kind:?}: {}", if yes { "yes" } else { "no" });
    std::thread::spawn(move || {
        let _busy = BUSY.lock().unwrap();
        let st = state();
        match (kind, yes) {
            (Ask::TakeOver, true) => match take_lock(&st, true) {
                Ok(m) => {
                    LOCK_HELD.store(true, Ordering::SeqCst);
                    STANDING_DOWN.store(false, Ordering::SeqCst);
                    set_status(format!("Took over from {}", meta.lock_device.clone().unwrap_or_default()));
                    reconcile_in_game(&st, &m);
                }
                Err(e) => set_status(why(&e)),
            },
            (Ask::TakeOver, false) => {
                STANDING_DOWN.store(true, Ordering::SeqCst);
                set_status(format!("In use on {}: not syncing", meta.lock_device.clone().unwrap_or_default()));
            }
            (Ask::Conflict | Ask::Replace | Ask::LoadNewer, true) => use_cloud(&st, &meta),
            (Ask::Conflict | Ask::Replace, false) => keep_mine(&st, &meta),
            (Ask::LoadNewer, false) => set_status(format!("A newer cloud save waits (v{})", meta.version)),
            (Ask::Notice, _) => {}
        }
    });
}

/// After a takeover or Sync now: the cloud newer than this device's last sync asks; else this save goes up
fn reconcile_in_game(st: &State, meta: &Meta) {
    let behind = st.last_version.is_none_or(|v| meta.version > v);
    if meta.version > 0 && behind {
        if st.last_version.is_none() {
            ask(Ask::Replace, meta.clone(), replace_text(meta));
        } else if CHANGED_AT_LAUNCH.load(Ordering::SeqCst) {
            // this device had changes the cloud lacks: both changed
            ask(Ask::Conflict, meta.clone(), conflict_text(meta));
        } else {
            ask(
                Ask::LoadNewer,
                meta.clone(),
                format!("The cloud has a newer save ({}). Load it? The game saves and closes; this device's save is kept as a backup.", whence(meta)),
            );
        }
        return;
    }
    push_live(st, meta.version, "Uploaded");
}

/// The cloud's save goes in at the next launch (this device's kept), and the game closes
fn use_cloud(st: &State, meta: &Meta) {
    let s = SETUP.get().unwrap();
    match fetch_to(st, meta.version, "ragnarok.db.import-pending") {
        Ok((_, h)) => {
            SUPPRESS.store(true, Ordering::SeqCst);
            synced(meta, h, true);
            set_status(format!("The cloud save (v{}) loads next time", meta.version));
            if SESSION.load(Ordering::SeqCst) {
                save_data::message("The cloud save loads the next time the game opens. Closing…".to_string());
                std::thread::sleep(Duration::from_millis(1500));
                (s.quit)();
            } else {
                save_data::message("The cloud save loads the next time the game opens.".to_string());
            }
        }
        Err(e) => set_status(format!("Download failed: {e}")),
    }
}

/// This device's save goes to the cloud over the version asked about (the cloud's stays in its history)
fn keep_mine(st: &State, meta: &Meta) {
    if !LOCK_HELD.load(Ordering::SeqCst) {
        match take_lock(st, false) {
            Ok(_) => LOCK_HELD.store(true, Ordering::SeqCst),
            Err(e) => {
                set_status(why(&e));
                return;
            }
        }
    }
    push_live(st, meta.version, "Kept this save; uploaded");
}

/// A copy of the save (the servers running or not) up over `if_match`
fn push_live(st: &State, if_match: u64, what: &str) {
    let live = SESSION.load(Ordering::SeqCst);
    let blob = match snapshot(live) {
        Ok(b) => b,
        Err(e) => {
            set_status(snap_status(&e));
            return;
        }
    };
    if st.last_version == Some(if_match) && st.last_sha.as_deref() == Some(sha(&blob).as_str()) {
        set_status(format!("Up to date (v{if_match}) {}", now_clock()));
        return;
    }
    match upload(st, if_match, &blob) {
        Ok(m) => {
            synced(&m, sha(&blob), !live);
            set_status(format!("{what} (v{}) {}", m.version, now_clock()));
        }
        Err(e) => handle_refusal(st, e),
    }
}

fn handle_refusal(st: &State, e: NetErr) {
    match e {
        NetErr::Status(423, m) => {
            LOCK_HELD.store(false, Ordering::SeqCst);
            STANDING_DOWN.store(true, Ordering::SeqCst);
            let other = m.and_then(|m| m.lock_device).unwrap_or_else(|| "another device".into());
            set_status(format!("Taken over on {other}: not syncing"));
            save_data::message(format!("Cloud save: your save is now in use on {other}. This {} stopped syncing.", st.device));
        }
        NetErr::Status(409, Some(m)) => {
            set_status("Waiting for your answer");
            ask(Ask::Conflict, m.clone(), conflict_text(&m));
        }
        e => {
            // nc: the chat says so (once, until a sync works again)
            crate::lifecycle::note_sync_failed(&why(&e));
            set_status(why(&e));
        }
    }
}

// ---- playing ----

/// The servers are up: this device's save may now change; the heartbeat and the periodic upload start
pub fn session_started() {
    SESSION.store(true, Ordering::SeqCst);
    if !state().enabled {
        return;
    }
    update(|st| st.dirty = true);
    std::thread::Builder::new()
        .name("cloud-save".into())
        .spawn(|| {
            let mut last_beat = Instant::now();
            let mut last_up = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(10));
                let st = state();
                if !st.enabled || SUPPRESS.load(Ordering::SeqCst) || STANDING_DOWN.load(Ordering::SeqCst) || REMOTE.load(Ordering::SeqCst) {
                    continue;
                }
                let Ok(_busy) = BUSY.try_lock() else { continue };
                if !LOCK_HELD.load(Ordering::SeqCst) {
                    // offline at launch (or the lock refused then): try again now and then
                    if last_beat.elapsed() >= HEARTBEAT {
                        last_beat = Instant::now();
                        retry_online(&st);
                    }
                    continue;
                }
                if last_beat.elapsed() >= HEARTBEAT {
                    last_beat = Instant::now();
                    if let Err(e) = take_lock(&st, false) {
                        match e {
                            NetErr::Offline(_) => set_status("Offline: it syncs later"),
                            e => handle_refusal(&st, e),
                        }
                        continue;
                    }
                }
                if last_up.elapsed() >= upload_every() {
                    last_up = Instant::now();
                    if let Some(v) = st.last_version {
                        push_live(&st, v, "Uploaded");
                    }
                }
            }
        })
        .ok();
}

/// Back online after a launch without the server: the lock, then this save up (or a question)
fn retry_online(st: &State) {
    let Ok(meta) = get_meta(st) else { return };
    if meta.lock_fresh && meta.lock_device.as_deref() != Some(st.device.as_str()) {
        if !ASKED.lock().unwrap().iter().any(|(_, k, _)| matches!(k, Ask::TakeOver)) {
            let other = meta.lock_device.clone().unwrap_or_default();
            ask(Ask::TakeOver, meta.clone(), format!("Your save is in use on {other}. Take over here? Cancel: keep playing without syncing."));
        }
        return;
    }
    if take_lock(st, false).is_ok() {
        LOCK_HELD.store(true, Ordering::SeqCst);
        tracing::info!("cloud: the server answers again");
        reconcile_in_game(st, &meta);
    }
}

/// The app goes to the background / the Deck sleeps: the save up now if it changed (the map server just saved),
/// then the lock let go, so another device can carry on without asking (`resume` takes it back)
pub fn flush(reason: &str) {
    // rs: on a remote server the lock was let go already (set_remote)
    if REMOTE.load(Ordering::SeqCst) {
        return;
    }
    flush_now(reason);
}

fn flush_now(reason: &str) {
    let st = state();
    if !st.enabled || !LOCK_HELD.load(Ordering::SeqCst) || SUPPRESS.load(Ordering::SeqCst) || STANDING_DOWN.load(Ordering::SeqCst) {
        return;
    }
    let Ok(_busy) = BUSY.lock() else { return };
    let release = |st: &State| {
        release_lock(st);
        LOCK_HELD.store(false, Ordering::SeqCst);
        tracing::info!("cloud: {reason}: the lock let go until the game is back");
    };
    let Some(v) = st.last_version else {
        release(&st);
        return;
    };
    tracing::info!("cloud: {reason}: uploading if the save changed");
    let blob = match save_data::snapshot_bytes_now() {
        Ok(b) => b,
        Err(e) => {
            set_status(snap_status(&e));
            return;
        }
    };
    if st.last_sha.as_deref() != Some(sha(&blob).as_str()) {
        match upload(&st, v, &blob) {
            Ok(m) => {
                synced(&m, sha(&blob), false);
                set_status(format!("Uploaded (v{}) {}", m.version, now_clock()));
            }
            Err(e) => {
                handle_refusal(&st, e);
                return;
            }
        }
    }
    release(&st);
}

/// The game is back (the app in front again, the Deck awake): the lock again, and the cloud compared: another
/// device's newer save asks to be loaded
pub fn resume(reason: &'static str) {
    let st = state();
    if REMOTE.load(Ordering::SeqCst) || !st.enabled || !SESSION.load(Ordering::SeqCst) || SUPPRESS.load(Ordering::SeqCst) || STANDING_DOWN.load(Ordering::SeqCst) || LOCK_HELD.load(Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let Ok(_busy) = BUSY.lock() else { return };
        tracing::info!("cloud: {reason}: taking the lock again");
        retry_online(&state());
    });
}

/// Exit Game, after the servers stopped: the final copy up, the lock let go
pub fn finish() {
    let st = state();
    // rs: Exit Game on a remote server: the lock was let go when the game went there
    if !st.enabled || REMOTE.load(Ordering::SeqCst) {
        return;
    }
    let _busy = BUSY.lock().unwrap();
    if SUPPRESS.load(Ordering::SeqCst) || STANDING_DOWN.load(Ordering::SeqCst) {
        if LOCK_HELD.load(Ordering::SeqCst) {
            release_lock(&st);
        }
        return;
    }
    if !LOCK_HELD.load(Ordering::SeqCst) {
        // offline until now: one try for the lock (never a takeover)
        match get_meta(&st) {
            Ok(m) if !(m.lock_fresh && m.lock_device.as_deref() != Some(st.device.as_str())) && take_lock(&st, false).is_ok() => {
                LOCK_HELD.store(true, Ordering::SeqCst);
            }
            _ => {
                tracing::info!("cloud: exit: no server or no lock: the save stays marked to sync");
                return;
            }
        }
    }
    let Some(v) = st.last_version else {
        release_lock(&st);
        return;
    };
    match snapshot(false) {
        Ok(blob) => {
            if st.last_sha.as_deref() == Some(sha(&blob).as_str()) {
                update(|st| st.dirty = false);
                tracing::info!("cloud: exit: the save is as uploaded (v{v})");
            } else {
                match upload(&st, v, &blob) {
                    Ok(m) => {
                        synced(&m, sha(&blob), true);
                        set_status(format!("Uploaded (v{}) {}", m.version, now_clock()));
                    }
                    Err(e) => {
                        tracing::warn!("cloud: exit: upload failed: {}", why(&e));
                        return;
                    }
                }
            }
        }
        Err(e) => {
            set_status(snap_status(&e));
            tracing::warn!("cloud: exit: not uploaded: {e}");
        }
    }
    release_lock(&st);
    tracing::info!("cloud: exit: the lock let go");
}

// ---- Settings ----

fn settings() -> nostalre_client::CloudSettings {
    let st = state();
    nostalre_client::CloudSettings { enabled: st.enabled, url: st.url, token: st.token, device: st.device }
}

fn status() -> String {
    state().status
}

fn set(new: nostalre_client::CloudSettings) {
    let old = state();
    let default_device = SETUP.get().map_or("Device", |s| s.default_device);
    update(|st| {
        st.url = new.url.trim().to_string();
        st.token = new.token.trim().to_string();
        st.device = if new.device.trim().is_empty() { default_device.to_string() } else { new.device.trim().to_string() };
        st.enabled = new.enabled;
    });
    let switched_on = new.enabled && !old.enabled;
    let server_changed = old.url != new.url.trim() || old.token != new.token.trim();
    if !new.enabled {
        if old.enabled {
            if LOCK_HELD.swap(false, Ordering::SeqCst) {
                let st = old.clone();
                std::thread::spawn(move || release_lock(&st));
            }
            set_status("Off");
        }
        return;
    }
    if server_changed {
        // another server or namespace: never synced there
        update(|st| {
            st.last_version = None;
            st.last_sha = None;
        });
    }
    if switched_on || server_changed {
        sync_now();
    }
}

/// Settings › Sync now (and turning it on): the lock, then the cloud and this save compared
fn sync_now() {
    std::thread::spawn(|| {
        let Ok(_busy) = BUSY.lock() else { return };
        let st = state();
        if !st.enabled {
            set_status("Off");
            return;
        }
        if st.url.trim().is_empty() || st.token.trim().is_empty() {
            set_status("Enter the server and token");
            return;
        }
        set_status("Syncing…");
        let meta = match get_meta(&st) {
            Ok(m) => m,
            Err(e) => {
                set_status(why(&e));
                return;
            }
        };
        if meta.lock_fresh && meta.lock_device.as_deref() != Some(st.device.as_str()) {
            let other = meta.lock_device.clone().unwrap_or_default();
            set_status(format!("In use on {other}: not syncing"));
            ask(Ask::TakeOver, meta.clone(), format!("Your save is in use on {other}. Take over here?"));
            return;
        }
        match take_lock(&st, false) {
            Ok(_) => {
                LOCK_HELD.store(true, Ordering::SeqCst);
                STANDING_DOWN.store(false, Ordering::SeqCst);
            }
            Err(e) => {
                set_status(why(&e));
                return;
            }
        }
        if meta.version == 0 {
            push_live(&st, 0, "Uploaded this save");
            return;
        }
        reconcile_in_game(&st, &meta);
    });
}

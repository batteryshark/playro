//! d28: Settings → Save data → Export save / Import save, for the iOS app and the Steam Deck (deck/host uses this
//! file by path). The save is the servers' SQLite database, save/ragnarok.db; both builds make the same `player`
//! account, so a copy made on one plays on the other.
//!
//! - Export: the map server saves the online character (the same request as leaving the screen), then a
//!   consistent copy (`VACUUM INTO`, which folds the WAL in) goes to the exports folder: iOS Documents/nostalRE-saves
//!   (the Files app: On My iPhone > PlayRO), the Deck ~/nostalRE-saves.
//! - Import: the game saves first; then the host offers a file (iOS: the document picker; the Deck: the newest save
//!   in ~/nostalRE-saves); it must be an rAthena database (login and char tables). It is copied beside the save as
//!   ragnarok.db.import-pending and the player confirms; the game then saves and closes (Exit Game's way), and the
//!   next launch puts the file in place before the servers start, the old save kept as
//!   ragnarok.db.before-import-<date>-<time> (`apply_pending`). A running game's database is never replaced.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use nostalre_client::SaveNews;

#[allow(non_camel_case_types)]
type sqlite3 = c_void;
const SQLITE_OK: c_int = 0;
const SQLITE_OPEN_READONLY: c_int = 0x1;
const SQLITE_OPEN_READWRITE: c_int = 0x2;
const SQLITE_OPEN_CREATE: c_int = 0x4;
const SQLITE_BUSY: c_int = 5;
const SQLITE_LOCKED: c_int = 6;
const SQLITE_DONE: c_int = 101;

unsafe extern "C" {
    fn sqlite3_open_v2(path: *const c_char, db: *mut *mut sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close(db: *mut sqlite3) -> c_int;
    fn sqlite3_busy_timeout(db: *mut sqlite3, ms: c_int) -> c_int;
    fn sqlite3_errmsg(db: *mut sqlite3) -> *const c_char;
    fn sqlite3_exec(
        db: *mut sqlite3,
        sql: *const c_char,
        callback: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        arg: *mut c_void,
        err: *mut *mut c_char,
    ) -> c_int;
    // d35: the online backup API: a consistent copy from a read-only connection (no VACUUM, nothing written to the save)
    fn sqlite3_backup_init(dest: *mut sqlite3, dest_name: *const c_char, src: *mut sqlite3, src_name: *const c_char) -> *mut c_void;
    fn sqlite3_backup_step(backup: *mut c_void, pages: c_int) -> c_int;
    fn sqlite3_backup_finish(backup: *mut c_void) -> c_int;
    fn nostalre_map_save_all() -> u32;
    fn nostalre_map_saved(count: *mut c_int) -> u32;
}

struct Db(*mut sqlite3);

impl Drop for Db {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.0) };
    }
}

impl Db {
    fn open(path: &Path, flags: c_int) -> Result<Db, String> {
        let c_path = CString::new(path.display().to_string()).map_err(|e| e.to_string())?;
        let mut db = ptr::null_mut();
        let rc = unsafe { sqlite3_open_v2(c_path.as_ptr(), &mut db, flags, ptr::null()) };
        let db = Db(db);
        if rc != SQLITE_OK {
            return Err(format!("cannot open it ({})", db.error()));
        }
        unsafe { sqlite3_busy_timeout(db.0, 10_000) };
        Ok(db)
    }

    fn error(&self) -> String {
        if self.0.is_null() {
            return "out of memory".into();
        }
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) }.to_string_lossy().into_owned()
    }

    fn exec(&self, sql: &str) -> Result<Vec<String>, String> {
        unsafe extern "C" fn row(arg: *mut c_void, n: c_int, values: *mut *mut c_char, _: *mut *mut c_char) -> c_int {
            let rows = unsafe { &mut *(arg as *mut Vec<String>) };
            if n > 0 {
                let v = unsafe { *values };
                rows.push(if v.is_null() { String::new() } else { unsafe { CStr::from_ptr(v) }.to_string_lossy().into_owned() });
            }
            0
        }
        let c_sql = CString::new(sql).map_err(|e| e.to_string())?;
        let mut rows: Vec<String> = Vec::new();
        let rc = unsafe { sqlite3_exec(self.0, c_sql.as_ptr(), Some(row), &mut rows as *mut _ as *mut c_void, ptr::null_mut()) };
        if rc != SQLITE_OK {
            return Err(self.error());
        }
        Ok(rows)
    }
}

/// "20261101-021500", local time
fn stamp() -> String {
    unsafe {
        let now = libc::time(ptr::null_mut());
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
    }
}

/// What a save holds: "Player (lv 50), iOSHero (lv 1)"
fn describe(db: &Db) -> Result<String, String> {
    db.exec("SELECT COUNT(*) FROM login").map_err(|_| "not a PlayRO / nostalRE save (no accounts)".to_string())?;
    let chars = db
        .exec("SELECT name || ' (lv ' || base_level || ')' FROM `char` WHERE delete_date = 0")
        .map_err(|_| "not a PlayRO / nostalRE save (no characters)".to_string())?;
    Ok(if chars.is_empty() { "no characters".to_string() } else { chars.join(", ") })
}

struct Setup {
    save: PathBuf,
    exports: PathBuf,
    /// Where the exports are, as the player finds them ("Files > On My iPhone > PlayRO > nostalRE-saves")
    shown_as: String,
    /// The host's way to a file to import (it calls `picked` with it, or `failed`)
    pick: fn(),
    /// Exit Game's save and quit
    quit: fn(),
    /// d29: after an export, the host offers the file onward (iOS: the export picker, to iCloud Drive and the like)
    after_export: Option<fn(&Path)>,
}

static SETUP: OnceLock<Setup> = OnceLock::new();
static NEWS: Mutex<Vec<SaveNews>> = Mutex::new(Vec::new());

/// d31: a line for the player (the chat's system line), from the host's other modules (cloud_save)
pub fn message(text: String) {
    news(SaveNews::Message(text));
}

fn news(n: SaveNews) {
    if let Ok(mut q) = NEWS.lock() {
        q.push(n);
    }
}

/// Once, before the game: where the save and the exports are, the host's file picker and quit
pub fn init(save: PathBuf, exports: PathBuf, shown_as: String, pick: fn(), quit: fn(), after_export: Option<fn(&Path)>) {
    let _ = SETUP.set(Setup { save, exports, shown_as, pick, quit, after_export });
}

/// The client's hooks
pub fn hooks() -> nostalre_client::SaveHooks {
    nostalre_client::SaveHooks { export, import, commit, poll }
}

fn poll() -> Option<SaveNews> {
    NEWS.lock().ok().and_then(|mut q| (!q.is_empty()).then(|| q.remove(0)))
}

/// The map server saves the online characters now; waits for it (5 s at most), then for the char server's write
fn save_now(why: &str) -> bool {
    let started = Instant::now();
    let ticket = unsafe { nostalre_map_save_all() };
    let mut count: c_int = 0;
    while unsafe { nostalre_map_saved(&mut count) } < ticket {
        if started.elapsed() > Duration::from_secs(5) {
            tracing::warn!("save data: {why}: no save in 5 s");
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(800));
    tracing::info!("save data: {why}: {count} character(s) saved in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
    true
}

/// d31: Export's consistent copy of the save into `to` (`live`: the servers run: the map server saves first);
/// what it holds. d35: from a read-only connection through SQLite's online backup API (the d33 corruption: a
/// read-write connection's VACUUM INTO and close, through a second SQLite copy, deleted the servers' WAL under them),
/// then `PRAGMA integrity_check` on the copy: a copy that fails it is removed and refused ("Save check failed: ...")
pub fn snapshot(to: &Path, live: bool) -> Result<String, String> {
    let s = SETUP.get().ok_or("not set up")?;
    if live && !save_now("snapshot") {
        return Err("the game could not save first".into());
    }
    let _ = fs::remove_file(to);
    let src_path = s.save.join("ragnarok.db");
    // the servers keep -wal/-shm; at launch (no servers) a read-only open may lack them: then read-write, alone
    let src = match Db::open(&src_path, SQLITE_OPEN_READONLY) {
        Ok(db) if describe(&db).is_ok() => db,
        _ if !live => Db::open(&src_path, SQLITE_OPEN_READWRITE)?,
        Ok(db) => db,
        Err(e) => return Err(e),
    };
    let what = describe(&src)?;
    {
        let dest = Db::open(to, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE)?;
        let main = CString::new("main").unwrap();
        let backup = unsafe { sqlite3_backup_init(dest.0, main.as_ptr(), src.0, main.as_ptr()) };
        if backup.is_null() {
            return Err(format!("cannot copy it ({})", dest.error()));
        }
        let started = Instant::now();
        let rc = loop {
            let rc = unsafe { sqlite3_backup_step(backup, -1) };
            if (rc == SQLITE_BUSY || rc == SQLITE_LOCKED) && started.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            break rc;
        };
        unsafe { sqlite3_backup_finish(backup) };
        if rc != SQLITE_DONE {
            drop(dest);
            let _ = fs::remove_file(to);
            return Err(format!("cannot copy it (backup step {rc})"));
        }
        // the copy carries the save's WAL mode in its header: a standalone file (no -wal / -shm) for the check, the
        // upload and the server's own check
        let _ = dest.exec("PRAGMA journal_mode=DELETE");
    }
    drop(src);
    if let Err(e) = integrity(to) {
        let _ = fs::remove_file(to);
        return Err(format!("Save check failed: {e}"));
    }
    Ok(what)
}

/// d35: `PRAGMA integrity_check` of the database at `path`: Ok, or its first complaint. Only for files nobody else has
/// open (a fresh copy, a backup, the save before the servers start): opened read-write, as a read-only open of a WAL
/// file without its -shm cannot be made
pub fn integrity(path: &Path) -> Result<(), String> {
    let db = Db::open(path, SQLITE_OPEN_READWRITE)?;
    let rows = db.exec("PRAGMA integrity_check")?;
    if rows.len() == 1 && rows[0] == "ok" {
        Ok(())
    } else {
        Err(rows.first().cloned().unwrap_or_else(|| "no answer".into()))
    }
}

/// d31: the copy as bytes, without asking the map server first (it just saved: going to the background)
pub fn snapshot_bytes_now() -> Result<Vec<u8>, String> {
    let s = SETUP.get().ok_or("not set up")?;
    let tmp = s.save.join("ragnarok.db.cloud-snapshot");
    let _ = fs::remove_file(&tmp);
    snapshot(&tmp, false)?;
    let blob = fs::read(&tmp).map_err(|e| e.to_string());
    let _ = fs::remove_file(&tmp);
    blob
}

/// d31: `path` is a PlayRO / nostalRE save: what it holds
pub fn describe_file(path: &Path) -> Result<String, String> {
    describe(&Db::open(path, SQLITE_OPEN_READONLY)?)
}

/// d31: before the servers start: `file` becomes the save, the old one kept as ragnarok.db.<label>-<stamp>
pub fn install(save: &Path, file: &Path, label: &str) -> String {
    let keep = format!("ragnarok.db.{label}-{}", stamp());
    for ext in ["", "-wal", "-shm"] {
        let from = save.join(format!("ragnarok.db{ext}"));
        if from.is_file() {
            let _ = fs::rename(&from, save.join(format!("{keep}{ext}")));
        }
    }
    if let Err(e) = fs::rename(file, save.join("ragnarok.db")) {
        tracing::error!("save data: {} could not go in ({e}); the old save back", file.display());
        let _ = fs::rename(save.join(&keep), save.join("ragnarok.db"));
    }
    keep
}

fn export() {
    std::thread::spawn(|| {
        let Some(s) = SETUP.get() else { return };
        if !save_now("export") {
            news(SaveNews::Message("Export failed: the game could not save first.".into()));
            return;
        }
        let name = format!("nostalRE-save-{}.db", stamp());
        let to = s.exports.join(&name);
        let result = fs::create_dir_all(&s.exports).map_err(|e| e.to_string()).and_then(|()| snapshot(&to, false));
        match result {
            Ok(what) => {
                tracing::info!("save data: exported {what} to {}", to.display());
                news(SaveNews::Message(format!("Save exported ({what}): {} > {name}", s.shown_as)));
                if let Some(onward) = s.after_export {
                    onward(&to);
                }
            }
            Err(e) => {
                tracing::warn!("save data: export failed: {e}");
                news(SaveNews::Message(format!("Export failed: {e}")));
            }
        }
    });
}

fn import() {
    std::thread::spawn(|| {
        let Some(s) = SETUP.get() else { return };
        // never a save over unsaved play: the game saves first
        if !save_now("import") {
            news(SaveNews::Message("Import stopped: the game could not save first.".into()));
            return;
        }
        (s.pick)();
    });
}

/// The host's picker chose `path`: checked, copied beside the save, offered to the player
pub fn picked(path: &Path) {
    let Some(s) = SETUP.get() else { return };
    let result = (|| -> Result<String, String> {
        let what = describe(&Db::open(path, SQLITE_OPEN_READONLY)?)?;
        let pending = s.save.join("ragnarok.db.import-pending");
        fs::copy(path, &pending).map_err(|e| format!("cannot copy it ({e})"))?;
        Ok(what)
    })();
    match result {
        Ok(what) => {
            tracing::info!("save data: {} picked for import: {what}", path.display());
            news(SaveNews::ImportReady(format!("{} ({what})", path.file_name().and_then(|n| n.to_str()).unwrap_or("save"))));
        }
        Err(e) => {
            tracing::warn!("save data: {} refused: {e}", path.display());
            news(SaveNews::Message(format!("Import refused: {e}")));
        }
    }
}

/// The host's picker found nothing (cancelled, an empty folder)
pub fn failed(why: &str) {
    tracing::info!("save data: import: {why}");
    news(SaveNews::Message(why.to_string()));
}

/// The player confirmed: the game saves and closes; the next launch puts the file in place
fn commit() {
    let Some(s) = SETUP.get() else { return };
    if !s.save.join("ragnarok.db.import-pending").is_file() {
        news(SaveNews::Message("Import stopped: the picked save is gone.".into()));
        return;
    }
    tracing::info!("save data: import confirmed: saving and closing; the save loads at the next launch");
    (s.quit)();
}

/// At launch, before the servers: a confirmed import goes in, the old save kept beside it
pub fn apply_pending(save: &Path) {
    let pending = save.join("ragnarok.db.import-pending");
    if !pending.is_file() {
        return;
    }
    let db = save.join("ragnarok.db");
    let keep = format!("ragnarok.db.before-import-{}", stamp());
    for ext in ["", "-wal", "-shm"] {
        let from = save.join(format!("ragnarok.db{ext}"));
        if from.is_file() {
            let _ = fs::rename(&from, save.join(format!("{keep}{ext}")));
        }
    }
    match fs::rename(&pending, &db) {
        Ok(()) => tracing::info!("save data: the imported save is in place; the old one kept as {keep}"),
        Err(e) => {
            tracing::error!("save data: the imported save could not go in ({e}); the old one back");
            let _ = fs::rename(save.join(&keep), &db);
        }
    }
}

/// The newest .db in `dir` (the Deck's import: the save put in ~/nostalRE-saves last)
pub fn newest_in(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "db"))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

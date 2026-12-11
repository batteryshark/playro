//! mH-3: the client's gear sets (Equipment › Sets), kept per character in the save's own database: a table
//! `playro_loadouts (char_id, data)` in ragnarok.db beside rAthena's, so Export, Import and cloud save carry them
//! with the character (cloud_save.rs sends the whole database). rAthena never reads the table; the servers keep
//! the database in WAL mode, so a short write here waits its turn (busy timeout) while they run.
//! Shared by path by the three hosts, as compare.rs.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::OnceLock;

#[allow(non_camel_case_types)]
type sqlite3 = c_void;
#[allow(non_camel_case_types)]
type sqlite3_stmt = c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 0x2;
/// SQLITE_TRANSIENT: sqlite copies the bound text
const SQLITE_TRANSIENT: isize = -1;

unsafe extern "C" {
    fn sqlite3_open_v2(path: *const c_char, db: *mut *mut sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close(db: *mut sqlite3) -> c_int;
    fn sqlite3_busy_timeout(db: *mut sqlite3, ms: c_int) -> c_int;
    fn sqlite3_errmsg(db: *mut sqlite3) -> *const c_char;
    fn sqlite3_prepare_v2(
        db: *mut sqlite3,
        sql: *const c_char,
        n: c_int,
        stmt: *mut *mut sqlite3_stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(stmt: *mut sqlite3_stmt, index: c_int, text: *const c_char, n: c_int, destructor: isize) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut sqlite3_stmt, index: c_int, value: i64) -> c_int;
    fn sqlite3_step(stmt: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut sqlite3_stmt, column: c_int) -> *const u8;
    fn sqlite3_finalize(stmt: *mut sqlite3_stmt) -> c_int;
}

static DB_PATH: OnceLock<PathBuf> = OnceLock::new();

const CREATE: &str = "CREATE TABLE IF NOT EXISTS playro_loadouts (char_id INTEGER PRIMARY KEY, data TEXT NOT NULL)";

struct Db(*mut sqlite3);

impl Drop for Db {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.0) };
    }
}

impl Db {
    fn open(path: &Path) -> Result<Db, String> {
        let c_path = CString::new(path.display().to_string()).map_err(|e| e.to_string())?;
        let mut db = ptr::null_mut();
        let rc = unsafe { sqlite3_open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READWRITE, ptr::null()) };
        let db = Db(db);
        if rc != SQLITE_OK {
            return Err(format!("open {}: {}", path.display(), db.error()));
        }
        unsafe { sqlite3_busy_timeout(db.0, 5_000) };
        db.run(CREATE, None, None, |_| {})?;
        Ok(db)
    }

    fn error(&self) -> String {
        if self.0.is_null() {
            return "out of memory".into();
        }
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) }.to_string_lossy().into_owned()
    }

    /// `sql` with ?1 = `id`, ?2 = `text` when given; `row` for each result row
    fn run(&self, sql: &str, id: Option<i64>, text: Option<&str>, mut row: impl FnMut(*mut sqlite3_stmt)) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|e| e.to_string())?;
        let c_text = text.map(|t| CString::new(t).unwrap_or_default());
        let mut stmt = ptr::null_mut();
        unsafe {
            if sqlite3_prepare_v2(self.0, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                return Err(format!("{sql}: {}", self.error()));
            }
            if let Some(id) = id {
                sqlite3_bind_int64(stmt, 1, id);
            }
            if let Some(t) = &c_text {
                sqlite3_bind_text(stmt, 2, t.as_ptr(), -1, SQLITE_TRANSIENT);
            }
            let result = loop {
                match sqlite3_step(stmt) {
                    SQLITE_ROW => row(stmt),
                    SQLITE_DONE => break Ok(()),
                    _ => break Err(format!("{sql}: {}", self.error())),
                }
            };
            sqlite3_finalize(stmt);
            result
        }
    }
}

fn load(char_id: u32) -> Option<String> {
    let path = DB_PATH.get()?;
    let db = Db::open(path).map_err(|e| tracing::warn!("loadouts: {e}")).ok()?;
    let mut out = None;
    let read = db.run("SELECT data FROM playro_loadouts WHERE char_id = ?1", Some(i64::from(char_id)), None, |stmt| {
        let p = unsafe { sqlite3_column_text(stmt, 0) };
        if !p.is_null() {
            out = Some(unsafe { CStr::from_ptr(p as *const c_char) }.to_string_lossy().into_owned());
        }
    });
    if let Err(e) = read {
        tracing::warn!("loadouts: {e}");
    }
    out
}

fn save(char_id: u32, json: &str) -> bool {
    let Some(path) = DB_PATH.get() else {
        return false;
    };
    let done = Db::open(path).and_then(|db| {
        db.run(
            "INSERT INTO playro_loadouts (char_id, data) VALUES (?1, ?2) ON CONFLICT(char_id) DO UPDATE SET data = excluded.data",
            Some(i64::from(char_id)),
            Some(json),
            |_| {},
        )
    });
    match done {
        Ok(()) => {
            tracing::info!("loadouts: character {char_id}'s sets kept in the save ({} bytes)", json.len());
            true
        }
        Err(e) => {
            tracing::warn!("loadouts: {e}");
            false
        }
    }
}

/// The client's hooks, the database being `db` (the save's ragnarok.db)
pub fn hooks(db: PathBuf) -> nostalre_client::LoadoutHooks {
    let _ = DB_PATH.set(db);
    nostalre_client::LoadoutHooks { load, save }
}

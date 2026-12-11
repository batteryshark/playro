//! The save out and in (design/steam-deck/FINDINGS.md section 8, option 1: whole-database copy, one owner at a
//! time). The save is the servers' SQLite database, save/ragnarok.db; both builds use the same `player` account
//! (account.rs), so a copy made on one plays on the other.
//!
//! - `nostalre-deck export [file]`: a consistent copy (`VACUUM INTO`, which folds the WAL in) to `file`, by
//!   default ~/nostalRE-saves/nostalRE-save-<date>-<time>.db. It works while the game runs, but what was played
//!   since the map server's last save (60 s at most) is only in the copy once the game has quit or saved.
//! - `nostalre-deck import <file>`: refused while the game runs (its servers hold the database). The file must be
//!   an rAthena database (login and char tables); the current save is kept beside it as
//!   ragnarok.db.before-import-<date>-<time> (with its -wal/-shm), then the file is copied in.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener};
use std::path::{Path, PathBuf};
use std::ptr;

use crate::Dirs;

#[allow(non_camel_case_types)]
type sqlite3 = c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_OPEN_READONLY: c_int = 0x1;
const SQLITE_OPEN_READWRITE: c_int = 0x2;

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
            return Err(format!("open {}: {}", path.display(), db.error()));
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

    /// Runs `sql`; the first column of each row, as text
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
        let rc = unsafe {
            sqlite3_exec(self.0, c_sql.as_ptr(), Some(row), &mut rows as *mut _ as *mut c_void, ptr::null_mut())
        };
        if rc != SQLITE_OK {
            return Err(format!("{sql}: {}", self.error()));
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

/// The game is running when its login server's port is taken
fn game_running() -> bool {
    TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 6900)).is_err()
}

/// What is in a save: (accounts, characters) and the characters' names
fn describe(db: &Db) -> Result<String, String> {
    let accounts = db.exec("SELECT COUNT(*) FROM login WHERE sex != 'S'")?;
    let chars = db.exec("SELECT name || ' (lv ' || base_level || ')' FROM `char` WHERE delete_date = 0")?;
    Ok(format!(
        "{} account(s), {} character(s){}{}",
        accounts.first().map_or("0", String::as_str),
        chars.len(),
        if chars.is_empty() { "" } else { ": " },
        chars.join(", ")
    ))
}

pub fn export(dirs: &Dirs, to: Option<PathBuf>) -> i32 {
    let db_path = dirs.save.join("ragnarok.db");
    if !db_path.is_file() {
        eprintln!("no save at {}", db_path.display());
        return 1;
    }
    let to = to.unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        home.join("nostalRE-saves").join(format!("nostalRE-save-{}.db", stamp()))
    });
    if let Some(parent) = to.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if to.exists() {
        eprintln!("{} exists: not overwritten", to.display());
        return 1;
    }
    if game_running() {
        eprintln!("note: the game is running; play since the map server's last save (60 s at most) is not in the copy");
    }
    let result = Db::open(&db_path, SQLITE_OPEN_READONLY).and_then(|db| {
        let what = describe(&db)?;
        let quoted = to.display().to_string().replace('\'', "''");
        db.exec(&format!("VACUUM INTO '{quoted}'"))?;
        Ok(what)
    });
    match result {
        Ok(what) => {
            println!("exported {} ({what}) to {}", db_path.display(), to.display());
            0
        }
        Err(e) => {
            eprintln!("export failed: {e}");
            1
        }
    }
}

pub fn import(dirs: &Dirs, from: Option<PathBuf>) -> i32 {
    let Some(from) = from else {
        eprintln!("usage: nostalre-deck import <file>");
        return 2;
    };
    if game_running() {
        eprintln!("the game is running: quit it first (its servers hold the save)");
        return 1;
    }
    let what = match Db::open(&from, SQLITE_OPEN_READONLY).and_then(|db| {
        db.exec("PRAGMA quick_check").and_then(|r| {
            if r.first().is_some_and(|v| v == "ok") { Ok(()) } else { Err(format!("integrity check: {r:?}")) }
        })?;
        describe(&db)
    }) {
        Ok(what) => what,
        Err(e) => {
            eprintln!("{} is not a usable save: {e}", from.display());
            return 1;
        }
    };
    let _ = fs::create_dir_all(&dirs.save);
    let db_path = dirs.save.join("ragnarok.db");
    let backup = dirs.save.join(format!("ragnarok.db.before-import-{}", stamp()));
    if db_path.exists() {
        // the live save folded into one file first (its WAL), then kept
        if let Ok(db) = Db::open(&db_path, SQLITE_OPEN_READWRITE) {
            let _ = db.exec("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        for suffix in ["", "-wal", "-shm"] {
            let path = PathBuf::from(format!("{}{suffix}", db_path.display()));
            if path.exists()
                && let Err(e) = fs::rename(&path, format!("{}{suffix}", backup.display()))
            {
                eprintln!("could not move {} aside: {e}", path.display());
                return 1;
            }
        }
        println!("the current save is kept as {}", backup.display());
    }
    if let Err(e) = fs::copy(&from, &db_path) {
        eprintln!("copying {} in failed: {e}", from.display());
        return 1;
    }
    println!("imported {} ({what}) as {}", from.display(), db_path.display());
    0
}

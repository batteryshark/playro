//! The player's account, made by the app itself on first launch (as Android's Account.kt does in its hub): an offline
//! game has one player, whose account the app logs in to (config.json `solo`), so the player never types one.
//!
//! The account is the first one that is not the servers' own (sex 'S', rAthena's s1/p1): a database from elsewhere
//! (the simulator's test accounts) keeps its own. Without one, `player` / `ragnarokoffline` is created, a GM
//! (group 99: @commands work) unless NOSTALRE_GM=0. Done through the servers' own SQLite (RASQLite.framework)
//! before the servers start, so nothing else has the database open.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr;

/// Android's password for its player account (Account.kt): an offline game has nothing to protect
pub const PASSWORD: &str = "ragnarokoffline";
pub const DEFAULT_NAME: &str = "player";
const GM_GROUP: i64 = 99;

#[allow(non_camel_case_types)]
type sqlite3 = c_void;
#[allow(non_camel_case_types)]
type sqlite3_stmt = c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 0x2;
/// SQLITE_STATIC: the bound text outlives the statement
const SQLITE_STATIC: *const c_void = ptr::null();

unsafe extern "C" {
    fn sqlite3_open_v2(path: *const c_char, db: *mut *mut sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close(db: *mut sqlite3) -> c_int;
    fn sqlite3_busy_timeout(db: *mut sqlite3, ms: c_int) -> c_int;
    fn sqlite3_errmsg(db: *mut sqlite3) -> *const c_char;
    fn sqlite3_prepare_v2(
        db: *mut sqlite3,
        sql: *const c_char,
        len: c_int,
        stmt: *mut *mut sqlite3_stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut sqlite3_stmt,
        index: c_int,
        text: *const c_char,
        len: c_int,
        destructor: *const c_void,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut sqlite3_stmt, index: c_int, value: i64) -> c_int;
    fn sqlite3_step(stmt: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut sqlite3_stmt, column: c_int) -> *const u8;
    fn sqlite3_column_int64(stmt: *mut sqlite3_stmt, column: c_int) -> i64;
    fn sqlite3_finalize(stmt: *mut sqlite3_stmt) -> c_int;
}

pub struct Account {
    pub id: i64,
    pub name: String,
    pub password: String,
    pub group: i64,
    pub created: bool,
}

enum Arg<'a> {
    Text(&'a str),
    Int(i64),
}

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
        unsafe { sqlite3_busy_timeout(db.0, 10_000) };
        Ok(db)
    }

    fn error(&self) -> String {
        if self.0.is_null() {
            return "out of memory".into();
        }
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) }.to_string_lossy().into_owned()
    }

    /// Runs `sql`, calling `row` for each result row
    fn query(&self, sql: &str, args: &[Arg], mut row: impl FnMut(*mut sqlite3_stmt)) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|e| e.to_string())?;
        let texts: Vec<CString> = args
            .iter()
            .map(|a| match a {
                Arg::Text(t) => CString::new(*t).unwrap_or_default(),
                Arg::Int(_) => CString::default(),
            })
            .collect();
        let mut stmt = ptr::null_mut();
        unsafe {
            if sqlite3_prepare_v2(self.0, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                return Err(format!("{sql}: {}", self.error()));
            }
            for (i, arg) in args.iter().enumerate() {
                let index = i as c_int + 1;
                match arg {
                    Arg::Text(_) => sqlite3_bind_text(stmt, index, texts[i].as_ptr(), -1, SQLITE_STATIC),
                    Arg::Int(v) => sqlite3_bind_int64(stmt, index, *v),
                };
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

fn text(stmt: *mut sqlite3_stmt, column: c_int) -> String {
    let p = unsafe { sqlite3_column_text(stmt, column) };
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p as *const c_char) }.to_string_lossy().into_owned()
    }
}

fn find_player(db: &Db) -> Result<Option<Account>, String> {
    let mut found = None;
    db.query(
        "SELECT account_id, userid, user_pass, group_id FROM login WHERE sex != 'S' ORDER BY account_id LIMIT 1",
        &[],
        |stmt| {
            found = Some(Account {
                id: unsafe { sqlite3_column_int64(stmt, 0) },
                name: text(stmt, 1),
                password: text(stmt, 2),
                group: unsafe { sqlite3_column_int64(stmt, 3) },
                created: false,
            })
        },
    )?;
    Ok(found)
}

/// How many characters the account has (read only: characters are made through the char server, chars.rs)
pub fn character_count(db_path: &Path, account_id: i64) -> Result<i64, String> {
    let db = Db::open(db_path)?;
    let mut count = 0;
    db.query(
        "SELECT COUNT(*) FROM `char` WHERE account_id = ? AND delete_date = 0",
        &[Arg::Int(account_id)],
        |stmt| count = unsafe { sqlite3_column_int64(stmt, 0) },
    )?;
    Ok(count)
}

/// The player's account in `db`, created when there is none
pub fn ensure(db_path: &Path) -> Result<Account, String> {
    let db = Db::open(db_path)?;
    if let Some(account) = find_player(&db)? {
        return Ok(account);
    }
    let gm = std::env::var("NOSTALRE_GM").map_or(true, |v| v != "0");
    let name = std::env::var("NOSTALRE_ACCOUNT_NAME")
        .ok()
        .filter(|n| (4..=23).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or_else(|| DEFAULT_NAME.to_string());
    db.query(
        "INSERT INTO login (userid, user_pass, sex, email, group_id) VALUES (?, ?, 'M', 'a@a.com', ?)",
        &[Arg::Text(&name), Arg::Text(PASSWORD), Arg::Int(if gm { GM_GROUP } else { 0 })],
        |_| {},
    )?;
    let mut account = find_player(&db)?.ok_or("the new account is not in the database")?;
    account.created = true;
    Ok(account)
}

/// mA-2: the player's character in the game now (`char`.online, set by the char server while it plays), if any;
/// read beside the running servers (a reader of its own)
pub fn online_character(db_path: &Path, account_id: i64) -> Result<Option<i64>, String> {
    let db = Db::open(db_path)?;
    let mut id = None;
    db.query(
        "SELECT char_id FROM `char` WHERE account_id = ? AND online <> 0 AND delete_date = 0 LIMIT 1",
        &[Arg::Int(account_id)],
        |stmt| id = Some(unsafe { sqlite3_column_int64(stmt, 0) }),
    )?;
    Ok(id)
}

/// mA-2: whether `char_id` is one of the player's characters (not being deleted)
pub fn has_character(db_path: &Path, account_id: i64, char_id: i64) -> Result<bool, String> {
    let db = Db::open(db_path)?;
    let mut count = 0;
    db.query(
        "SELECT COUNT(*) FROM `char` WHERE account_id = ? AND char_id = ? AND delete_date = 0",
        &[Arg::Int(account_id), Arg::Int(char_id)],
        |stmt| count = unsafe { sqlite3_column_int64(stmt, 0) },
    )?;
    Ok(count > 0)
}

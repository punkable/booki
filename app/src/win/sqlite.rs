//! Numbers out of another program's database, with the SQLite that Windows
//! itself carries. Read-only, and only integers can come out: no text of the
//! person's ever passes through here.
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::ptr::null_mut;

const OK: c_int = 0;
const ROW: c_int = 100;
const DONE: c_int = 101;
const NULL: c_int = 5;
const READONLY: c_int = 1;

#[link(name = "winsqlite3", kind = "raw-dylib")]
extern "system" {
    fn sqlite3_open_v2(
        path: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close_v2(db: *mut c_void) -> c_int;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        len: c_int,
        statement: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_int64(statement: *mut c_void, index: c_int, value: i64) -> c_int;
    fn sqlite3_step(statement: *mut c_void) -> c_int;
    fn sqlite3_column_count(statement: *mut c_void) -> c_int;
    fn sqlite3_column_type(statement: *mut c_void, column: c_int) -> c_int;
    fn sqlite3_column_int64(statement: *mut c_void, column: c_int) -> i64;
    fn sqlite3_finalize(statement: *mut c_void) -> c_int;
}

struct Database(*mut c_void);
impl Drop for Database {
    fn drop(&mut self) {
        unsafe { sqlite3_close_v2(self.0) };
    }
}
struct Statement(*mut c_void);
impl Drop for Statement {
    fn drop(&mut self) {
        unsafe { sqlite3_finalize(self.0) };
    }
}

/// The rows of `sql`, whose `?1` is `value`. None when the file, a table or a
/// column is not there: another version of that program.
pub(crate) fn numbers(path: &Path, sql: &str, value: i64) -> Option<Vec<Vec<Option<i64>>>> {
    let path = CString::new(path.to_str()?).ok()?;
    let sql = CString::new(sql).ok()?;
    unsafe {
        let mut raw = null_mut();
        let opened = sqlite3_open_v2(path.as_ptr(), &mut raw, READONLY, std::ptr::null());
        // It has to be closed even when opening failed.
        let db = Database(raw);
        if opened != OK {
            return None;
        }
        sqlite3_busy_timeout(db.0, 200);
        let mut raw = null_mut();
        if sqlite3_prepare_v2(db.0, sql.as_ptr(), -1, &mut raw, null_mut()) != OK {
            return None;
        }
        let statement = Statement(raw);
        if sqlite3_bind_int64(statement.0, 1, value) != OK {
            return None;
        }
        let mut rows = Vec::new();
        loop {
            match sqlite3_step(statement.0) {
                ROW => rows.push(
                    (0..sqlite3_column_count(statement.0))
                        .map(|column| {
                            (sqlite3_column_type(statement.0, column) != NULL)
                                .then(|| sqlite3_column_int64(statement.0, column))
                        })
                        .collect(),
                ),
                DONE => return Some(rows),
                _ => return None,
            }
        }
    }
}

/// Make a database to read, for the tests.
#[cfg(test)]
pub(crate) fn create(path: &Path, sql: &str) {
    #[link(name = "winsqlite3", kind = "raw-dylib")]
    extern "system" {
        fn sqlite3_exec(
            db: *mut c_void,
            sql: *const c_char,
            each: *const c_void,
            data: *mut c_void,
            error: *mut *mut c_char,
        ) -> c_int;
    }
    let path = CString::new(path.to_str().unwrap()).unwrap();
    let sql = CString::new(sql).unwrap();
    unsafe {
        let mut raw = null_mut();
        assert_eq!(
            sqlite3_open_v2(path.as_ptr(), &mut raw, 6, std::ptr::null()),
            OK
        );
        let db = Database(raw);
        assert_eq!(
            sqlite3_exec(db.0, sql.as_ptr(), std::ptr::null(), null_mut(), null_mut()),
            OK
        );
    }
}

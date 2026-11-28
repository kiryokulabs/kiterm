//! Optional system SQLite, read-only. Only allowlisted usage columns are selected.
//! Dynamic loading keeps Linux installations without SQLite functional.
use serde_json::Value;
use std::{path::Path, sync::atomic::AtomicBool};

#[cfg(unix)]
pub(super) fn read_messages(path: &Path, stop: &AtomicBool) -> Result<Vec<Value>, &'static str> {
    use libc::{c_char, c_int, c_void};
    use std::{
        ffi::{CStr, CString},
        os::unix::ffi::OsStrExt,
        sync::atomic::Ordering,
    };
    type Db = c_void;
    type Callback =
        unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
    type Open = unsafe extern "C" fn(*const c_char, *mut *mut Db, c_int, *const c_char) -> c_int;
    type Close = unsafe extern "C" fn(*mut Db) -> c_int;
    type Exec = unsafe extern "C" fn(
        *mut Db,
        *const c_char,
        Option<Callback>,
        *mut c_void,
        *mut *mut c_char,
    ) -> c_int;
    type Timeout = unsafe extern "C" fn(*mut Db, c_int) -> c_int;
    type Progress = unsafe extern "C" fn(
        *mut Db,
        c_int,
        Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        *mut c_void,
    );
    struct Library(*mut c_void);
    impl Drop for Library {
        fn drop(&mut self) {
            unsafe {
                libc::dlclose(self.0);
            }
        }
    }
    struct Connection {
        db: *mut Db,
        close: Close,
    }
    impl Drop for Connection {
        fn drop(&mut self) {
            unsafe {
                (self.close)(self.db);
            }
        }
    }
    struct Rows<'a> {
        data: Vec<Value>,
        stop: &'a AtomicBool,
        invalid: bool,
    }
    unsafe extern "C" fn callback(
        ctx: *mut c_void,
        n: c_int,
        values: *mut *mut c_char,
        _: *mut *mut c_char,
    ) -> c_int {
        // SAFETY: exec is synchronous; context and returned column pointers live for the callback.
        let rows = unsafe { &mut *ctx.cast::<Rows<'_>>() };
        if rows.stop.load(Ordering::Relaxed) || rows.data.len() >= 200_000 {
            return 1;
        }
        if n == 1 && !values.is_null() {
            let ptr = unsafe { *values };
            if !ptr.is_null() {
                match serde_json::from_slice(unsafe { CStr::from_ptr(ptr) }.to_bytes()) {
                    Ok(v) => rows.data.push(v),
                    Err(_) => rows.invalid = true,
                }
            }
        }
        0
    }
    unsafe extern "C" fn progress(ctx: *mut c_void) -> c_int {
        // SAFETY: caller retains the stop flag until sqlite3_exec returns.
        i32::from(unsafe { &*ctx.cast::<AtomicBool>() }.load(Ordering::Relaxed))
    }
    let mut handle = std::ptr::null_mut();
    for lib in [
        c"/usr/lib/libsqlite3.dylib",
        c"libsqlite3.so.0",
        c"libsqlite3.so",
    ] {
        // SAFETY: constant NUL-terminated library names, local symbol scope.
        handle = unsafe { libc::dlopen(lib.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
        if !handle.is_null() {
            break;
        }
    }
    if handle.is_null() {
        return Err("System SQLite unavailable");
    }
    let library = Library(handle);
    macro_rules! symbol {
        ($name:literal, $ty:ty) => {{
            // SAFETY: symbol signatures match the stable SQLite C API.
            let ptr = unsafe { libc::dlsym(library.0, concat!($name, "\0").as_ptr().cast()) };
            if ptr.is_null() {
                return Err("SQLite API unavailable");
            }
            unsafe { std::mem::transmute::<*mut c_void, $ty>(ptr) }
        }};
    }
    let open = symbol!("sqlite3_open_v2", Open);
    let close = symbol!("sqlite3_close", Close);
    let exec = symbol!("sqlite3_exec", Exec);
    let timeout = symbol!("sqlite3_busy_timeout", Timeout);
    let set_progress = symbol!("sqlite3_progress_handler", Progress);
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| "Invalid SQLite path")?;
    let mut db = std::ptr::null_mut();
    // SQLITE_OPEN_READONLY | SQLITE_OPEN_NOMUTEX; never create or write the database.
    let code = unsafe { open(path.as_ptr(), &mut db, 1 | 0x8000, std::ptr::null()) };
    if db.is_null() {
        return Err("Cannot open usage database");
    }
    let connection = Connection { db, close };
    if code != 0 {
        return Err("Cannot read usage database");
    }
    unsafe {
        timeout(connection.db, 500);
        set_progress(
            connection.db,
            1000,
            Some(progress),
            (stop as *const AtomicBool).cast_mut().cast(),
        );
    }
    // Do not select arbitrary data, prompts, credentials, accounts or auth tables.
    let sql = c"SELECT json_object('id',id,'sessionID',session_id,'role','assistant','modelID',json_extract(data,'$.modelID'),'providerID',json_extract(data,'$.providerID'),'tokens',json_extract(data,'$.tokens'),'time',json_extract(data,'$.time'),'cost',json_extract(data,'$.cost')) FROM message WHERE json_extract(data,'$.role')='assistant' LIMIT 200001";
    let mut rows = Rows {
        data: Vec::new(),
        stop,
        invalid: false,
    };
    let code = unsafe {
        exec(
            connection.db,
            sql.as_ptr(),
            Some(callback),
            (&mut rows as *mut Rows<'_>).cast(),
            std::ptr::null_mut(),
        )
    };
    if code != 0 || rows.invalid {
        return Err("Unsupported, busy, cancelled or oversized usage database");
    }
    Ok(rows.data)
}
#[cfg(not(unix))]
pub(super) fn read_messages(_: &Path, _: &AtomicBool) -> Result<Vec<Value>, &'static str> {
    Err("System SQLite adapter unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only_open_does_not_create_a_missing_database() {
        let path =
            std::env::temp_dir().join(format!("kiterm-ai-missing-{}.db", std::process::id()));
        assert!(read_messages(&path, &AtomicBool::new(false)).is_err());
        assert!(!path.exists());
    }
}

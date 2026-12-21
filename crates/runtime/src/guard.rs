//! Panic containment. Mod code runs inside [`call`]: a panic is caught, logged, and the mod is marked failed for
//! the rest of the session (its detours then fall back to the original code). A panic must never unwind out of an
//! `extern` function: that aborts the game.

use std::collections::BTreeSet;
use std::sync::Mutex;

/// The mod whose code this thread is running inside [`call`] (`""` outside), for the crash logger. On Windows it
/// lives in two Win32 TLS slots (pointer, length): `TlsGetValue` never allocates, so the exception filter can read
/// it even after the heap broke (std's `thread_local!` is key-based on this target and boxes on first use).
#[cfg(windows)]
mod cur {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};

    unsafe extern "system" {
        fn TlsAlloc() -> u32;
        fn TlsGetValue(index: u32) -> *mut c_void;
        fn TlsSetValue(index: u32, value: *mut c_void) -> i32;
    }
    const NONE: u32 = u32::MAX;
    /// The two slots, `NONE` until the first `set`.
    static SLOTS: [AtomicU32; 2] = [AtomicU32::new(NONE), AtomicU32::new(NONE)];

    fn slots() -> Option<(u32, u32)> {
        let (p, l) = (
            SLOTS[0].load(Ordering::Acquire),
            SLOTS[1].load(Ordering::Acquire),
        );
        (p != NONE && l != NONE).then_some((p, l))
    }

    pub fn get() -> &'static str {
        let Some((p, l)) = slots() else { return "" };
        // SAFETY: allocated slots; a null pointer means never set on this thread.
        let (ptr, len) = unsafe { (TlsGetValue(p) as *const u8, TlsGetValue(l) as usize) };
        if ptr.is_null() {
            return "";
        }
        // SAFETY: only `set` writes these slots, from a `&'static str`.
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, len)) }
    }

    pub fn set(id: &'static str) {
        let (p, l) = match slots() {
            Some(s) => s,
            None => {
                static INIT: std::sync::Once = std::sync::Once::new();
                INIT.call_once(|| {
                    for s in &SLOTS {
                        // SAFETY: plain FFI call.
                        s.store(unsafe { TlsAlloc() }, Ordering::Release);
                    }
                });
                match slots() {
                    Some(s) => s,
                    None => return,
                }
            }
        };
        // SAFETY: allocated slots, written only here.
        unsafe {
            TlsSetValue(p, id.as_ptr() as *mut c_void);
            TlsSetValue(l, id.len() as *mut c_void);
        }
    }
}

#[cfg(not(windows))]
mod cur {
    use std::cell::Cell;
    thread_local! {
        static CURRENT: Cell<&'static str> = const { Cell::new("") };
    }
    pub fn get() -> &'static str {
        CURRENT.try_with(Cell::get).unwrap_or("")
    }
    pub fn set(id: &'static str) {
        let _ = CURRENT.try_with(|c| c.set(id));
    }
}

/// The mod whose code this thread is running inside [`call`], or `""`.
pub fn current() -> &'static str {
    cur::get()
}

static FAILED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn failed() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    FAILED.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_failed(mod_id: &str) -> bool {
    failed().contains(mod_id)
}

/// Marks `mod_id` failed and logs why.
pub fn fail(mod_id: &str, why: &str) {
    if failed().insert(mod_id.to_owned()) {
        crate::log(&format!("{mod_id}: {why}; switched off for this session"));
    }
}

/// Runs `f` for `mod_id`; `None` if it panics (the mod is then failed) or the mod already failed.
pub fn call<R>(mod_id: &'static str, f: impl FnOnce() -> R) -> Option<R> {
    if is_failed(mod_id) {
        return None;
    }
    let outer = cur::get();
    cur::set(mod_id);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    cur::set(outer);
    match r {
        Ok(v) => Some(v),
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".into());
            std::mem::forget(p);
            fail(mod_id, &format!("panicked: {msg}"));
            None
        }
    }
}

/// [`call`] for detour bodies: `fallback` (normally the original function) runs if `f` panics or the mod failed.
pub fn call_or<R>(mod_id: &'static str, f: impl FnOnce() -> R, fallback: impl FnOnce() -> R) -> R {
    call(mod_id, f).unwrap_or_else(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_fails_the_mod() {
        assert_eq!(call("t-ok", || 1), Some(1));
        assert_eq!(call_or("t-bad", || -> i32 { panic!("boom") }, || 7), 7);
        assert!(is_failed("t-bad"));
        assert_eq!(call("t-bad", || 1), None);
        assert!(!is_failed("t-ok"));
    }
}

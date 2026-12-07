//! Panic containment. Mod code runs inside [`call`]: a panic is caught, logged, and the mod is marked failed for
//! the rest of the session (its detours then fall back to the original code). A panic must never unwind out of an
//! `extern` function: that aborts the game.

use std::collections::BTreeSet;
use std::sync::Mutex;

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
pub fn call<R>(mod_id: &str, f: impl FnOnce() -> R) -> Option<R> {
    if is_failed(mod_id) {
        return None;
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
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
pub fn call_or<R>(mod_id: &str, f: impl FnOnce() -> R, fallback: impl FnOnce() -> R) -> R {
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

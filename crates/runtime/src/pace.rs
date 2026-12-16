//! Shared between mods: music-fix paces the game's message-pump pass to its frame rate; fast-combat asks it to
//! let passes run unpaced in a fight's animation waits (it paces their steps itself) and instant message pauses
//! (they end after a pass, so the pace alone would set the speed).

use std::sync::atomic::{AtomicU32, Ordering};

/// How many unpaced stretches are open (nested waits each hold one).
static UNPACED: AtomicU32 = AtomicU32::new(0);

/// Whether pump passes should run without the pace now.
pub fn unpaced() -> bool {
    UNPACED.load(Ordering::Relaxed) != 0
}

/// Passes run unpaced until the returned guard is dropped.
pub fn unpace() -> Unpaced {
    UNPACED.fetch_add(1, Ordering::Relaxed);
    Unpaced(())
}

/// Ends an unpaced stretch when dropped.
pub struct Unpaced(());

impl Drop for Unpaced {
    fn drop(&mut self) {
        UNPACED.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests() {
        assert!(!unpaced());
        let a = unpace();
        let b = unpace();
        drop(a);
        assert!(unpaced());
        drop(b);
        assert!(!unpaced());
    }
}

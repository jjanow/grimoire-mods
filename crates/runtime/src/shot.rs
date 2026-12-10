//! The screenshot key, shared between mods: key-map sets the keys and takes the picture (its `SetDIBitsToDevice`
//! and `StretchDIBits` hooks); the notebook, whose own message loop takes the keys while it is open, asks here
//! too, so a press there is a screenshot as well.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Per virtual key: a screenshot key.
pub static KEYS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
/// A screenshot was asked for: the next whole frame that goes to the window is saved.
pub static PENDING: AtomicBool = AtomicBool::new(false);
/// When the last picture was asked for.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
/// A second press this soon after one makes no second picture: on the rig one press in a message box was read
/// twice (two identical files).
const DEBOUNCE: Duration = Duration::from_millis(300);

/// Keys a text box uses: characters (space, digits, letters, the keypad, punctuation) and the editing keys
/// (arrows, Home, End, Page Up/Down, Insert, Delete, keypad 5). While typing they stay text.
pub fn typing_key(vk: u32) -> bool {
    matches!(vk, 0x0C | 0x20..=0x28 | 0x2D | 0x2E | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
}

/// A `WM_KEYDOWN` (virtual key, lParam). True if it is a fresh press of a screenshot key that is taken as one:
/// the screenshot is then pending and the caller drops the key. `typing`: a text box has the focus; a key it uses
/// stays text (no screenshot).
pub fn request(vk: u32, lparam: u32, typing: bool) -> bool {
    request_at(vk, lparam, typing, Instant::now())
}

fn request_at(vk: u32, lparam: u32, typing: bool, now: Instant) -> bool {
    if vk == 0 || vk > 0xFF || !KEYS[vk as usize].load(Ordering::Relaxed) {
        return false;
    }
    if typing && typing_key(vk) {
        return false;
    }
    // An auto-repeat of a held key, or a press read twice: taken (not text, not an action), no second picture.
    if lparam & (1 << 30) == 0
        && let Ok(mut last) = LAST.lock()
        && last.is_none_or(|t| now.duration_since(t) >= DEBOUNCE)
    {
        *last = Some(now);
        PENDING.store(true, Ordering::Relaxed);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_rules() {
        KEYS[0x13].store(true, Ordering::Relaxed);
        KEYS[b'K' as usize].store(true, Ordering::Relaxed);
        PENDING.store(false, Ordering::Relaxed);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert!(!request_at(0x14, 0, false, at(0)));
        assert!(!PENDING.load(Ordering::Relaxed));
        // A letter while typing stays a letter.
        assert!(!request_at(b'K' as u32, 0, true, at(0)));
        assert!(!PENDING.load(Ordering::Relaxed));
        // A held key is taken, no picture.
        assert!(request_at(0x13, 1 << 30, true, at(0)));
        assert!(!PENDING.load(Ordering::Relaxed));
        assert!(request_at(0x13, 0, true, at(1000)));
        assert!(PENDING.swap(false, Ordering::Relaxed));
        // Read twice: one picture.
        assert!(request_at(0x13, 0, false, at(1100)));
        assert!(!PENDING.load(Ordering::Relaxed));
        assert!(request_at(b'K' as u32, 0, false, at(1400)));
        assert!(PENDING.swap(false, Ordering::Relaxed));
        // Pause, Scroll Lock, Print Screen and the F keys are no typing keys.
        for vk in [0x13, 0x91, 0x2C, 0x70, 0x7B] {
            assert!(!typing_key(vk), "{vk:#x}");
        }
        KEYS[0x13].store(false, Ordering::Relaxed);
        KEYS[b'K' as usize].store(false, Ordering::Relaxed);
    }
}

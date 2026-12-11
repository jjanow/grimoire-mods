//! **The Moravia Level VI fountain promises good and does harm** (2.64 (a), s70; notes: docs/re/data-slips.md).
//! Outright, no setting: a writing slip in the map data.
//!
//! Map record 5321 (cell (75, 78), a north wall FOUNTAIN) gives the drinker 32d6 Disease and 32d6 Poison
//! (`@WATEREFX` bits 10 and 12, D1 = 5120) but its word D3 (byte +6) is 11 "ENERGIZING!". Every other harmful
//! fountain warns with its word. The effect is kept; the word becomes 3 "BAD WATERS!". The world map is one live
//! object (screen + 0x4E9, records at + 0x72B7C, 12 bytes each) that a save carries, so at every game start (new
//! game, Quick Start, a loaded save; 0x5A3E70; the screen object from the global 0x6C36B8, as `quests.rs` reads
//! it) the record is put right when it still holds the shipped bytes. A save made with the fix already holds the new word.

#[cfg(target_arch = "x86")]
use super::ID;
use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use grim_runtime::guard;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Game start 0x5A3E70: `push ebp; mov ebp, esp; sub esp, 0x28` (cells.rs,
/// metabol.rs and npc_difficulty.rs hook it too; hooks chain).
const GAME_START: u32 = 0x005A_3E70;
const GAME_START_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];
/// Global holding the screen object (written once at start-up, 0x4CEA5F).
const SCREEN_PTR: u32 = 0x006C_36B8;
/// Screen object + 0x4E9: the world map; its event records at + 0x72B7C, 12 bytes each.
const SCREEN_MAP: usize = 0x4E9;
const MAP_RECS: usize = 0x72B7C;
const REC_SIZE: usize = 12;
/// The fountain's record and its shipped first seven bytes (kind 1, 0x4B, FOUNTAIN, D1 5120, D2 32, D3 11).
pub const RECORD: usize = 5321;
pub const SHIPPED: [u8; 7] = [0x01, 0x4B, 0x1B, 0x00, 0x14, 0x20, 0x0B];
/// Byte +6, D3: the `@FOUNTAIN` word; 3 = "BAD WATERS!".
const WORD: usize = 6;
pub const BAD_WATERS: u8 = 3;

/// Puts the word right in a record's bytes; true when it changed them.
pub fn honest(rec: &mut [u8]) -> bool {
    if rec.len() < SHIPPED.len() || rec[..SHIPPED.len()] != SHIPPED {
        return false;
    }
    rec[WORD] = BAD_WATERS;
    true
}

#[cfg(target_arch = "x86")]
static START_TRAMP: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static SCREEN_VA: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "x86")]
static LOGGED: AtomicBool = AtomicBool::new(false);

#[cfg(target_arch = "x86")]
extern "C" fn start() {
    guard::call_or(
        ID,
        || {
            let sv = SCREEN_VA.load(Ordering::Relaxed);
            if sv == 0 {
                return;
            }
            // SAFETY: the game's screen object (the global's value) and its map of 0x3000 records of 12 bytes.
            unsafe {
                let screen = *(sv as *const usize);
                if screen == 0 {
                    return;
                }
                let map = ((screen + SCREEN_MAP) as *const usize).read_unaligned();
                if map == 0 {
                    return;
                }
                let rec = std::slice::from_raw_parts_mut(
                    (map + MAP_RECS + RECORD * REC_SIZE) as *mut u8,
                    REC_SIZE,
                );
                if honest(rec) && !LOGGED.swap(true, Ordering::Relaxed) {
                    grim_runtime::log(&format!(
                        "{ID}: Moravia Level VI fountain (75, 78) now says BAD WATERS! (it gives disease and poison)"
                    ));
                }
            }
        },
        || (),
    )
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x5A3E70: `start()`, every register and flag kept, then the game start.
    #[unsafe(naked)]
    pub extern "C" fn start_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym start,
            t = sym START_TRAMP,
        )
    }
}

/// Always installed with game-fixes (no option).
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    SCREEN_VA.store(ctx.va(SCREEN_PTR), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    unsafe {
        let t = ctx.hook(
            GAME_START,
            &GAME_START_PROLOGUE,
            detours::start_stub as *const () as usize,
        )?;
        START_TRAMP.store(t, Ordering::Relaxed);
    }
    ctx.log("the Moravia Level VI fountain that gives disease and poison says BAD WATERS!, not ENERGIZING!");
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_fixed_once() {
        let mut rec = [
            0x01, 0x4B, 0x1B, 0x00, 0x14, 0x20, 0x0B, 0x53, 0xDD, 0xC8, 0x00, 0x00,
        ];
        assert!(honest(&mut rec));
        assert_eq!(rec[6], BAD_WATERS);
        assert_eq!(&rec[7..], &[0x53, 0xDD, 0xC8, 0x00, 0x00]);
        // Already fixed, or not the shipped record: left alone.
        assert!(!honest(&mut rec));
        let mut other = [0x01, 0x4B, 0x1B, 0xC7, 0x03, 0x20, 0x0B, 0, 0, 0, 0, 0];
        assert!(!honest(&mut other));
        assert_eq!(other[6], 0x0B);
        // Record 5321 sits at the file offset the notes give.
        assert_eq!(MAP_RECS + RECORD * REC_SIZE, 0x824E8);
    }
}

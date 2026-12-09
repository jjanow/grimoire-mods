//! **METABOL.DBS read with the wrong row length** (notes: docs/re/combat.md, "Step delay"). Each condition n
//! (1..30) of a character counts down a delay (+0x46 + 0xB·n, its counter +0x47 + 0xB·n) between its steps
//! (regeneration, wearing off). 0x496F60 (thiscall: data accessor; stack: the character; `ret 4`) sets them at
//! creation (0x4EB450) and for monsters (0x549BD0): max(10, METABOL[n][race] + METABOL[n][15 + class]), the word
//! sum stored as a byte. The file is 31 rows of 45 bytes (a zero, races 1..14, a zero, classes 1..29), but the
//! code steps 44 bytes a row (`imul ecx, ecx, 0x2C` at 0x496FA8 and 0x496FC8), so row n is read n bytes early
//! and most conditions get a neighbour's value (Encumbrance 50 for a Human instead of 10, Disease 10 for a
//! Barrower instead of 120).
//!
//! `metabol_rows` makes both multiplies 0x2D. Characters made before (the Quick Start party, every saved one)
//! hold old delays, so at each game start (0x5A3E70: new game, Quick Start, a loaded save) every party member's
//! delays 5..30 but 18 are recomputed from the 45-byte rows (same arithmetic as 0x496F60, byte wrap included),
//! and a counter above its new delay is cut to it. Left alone: delays 1..4 and 18 of saved characters. 0x496F60
//! (loop 1..30, one byte store at 0x497012) is the exe's only writer of a step delay; a character made in the game
//! gets all thirty from METABOL. The Quick Start party's other values (Hitpoints 200 − CON, Vitality = CON,
//! Magic 10..128, Charm 39..70) are in its records in `fast.qst` (eight raw 0x43C-byte records, loaded as
//! they are), so they come from whatever made that file, not from the game's code (s40) `[?]` whether to bring
//! them in line with a made character.
//!
//! Sums over 255 wrap (16-bit sum, byte store at 0x497012), as coded. With 45-byte rows no reachable pair wraps:
//! the over-255 sums need a monster class (19, 22, 24..28) and a race of 1 or more, and no MONSTERS.DBS record
//! has both (records of 0xAA bytes, class +0, race +4, as 0x549BD0 copies them) `[?]` the record size, inferred.
//! With the game's 44-byte reading, Charm (18) wraps for a Warrior who is a Leonar, Durendil or Giant (a new
//! character made with the fix gets 10 instead). The only reader is the step countdown 0x5F28F0 (reload with
//! min(delay [+ 12 % CON for Vitality], 254)).

use super::ID;
use grim_runtime::{ModCtx, guard};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// 0x496F60's two `imul ecx, ecx, 0x2C` (row n's race part, then its class part).
const ROW_MULS: [u32; 2] = [0x0049_6FA8, 0x0049_6FC8];
const ROW_MUL_OLD: [u8; 3] = [0x6B, 0xC9, 0x2C];
const ROW_MUL_NEW: [u8; 3] = [0x6B, 0xC9, 0x2D];

/// Game start 0x5A3E70 (no arguments): `push ebp; mov ebp, esp; sub esp, 0x28`.
const GAME_START: u32 = 0x005A_3E70;
const GAME_START_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x28];

/// METABOL.DBS: data type 0xD, entry 5, 31 rows of 45 bytes.
const DBS: u32 = 0xD;
const METABOL: u32 = 5;
const ROW: usize = 45;
#[cfg(test)]
const OLD_ROW: usize = 44;
const ROWS: usize = 31;
/// Class columns start after a zero and the 14 races.
const CLASS_COL: usize = 15;
const MAX_RACE: u8 = 14;
const MAX_CLASS: u8 = 29;
/// Conditions refreshed on saved characters.
const REFRESHED: std::ops::RangeInclusive<usize> = 5..=30;
/// Charm's delay: live records hold values no table cell gives (writer not found).
const KEEP: usize = 18;

const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
const RACE: usize = 0x2A;
const CLASS: usize = 0x2C;
const DELAY: usize = 0x46;
const COUNTER: usize = 0x47;
const COND_SIZE: usize = 0xB;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static RECORD_VA: AtomicUsize = AtomicUsize::new(0);
static START_TRAMP: AtomicUsize = AtomicUsize::new(0);
/// Refresh lines logged so far.
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static METABOL_ON: AtomicBool = AtomicBool::new(false);

/// One delay as 0x496F60 computes it from row `n` read with `stride`: word sum, at least 10, stored as a byte.
fn delay(table: &[u8], stride: usize, n: usize, race: u8, class: u8) -> u8 {
    let cell = |col: usize| table.get(n * stride + col).copied().unwrap_or(0) as u16;
    let sum = cell(race as usize) + cell(CLASS_COL + class as usize);
    sum.max(10) as u8
}

/// New (delay, counter) for condition `n` of a saved character, or `None` when it already holds it.
fn refreshed(
    table: &[u8],
    n: usize,
    race: u8,
    class: u8,
    cur: u8,
    counter: u8,
) -> Option<(u8, u8)> {
    let new = delay(table, ROW, n, race, class);
    (cur != new).then_some((new, counter.min(new)))
}

/// At every game start: the party's delays 5..30 recomputed from the 45-byte rows.
extern "C" fn before_start() {
    guard::call_or(
        ID,
        || {
            let at = GAME_VA.load(Ordering::Relaxed);
            let rec = RECORD_VA.load(Ordering::Relaxed);
            if at == 0 || rec == 0 {
                return;
            }
            // SAFETY: the exe's game-object global; the party's eight records follow it.
            let party = unsafe { *(at as *const usize) } as *mut u8;
            let base = table_base(rec);
            if party.is_null() || base.is_null() {
                return;
            }
            // SAFETY: METABOL.DBS as loaded by the game, 31 rows of 45 bytes (the file is 1395 bytes).
            let table = unsafe { std::slice::from_raw_parts(base, ROWS * ROW) };
            for i in 0..PARTY_SLOTS {
                // SAFETY: a party record slot inside the live game object.
                unsafe {
                    let ch = party.add(i * CHAR_SIZE);
                    let (race, class) = (*ch.add(RACE), *ch.add(CLASS));
                    if !(1..=MAX_RACE).contains(&race) || !(1..=MAX_CLASS).contains(&class) {
                        continue;
                    }
                    let mut changed = Vec::new();
                    for n in REFRESHED.filter(|&n| n != KEEP) {
                        let d = ch.add(DELAY + COND_SIZE * n);
                        let c = ch.add(COUNTER + COND_SIZE * n);
                        if let Some((nd, nc)) = refreshed(table, n, race, class, *d, *c) {
                            changed.push(format!("{n}: {} -> {nd}", *d));
                            *d = nd;
                            *c = nc;
                        }
                    }
                    if !changed.is_empty() && LOGGED.fetch_add(1, Ordering::Relaxed) < 24 {
                        grim_runtime::log(&format!(
                            "{ID}: party slot {i} (race {race}, class {class}) step delays from METABOL's 45-byte rows: {}",
                            changed.join(", ")
                        ));
                    }
                }
            }
        },
        || (),
    );
}

#[cfg(target_arch = "x86")]
fn table_base(rec: usize) -> *const u8 {
    type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> *const u8;
    // SAFETY: the game's data-pack lookup (0x566340), as 0x497100 reaches METABOL.DBS; record 0 of size 1 is
    // the table's first byte.
    unsafe {
        let f: RecordFn = std::mem::transmute(rec);
        f(DBS, METABOL, 1, 0)
    }
}

#[cfg(not(target_arch = "x86"))]
fn table_base(_: usize) -> *const u8 {
    std::ptr::null()
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    /// At 0x5A3E70: `before_start()`, every register and flag kept, then the game start.
    #[unsafe(naked)]
    pub extern "C" fn start_stub() {
        core::arch::naked_asm!(
            "pushfd",
            "pushad",
            "call {f}",
            "popad",
            "popfd",
            "jmp dword ptr [{t}]",
            f = sym before_start,
            t = sym START_TRAMP,
        )
    }
}

/// Rows of 45 bytes at creation; saved party members' delays refreshed at each game start.
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    for at in ROW_MULS {
        ctx.patch(at, &ROW_MUL_OLD, &ROW_MUL_NEW)?;
    }
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    RECORD_VA.store(ctx.va(super::RECORD), Ordering::Relaxed);
    // SAFETY: the stub keeps every register, flag and the stack; the trampoline is stored before the game runs.
    let t = unsafe {
        ctx.hook(
            GAME_START,
            &GAME_START_PROLOGUE,
            detours::start_stub as *const () as usize,
        )?
    };
    START_TRAMP.store(t, Ordering::Relaxed);
    ctx.log("METABOL.DBS read in 45-byte rows (step delays of conditions); saved characters get theirs at game start");
    METABOL_ON.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table with the cells the s36 rig checked: row 4's tail (read by row 5 at stride 44) and row 19.
    fn table() -> Vec<u8> {
        let mut t = vec![0u8; ROWS * ROW];
        // Row 4, columns 40..44 (classes 25..29): 30, 50, 15, 10, 0.
        t[4 * ROW + 40..4 * ROW + 45].copy_from_slice(&[30, 50, 15, 10, 0]);
        // Row 19 (Disease), races 1..3: 100, 80, 120.
        t[19 * ROW + 1..19 * ROW + 4].copy_from_slice(&[100, 80, 120]);
        // Row 17, class 22: 255; race 1: 10 (the sum wraps as the game's byte store does).
        t[17 * ROW + 1] = 10;
        t[17 * ROW + CLASS_COL + 22] = 255;
        t
    }

    #[test]
    fn rows_of_45() {
        let t = table();
        // Encumbrance (5), Human (1), class 6: stride 44 reads row 4's column 41 = 50; stride 45 the zeros → 10.
        assert_eq!(delay(&t, OLD_ROW, 5, 1, 6), 50);
        assert_eq!(delay(&t, ROW, 5, 1, 6), 10);
        // Disease (19), Barrower (3): 10 → 120.
        assert_eq!(delay(&t, ROW, 19, 3, 6), 120);
        // 10 + 255 = 265, stored as a byte: 9.
        assert_eq!(delay(&t, ROW, 17, 1, 22), 9);
    }

    #[test]
    fn refresh_to_45_byte_rows() {
        let t = table();
        assert_eq!(refreshed(&t, 5, 1, 6, 50, 37), Some((10, 10)));
        assert_eq!(refreshed(&t, 5, 1, 6, 50, 4), Some((10, 4)));
        assert_eq!(refreshed(&t, 19, 3, 2, 10, 10), Some((120, 10)));
        // Already the new value: left alone.
        assert_eq!(refreshed(&t, 5, 1, 6, 10, 4), None);
    }

    #[test]
    fn patches_change_the_stride_only() {
        assert_eq!(ROW_MUL_OLD[..2], ROW_MUL_NEW[..2]);
        assert_eq!(ROW_MUL_OLD[2] as usize, OLD_ROW);
        assert_eq!(ROW_MUL_NEW[2] as usize, ROW);
    }
}

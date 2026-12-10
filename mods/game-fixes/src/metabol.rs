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
//! delays 1..30 but Hitpoints and Vitality (see below) are set to what creation gives a character made with the fix (user, s41): 0x496F60's value
//! from the 45-byte rows (one loop over 1..30, no case for any condition; byte wrap included), then, as the
//! creation routine 0x4EB450 does right after it on its stack copy of the record, Hitpoints (1) = 200 − CON
//! clamped to 100..255 (0x4EBDA7..0x4EBE46) and Vitality (3) = CON (0x4EBE4C..0x4EBE93), CON being the base byte
//! +0x1A9. A counter above its new delay is cut to it (creation sets counter = delay; a refresh lets a running
//! countdown go on). Those two stack stores and 0x496F60's byte store at 0x497012 are the only writers of a
//! step delay (s42; the s40 scan of record stores missed the stack copy). The Quick Start party (`fast.qst`,
//! eight raw 0x43C-byte records loaded as they are) already holds creation's Hitpoints and Vitality delays for
//! its CON; its Magic (10..128) and Charm (39..70) delays match no reading of the table `[?]` what produced
//! them, and are replaced like the rest. Hitpoints and Vitality are left as they are (s42): they never came from
//! the rows, and the game keeps them from creation on even when CON changes later; a refresh from today's CON
//! would be a new rule.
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
/// Conditions refreshed on saved characters: all that creation sets (0x496F60 loops 1..30, `cmp [ebp-8], 0x1F`
/// at 0x496F93).
const REFRESHED: std::ops::RangeInclusive<usize> = 1..=30;

const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
const RACE: usize = 0x2A;
const CLASS: usize = 0x2C;
const DELAY: usize = 0x46;
const COUNTER: usize = 0x47;
const COND_SIZE: usize = 0xB;
/// CON's base byte (attribute 5 at +0x195 + 4·5), as creation reads it.
const CON_BASE: usize = 0x1A9;
/// Conditions whose delay creation overwrites after 0x496F60.
const HITPOINTS: usize = 1;
const VITALITY: usize = 3;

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

/// New (delay, counter) for condition `n` of a saved character, or `None` when it already holds it. Hitpoints
/// and Vitality are never changed: creation sets them from CON, not from the rows, so the row bug never touched
/// them, and the game keeps them from creation on (s42 call: no new rule for a CON that changed since).
fn refreshed(
    table: &[u8],
    n: usize,
    (race, class, con): (u8, u8, u8),
    cur: u8,
    counter: u8,
) -> Option<(u8, u8)> {
    if n == HITPOINTS || n == VITALITY {
        return None;
    }
    let new = made_delay(table, n, race, class, con);
    (cur != new).then_some((new, counter.min(new)))
}

/// Delay `n` as creation (0x4EB450) leaves it: 0x496F60's value, then Hitpoints (1) = 200 − CON, at least 100
/// and at most 255 (0x4EBDA7..0x4EBE46), and Vitality (3) = CON (0x4EBE4C..0x4EBE93); CON is the base byte.
fn made_delay(table: &[u8], n: usize, race: u8, class: u8, con: u8) -> u8 {
    match n {
        HITPOINTS => (200 - con as i32).clamp(100, 255) as u8,
        VITALITY => con,
        _ => delay(table, ROW, n, race, class),
    }
}

/// At every game start: the party's delays 1..30 recomputed from the 45-byte rows.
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
                    let (race, class, con) = (*ch.add(RACE), *ch.add(CLASS), *ch.add(CON_BASE));
                    if !(1..=MAX_RACE).contains(&race) || !(1..=MAX_CLASS).contains(&class) {
                        continue;
                    }
                    let mut changed = Vec::new();
                    for n in REFRESHED {
                        let d = ch.add(DELAY + COND_SIZE * n);
                        let c = ch.add(COUNTER + COND_SIZE * n);
                        if let Some((nd, nc)) = refreshed(table, n, (race, class, con), *d, *c) {
                            changed.push(format!("{n}: {} -> {nd}", *d));
                            *d = nd;
                            *c = nc;
                        }
                    }
                    if !changed.is_empty() && LOGGED.fetch_add(1, Ordering::Relaxed) < 24 {
                        grim_runtime::log(&format!(
                            "{ID}: party slot {i} (race {race}, class {class}, CON {con}) step delays as creation sets them with 45-byte rows: {}",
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
    ctx.log("METABOL.DBS read in 45-byte rows (step delays of conditions); saved and Quick Start party members get theirs at game start (Hitpoints and Vitality kept)");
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
        assert_eq!(refreshed(&t, 5, (1, 6, 45), 50, 37), Some((10, 10)));
        assert_eq!(refreshed(&t, 5, (1, 6, 45), 50, 4), Some((10, 4)));
        assert_eq!(refreshed(&t, 19, (3, 2, 45), 10, 10), Some((120, 10)));
        // Already the new value: left alone.
        assert_eq!(refreshed(&t, 5, (1, 6, 45), 10, 4), None);
    }

    #[test]
    fn refresh_matches_creation_for_every_condition() {
        // 0x496F60 loops n = 1..30; the last cell it reads stays inside the 1395 bytes.
        assert_eq!(*REFRESHED.start(), 1);
        assert_eq!(*REFRESHED.end(), ROWS - 1);
        assert!(REFRESHED.end() * ROW + CLASS_COL + (MAX_CLASS as usize) < ROWS * ROW);
        let mut t = table();
        // Table cells for Hitpoints, Vitality, Magic (4) and Charm (18), Human class 6.
        for n in [1, 3, 4, 18] {
            t[n * ROW + 1] = 20;
            t[n * ROW + CLASS_COL + 6] = 25;
        }
        // Creation overwrites Hitpoints with 200 − CON (100..255) and Vitality with CON.
        assert_eq!(made_delay(&t, 1, 1, 6, 45), 155);
        assert_eq!(made_delay(&t, 1, 1, 6, 150), 100);
        assert_eq!(made_delay(&t, 3, 1, 6, 45), 45);
        assert_eq!(made_delay(&t, 4, 1, 6, 45), 45);
        assert_eq!(made_delay(&t, 18, 1, 6, 45), 45);
        // Quick Start Flint (CON 45): Hitpoints 155 and Vitality 45 kept; Magic 128 and Charm 40 replaced.
        assert_eq!(refreshed(&t, 1, (1, 6, 45), 155, 120), None);
        assert_eq!(refreshed(&t, 3, (1, 6, 45), 45, 3), None);
        // A CON changed since creation: Hitpoints and Vitality stay the game's.
        assert_eq!(refreshed(&t, 1, (1, 6, 60), 155, 120), None);
        assert_eq!(refreshed(&t, 3, (1, 6, 60), 45, 3), None);
        assert_eq!(refreshed(&t, 4, (1, 6, 45), 128, 100), Some((45, 45)));
        assert_eq!(refreshed(&t, 18, (1, 6, 45), 40, 7), Some((45, 7)));
    }

    #[test]
    fn patches_change_the_stride_only() {
        assert_eq!(ROW_MUL_OLD[..2], ROW_MUL_NEW[..2]);
        assert_eq!(ROW_MUL_OLD[2] as usize, OLD_ROW);
        assert_eq!(ROW_MUL_NEW[2] as usize, ROW);
    }
}

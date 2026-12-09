//! **Silence doesn't stop a party member's spells** (notes: docs/re/combat.md, "Capability gate"). The gate
//! 0x5F3EC0(character, capability) has Silence (condition 9) only in capability 5 (talking); SPELL is
//! capability 4 (Petrified, Paralysed, Unconscious, Asleep, Lycanthrope, Morphed), the SPELL handler 0x590DD0
//! asks no gate at all, and the order check 0x5D2D30 tests only the magic for a SPELL order (type 3). Monsters'
//! spell choice does test Silence (0x5C8680).
//!
//! `silence_blocks_spells`, for party members with Silence above 0, in combat and outside it (user s39):
//! - the gate refuses capability 4 (SPELL) and 10 (Autoheal), so both are greyed on the action icon and SPELL
//!   in party-orders' lists. The icon is redrawn (0x555BA0 asks the gate) on dirty bit 4 of the record (+0x1C):
//!   a Silence change through 0x5F17E0 rings 0x44, so a silenced character's icon greys at once; clearing it
//!   with 0x5F00C0 rings only 0x40, so the icon stays grey until the next redraw (as for every condition in the
//!   game) `[?]` which cures clear Silence that way. (s39's "not greyed" came from writing Silence into memory,
//!   which rings nothing; rig s40: with bit 4 rung the SPELL icon is grey, as it is for Sleep);
//! - the icon's right-click list (0x594CF0, every mode) greys SPELL and AUTOHEAL: its call of the list pop-up
//!   0x595040 (at 0x594E0D) gets those entries in the pop-up's disabled-entry mask (its fifth argument, which
//!   the portrait menu 0x597400 uses and the action list leaves 0). A greyed entry can't be picked: the list
//!   stays open. Exploring, this replaces the "IN NO SHAPE TO "SPELL"" line the pick gave (s39);
//! - the SPELL handler (right-click list, icon click; exploring and combat) calls the game's "can't" routine
//!   (0x58ECB0, action 7; nothing visible on the rig in combat) instead of opening CHOOSE SPELL (in combat the
//!   right-click list has already stored the pick and cleared the old order);
//! - Autoheal's spell pick 0x58F260 (exploring 0x58F500, meetings 0x5D86C0; their casts at 0x58F651 and
//!   0x5D8957) finds nothing, so the game says "NO HEALING MAGIC" and casts nothing;
//! - the order check fails a SPELL order (bit 6 of +0x18 cleared, the panel marked for redraw), which covers
//!   orders carried over from the last round and party-orders' presets, saved plans and SAME AS LAST ROUND;
//! - a character silenced after giving the order doesn't cast when its turn comes (the round's SPELL call at
//!   0x5CEBC8 is skipped; nothing is shown, the turn passes).
//!
//! Monsters are unchanged; items and the racial power (USE, USE POWER) are unchanged.

use super::ID;
use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Gate 0x5F3EC0 (thiscall: character; stack: capability; `ret 4`): `push ebp; mov ebp, esp; sub esp, 8`.
const GATE: u32 = 0x005F_3EC0;
const GATE_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x08];
/// Order check 0x5D2D30 (thiscall: screen; stack: character; `ret 4`): `push ebp; mov ebp, esp; push -1`.
const VALIDATE: u32 = 0x005D_2D30;
/// SPELL handler 0x590DD0 (thiscall: screen; stack: party index; `ret 4`): same first five bytes.
const SPELL_HANDLER: u32 = 0x0059_0DD0;
const SEH_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// Autoheal's spell pick 0x58F260 (thiscall: screen; stack: party index; `ret 4`; -1 = no healing magic):
/// same first five bytes.
const HEAL_PICK: u32 = 0x0058_F260;
/// "<name> can't …" 0x58ECB0 through its thunk (thiscall: screen; stack: action id, party index; `ret 8`).
const CANT: u32 = 0x0040_5033;
/// 0x5CEAA0, order type 3: `call 0x4047B4` (thunk of the cast 0x5B97D0; thiscall: combat object; stack: the
/// character; `ret 4`).
const ROUND_CAST: u32 = 0x005C_EBC8;
const ROUND_CAST_OLD: [u8; 5] = [0xE8, 0xE7, 0x5B, 0xE3, 0xFF];
const CAST: u32 = 0x0040_47B4;
/// 0x594CF0: `call 0x403B9D` (thunk of the list pop-up 0x595040; thiscall: screen; stack: x, y, width, the
/// strings, the disabled mask; `ret 0x14`). The character's party index is 0x594CF0's argument, [ebp+8].
const LIST_CALL: u32 = 0x0059_4E0D;
const LIST_CALL_OLD: [u8; 5] = [0xE8, 0x8B, 0xED, 0xE6, 0xFF];
const LIST_FN: u32 = 0x0040_3B9D;
const LIST_BACK: u32 = 0x0059_4E12;
/// The panels' play mode (dword; 0 exploring, 2 combat) and the per-mode action lists the pop-up is built from
/// (0x5573B0): 8 bytes per mode, a pointer to the action ids (dwords) and their count.
const PANEL_MODE: u32 = 0x006C_4EF8;
const MODE_LISTS: u32 = 0x006B_5524;
const MODES: u32 = 8;
const ACT_AUTOHEAL: u32 = 4;

const CAP_SPELL: u32 = 4;
const CAP_AUTOHEAL: u32 = 10;
const ACTION_SPELL: u32 = 7;
const ORDER_SPELL: u32 = 3;
const SILENCE: usize = 9;

const CHAR_SIZE: usize = 0x43C;
const PARTY_SLOTS: usize = 8;
const FLAGS: usize = 0x18;
const DIRTY: usize = 0x1C;
/// Flags +0x18 bit 6: the order is valid.
const ORDER_VALID: u32 = 1 << 6;
/// Dirty bits the order check sets when bit 6 changes (0x5EFF70(0x264)).
const ORDER_DIRTY: u32 = 0x264;
const ORDER_TYPE: usize = 0x399;
const COND_VALUE: usize = 0x40;
const COND_SIZE: usize = 0xB;

static GAME_VA: AtomicUsize = AtomicUsize::new(0);
static GATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static VALIDATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static HANDLER_TRAMP: AtomicUsize = AtomicUsize::new(0);
static HEAL_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CANT_VA: AtomicUsize = AtomicUsize::new(0);
static CAST_VA: AtomicUsize = AtomicUsize::new(0);
static LIST_FN_VA: AtomicUsize = AtomicUsize::new(0);
static LIST_BACK_VA: AtomicUsize = AtomicUsize::new(0);
static PANEL_MODE_VA: AtomicUsize = AtomicUsize::new(0);
static MODE_LISTS_VA: AtomicUsize = AtomicUsize::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Set once the fix is in (the `info` mod describes the fixed game then).
pub static SILENCE_ON: AtomicBool = AtomicBool::new(false);

/// Whether `off` (a record's distance from the party's first) is one of the eight party records.
fn party_offset(off: usize) -> Option<usize> {
    (off < PARTY_SLOTS * CHAR_SIZE && off.is_multiple_of(CHAR_SIZE)).then_some(off / CHAR_SIZE)
}

fn game() -> *mut u8 {
    let at = GAME_VA.load(Ordering::Relaxed);
    if at == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: the exe's game-object global.
    unsafe { *(at as *const usize) as *mut u8 }
}

/// Party index of `ch` when it is a silenced party member.
fn silenced(ch: *const u8) -> Option<usize> {
    let g = game();
    if g.is_null() || ch.is_null() {
        return None;
    }
    let i = party_offset((ch as usize).wrapping_sub(g as usize))?;
    // SAFETY: a party record inside the game object.
    unsafe {
        let v = (ch.add(COND_VALUE + COND_SIZE * SILENCE) as *const i16).read_unaligned();
        (v > 0).then_some(i)
    }
}

/// The pop-up mask for a list of action ids: SPELL and AUTOHEAL entries (at most 32).
pub fn spell_mask(ids: &[u32]) -> u32 {
    ids.iter()
        .take(32)
        .enumerate()
        .filter(|&(_, &id)| id == ACTION_SPELL || id == ACT_AUTOHEAL)
        .fold(0, |m, (i, _)| m | 1 << i)
}

fn note(what: &str, i: usize) {
    if LOGGED.fetch_add(1, Ordering::Relaxed) < 16 {
        grim_runtime::log(&format!("{ID}: party slot {i} is silenced: {what}"));
    }
}

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;
    use grim_runtime::guard;

    type GateFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;
    type RecFn = unsafe extern "thiscall" fn(*mut u8, *mut u8) -> u32;
    type IndexFn = unsafe extern "thiscall" fn(*mut u8, u32) -> u32;
    type CantFn = unsafe extern "thiscall" fn(*mut u8, u32, u32) -> u32;

    fn f<T: Copy>(slot: &AtomicUsize) -> T {
        let a = slot.load(Ordering::Relaxed);
        // SAFETY: every slot holds the address of a function of type T, stored at install.
        unsafe { std::mem::transmute_copy(&a) }
    }

    /// Party record `index`, or null.
    fn record(index: u32) -> *const u8 {
        let g = game();
        if g.is_null() || index as usize >= PARTY_SLOTS {
            std::ptr::null()
        } else {
            g.wrapping_add(index as usize * CHAR_SIZE) as *const u8
        }
    }

    /// Gate: capabilities 4 (SPELL) and 10 (Autoheal) refused for a silenced party member.
    pub extern "thiscall" fn gate(ch: *mut u8, cap: u32) -> u32 {
        let stop = (cap == CAP_SPELL || cap == CAP_AUTOHEAL)
            && guard::call_or(ID, || silenced(ch).is_some(), || false);
        if stop {
            return 0;
        }
        // SAFETY: the game's gate through the trampoline, with its own arguments.
        unsafe { f::<GateFn>(&GATE_TRAMP)(ch, cap) }
    }

    /// Order check: the game's, then a SPELL order of a silenced party member is not valid.
    pub extern "thiscall" fn validate(screen: *mut u8, ch: *mut u8) -> u32 {
        // SAFETY: the game's order check through the trampoline, with its own arguments.
        let r = unsafe { f::<RecFn>(&VALIDATE_TRAMP)(screen, ch) };
        guard::call_or(
            ID,
            || {
                let Some(i) = silenced(ch) else { return };
                // SAFETY: a party record (checked by `silenced`).
                unsafe {
                    if (ch.add(ORDER_TYPE) as *const u32).read_unaligned() != ORDER_SPELL {
                        return;
                    }
                    let flags = ch.add(FLAGS) as *mut u32;
                    if flags.read_unaligned() & ORDER_VALID != 0 {
                        flags.write_unaligned(flags.read_unaligned() & !ORDER_VALID);
                        let dirty = ch.add(DIRTY) as *mut u32;
                        dirty.write_unaligned(dirty.read_unaligned() | ORDER_DIRTY);
                        note("SPELL order not valid", i);
                    }
                }
            },
            || (),
        );
        r
    }

    /// SPELL handler: a silenced party member gets the game's "can't" line instead.
    pub extern "thiscall" fn spell_handler(screen: *mut u8, index: u32) -> u32 {
        let ch = record(index);
        if let Some(i) = guard::call_or(ID, || silenced(ch), || None) {
            note("SPELL refused", i);
            // SAFETY: the game's "can't" message, called as the other handlers call it.
            return unsafe { f::<CantFn>(&CANT_VA)(screen, ACTION_SPELL, index) };
        }
        // SAFETY: the game's handler through the trampoline, with its own arguments.
        unsafe { f::<IndexFn>(&HANDLER_TRAMP)(screen, index) }
    }

    /// Autoheal's spell pick: none for a silenced caster ("NO HEALING MAGIC").
    pub extern "thiscall" fn heal_pick(screen: *mut u8, index: u32) -> u32 {
        if let Some(i) = guard::call_or(ID, || silenced(record(index)), || None) {
            note("no Autoheal", i);
            return u32::MAX;
        }
        // SAFETY: the game's pick through the trampoline, with its own arguments.
        unsafe { f::<IndexFn>(&HEAL_TRAMP)(screen, index) }
    }

    /// Disabled-entry mask for the right-click list of party member `index`: SPELL and AUTOHEAL when silenced.
    pub extern "C" fn list_mask(index: u32) -> u32 {
        guard::call_or(
            ID,
            || {
                let Some(i) = silenced(record(index)) else {
                    return 0;
                };
                // SAFETY: the exe's mode global and its static mode table, read as 0x5573B0 reads them.
                let m = unsafe {
                    let mode = *(PANEL_MODE_VA.load(Ordering::Relaxed) as *const u32);
                    if mode >= MODES {
                        return 0;
                    }
                    let e =
                        (MODE_LISTS_VA.load(Ordering::Relaxed) + 8 * mode as usize) as *const usize;
                    let (list, n) = (*e as *const u32, *e.add(1));
                    if list.is_null() || n > 32 {
                        return 0;
                    }
                    spell_mask(std::slice::from_raw_parts(list, n))
                };
                if m != 0 {
                    note("SPELL greyed in the right-click list", i);
                }
                m
            },
            || 0,
        )
    }

    /// Replaces `call 0x403B9D` in 0x594CF0 (ECX = screen, the five arguments pushed, [ebp+8] = party index):
    /// ORs `list_mask` into the fifth argument, then calls the pop-up with the return address the call had.
    #[unsafe(naked)]
    pub extern "C" fn list_stub() {
        core::arch::naked_asm!(
            "push ecx",
            "push dword ptr [ebp+8]",
            "call {m}",
            "add esp, 4",
            "pop ecx",
            "or dword ptr [esp+16], eax",
            "push dword ptr [{b}]",
            "jmp dword ptr [{f}]",
            m = sym list_mask,
            b = sym LIST_BACK_VA,
            f = sym LIST_FN_VA,
        )
    }

    /// The round's SPELL call: skipped for a party member silenced since the order was given.
    pub extern "thiscall" fn round_cast(combat: *mut u8, ch: *mut u8) -> u32 {
        if let Some(i) = guard::call_or(ID, || silenced(ch), || None) {
            note("no cast this turn", i);
            return 0;
        }
        // SAFETY: the game's cast, as the round calls it.
        unsafe { f::<RecFn>(&CAST_VA)(combat, ch) }
    }
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    GAME_VA.store(ctx.va(super::GAME_PTR), Ordering::Relaxed);
    CANT_VA.store(ctx.va(CANT), Ordering::Relaxed);
    CAST_VA.store(ctx.va(CAST), Ordering::Relaxed);
    LIST_FN_VA.store(ctx.va(LIST_FN), Ordering::Relaxed);
    LIST_BACK_VA.store(ctx.va(LIST_BACK), Ordering::Relaxed);
    PANEL_MODE_VA.store(ctx.va(PANEL_MODE), Ordering::Relaxed);
    MODE_LISTS_VA.store(ctx.va(MODE_LISTS), Ordering::Relaxed);
    // SAFETY: each detour has its function's exact convention (thiscall, one stack argument, `ret 4`) and
    // calls the trampoline, which is stored before the game runs.
    unsafe {
        let t = ctx.hook(GATE, &GATE_PROLOGUE, detours::gate as *const () as usize)?;
        GATE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            VALIDATE,
            &SEH_PROLOGUE,
            detours::validate as *const () as usize,
        )?;
        VALIDATE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            SPELL_HANDLER,
            &SEH_PROLOGUE,
            detours::spell_handler as *const () as usize,
        )?;
        HANDLER_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            HEAL_PICK,
            &SEH_PROLOGUE,
            detours::heal_pick as *const () as usize,
        )?;
        HEAL_TRAMP.store(t, Ordering::Relaxed);
        // The stub calls the pop-up as the replaced `call` did; the trampoline is not used.
        ctx.hook(
            LIST_CALL,
            &LIST_CALL_OLD,
            detours::list_stub as *const () as usize,
        )?;
    }
    let site = ctx.va(ROUND_CAST) as u32;
    let to = detours::round_cast as *const () as usize as u32;
    let mut new = [0xE8, 0, 0, 0, 0];
    new[1..].copy_from_slice(&to.wrapping_sub(site.wrapping_add(5)).to_le_bytes());
    ctx.patch(ROUND_CAST, &ROUND_CAST_OLD, &new)?;
    ctx.log("Silence stops a party member's spells, in combat and outside (SPELL and Autoheal greyed and refused, the order not valid)");
    SILENCE_ON.store(true, Ordering::Relaxed);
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
    fn party_records_only() {
        assert_eq!(party_offset(0), Some(0));
        assert_eq!(party_offset(7 * CHAR_SIZE), Some(7));
        assert_eq!(party_offset(8 * CHAR_SIZE), None);
        assert_eq!(party_offset(CHAR_SIZE + 4), None);
        assert_eq!(party_offset(usize::MAX - 3), None);
    }

    #[test]
    fn mask_marks_spell_and_autoheal() {
        // Mode 0 (Autoheal, Look, Assay, Spell, Use, Pick Lock, Equip) and a combat-like list.
        assert_eq!(spell_mask(&[4, 6, 5, 7, 11, 10, 9]), 0b1001);
        assert_eq!(spell_mask(&[3, 7, 11, 12, 13]), 0b10);
        assert_eq!(spell_mask(&[]), 0);
    }

    #[test]
    fn list_call_reaches_the_popup_thunk() {
        let o = LIST_CALL_OLD;
        let rel = i32::from_le_bytes([o[1], o[2], o[3], o[4]]);
        assert_eq!((LIST_CALL as i64 + 5 + rel as i64) as u32, LIST_FN);
        assert_eq!(LIST_BACK, LIST_CALL + 5);
    }

    #[test]
    fn round_call_reaches_the_cast_thunk() {
        let o = ROUND_CAST_OLD;
        let rel = i32::from_le_bytes([o[1], o[2], o[3], o[4]]);
        assert_eq!((ROUND_CAST as i64 + 5 + rel as i64) as u32, CAST);
    }
}

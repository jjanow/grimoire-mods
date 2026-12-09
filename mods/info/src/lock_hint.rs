//! **Where to turn the quest-item lock off** (`critical_hint`, on by default; community NR4, user request s27).
//! Notes: docs/re/critical-items.md.
//!
//! Players who want to get rid of a quest ("critical") item they no longer need get only "CRITICAL!" and never
//! learn that SETTINGS has CRITICAL ITEM LOCK. Two refusals say so now, in extra lines under the game's own:
//!
//! - **Dropping on the floor** (0x599E90, the square button): refused for a critical item unless the option is
//!   NONE (`cmp dword [0x6C34E4], 1` at 0x599EF8). It shows "CRITICAL!" (`@GUI` 30) on the message line with
//!   0x6118B0 at 0x599F4A; that call now goes to [`floor_show`], which shows the game's line and then
//!   [`FLOOR_LINES`].
//! - **Selling** (0x5E1300): refused for an item whose type is still in the party's critical set, whatever the
//!   option says (selling never reads it). Its "CRITICAL!" goes through 0x6118B0 at 0x5E14D6, now [`sell_show`]:
//!   the game's line, then [`SELL_LINES`] (with NONE the floor takes the item; selling still refuses).
//!
//! - **LEAVE** in the TAKE/LEAVE window (0x5720C0): its "CRITICAL!" goes to the window's one-line item-name box
//!   (0x4FF720 through the thunk at 0x572422), not the message line (the window covers it). The game refuses
//!   there whatever the option says, so a hint would be wrong without game-fixes `leave_follows_lock` (NONE then
//!   lets it go, to the floor, as TAKE does with a full pack). With that option on (its `call` at 0x5723F4 is in
//!   place, checked at each refusal) the box reads [`LEAVE_TEXT`] instead; the item's hover names the option in
//!   full. The box is one line; these 22 characters fill it (rig s53).
//!
//! The message line is one line of about 38 characters, centred and cut at both ends, not wrapped (rig s51: one
//! long line lost its ends); each call of 0x6118B0 adds a line, so the hint is short lines of its own. Text
//! only: what the game allows is unchanged.

use grim_runtime::ModCtx;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The message line's show (thiscall: message object; text, four values; `ret 0x14`).
const MSG_SHOW: u32 = 0x0061_18B0;

/// 0x599E90, critical item refused: `call 0x404C73` (thunk of 0x6118B0) showing `@GUI` 30.
const FLOOR_CALL: u32 = 0x0059_9F4A;
const FLOOR_CALL_OLD: [u8; 5] = [0xE8, 0x24, 0xAD, 0xE6, 0xFF];
/// 0x5E1300, critical type refused at the shop: `call 0x404C73` showing `@GUI` 30.
const SELL_CALL: u32 = 0x005E_14D6;
const SELL_CALL_OLD: [u8; 5] = [0xE8, 0x98, 0x37, 0xE2, 0xFF];
/// 0x5720C0, LEAVE refused: `call 0x402310` (thunk of 0x4FF720, thiscall window; text; `ret 4`) with `@GUI` 30
/// in a `GString` (the window's local at [ebp−0x40]: vtable, +4 the characters, +8 capacity, +0xC length).
const LEAVE_CALL: u32 = 0x0057_2422;
const LEAVE_CALL_OLD: [u8; 5] = [0xE8, 0xE9, 0xFE, 0xE8, 0xFF];
/// The window's text box setter.
const LEAVE_SHOW: u32 = 0x004F_F720;
/// `GString` = C string (thiscall: string; text; `ret 4`; grows the buffer as needed).
const GSTRING_SET: u32 = 0x004F_A4E0;
/// game-fixes `leave_follows_lock` puts a `call` (0xE8) here in place of `shr ecx,0x18` (0xC1).
const LEAVE_TEST: u32 = 0x0057_23F4;
/// The LEAVE box's text with `leave_follows_lock` on (one line; 22 characters filled it on the rig, s53).
pub const LEAVE_TEXT: &str = "CRITICAL! SEE SETTINGS";
pub const LEAVE_MAX: usize = 22;
const LEAVE_Z: &[u8] = b"CRITICAL! SEE SETTINGS\0";

/// The longest line the message line shows whole (rig s51, about 38 at its font; kept under).
pub const MAX_LINE: usize = 32;
pub const FLOOR_LINES: [&str; 2] = ["SETTINGS: CRITICAL ITEM LOCK", "NONE LETS YOU DROP IT."];
pub const SELL_LINES: [&str; 3] = [
    "QUEST ITEMS CANNOT BE SOLD.",
    "SETTINGS: CRITICAL ITEM LOCK",
    "NONE LETS YOU DROP THEM.",
];

static MSG_SHOW_VA: AtomicUsize = AtomicUsize::new(0);
static LEAVE_SHOW_VA: AtomicUsize = AtomicUsize::new(0);
static LEAVE_TEST_VA: AtomicUsize = AtomicUsize::new(0);
static GSTRING_SET_VA: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
mod detours {
    use super::*;

    type ShowFn = unsafe extern "thiscall" fn(usize, *const u8, u32, u32, u32, u32) -> u32;

    fn show() -> ShowFn {
        // SAFETY: 0x6118B0's address, stored before the game runs; the type is its convention.
        unsafe { std::mem::transmute::<usize, ShowFn>(MSG_SHOW_VA.load(Ordering::Relaxed)) }
    }

    /// The game's line, then `lines` with the same layout values (no field substitution).
    fn show_with(
        o: usize,
        text: *const u8,
        v: [u32; 4],
        lines: &[&str],
        bit: u32,
        what: &str,
    ) -> u32 {
        // SAFETY: the game's own call, same arguments.
        let r = unsafe { show()(o, text, v[0], v[1], v[2], v[3]) };
        grim_runtime::guard::call_or(
            crate::ID,
            || {
                for l in lines {
                    let mut z = l.as_bytes().to_vec();
                    z.push(0);
                    // SAFETY: the same message object and values; the routine copies the text.
                    unsafe { show()(o, z.as_ptr(), v[0], v[1], 0, v[3]) };
                }
                crate::note_once(bit, what);
            },
            || (),
        );
        r
    }

    pub unsafe extern "thiscall" fn floor_show(
        o: usize,
        text: *const u8,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
    ) -> u32 {
        show_with(
            o,
            text,
            [a, b, c, d],
            &FLOOR_LINES,
            20,
            "critical item refused at the floor: hint shown",
        )
    }

    /// LEAVE refused: the game's text, or [`LEAVE_TEXT`] when game-fixes lets NONE leave a quest item.
    pub unsafe extern "thiscall" fn leave_show(w: usize, text: usize) {
        type BoxFn = unsafe extern "thiscall" fn(usize, usize);
        type SetFn = unsafe extern "thiscall" fn(usize, *const u8);
        grim_runtime::guard::call_or(
            crate::ID,
            || {
                // SAFETY: a byte of the exe's code, readable.
                let on = unsafe { *(LEAVE_TEST_VA.load(Ordering::Relaxed) as *const u8) } == 0xE8;
                if on {
                    // SAFETY: the game's own string object, about to be shown; the setter copies the text.
                    unsafe {
                        let set = std::mem::transmute::<usize, SetFn>(
                            GSTRING_SET_VA.load(Ordering::Relaxed),
                        );
                        set(text, LEAVE_Z.as_ptr());
                    }
                    crate::note_once(22, "critical item refused at LEAVE: hint shown");
                }
            },
            || (),
        );
        // SAFETY: the game's own call (window, string object).
        unsafe {
            let f = std::mem::transmute::<usize, BoxFn>(LEAVE_SHOW_VA.load(Ordering::Relaxed));
            f(w, text)
        }
    }

    pub unsafe extern "thiscall" fn sell_show(
        o: usize,
        text: *const u8,
        a: u32,
        b: u32,
        c: u32,
        d: u32,
    ) -> u32 {
        show_with(
            o,
            text,
            [a, b, c, d],
            &SELL_LINES,
            21,
            "critical item refused at the shop: hint shown",
        )
    }
}

/// Points the two refusals' show calls at the detours (the bytes replaced are checked first).
#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    MSG_SHOW_VA.store(ctx.va(MSG_SHOW), Ordering::Relaxed);
    LEAVE_SHOW_VA.store(ctx.va(LEAVE_SHOW), Ordering::Relaxed);
    LEAVE_TEST_VA.store(ctx.va(LEAVE_TEST), Ordering::Relaxed);
    GSTRING_SET_VA.store(ctx.va(GSTRING_SET), Ordering::Relaxed);
    for (at, old, to) in [
        (
            FLOOR_CALL,
            FLOOR_CALL_OLD,
            detours::floor_show as *const () as usize,
        ),
        (
            SELL_CALL,
            SELL_CALL_OLD,
            detours::sell_show as *const () as usize,
        ),
        (
            LEAVE_CALL,
            LEAVE_CALL_OLD,
            detours::leave_show as *const () as usize,
        ),
    ] {
        let from = ctx.va(at) as u32;
        let rel = (to as u32).wrapping_sub(from.wrapping_add(5));
        let mut new = [0xE8u8; 5];
        new[1..].copy_from_slice(&rel.to_le_bytes());
        ctx.patch(at, &old, &new)?;
    }
    ctx.log(
        "critical items: the floor and shop refusals name SETTINGS > CRITICAL ITEM LOCK (LEAVE too, with game-fixes leave_follows_lock)",
    );
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
pub fn install(_: &mut ModCtx) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_fit_the_message_line() {
        for l in FLOOR_LINES.iter().chain(SELL_LINES.iter()) {
            assert!(l.len() <= MAX_LINE, "{l}");
            assert!(l.is_ascii() && !l.contains(','), "{l}");
        }
        assert!(LEAVE_TEXT.len() <= LEAVE_MAX && LEAVE_TEXT.is_ascii());
        assert_eq!(&LEAVE_Z[..LEAVE_Z.len() - 1], LEAVE_TEXT.as_bytes());
    }
}

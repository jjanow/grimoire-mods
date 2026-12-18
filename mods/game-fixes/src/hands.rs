//! **The Alter hand stays greyed after a two-handed weapon comes off** (s88, found on the rig for quick-equip
//! 2.82; docs/re/explore-screen.md, "Character panel elements"). A character panel's element 7 (the Prime hand)
//! is drawn by 0x556120 (from 0x557000, case 7). With a two-handed item in the Prime hand it greys element 8, the
//! Alter hand (widget vtable +0x100 with 1, when +0xFC says it isn't greyed yet); with a one-handed item it frees
//! it again (+0x100 with 0). With nothing in the Prime hand it skips both, so once a two-handed weapon is taken
//! off (the equipment screen, or quick-equip) the Alter hand stays greyed: its picture hatched, and a click on it
//! no longer opens the equipment screen, until something one-handed is put in the Prime hand.
//! `alter_hand_unlock`: after the Prime hand is drawn, an empty Prime hand frees the Alter hand as a one-handed
//! item does.

use grim_runtime::ModCtx;
#[cfg(target_arch = "x86")]
use std::sync::atomic::{AtomicUsize, Ordering};

/// The call of the Prime hand's drawing (0x556120, through its thunk 0x404525; thiscall: panel) in 0x557000.
const DRAW_CALL: u32 = 0x0055_7076;
const DRAW: u32 = 0x0040_4525;
/// Panel: the character's record; the Alter hand's widget (element 8).
const PANEL_RECORD: usize = 0xC1;
const PANEL_ALTER: usize = 0xB1;
/// Record: the item id in the Prime hand (place 6: +0x2DD + 6 × 0xC).
const REC_PRIME: usize = 0x325;
/// Widget vtable: greyed? (+0xFC), set greyed (+0x100, thiscall: widget, flag).
const VT_GREYED: usize = 0xFC;
const VT_SET_GREYED: usize = 0x100;
/// Widget vtable +0x10: draw (as 0x5570E0 redraws a dirty element).
const VT_DRAW: usize = 0x10;

#[cfg(target_arch = "x86")]
static DRAW_VA: AtomicUsize = AtomicUsize::new(0);

/// The `call rel32` at `at` to `target`.
fn call_bytes(at: usize, target: usize) -> [u8; 5] {
    let rel = (target as u32).wrapping_sub(at as u32 + 5).to_le_bytes();
    [0xE8, rel[0], rel[1], rel[2], rel[3]]
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn draw_prime(panel: usize) {
    // SAFETY: the game's drawing with its own argument.
    unsafe {
        let f: unsafe extern "thiscall" fn(usize) =
            std::mem::transmute(DRAW_VA.load(Ordering::Relaxed));
        f(panel);
    }
    grim_runtime::guard::call(super::ID, || {
        // SAFETY: the panel's record and Alter widget, and the widget's own vtable calls, as 0x556120 makes them.
        unsafe {
            let rec = *((panel + PANEL_RECORD) as *const usize);
            let w = *((panel + PANEL_ALTER) as *const usize);
            if rec == 0 || w == 0 || *((rec + REC_PRIME) as *const u16) != 0 {
                return;
            }
            let vt = *(w as *const usize);
            let greyed: unsafe extern "thiscall" fn(usize) -> u32 =
                std::mem::transmute(*((vt + VT_GREYED) as *const usize));
            if greyed(w) != 0 {
                let set: unsafe extern "thiscall" fn(usize, u32) =
                    std::mem::transmute(*((vt + VT_SET_GREYED) as *const usize));
                set(w, 0);
                let draw: unsafe extern "thiscall" fn(usize) =
                    std::mem::transmute(*((vt + VT_DRAW) as *const usize));
                draw(w);
            }
        }
    });
}

#[cfg(target_arch = "x86")]
pub fn install(ctx: &mut ModCtx) -> Result<(), String> {
    DRAW_VA.store(ctx.va(DRAW), Ordering::Relaxed);
    ctx.patch(
        DRAW_CALL,
        &call_bytes(DRAW_CALL as usize, DRAW as usize),
        &call_bytes(ctx.va(DRAW_CALL), draw_prime as *const () as usize),
    )?;
    ctx.log("hands: an empty Prime hand frees the Alter hand a two-handed weapon greyed");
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
    fn the_original_call() {
        assert_eq!(
            call_bytes(DRAW_CALL as usize, DRAW as usize),
            [0xE8, 0xAA, 0xD4, 0xEA, 0xFF]
        );
    }
}

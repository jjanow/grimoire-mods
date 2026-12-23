//! The game's icons of the running party effects, gathered side by side (`gather_icons`).
//!
//! The game gives every effect a fixed place, along the top and the bottom of the view (table 0x6B5AD8), so a few
//! running ones stand scattered. The view's icon layer 0x6169A0 reads the places afresh each time it draws, so just
//! before that the shown icons get places in one row at the top left of the view, battle spells first; nine to a row.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// (x, y) in the icon window, by effect id.
pub type Places = [(i32, i32); 22];

/// The game's own places. 8 and 9, and 10 and 11, share one.
pub const OWN: Places = [
    (246, 22),
    (46, 22),
    (96, 22),
    (396, 380),
    (146, 22),
    (96, 380),
    (46, 380),
    (146, 380),
    (346, 380),
    (346, 380),
    (446, 380),
    (446, 380),
    (446, 22),
    (196, 22),
    (296, 22),
    (396, 22),
    (346, 22),
    (246, 330),
    (296, 380),
    (246, 380),
    (246, 72),
    (196, 380),
];
/// Left to right: the battle spells, the travel spells, then the rest.
const ORDER: [usize; 22] = [
    16, 15, 14, 12, 13, 8, 7, 3, 4, 18, 19, 21, 9, 20, 17, 1, 2, 5, 6, 10, 11, 0,
];
/// The first place, the step to the next, and how many in a row (the game's own top row).
const FIRST: (i32, i32) = (46, 22);
const STEP: i32 = 50;
const PER_ROW: i32 = 9;

static ON: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);
/// The effects that have a place in the row, one bit each.
static SHOWN: AtomicU32 = AtomicU32::new(0);
#[cfg_attr(not(target_arch = "x86"), allow(dead_code))]
static DRAW_TRAMP: AtomicUsize = AtomicUsize::new(0);

/// The places with the `shown` effects side by side; the others keep their own.
pub fn pack(shown: &[bool; 22]) -> Places {
    let mut p = OWN;
    for (k, &n) in ORDER.iter().filter(|&&n| shown[n]).enumerate() {
        let k = k as i32;
        p[n] = (
            FIRST.0 + STEP * (k % PER_ROW),
            FIRST.1 + STEP * (k / PER_ROW),
        );
    }
    p
}

/// Where the icons are drawn now.
pub fn places() -> Places {
    let s = SHOWN.load(Ordering::Relaxed);
    pack(&std::array::from_fn(|n| s >> n & 1 != 0))
}

/// Effect `n` has a place (always, with the icons where the game puts them).
pub fn placed(n: usize) -> bool {
    !ON.load(Ordering::Relaxed) || SHOWN.load(Ordering::Relaxed) >> n & 1 != 0
}

/// The row changed since the last call.
pub fn take_moved() -> bool {
    MOVED.swap(false, Ordering::Relaxed)
}

#[cfg(target_arch = "x86")]
mod hook {
    use super::*;

    /// The icons: 0x2E bytes each, the effect's id first (-1 ends the list).
    const TABLE: u32 = 0x006B_5AD8;
    const SIZE: usize = 0x2E;
    const ICON_SHOWN: usize = 4;
    const ICON_X: usize = 6;
    const ICON_Y: usize = 0xA;
    /// Draws the shown icons (thiscall, the layer; one argument, `ret 4`).
    const DRAW: u32 = 0x0061_69A0;
    /// `push ebp; mov ebp, esp; sub esp, 0x4C`
    const DRAW_PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x4C];

    fn gather() {
        let base = grim_runtime::va(TABLE);
        // SAFETY: the game's static table of 22 icons, written only by this (the game's) thread.
        let id = |k: usize| unsafe { ((base + k * SIZE) as *const i32).read_unaligned() };
        let mut shown = [false; 22];
        for k in 0..22 {
            if let Some(s) = usize::try_from(id(k)).ok().and_then(|n| shown.get_mut(n)) {
                // SAFETY: as above.
                *s = unsafe { ((base + k * SIZE + ICON_SHOWN) as *const u8).read() } == 1;
            }
        }
        let bits = (0..22).fold(0, |b, n| b | u32::from(shown[n]) << n);
        if SHOWN.swap(bits, Ordering::Relaxed) != bits {
            MOVED.store(true, Ordering::Relaxed);
        }
        // Every time: whatever else writes the table, the icons stand where the numbers are.
        let p = pack(&shown);
        for k in 0..22 {
            if let Some(&(x, y)) = usize::try_from(id(k)).ok().and_then(|n| p.get(n)) {
                // SAFETY: as above; the places are only read by the draw this runs in front of.
                unsafe {
                    ((base + k * SIZE + ICON_X) as *mut i32).write_unaligned(x);
                    ((base + k * SIZE + ICON_Y) as *mut i32).write_unaligned(y);
                }
            }
        }
    }

    unsafe extern "thiscall" fn draw(layer: usize, arg: usize) -> usize {
        grim_runtime::guard::call_or(crate::ID, gather, || ());
        // SAFETY: the trampoline runs the next hook or the draw with the same arguments.
        unsafe {
            std::mem::transmute::<usize, unsafe extern "thiscall" fn(usize, usize) -> usize>(
                DRAW_TRAMP.load(Ordering::Relaxed),
            )(layer, arg)
        }
    }

    pub fn install(ctx: &mut grim_runtime::ModCtx) -> Result<(), String> {
        // SAFETY: a thiscall detour with the draw's own arguments; the game doesn't run yet.
        let t = unsafe { ctx.hook(DRAW, &DRAW_PROLOGUE, draw as *const () as usize)? };
        DRAW_TRAMP.store(t, Ordering::Relaxed);
        ON.store(true, Ordering::Relaxed);
        Ok(())
    }
}
#[cfg(target_arch = "x86")]
pub use hook::install;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_has_one_turn() {
        let mut o = ORDER;
        o.sort_unstable();
        assert!(o.into_iter().eq(0..22));
    }

    #[test]
    fn shown_icons_stand_side_by_side() {
        let on = |l: &[usize]| pack(&std::array::from_fn(|n| l.contains(&n)));
        // Light, Feather Fall and Magic Bells: three neighbours.
        let p = on(&[3, 4, 18]);
        assert_eq!([p[3], p[4], p[18]], [(46, 22), (96, 22), (146, 22)]);
        // Battle spells come first, in the same row.
        let p = on(&[3, 4, 18, 12, 13, 14, 15, 16]);
        assert_eq!([p[16], p[13], p[3]], [(46, 22), (246, 22), (296, 22)]);
        assert!([3, 4, 18, 12, 13, 14, 15, 16].iter().all(|&n| p[n].1 == 22));
        // All of them: no two in one place.
        let mut p = pack(&[true; 22]).to_vec();
        p.sort_unstable();
        p.dedup();
        assert_eq!(p.len(), 22);
        assert_eq!(pack(&[false; 22]), OWN);
    }
}

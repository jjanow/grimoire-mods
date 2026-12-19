//! The workshop's crafts for the character screen's Workshop tab (PLAN 2.84): FORGE, SHARPEN, POISON, ENCHANT and
//! MERGE run through the game's own routines on a workshop object of our own, so the game decides who may do a
//! job, rolls it, charges vitality or magic, sets the craft levels and names what a merge makes. Notes:
//! docs/re/character-screen.md "Workshop tab", docs/re/skills.md "Workshop crafts".
//!
//! The craft routines (0x61C440 FORGE, 0x61C740 SHARPEN, 0x61CA40 POISON, 0x61CD00 ENCHANT; thiscall on the
//! workshop, no arguments, `ret`, AL = done) read only the workshop's character (+0x70), the party's items (+0x74)
//! and the picked slot (+0x80), and write their refusals to its text box (+0xB4) through the box's setter
//! 0x6145C0 (thiscall: box, GString; `ret 4`) and its vtable +0x10 (draw), plus 0x4F9A60 (box +0xDF). MERGE
//! 0x61D240 (thiscall: workshop, the slot merged into; `ret 4`) takes the item on the pointer of the exploring
//! screen (+0xDC, item at +0x28) as the other half. The box here is a stand-in whose draw does nothing; the
//! character mod hooks the setter and hands its calls to [`line_set`], which keeps the text.

use super::*;
use std::sync::Mutex;

const WS_SIZE: usize = 0xE0;
const WS_CHAR: usize = 0x70;
const WS_LIST: usize = 0x74;
const WS_STATION: usize = 0x78;
const WS_PICK: usize = 0x80;
const WS_HOVER: usize = 0x84;
const WS_PICK2: usize = 0x88;
const WS_LINE: usize = 0xB4;
const WS_SCREEN: usize = 0xDC;
const SCR_HELD: usize = 0x28;
/// The exploring screen's pointer to the party's cell; the cell's flags bits 10..13 are the workshop station
/// (0x5F7750: 1 forge, 2 hearth, 3 shrine, 4 alchemy bench or cauldron; 0x597210 passes it to the workshop).
const SCR_CELL: usize = 0x4F1;

/// FORGE, SHARPEN, POISON, ENCHANT.
const CRAFT_FN: [u32; 4] = [0x0061_C440, 0x0061_C740, 0x0061_CA40, 0x0061_CD00];
const MERGE_FN: u32 = 0x0061_D240;
/// Capability check (thiscall: record, capability; `ret 4`; AL). MERGE's button needs capability 0x1C.
const CAPABLE: u32 = 0x005F_3EC0;
pub const CAP_MERGE: u32 = 0x1C;
/// Take the pointer's item (thiscall: screen, out item; restores the normal pointer).
const TAKE_HELD: u32 = 0x0056_D630;

#[repr(C, align(8))]
struct Fake {
    ws: [u8; WS_SIZE],
    line: [u8; 0x100],
    vtable: [usize; 32],
}

static FAKE: AtomicUsize = AtomicUsize::new(0);
static TEXT: Mutex<String> = Mutex::new(String::new());

unsafe extern "thiscall" fn noop(_: usize) {}

fn fake() -> &'static mut Fake {
    let mut p = FAKE.load(Ordering::Relaxed);
    if p == 0 {
        let f = Box::leak(Box::new(Fake {
            ws: [0; WS_SIZE],
            line: [0; 0x100],
            vtable: [noop as *const () as usize; 32],
        }));
        p = f as *mut Fake as usize;
        FAKE.store(p, Ordering::Relaxed);
    }
    // SAFETY: our own leaked block; used on the game's thread only, one call at a time.
    unsafe { &mut *(p as *mut Fake) }
}

/// The text box's setter was called on `this` with the GString at `gstr`: true if `this` is our stand-in box
/// (the text is kept and the game's setter must not run).
pub fn line_set(this: usize, gstr: usize) -> bool {
    let p = FAKE.load(Ordering::Relaxed);
    if p == 0 || this != p + WS_SIZE {
        return false;
    }
    // SAFETY: a game GString: word 1 is its C string.
    let s = unsafe {
        let b = *((gstr + 4) as *const usize);
        if b == 0 {
            String::new()
        } else {
            grim_runtime::text::decode(
                std::ffi::CStr::from_ptr(b as *const std::ffi::c_char).to_bytes(),
            )
        }
    };
    if let Ok(mut t) = TEXT.lock() {
        *t = s;
    }
    true
}

/// The station the party stands at (0 none, 1 forge, 2 hearth, 3 shrine, 4 alchemy bench or cauldron).
pub fn station(screen: usize) -> u8 {
    if screen == 0 {
        return 0;
    }
    // SAFETY: the exploring screen's cell pointer (unaligned field) and the cell's flags word.
    let flags = unsafe {
        let cell = ((screen + SCR_CELL) as *const usize).read_unaligned();
        if cell == 0 {
            return 0;
        }
        *(cell as *const u32)
    };
    match () {
        _ if flags & 1 << 10 != 0 => 1,
        _ if flags & 1 << 11 != 0 => 2,
        _ if flags & 1 << 12 != 0 => 3,
        _ if flags & 1 << 13 != 0 => 4,
        _ => 0,
    }
}

/// The game's capability check for `ch` (MERGE: [`CAP_MERGE`]).
pub fn capable(ch: usize, cap: u32) -> bool {
    type CapFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    // SAFETY: the game's check on the record.
    in_party(ch) && unsafe { f::<CapFn>(CAPABLE)(record(ch), cap) } & 0xFF == 1
}

/// Sets up our workshop for `ch` at the party's station, with the line cleared.
fn setup(screen: usize, ch: usize, pick: usize) -> usize {
    let fk = fake();
    fk.ws = [0; WS_SIZE];
    fk.line = [0; 0x100];
    let ws = fk.ws.as_mut_ptr() as usize;
    let line = fk.line.as_mut_ptr() as usize;
    let vt = fk.vtable.as_ptr() as usize;
    // SAFETY: fields of our own block.
    unsafe {
        *(line as *mut usize) = vt;
        *((ws + WS_CHAR) as *mut u32) = ch as u32;
        *((ws + WS_LIST) as *mut usize) = party() + STORE;
        *((ws + WS_STATION) as *mut u32) = u32::from(station(screen));
        *((ws + WS_PICK) as *mut i32) = pick as i32;
        *((ws + WS_HOVER) as *mut i32) = -1;
        *((ws + WS_PICK2) as *mut i32) = -1;
        *((ws + WS_LINE) as *mut usize) = line;
        *((ws + WS_SCREEN) as *mut usize) = screen;
    }
    if let Ok(mut t) = TEXT.lock() {
        t.clear();
    }
    ws
}

fn said() -> String {
    TEXT.lock().map(|t| t.clone()).unwrap_or_default()
}

/// Runs craft `k` (1 FORGE, 2 SHARPEN, 3 POISON, 4 ENCHANT) by `ch` on store slot `slot`. Ok: done (the item's
/// copy now carries the level); Err: the game's refusal, or empty when it said nothing (no craft bit).
pub fn craft(screen: usize, ch: usize, k: u8, slot: usize) -> Result<String, String> {
    if !(1..=4).contains(&k) || slot >= STORE_SLOTS || !in_party(ch) || store_get(slot).id == 0 {
        return Err(String::new());
    }
    type CraftFn = unsafe extern "thiscall" fn(usize) -> u32;
    let ws = setup(screen, ch, slot);
    // SAFETY: the game's craft routine on our workshop (the fields it reads are set).
    let done = unsafe { f::<CraftFn>(CRAFT_FN[usize::from(k - 1)])(ws) } & 0xFF != 0;
    let line = said();
    if done { Ok(line) } else { Err(line) }
}

/// MERGE by `ch`: the item of slot `a` merged into slot `b` (the game's routine, as if `a` were on the pointer
/// and MERGE clicked on `b`). What is left of `a` goes back into its slot. Ok / Err: the game's line.
pub fn merge(screen: usize, ch: usize, a: usize, b: usize) -> Result<String, String> {
    if a >= STORE_SLOTS || b >= STORE_SLOTS || a == b || !in_party(ch) || screen == 0 {
        return Err(String::new());
    }
    let it = store_get(a);
    if it.id == 0 || store_get(b).id == 0 {
        return Err(String::new());
    }
    // SAFETY: the item on the exploring screen's pointer (8 bytes).
    let held = unsafe { &mut *((screen + SCR_HELD) as *mut Item) };
    if held.id != 0 {
        return Err(String::new());
    }
    store_set(a, Item::default());
    *held = it;
    type MergeFn = unsafe extern "thiscall" fn(usize, u32) -> u32;
    let ws = setup(screen, ch, b);
    // SAFETY: the game's MERGE on our workshop, the other half on the pointer as the game's own puts it.
    let done = unsafe { f::<MergeFn>(MERGE_FN)(ws, b as u32) } & 0xFF != 0;
    // SAFETY: as above.
    // Only with a slot to put it in: otherwise it stays on the pointer (nothing is dropped).
    if unsafe { (*((screen + SCR_HELD) as *const Item)).id } != 0
        && (store_get(a).id == 0 || store_empty().is_some())
    {
        let mut back = Item::default();
        type TakeFn = unsafe extern "thiscall" fn(usize, *mut Item);
        // SAFETY: the game's take-off-the-pointer (it restores the normal pointer).
        unsafe { f::<TakeFn>(TAKE_HELD)(screen, &mut back) };
        if store_get(a).id == 0 {
            store_set(a, back);
        } else if let Some(s) = store_empty() {
            store_set(s, back);
        }
    }
    let line = said();
    if done { Ok(line) } else { Err(line) }
}

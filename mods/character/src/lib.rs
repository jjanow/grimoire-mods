//! character: the character screen (PLAN 2.84, user s88/s91).
//!
//! Press **I** while exploring (the setting `key`), a hand slot or EQUIP (Equipment tab), a portrait (Stats tab)
//! or the backpack icon (Workshop tab) and a screen of tabs opens over the picture: Equipment (the
//! figure with the ten places beside the party's 100 items, in the game's pictures), Stats, Skills, Spells,
//! Conditions (and the resistances), Party (everyone's worn gear) and Workshop (FORGE, SHARPEN, POISON, ENCHANT
//! and MERGE through the game's routines, at the station the party stands on). With fit-screen's side bars the
//! party's cards go to the left bar (drop an item on one to put it on) and the item's details and the messages to
//! the right one. Items move by drag and drop or by click and click;
//! a right-click puts an item on or takes it off. Pointing at a stat or bar shows what it is and how its value
//! is made up (`help`, PLAN 2.92). Every move goes through the game's own routines (quick-equip's
//! [`grim_mod_quick_equip::api`]): its equip check, curses, the spell some items cast when put on, the hands, the
//! two-handed rule. Built like the guide's page: the key is taken in the exploring pass's key translation, the
//! screen runs its own message loop on the game's thread after the pass, and is laid on a copy of the game's
//! frame on its way to the window, so fit-screen scales it with the picture.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod assay;
pub mod drop;
pub mod find;
pub mod help;
pub mod keep;
pub mod look;
pub mod marks;
pub mod pages;
pub mod split;
pub mod stack;
pub mod tabs;
pub mod ui;
pub mod weigh;

use help::Tip;

// Used by the hooks only (32-bit game builds).
use grim_mod_fit_screen as _;
use grim_mod_inventory_switch as _;

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, KEY_BYTE, KEY_LPARAM, KEY_TRANSLATE,
    KEY_TRANSLATE_PROLOGUE, KEY_VK, PARTY_PTR,
};
use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "character";

pub static MOD: ModDef = ModDef {
    id: "character",
    about: "The character screen: I, a hand slot or EQUIP opens equipment, a portrait the stats, the backpack the workshop (FORGE..MERGE by the game's rules); skills, spells, conditions and the party's gear on the same tabbed screen; the party's items in category tabs (weapons, armour, scrolls, potions, food, ammunition, keys and quest items, other), SORT within a tab; SPLIT (or split-stack's Shift + click) carries half of a stack, the wheel or + / - more or fewer, right-click puts it back; hover help on AUTO-STACK, SORT and SPLIT; drag items onto the figure; an item already on the pointer (picked up from the floor or the item bar) comes in carried, ready to put in a cell, on the figure or on a character, and goes back on the pointer if the screen closes with it still carried; LOOK, USE, ASSAY and DROP buttons, ASSAY ALL (the selected character assays every unidentified party item, pack and worn, by the game's own test, one summary line); JUNK and LOCK marks (J, L): SORT, AUTO-STACK and every drop leave a locked item alone, and a shop's SELL offers SELL ALL JUNK at the game's prices; every drop of a valuable item (a quest item, an enchanted or unidentified copy, a magical item, or base value × quantity of 100 gold or more; junk never) asks first in the game's yes / no box, and Ctrl+Z (exploring or on the screen) takes the last dropped item back exactly as it was while the party stands on that square (a step, another area, a fight, a save or a load ends it); inventory pages past the 100 slots (PgUp/PgDn, page tabs; items picked up with page 1 full go to the pages, quest items, keys and bags stay on page 1; the game's searches, recharging and selling reach every page, PgUp/PgDn on the item bar while the game asks for an item); the side bars hold the party and item details on a wide screen; the LOAD line shows the load and Encumbrance an item carried or pointed at would give (warning colour when it crosses a step: encumbered, 60 % turns lost, above 90 % most actions refused); the screen opens as it was left (tab, category, search and filters, page; the game's hand slots, EQUIP, portraits and backpack still pick their tab), across restarts with remember.",
    enabled: true,
    defaults: "# The key that opens the character screen while exploring: a letter A..Z, a digit 0..9 or F1..F12.\n\
               # I is key-map's Inventory Workshop key (the game has none).\n\
               # Escape (or the key again) closes it. The key is taken before key-map's, so don't list it there.\n\
               key = \"I\"\n\
               # The game's own ways into its equipment screen (a hand slot, EQUIP, key-map's action_equip, Tab or a\n\
               # hand slot in the workshop with inventory-switch) open this screen on the Equipment tab instead.\n\
               equipment_screen = true\n\
               # A portrait click (and side-panels' party rows) opens the Stats tab in place of the review screen,\n\
               # except when the character has points to spend, spells to scribe or a level due (game-fixes\n\
               # levelup_on_demand: the click then takes the level); the Stats tab's REVIEW SCREEN button opens the\n\
               # game's own.\n\
               review_screen = true\n\
               # The backpack icon (and key-map's inventory key) opens the Workshop tab in place of the game's\n\
               # Inventory Workshop: FORGE, SHARPEN, POISON, ENCHANT and MERGE by the game's own rules (benches\n\
               # included). The tab's button still opens the game's own.\n\
               workshop_screen = true\n\
               # Inventory pages: items past the game's 100 slots go to further pages (PgUp / PgDn and the page\n\
               # tabs on the screen; PgUp / PgDn on the item bar while the game asks for an item, as when selling).\n\
               # Kept in the save itself, and kept by the game when the mod is off. Quest items, keys and bags\n\
               # stay on page 1. Off: the game's 100 slots only (items already on pages stay there, unseen).\n\
               pages = true\n\
               # The items on pages count toward the party's load: an equal share on each character's. The game\n\
               # counts only what is worn (page 1 weighs nothing), so this is off by default.\n\
               page_weight = false\n\
               # Drops: a yes / no box before a valuable item goes on the floor (every drop: the character screen's\n\
               # DROP, quick-equip's DROP, the floor button): a quest item (with CRITICAL ITEM LOCK at NONE), an\n\
               # enchanted or unidentified copy, a magical item, or one whose base value times its quantity is\n\
               # drop_confirm_value gold or more (0: value alone never asks). Items marked junk never ask.\n\
               drop_confirm = true\n\
               drop_confirm_value = 100\n\
               # Ctrl+Z takes the last dropped item back, exactly as it was (the game's own pick-up from the floor\n\
               # loses enchantments, identification and marks), while the party still stands on that square: a\n\
               # step, another area, a fight, a save or a load ends it.\n\
               drop_undo = true\n\
               # The screen opens as it was left (tab, category tab, search and filters, page, character) while the\n\
               # game runs. On: also after a restart, kept in mods\\character-screen.txt (a few lines).\n\
               remember = false",
    init,
};

const PARTY_COMBAT: usize = 0x4C10;
/// The Inventory Workshop (thiscall: the exploring screen, character to select; `ret 4`).
const WORKSHOP: u32 = 0x0059_7210;
/// The game's equipment screen (thiscall: the exploring screen, character; `ret 4`; returns EDX:EAX): hand
/// slots (0x597840 → 0x594930), EQUIP (0x5912B0), key-map's `action_equip`.
const EQ_OPEN: u32 = 0x0059_15A0;
/// The review screen (thiscall: the exploring screen, character; `ret 4`): a portrait click (0x597840 event 0),
/// side-panels' party rows, the small icon when points are owed (0x594980).
const REVIEW: u32 = 0x0059_39E0;
/// The workshop text box's setter (thiscall: box, GString; `ret 4`), `push ebp; mov ebp, esp; push -1`: quick-equip's
/// craft calls answer through it (`api::craft_line`).
const LINE_SET: u32 = 0x0061_45C0;
/// Both start `push ebp; mov ebp, esp; push -1`.
const OPEN_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The mouse event byte (2 left down, 4 left up, 0 none).
const MOUSE_EVENT: u32 = 0x006C_3428;

static OPEN_VK: AtomicU32 = AtomicU32::new(0x49);
/// Z: with Ctrl, UNDO of the last drop (2.103).
const UNDO_VK: u32 = 0x5A;
/// Ctrl+Z was pressed while exploring: UNDO runs after the pass.
static UNDO_PENDING: AtomicBool = AtomicBool::new(false);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EQ_TRAMP: AtomicUsize = AtomicUsize::new(0);
static REVIEW_TRAMP: AtomicUsize = AtomicUsize::new(0);
static WS_TRAMP: AtomicUsize = AtomicUsize::new(0);
static LINE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static TAKE_WORKSHOP: AtomicBool = AtomicBool::new(true);
/// The next workshop entry goes to the game's own (the tab's button); one-shot, so the switches inside it still
/// reach this screen.
static WS_BYPASS: AtomicBool = AtomicBool::new(false);
/// Set while this mod opens a game screen itself: its hooks let that one through.
static BYPASS: AtomicBool = AtomicBool::new(false);
/// The settings `equipment_screen` and `review_screen`.
static TAKE_EQUIP: AtomicBool = AtomicBool::new(true);
static TAKE_REVIEW: AtomicBool = AtomicBool::new(true);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static GAME: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);

/// The character screen is on screen (side-panels' quick-use strip stays off it).
pub fn screen_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}
static PAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);
static NOTED: AtomicU32 = AtomicU32::new(0);
static POINTER: Mutex<Option<grim_mod_guide::pointer::Sprite>> = Mutex::new(None);
static MOUSE: Mutex<(i32, i32)> = Mutex::new((i32::MAX, i32::MAX));
/// `stats = true` (not in the defaults; for measuring): when the screen closes, the loader log gets its repaints
/// and their cost (the picture's page and the bars), as side-panels' stats do.
static STATS_ON: AtomicBool = AtomicBool::new(false);

/// Repaint cost while the screen is open (`stats`).
#[derive(Default)]
struct Cost {
    n: u32,
    page: std::time::Duration,
    bars: std::time::Duration,
    slowest: std::time::Duration,
}

impl Cost {
    fn add(&mut self, page: std::time::Duration, bars: std::time::Duration) {
        self.n += 1;
        self.page += page;
        self.bars += bars;
        self.slowest = self.slowest.max(page + bars);
    }
    fn log(&self) {
        if !STATS_ON.load(Ordering::Relaxed) || self.n == 0 {
            return;
        }
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        grim_runtime::log(&format!(
            "{ID} stats: {} repaints, page {:.1} ms and bars {:.1} ms a repaint on average, slowest {:.1} ms",
            self.n,
            ms(self.page) / f64::from(self.n),
            ms(self.bars) / f64::from(self.n),
            ms(self.slowest)
        ));
    }
}

fn note_once(bit: u32, what: &str) {
    if NOTED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        grim_runtime::log(&format!("{ID}: {what}"));
    }
}

fn read<T: Copy>(addr: usize) -> T {
    // SAFETY: callers pass live game addresses.
    unsafe { (addr as *const T).read_unaligned() }
}

fn party() -> usize {
    read(PARTY_VA.load(Ordering::Relaxed))
}

fn in_combat() -> bool {
    let p = party();
    p == 0 || read::<i16>(p + PARTY_COMBAT) != 0
}

// ---- the frame (as the guide's) ----

struct Dib {
    width: usize,
    height: usize,
    stride: usize,
    palette: Vec<[u8; 3]>,
}

fn read_dib(bmi: usize, usage: u32) -> Option<Dib> {
    if bmi == 0 || usage != 0 {
        return None;
    }
    // SAFETY: the game's BITMAPINFO (header and colour table), which lives as long as its screen.
    unsafe {
        let p = bmi as *const u8;
        let size = (p as *const u32).read_unaligned() as usize;
        let width = (p.add(4) as *const i32).read_unaligned();
        let height = (p.add(8) as *const i32).read_unaligned();
        let bpp = (p.add(14) as *const u16).read_unaligned();
        let comp = (p.add(16) as *const u32).read_unaligned();
        let used = (p.add(32) as *const u32).read_unaligned() as usize;
        if !(40..=124).contains(&size) || bpp != 8 || comp != 0 || width <= 0 || height <= 0 {
            return None;
        }
        let n = if used == 0 { 256 } else { used.min(256) };
        let t = p.add(size);
        let palette = (0..n)
            .map(|i| [*t.add(i * 4 + 2), *t.add(i * 4 + 1), *t.add(i * 4)])
            .collect();
        let width = width as usize;
        Some(Dib {
            width,
            height: height as usize,
            stride: (width + 3) & !3,
            palette,
        })
    }
}

fn palette() -> Option<Vec<[u8; 3]>> {
    let a = (*LAST_FULL.lock().ok()?)?;
    Some(read_dib(a[10], a[11] as u32)?.palette)
}

#[allow(clippy::too_many_arguments)]
fn compose(
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> Option<usize> {
    if !OPEN.load(Ordering::Relaxed) {
        return None;
    }
    let dib = read_dib(bmi, usage)?;
    if start != 0 || lines as usize != dib.height || bits == 0 {
        return None;
    }
    let page = PAGE.lock().ok()?;
    let (pw, ph) = (ui::W as usize, ui::H as usize);
    if page.len() != pw * ph {
        return None;
    }
    let total = dib.stride * dib.height;
    let mut frame = FRAME.lock().ok()?;
    if frame.len() != total {
        frame.resize(total, 0);
    }
    // SAFETY: the game's DIB holds `height` scan lines of `stride` bytes from scan line 0 (checked above).
    unsafe { std::ptr::copy_nonoverlapping(bits as *const u8, frame.as_mut_ptr(), total) };
    let at = |gx: i32, gy: i32| -> Option<usize> {
        let mr = sy + (h as i32 - 1) - (gy - y);
        let mc = sx + (gx - x);
        (mr >= 0
            && (mr as usize) < dib.height
            && gy >= y
            && gy < y + h as i32
            && mc >= 0
            && (mc as usize) < dib.width
            && gx >= x
            && gx < x + w as i32)
            .then(|| mr as usize * dib.stride + mc as usize)
    };
    for row in 0..ph {
        for col in 0..pw {
            if let Some(i) = at(col as i32, row as i32) {
                frame[i] = page[row * pw + col];
            }
        }
    }
    if let (Ok(p), Ok(m)) = (POINTER.lock(), MOUSE.lock())
        && let Some(sprite) = p.as_ref()
    {
        sprite.plot(m.0, m.1, |gx, gy, v| {
            if let Some(i) = at(gx, gy) {
                frame[i] = v;
            }
        });
    }
    Some(frame.as_ptr() as usize)
}

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;

#[allow(clippy::too_many_arguments)]
extern "system" fn set_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    sx: i32,
    sy: i32,
    start: u32,
    lines: u32,
    bits: usize,
    bmi: usize,
    usage: u32,
) -> i32 {
    // SAFETY: the previous `SetDIBitsToDevice` in the chain, stored when the import slot was swapped.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    if w >= 1024
        && h >= 768
        && let Ok(mut l) = LAST_FULL.lock()
    {
        *l = Some([
            dc as usize,
            x as usize,
            y as usize,
            w as usize,
            h as usize,
            sx as usize,
            sy as usize,
            start as usize,
            lines as usize,
            bits,
            bmi,
            usage as usize,
        ]);
    }
    let ours = guard::call_or(
        ID,
        || compose(x, y, w, h, sx, sy, start, lines, bits, bmi, usage),
        || None,
    );
    orig(
        dc,
        x,
        y,
        w,
        h,
        sx,
        sy,
        start,
        lines,
        ours.unwrap_or(bits),
        bmi,
        usage,
    )
}

/// Sends the game's last frame again (with the screen while it is open).
fn redraw() {
    let last = LAST_FULL.lock().ok().and_then(|l| *l);
    if let Some(a) = last {
        set_dib_detour(
            a[0] as isize,
            a[1] as i32,
            a[2] as i32,
            a[3] as u32,
            a[4] as u32,
            a[5] as i32,
            a[6] as i32,
            a[7] as u32,
            a[8] as u32,
            a[9],
            a[10],
            a[11] as u32,
        );
    }
}

// ---- drawing (GDI into a 32-bit section, then the frame's palette) ----

#[cfg(target_arch = "x86")]
mod gdi {
    use super::ui::{Canvas, Font, H, Rgb, W};
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        xppm: i32,
        yppm: i32,
        clr_used: u32,
        clr_important: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn DeleteDC(dc: isize) -> i32;
        fn CreateDIBSection(
            dc: isize,
            bmi: *const BitmapInfoHeader,
            usage: u32,
            bits: *mut *mut u8,
            section: isize,
            offset: u32,
        ) -> isize;
        fn SelectObject(dc: isize, obj: isize) -> isize;
        fn DeleteObject(obj: isize) -> i32;
        #[allow(clippy::too_many_arguments)]
        fn CreateFontW(
            h: i32,
            w: i32,
            esc: i32,
            orient: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            outprec: u32,
            clipprec: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> isize;
        fn SetTextColor(dc: isize, c: u32) -> u32;
        fn SetBkMode(dc: isize, mode: i32) -> i32;
        fn TextOutW(dc: isize, x: i32, y: i32, s: *const u16, n: i32) -> i32;
        fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, size: *mut Size) -> i32;
        fn GdiFlush() -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn slot(f: Font) -> usize {
        match f {
            Font::Banner | Font::Title => 0,
            Font::Head => 1,
            Font::Body => 2,
            Font::Bold => 3,
            Font::Small => 4,
        }
    }

    pub use crate::look::Pic;

    /// The game's picture loader 0x4195C0 (cdecl: set, entry; the decoded picture: width and height words,
    /// three more words and a byte, then the indices, rows bottom-up), copied out at once (the pack's cache may
    /// drop it later).
    pub fn load_pic(key: u32) -> Option<Pic> {
        type LoadFn = unsafe extern "C" fn(u32, u32) -> *const u8;
        let (set, entry) = (key >> 16, key & 0xFFFF);
        // SAFETY: the game's own picture lookup, as 0x4B9100 calls it for the item on the pointer.
        let p = unsafe {
            std::mem::transmute::<usize, LoadFn>(grim_runtime::va(0x0041_95C0))(set, entry)
        };
        if p.is_null() {
            return None;
        }
        // SAFETY: the picture's header and its w*h indices.
        unsafe {
            let w = i32::from(*(p as *const i16));
            let h = i32::from(*(p.add(2) as *const i16));
            if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
                return None;
            }
            let d = std::slice::from_raw_parts(p.add(9), (w * h) as usize);
            let mut px = vec![0u8; (w * h) as usize];
            for y in 0..h as usize {
                let src = &d[(h as usize - 1 - y) * w as usize..][..w as usize];
                px[y * w as usize..][..w as usize].copy_from_slice(src);
            }
            Some(Pic { w, h, px })
        }
    }

    pub struct Gdi {
        /// Pictures by key, and the frame's palette to draw them in.
        pics: HashMap<u32, Option<Pic>>,
        pal: Vec<[u8; 3]>,
        /// The section's size in pixels, and pixels per game pixel (the bars are drawn at the window's size).
        w: i32,
        h: i32,
        scale: f32,
        dc: isize,
        bmp: isize,
        bits: *mut u32,
        old_bmp: isize,
        old_font: isize,
        fonts: [isize; 5],
        heights: [i32; 5],
        widths: RefCell<HashMap<(usize, String), i32>>,
    }

    impl Gdi {
        /// A canvas of `w` × `h` pixels on which a game pixel is `scale` pixels (text sized to match).
        pub fn sized(w: i32, h: i32, scale: f32) -> Option<Gdi> {
            if w <= 0 || h <= 0 || scale <= 0.0 {
                return None;
            }
            // SAFETY: plain GDI calls; everything made here is freed in `drop`.
            unsafe {
                let dc = CreateCompatibleDC(0);
                if dc == 0 {
                    return None;
                }
                let bih = BitmapInfoHeader {
                    size: 40,
                    width: w,
                    height: -h,
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 0,
                    xppm: 0,
                    yppm: 0,
                    clr_used: 0,
                    clr_important: 0,
                };
                let mut bits: *mut u8 = std::ptr::null_mut();
                let bmp = CreateDIBSection(dc, &bih, 0, &mut bits, 0, 0);
                if bmp == 0 || bits.is_null() {
                    DeleteDC(dc);
                    return None;
                }
                let old_bmp = SelectObject(dc, bmp);
                let serif = wide("Georgia\0");
                let sans = wide("Tahoma\0");
                let font = |h: i32, weight: i32, face: &[u16]| {
                    let h = (h as f32 * scale).round() as i32;
                    CreateFontW(-h, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr())
                };
                let fonts = [
                    font(21, 700, &serif),
                    font(13, 700, &serif),
                    font(15, 400, &sans),
                    font(15, 700, &sans),
                    font(12, 400, &sans),
                ];
                let old_font = SelectObject(dc, fonts[2]);
                SetBkMode(dc, 1);
                let mut g = Gdi {
                    pics: HashMap::new(),
                    pal: Vec::new(),
                    w,
                    h,
                    scale,
                    dc,
                    bmp,
                    bits: bits as *mut u32,
                    old_bmp,
                    old_font,
                    fonts,
                    heights: [0; 5],
                    widths: RefCell::new(HashMap::new()),
                };
                for (i, f) in fonts.iter().enumerate() {
                    SelectObject(dc, *f);
                    let mut sz = Size::default();
                    let s = wide("Mg");
                    GetTextExtentPoint32W(dc, s.as_ptr(), 2, &mut sz);
                    g.heights[i] = sz.cy.max(8);
                }
                Some(g)
            }
        }

        /// The frame's palette, for the pictures.
        pub fn set_palette(&mut self, pal: &[[u8; 3]]) {
            if self.pal != pal {
                self.pal = pal.to_vec();
            }
        }

        /// The drawn pixels, 0x00RRGGBB, top row first.
        pub fn pixels(&self) -> &[u32] {
            // SAFETY: queued text lands first; then our section of w*h pixels.
            unsafe {
                GdiFlush();
                std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize)
            }
        }

        fn px(&self, v: i32) -> i32 {
            (v as f32 * self.scale).round() as i32
        }

        /// The drawn screen in the frame's colours (nearest palette entry).
        pub fn to_palette(&self, pal: &[[u8; 3]]) -> Vec<u8> {
            let n = (W * H) as usize;
            let mut out = vec![0u8; n];
            let mut cache: HashMap<u32, u8> = HashMap::new();
            // SAFETY: our section of W*H pixels.
            unsafe { GdiFlush() };
            let px = unsafe { std::slice::from_raw_parts(self.bits, n) };
            let mut last = (u32::MAX, 0u8);
            for (o, &p) in out.iter_mut().zip(px.iter()) {
                let p = p & 0x00FF_FFFF;
                if p == last.0 {
                    *o = last.1;
                    continue;
                }
                let v = *cache.entry(p).or_insert_with(|| {
                    let (r, g, b) = (
                        (p >> 16) as i32 & 0xFF,
                        (p >> 8) as i32 & 0xFF,
                        p as i32 & 0xFF,
                    );
                    pal.iter()
                        .enumerate()
                        .min_by_key(|(_, c)| {
                            let (dr, dg, db) = (
                                i32::from(c[0]) - r,
                                i32::from(c[1]) - g,
                                i32::from(c[2]) - b,
                            );
                            // Weighted towards green, as the eye is.
                            3 * dr * dr + 4 * dg * dg + 2 * db * db
                        })
                        .map_or(0, |(i, _)| i as u8)
                });
                last = (p, v);
                *o = v;
            }
            out
        }
    }

    impl Canvas for Gdi {
        fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
            let (x0, y0) = (self.px(x).max(0), self.px(y).max(0));
            let (x1, y1) = (self.px(x + w).min(self.w), self.px(y + h).min(self.h));
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            let v = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
            // SAFETY: queued text lands first; then our section's rows inside the bounds checked above.
            unsafe {
                GdiFlush();
                for yy in y0..y1 {
                    let row = self.bits.add((yy * self.w) as usize);
                    for xx in x0..x1 {
                        *row.add(xx as usize) = v;
                    }
                }
            }
        }

        fn text(&mut self, x: i32, y: i32, s: &str, f: Font, c: Rgb) {
            let w = wide(s);
            if w.is_empty() {
                return;
            }
            // SAFETY: our DC and font; the buffer outlives the call.
            unsafe {
                SelectObject(self.dc, self.fonts[slot(f)]);
                SetTextColor(
                    self.dc,
                    u32::from(c[2]) << 16 | u32::from(c[1]) << 8 | u32::from(c[0]),
                );
                TextOutW(self.dc, self.px(x), self.px(y), w.as_ptr(), w.len() as i32);
            }
        }

        fn text_w(&self, s: &str, f: Font) -> i32 {
            if s.is_empty() {
                return 0;
            }
            let key = (slot(f), s.to_string());
            if let Some(&w) = self.widths.borrow().get(&key) {
                return w;
            }
            let w16 = wide(s);
            let mut sz = Size::default();
            // SAFETY: our DC; the buffer outlives the call.
            unsafe {
                SelectObject(self.dc, self.fonts[slot(f)]);
                GetTextExtentPoint32W(self.dc, w16.as_ptr(), w16.len() as i32, &mut sz);
            }
            let mut m = self.widths.borrow_mut();
            if m.len() > 20_000 {
                m.clear();
            }
            let w = (sz.cx as f32 / self.scale).ceil() as i32;
            m.insert(key, w);
            w
        }

        fn line_h(&self, f: Font) -> i32 {
            (self.heights[slot(f)] as f32 / self.scale).ceil() as i32
        }

        fn picture(&mut self, x: i32, y: i32, w: i32, h: i32, key: u32) -> bool {
            if self.pal.len() < 256 {
                return false;
            }
            let pic = self.pics.entry(key).or_insert_with(|| load_pic(key));
            let Some(p) = pic.as_ref() else {
                return false;
            };
            // Centred in the box, at most its size; one picture pixel a game pixel (scaled with the canvas).
            let (pw, ph) = (p.w.min(w), p.h.min(h));
            let (ox, oy) = (x + (w - pw) / 2, y + (h - ph) / 2);
            let (sw, sh) = (self.w, self.h);
            let scale = self.scale;
            // SAFETY: queued text lands first; then our section's pixels inside its bounds.
            unsafe {
                GdiFlush();
                for py in 0..ph {
                    let y0 = ((oy + py) as f32 * scale).round() as i32;
                    let y1 = ((oy + py + 1) as f32 * scale).round() as i32;
                    for px in 0..pw {
                        let i = p.px[(py * p.w + px + (p.w - pw) / 2) as usize];
                        if i == 0 {
                            continue;
                        }
                        let c = self.pal[usize::from(i)];
                        let v = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
                        let x0 = ((ox + px) as f32 * scale).round() as i32;
                        let x1 = ((ox + px + 1) as f32 * scale).round() as i32;
                        for yy in y0.max(0)..y1.min(sh) {
                            let row = self.bits.add((yy * sw) as usize);
                            for xx in x0.max(0)..x1.min(sw) {
                                *row.add(xx as usize) = v;
                            }
                        }
                    }
                }
            }
            true
        }
    }

    impl Drop for Gdi {
        fn drop(&mut self) {
            // SAFETY: objects made in `new`.
            unsafe {
                SelectObject(self.dc, self.old_font);
                SelectObject(self.dc, self.old_bmp);
                for f in self.fonts {
                    DeleteObject(f);
                }
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
            }
        }
    }
}

/// Where the screen is drawn: in the game's look (its art read), or the flat look through GDI.
#[cfg(target_arch = "x86")]
enum Surface {
    Look(Box<look::Look>),
    Gdi(Box<gdi::Gdi>),
}

#[cfg(target_arch = "x86")]
impl Surface {
    /// `w`×`h` client pixels at `scale` pixels a game pixel: the game's look when its art can be read.
    fn new(w: i32, h: i32, scale: f32) -> Option<Surface> {
        if let Some(l) = look::Look::new(w, h, f64::from(scale), gdi::load_pic) {
            return Some(Surface::Look(Box::new(l)));
        }
        note_once(5, "the game's art could not be read: the flat look");
        gdi::Gdi::sized(w, h, scale).map(|g| Surface::Gdi(Box::new(g)))
    }
    fn canvas(&mut self) -> &mut dyn ui::Canvas {
        match self {
            Surface::Look(l) => l.as_mut(),
            Surface::Gdi(g) => g.as_mut(),
        }
    }
    fn set_palette(&mut self, pal: &[[u8; 3]]) {
        match self {
            Surface::Look(l) => l.set_palette(pal),
            Surface::Gdi(g) => g.set_palette(pal),
        }
    }
    fn pixels(&self) -> &[u32] {
        match self {
            Surface::Look(l) => l.pixels(),
            Surface::Gdi(g) => g.pixels(),
        }
    }
    /// The page in the frame's palette (the game's look also gets its frame first).
    fn page(&mut self, pal: &[[u8; 3]]) -> Vec<u8> {
        match self {
            Surface::Look(l) => {
                l.finish_page();
                l.to_palette(pal)
            }
            Surface::Gdi(g) => g.to_palette(pal),
        }
    }
}

// ---- the model, read from the game ----

#[cfg(target_arch = "x86")]
mod read {
    use super::ui::{Member, Model, Names, Recipe, Row, Shop, Spell, Thing};
    use grim_mod_info::snap::{Snap, read::snap};
    use grim_mod_quick_equip::api;
    use std::collections::HashMap;
    use std::sync::atomic::Ordering;

    const KINDS: [&str; 8] = [
        "",
        "Armor",
        "Weapon",
        "Shield",
        "Missile",
        "Magic Item",
        "Scroll",
        "Musical",
    ];

    fn group(g: u32, n: usize) -> Vec<String> {
        (0..=n as u32)
            .map(|i| {
                if i == 0 {
                    String::new()
                } else {
                    api::game_text(g, i)
                }
            })
            .collect()
    }

    pub fn names() -> Names {
        let attrs = group(4, 11).into_iter().skip(1).collect();
        Names {
            attrs,
            conds: group(0x12, 30),
            resists: group(0x15, 16),
            skills: group(0x16, 49),
            places: group(9, 10),
        }
    }

    fn pct(a: i32, b: i32) -> i32 {
        if b <= 0 { 0 } else { a * 100 / b }
    }

    /// Names by item id, looked up once per model.
    pub struct Labels(HashMap<u16, String>);

    impl Labels {
        pub fn new() -> Labels {
            Labels(HashMap::new())
        }
        fn get(&mut self, screen: usize, id: u16) -> String {
            self.0
                .entry(id)
                .or_insert_with(|| api::label(screen, id))
                .clone()
        }
    }

    /// The crafts an item takes and the merges it holds (definition word +0, +0x20, +0x43..+0x5A).
    fn crafts(screen: usize, id: u16, identified: bool, labels: &mut Labels) -> (u8, Vec<Recipe>) {
        let Some(d) = api::definition_bytes(id) else {
            return (0, Vec::new());
        };
        let w = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]);
        let (w0, w20) = (w(0), w(0x20));
        let accepts = u8::from(w20 >> 13 & 1 != 0)
            | u8::from(w0 >> 7 & 1 != 0) << 1
            | u8::from(w0 >> 11 & 1 != 0) << 2
            | u8::from(w20 >> 14 & 1 != 0) << 3;
        let mut recipes = Vec::new();
        for k in 0..4 {
            let partner = w(0x43 + 2 * k);
            if !identified || partner == 0 || w(0x4B + 2 * k) == 0 {
                continue;
            }
            recipes.push(Recipe {
                partner,
                partner_name: labels.get(screen, partner),
                skill: d[0x53 + k],
                need: d[0x57 + k],
            });
        }
        (accepts, recipes)
    }

    fn thing(screen: usize, sel: usize, t: api::Thing, labels: &mut Labels) -> Option<Thing> {
        if t.id == 0 {
            return None;
        }
        let identified = t.flags >> 25 & 1 != 0;
        let (accepts, recipes) = crafts(screen, t.id, identified, labels);
        let d = api::definition(t.id);
        let mut detail = Vec::new();
        let mut place = 0;
        let mut kind = 0;
        let mut cat = crate::tabs::Category::Other;
        if let Some(d) = d {
            place = d.location;
            kind = d.kind;
            // Critical: definition word +0 bit 0 (not the copy's bit 24, which a container holding a quest item
            // also gets).
            let critical = api::definition_bytes(t.id).is_some_and(|b| b[0] & 1 != 0);
            cat = crate::tabs::category_of(d.kind, d.class, d.location, critical);
            if let Some(k) = KINDS.get(usize::from(d.kind)).filter(|k| !k.is_empty()) {
                detail.push(k.to_string());
            }
            if d.dice.0 > 0 && d.dice.1 > 0 {
                detail.push(format!("damage {}d{}", d.dice.0, d.dice.1));
            }
            if d.to_hit != 0 {
                detail.push(format!("to-hit {:+}", d.to_hit));
            }
            if d.ac != 0 {
                detail.push(format!("armour {}", d.ac));
            }
            if d.two_handed {
                detail.push("two-handed".into());
            }
        }
        if t.quantity >= 2 {
            detail.push(format!("quantity {}", t.quantity));
        } else if t.charges >= 2 {
            detail.push(format!("charges {}", t.charges));
        }
        let lv = |b: u32| (t.flags >> b & 7) as u8;
        Some(Thing {
            id: t.id,
            name: labels.get(screen, t.id),
            accepts,
            levels: [lv(11), lv(14), lv(17)],
            enchanted: t.flags >> 23 & 1 != 0,
            identified,
            recipes,
            junk: crate::marks::is_junk(t.flags),
            locked: crate::marks::is_locked(t.flags),
            pic: api::definition_bytes(t.id).map_or(0, |d| u16::from(d[0x6D])),
            mark: match () {
                _ if t.flags >> 14 & 7 != 0 => 99,
                _ if t.flags >> 11 & 7 != 0 => 100,
                _ if t.flags >> 17 & 7 != 0 => 101,
                _ if t.flags >> 23 & 1 != 0 => 102,
                _ => 0,
            },
            wearers: if place == 0 {
                0
            } else {
                (0..8)
                    .filter(|&c| api::present(c) && api::may_wear(c, t.id))
                    .fold(0u8, |b, c| b | 1 << c)
            },
            quantity: t.quantity,
            charges: t.charges,
            place,
            wearable: place != 0 && api::may_wear(sel, t.id),
            detail: detail.join(" · "),
            kind,
            cat,
            facts: Default::default(),
            weight: weight(t.id, t.quantity),
            two_handed: d.is_some_and(|d| d.two_handed),
            stuck: false,
        })
    }

    /// Weight x quantity in tenths, as the load 0x5F3B40 sums it (definition short +0x22; 2.104).
    fn weight(id: u16, quantity: u8) -> i32 {
        api::definition_bytes(id).map_or(0, |d| {
            i32::from(i16::from_le_bytes([d[0x22], d[0x23]])) * i32::from(quantity.max(1))
        })
    }

    /// A bit of one of the game's per-type bitsets (0x613B70): the known types (party +0x8B62), the critical
    /// types (+0x8BE2).
    fn type_bit(party: usize, set: usize, id: u16) -> bool {
        super::read::<u8>(party + set + usize::from(id / 8)) >> (id % 8) & 1 != 0
    }

    /// What the find filters (2.95) need about party item `slot` for character record `rec`, by the game's own
    /// tests (docs/re/character-screen.md "Search and filters").
    /// `at`: the copy's 8-byte record (a party slot, or a page record in the container list).
    fn facts(rec: usize, s: &Snap, at: usize, t: &Thing) -> crate::find::Facts {
        let party = super::party();
        let Some(d) = api::definition_bytes(t.id) else {
            return Default::default();
        };
        let b = |o: usize| d.get(o).copied().unwrap_or(0);
        let flags: u32 = super::read(at + 4);
        let quantity: u8 = super::read(at + 3);
        let charges: u8 = super::read(at + 2);
        let known = t.identified || type_bit(party, 0x8B62, t.id);
        // The game's item record (copy, definition, Super ID) only where a test needs it.
        let item = (t.wearable || t.identified)
            .then(|| grim_mod_info::snap::read::item(at))
            .flatten();
        let usable = if t.place != 0 {
            t.wearable
        } else if !known {
            false
        } else {
            match b(0x1B) {
                // Scribing (0x56E7B0 use kind 1): a craft book (class '!') `[?]` beyond the type; a spellbook:
                // the class casts from its level (0x552630), the class mask for school 11 (0x550720, unless
                // record +0x18 bit 22), the spell not yet known (+0x35D).
                1 if b(7) == 0x21 => true,
                1 => {
                    let spell = b(0x5B);
                    scribes(rec, s, spell)
                }
                // Casting from the item (kinds 2..4): a charge left, and the spell casts exploring or in combat
                // (0x60D1B0).
                k @ 2..=4 => {
                    let spell = b(0x5A + usize::from(k));
                    charges > 0
                        && grim_mod_info::spell_dat(spell).is_some_and(|sd| sd.flags & 5 != 0)
                }
                _ => false,
            }
        };
        let better = t.wearable
            && item.as_ref().is_some_and(|it| {
                matches!(
                    grim_mod_info::compare::compare(it, s),
                    Ok(grim_mod_info::compare::Cmp {
                        verdict: Some((_, grim_mod_info::compare::Verdict::Better)),
                        ..
                    })
                )
            });
        crate::find::Facts {
            usable,
            better,
            critical: flags >> 24 & 1 != 0,
            cursed: item.as_ref().is_some_and(|it| it.super_id && b(0x24) > 0),
            // Selling (0x5E1300) refuses a critical type, a container (+9) and a price of 0 (value +0x1E times the
            // shop's rates and the quantity, copy +3).
            sellable: !type_bit(party, 0x8BE2, t.id)
                && b(9) == 0
                && u16::from_le_bytes([b(0x1E), b(0x1F)]) > 0
                && quantity > 0,
        }
    }

    /// The scribing tests of 0x56E7B0 for the character at `rec`: the class table (data pack set 0xD entry 1,
    /// 0xDB bytes a class) gives the level it casts from (+0x67A) and its book mask (+0x677).
    fn scribes(rec: usize, s: &Snap, spell: u8) -> bool {
        let Some(sd) = grim_mod_info::spell_dat(spell) else {
            return false;
        };
        let known_set = rec + 0x35D;
        if super::read::<u8>(known_set + usize::from(spell / 8)) >> (spell % 8) & 1 != 0 {
            return false;
        }
        let class = usize::from(s.class);
        if class >= 0x10 {
            return true;
        }
        type LoadFn = unsafe extern "C" fn(u32, u32) -> *const u8;
        // SAFETY: the data pack lookup 0x4195C0 (cdecl: set, entry), as 0x553F10 calls it for the class table.
        let tab =
            unsafe { std::mem::transmute::<usize, LoadFn>(grim_runtime::va(0x0041_95C0))(0xD, 1) }
                as usize;
        if tab == 0 {
            return true;
        }
        let row = tab + class * 0xDB;
        if i32::from(s.level) < i32::from(super::read::<u8>(row + 0x67A)) {
            return false;
        }
        let mask = sd
            .books
            .iter()
            .enumerate()
            .filter(|(_, n)| **n != 0)
            .fold(0u8, |m, (k, _)| m | 1 << k);
        let flag22 = super::read::<u32>(rec + 0x18) >> 22 & 1 != 0;
        super::read::<u8>(row + 0x677) & mask != 0 || sd.school != 11 || flag22
    }

    /// "ROBIN HOOD" -> "Robin Hood" (the records hold names in capitals).
    pub fn display_name(n: &str) -> String {
        n.split(' ')
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => f
                        .to_uppercase()
                        .chain(c.flat_map(char::to_lowercase))
                        .collect(),
                    None => String::new(),
                }
            })
            .collect::<Vec<String>>()
            .join(" ")
    }

    /// The caster's known spells (the set at record +0x35D, ids 1..199), with info's text for each.
    fn spells(rec: usize, s: &Snap) -> Vec<Spell> {
        use grim_mod_info::spells as sp;
        let mut set = [0u8; 32];
        for (i, b) in set.iter_mut().enumerate() {
            *b = super::read(rec + sp::KNOWN_SET + i);
        }
        let k = usize::from(s.casting_skill).min(49);
        let caster = sp::Caster {
            snap: s,
            skill: s.skills[k].value,
            skill_name: grim_mod_info::skills::SKILL_NAMES[k],
        };
        let win = sp::Win {
            points: s.cond[4].cur,
            ..sp::Win::default()
        };
        let mut v = Vec::new();
        for id in 1..200u8 {
            if set[usize::from(id >> 3)] >> (id & 7) & 1 == 0 {
                continue;
            }
            let Some(d) = grim_mod_info::spell_dat(id) else {
                continue;
            };
            let name = grim_mod_info::spell_name(id);
            let (lines, fixed) = grim_mod_info::spell_lines(id);
            let (title, body) = sp::spell(id, &name, &d, &win, Some(&caster), &lines, fixed);
            let m = d.flags & 0x3F;
            v.push(Spell {
                id,
                name: super::read::display_name(&name),
                school: d.school,
                cost: d.cost,
                when: match (m & 1 != 0, m & 4 != 0) {
                    (true, true) => "both",
                    (true, false) => "explore",
                    (false, true) => "combat",
                    _ => "",
                },
                title,
                body,
            });
        }
        v
    }

    fn member(ch: usize, s: &Snap) -> Member {
        let class = api::game_text(0x10, u32::from(s.class));
        Member {
            ch,
            name: display_name(&api::char_name(ch)),
            line: format!("{class} {}", s.level),
            vitals: [1, 2, 3, 4].map(|n| (s.cond[n].cur, s.cond[n].max)),
        }
    }

    pub fn model(screen: usize, sel: usize, names: &Names) -> Model {
        let mut m = Model {
            names: names.clone(),
            ..Model::default()
        };
        for ch in 0..8 {
            if !api::present(ch) {
                continue;
            }
            let s = snap(api::record_of(ch));
            m.members.push(member(ch, &s));
            let worn: Vec<String> = (0..=10u8)
                .map(|p| {
                    if p == 0 {
                        String::new()
                    } else {
                        api::label(screen, api::worn_at(ch, p))
                    }
                })
                .collect();
            let two = api::definition(api::worn_at(ch, 6)).is_some_and(|d| d.two_handed);
            m.rows.push(Row {
                ch,
                name: display_name(&api::char_name(ch)),
                worn,
                two_handed: two,
                tac: s.armour[0],
                load_pct: pct(s.load, s.max_load),
            });
        }
        let sel = if m.members.iter().any(|x| x.ch == sel) {
            sel
        } else {
            m.members.first().map_or(0, |x| x.ch)
        };
        m.sel = sel;
        m.snap = snap(api::record_of(sel));
        m.race = api::game_text(7, u32::from(m.snap.race));
        m.class = api::game_text(0x10, u32::from(m.snap.class));
        m.sex = api::game_text(0x21, u32::from(m.snap.sex));
        m.skill_texts = (0..50)
            .map(|n| {
                if n > 0 && m.snap.skills[n].known() {
                    grim_mod_info::skills::describe(n, &m.snap).unwrap_or_default()
                } else {
                    Default::default()
                }
            })
            .collect();
        m.spells = spells(api::record_of(sel), &m.snap);
        m.shop = Shop {
            station: api::station(screen),
            may_merge: api::may_merge(sel),
        };
        let mut labels = Labels::new();
        m.schools = group(0x25, 12);
        m.worn = (0..=10u8)
            .map(|p| {
                if p == 0 {
                    None
                } else {
                    let w = api::worn_thing(sel, p);
                    thing(
                        screen,
                        sel,
                        api::Thing {
                            id: api::worn_at(sel, p),
                            ..Default::default()
                        },
                        &mut labels,
                    )
                    .map(|t| Thing {
                        junk: crate::marks::is_junk(w.flags),
                        locked: crate::marks::is_locked(w.flags),
                        weight: weight(t.id, w.quantity),
                        stuck: w.flags >> 20 & 7 != 0,
                        ..t
                    })
                }
            })
            .collect();
        m.store = (0..api::SLOTS)
            .map(|i| thing(screen, sel, api::store(i), &mut labels))
            .collect();
        // The inventory pages (2.94) follow page 1: store slot 100 + k is page item k.
        let mut addrs: Vec<usize> = (0..api::SLOTS)
            .map(|i| super::party() + 0x48F0 + 8 * i)
            .collect();
        if crate::pages::ON.load(Ordering::Relaxed) {
            for (r, a) in crate::pages::items()
                .into_iter()
                .zip(crate::pages::item_addrs())
            {
                let t = api::Thing {
                    id: r.id,
                    charges: r.charges,
                    quantity: r.quantity,
                    flags: r.flags,
                };
                m.store.push(thing(screen, sel, t, &mut labels));
                addrs.push(a);
            }
        }
        let rec = api::record_of(sel);
        for i in 0..m.store.len() {
            if let Some(t) = m.store[i].as_ref() {
                let f = facts(rec, &m.snap, addrs[i], t);
                if let Some(t) = m.store[i].as_mut() {
                    t.facts = f;
                }
            }
        }
        m.unknown = api::unidentified();
        m.shares = (crate::pages::ON.load(Ordering::Relaxed)
            && crate::pages::WEIGHT.load(Ordering::Relaxed))
        .then(|| crate::weigh::Shares {
            members: (0..8).filter(|&c| api::present(c)).count().max(1) as i32,
            room: crate::pages::room(),
        });
        m
    }
}

// ---- the screen's loop ----

#[cfg(target_arch = "x86")]
mod win {
    #[repr(C)]
    #[derive(Default)]
    pub struct Msg {
        pub hwnd: usize,
        pub message: u32,
        pub wparam: usize,
        pub lparam: isize,
        pub time: u32,
        pub pt: [i32; 2],
        pub private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn PeekMessageW(msg: *mut Msg, hwnd: usize, min: u32, max: u32, remove: u32) -> i32;
        pub fn TranslateMessage(msg: *const Msg) -> i32;
        pub fn DispatchMessageW(msg: *const Msg) -> isize;
        pub fn PostQuitMessage(code: i32);
        pub fn MsgWaitForMultipleObjects(
            n: u32,
            handles: *const usize,
            wait_all: i32,
            ms: u32,
            mask: u32,
        ) -> u32;
        pub fn GetKeyState(vk: i32) -> i16;
        pub fn PostThreadMessageW(thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetCurrentThreadId() -> u32;
    }

    pub const WM_CLOSE: u32 = 0x10;
    pub const WM_QUIT: u32 = 0x12;
    pub const WM_KEYDOWN: u32 = 0x100;
    pub const WM_KEYUP: u32 = 0x101;
    pub const WM_CHAR: u32 = 0x102;
    pub const WM_SYSKEYDOWN: u32 = 0x104;
    pub const WM_MOUSEMOVE: u32 = 0x200;
    pub const WM_LBUTTONDOWN: u32 = 0x201;
    pub const WM_LBUTTONUP: u32 = 0x202;
    pub const WM_MOUSEWHEEL: u32 = 0x20A;
    pub const WM_LBUTTONDBLCLK: u32 = 0x203;
    pub const WM_RBUTTONDOWN: u32 = 0x204;
    pub const WM_RBUTTONDBLCLK: u32 = 0x206;
    pub const MOUSE_BUTTONS: std::ops::RangeInclusive<u32> = 0x201..=0x209;
    pub const XBUTTONS: std::ops::RangeInclusive<u32> = 0x20B..=0x20D;
    pub const PM_REMOVE: u32 = 1;
    pub const QS_ALLINPUT: u32 = 0x4FF;

    pub fn down(vk: i32) -> bool {
        // SAFETY: a plain Win32 call.
        unsafe { GetKeyState(vk) < 0 }
    }
}

/// The overlay's mouse messages, posted to the game thread: wParam = message | key flags << 16 (the wheel's turn
/// for a wheel), lParam = client position.
const WM_BAR_MOUSE: u32 = 0x8000 + 0x51;
static GAME_TID: AtomicU32 = AtomicU32::new(0);

/// fit-screen's overlay (window thread): every mouse message goes on to the screen's loop.
#[cfg(target_arch = "x86")]
fn overlay_mouse(msg: u32, wp: usize, x: i32, y: i32) {
    let tid = GAME_TID.load(Ordering::Relaxed);
    if tid == 0 {
        return;
    }
    let lp = ((y as u32 & 0xFFFF) << 16 | (x as u32 & 0xFFFF)) as i32 as isize;
    // The wheel's high word is its turn (SPLIT's more or fewer, 2.114), the key flags otherwise.
    let hi = if msg == win::WM_MOUSEWHEEL {
        wp >> 16
    } else {
        wp & 0xFFFF
    };
    // SAFETY: a message posted to the game thread, as the window procedure posts its mouse messages.
    unsafe { win::PostThreadMessageW(tid, WM_BAR_MOUSE, msg as usize | (hi & 0xFFFF) << 16, lp) };
}

/// The message box's show-a-line routine (thiscall: message object; stack: text, four values; `ret 0x14`;
/// game-fixes attack.rs), heard while an item button's action runs: the game's lines (USE's results, refusals)
/// go to the exploring screen's box, under this screen, so they are shown here too.
#[cfg(target_arch = "x86")]
const MSG_SHOW: u32 = 0x0061_18B0;
#[cfg(target_arch = "x86")]
const MSG_SHOW_PROLOGUE: [u8; 5] = [0x55, 0x8B, 0xEC, 0x51, 0x56];
#[cfg(target_arch = "x86")]
static MSG_TRAMP: AtomicUsize = AtomicUsize::new(0);
static CATCH: AtomicBool = AtomicBool::new(false);
static CAUGHT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where the game's ASSAY ITEM window opens from the item buttons (game pixels): the picture's middle.
#[cfg(target_arch = "x86")]
const ASSAY_AT: (i32, i32) = (512, 300);

#[cfg(target_arch = "x86")]
static OVERLAY: grim_mod_fit_screen::Overlay = grim_mod_fit_screen::Overlay {
    mouse: overlay_mouse,
};

/// The side bars while the screen is open: fit-screen's layout, the picture's scale, a canvas per bar (sized in
/// game pixels as `lw`, `rw` × `bh`).
#[cfg(target_arch = "x86")]
struct Bars {
    lay: grim_mod_fit_screen::Layout,
    scale: f32,
    left: Surface,
    right: Surface,
    lw: i32,
    rw: i32,
    bh: i32,
    lhits: ui::Hits,
}

/// Narrower bars (in game pixels) are left alone: the 4:3 layout stays.
const MIN_BAR: f32 = 150.0;

#[cfg(target_arch = "x86")]
impl Bars {
    fn new() -> Option<Bars> {
        use grim_mod_fit_screen as fit;
        if !fit::active() {
            return None;
        }
        let lay = fit::current()?;
        if lay.identity() || lay.dh <= 0 {
            return None;
        }
        let scale = lay.dh as f32 / ui::H as f32;
        let rpx = lay.cw - (lay.dx + lay.dw);
        if (lay.dx as f32) < MIN_BAR * scale || (rpx as f32) < MIN_BAR * scale {
            return None;
        }
        // Narrow bars (1920x1080: 170 game pixels) take smaller text, as side-panels' do.
        let narrow = (lay.dx as f32) < 240.0 * scale;
        let surface = |w: i32| {
            let mut sf = Surface::new(w, lay.ch, scale)?;
            if narrow && let Surface::Look(l) = &mut sf {
                l.text_scale(0.78);
            }
            Some(sf)
        };
        Some(Bars {
            lay,
            scale,
            left: surface(lay.dx)?,
            right: surface(rpx)?,
            lw: (lay.dx as f32 / scale) as i32,
            rw: (rpx as f32 / scale) as i32,
            bh: (lay.ch as f32 / scale) as i32,
            lhits: ui::Hits::default(),
        })
    }

    fn paint(&mut self, m: &ui::Model, st: &ui::State) {
        use grim_mod_fit_screen as fit;
        self.lhits = ui::paint_left(self.left.canvas(), m, st, self.lw, self.bh);
        ui::paint_right(self.right.canvas(), m, st, self.rw, self.bh);
        let l = self.lay;
        let rx = l.dx + l.dw;
        fit::put(&l, 0, 0, l.dx, l.ch, self.left.pixels());
        fit::put(&l, rx, 0, l.cw - rx, l.ch, self.right.pixels());
    }

    /// A client position: (game pixel inside the picture, or None), what lies under it and its help.
    fn at(
        &self,
        x: i32,
        y: i32,
        hits: &ui::Hits,
    ) -> (Option<(i32, i32)>, Option<ui::Hit>, Option<Tip>) {
        let l = self.lay;
        if x >= l.dx && x < l.dx + l.dw && y >= l.dy && y < l.dy + l.dh {
            let gx = (x - l.dx) * ui::W / l.dw;
            let gy = (y - l.dy) * ui::H / l.dh;
            (Some((gx, gy)), hits.at(gx, gy), hits.tip_at(gx, gy))
        } else if x < l.dx {
            let (bx, by) = (
                (x as f32 / self.scale) as i32,
                (y as f32 / self.scale) as i32,
            );
            (None, self.lhits.at(bx, by), self.lhits.tip_at(bx, by))
        } else {
            (None, None, None)
        }
    }
}

/// info's text about the item `src` shows (description, then the comparison for the selected character) and
/// its one-line comparison for the 4:3 bottom line.
#[cfg(target_arch = "x86")]
fn item_info(m: &ui::Model, src: ui::Src) -> (String, String) {
    use grim_mod_info::{compare, items, snap};
    let it = match src {
        ui::Src::Cell(i) => {
            let party: usize = read(PARTY_VA.load(Ordering::Relaxed));
            if party == 0 {
                return Default::default();
            }
            if i < 100 {
                snap::read::item(party + 0x48F0 + 8 * i)
            } else {
                pages::item_addrs()
                    .get(i - 100)
                    .and_then(|&a| snap::read::item(a))
            }
        }
        ui::Src::Place(p) => m.snap.worn.get(usize::from(p)).cloned().flatten(),
    };
    let Some(it) = it else {
        return Default::default();
    };
    let desc = items::describe(&it);
    let mut text: String = desc.lines().skip(1).collect::<Vec<_>>().join("\n");
    let who = read::display_name(&grim_mod_quick_equip::api::char_name(m.sel));
    let mut line = String::new();
    if let ui::Src::Cell(i) = src {
        let t = m.store.get(i).cloned().flatten();
        if t.as_ref().is_some_and(|t| t.place != 0) {
            if t.is_some_and(|t| t.wearable) {
                let r = compare::compare(&it, &m.snap);
                text += "\n";
                text += &compare::block(&r, &who);
                line = compare::line(&r, &who).unwrap_or_default();
            } else {
                text += &format!("\n{who} can't wear it.");
            }
        }
    }
    (text, line)
}

/// The help for a stat or bar: a member's vitals from that member's own record, the rest from the selected.
#[cfg(target_arch = "x86")]
fn tip_info(m: &ui::Model, t: Tip) -> help::Help {
    match t {
        Tip::Vital(ch, _) if ch != m.sel => {
            let s = grim_mod_info::snap::read::snap(grim_mod_quick_equip::api::record_of(ch));
            help::text(t, m, &s)
        }
        _ => help::text(t, m, &m.snap),
    }
}

/// A store slot of the screen: page 1 (0..99), or page item `k` at 100 + k (2.94).
#[cfg(target_arch = "x86")]
fn page_item(slot: usize) -> Option<usize> {
    slot.checked_sub(pages::PAGE)
}

/// An action on a page item: the item comes to page 1 first (a free cell, else in place of the last item that
/// may leave). Returns the action on its page-1 slot and whether anything moved.
#[cfg(target_arch = "x86")]
fn page_first(a: ui::Action) -> Result<(ui::Action, bool), String> {
    use ui::{Action, Src};
    let mut moved = false;
    let mut up = |s: usize, keep: Option<usize>| -> Result<usize, String> {
        let Some(k) = page_item(s) else { return Ok(s) };
        let empty = pages::slots().is_some_and(|sl| sl.iter().any(pages::Rec::empty));
        if !empty && keep.is_some() && pages::room() == keep {
            return Err("Make room on page 1 first.".into());
        }
        moved = true;
        pages::bring(k, None).map_err(String::from)
    };
    let a = match a {
        Action::PutOn { slot } => Action::PutOn {
            slot: up(slot, None)?,
        },
        Action::Craft { k, slot } => Action::Craft {
            k,
            slot: up(slot, None)?,
        },
        Action::Give { ch, slot } => Action::Give {
            ch,
            slot: up(slot, None)?,
        },
        Action::Item {
            act,
            src: Src::Cell(c),
        } => Action::Item {
            act,
            src: Src::Cell(up(c, None)?),
        },
        Action::Merge(a, b) if page_item(a).is_some() && page_item(b).is_some() => {
            return Err("MERGE: put one of the two on page 1 first.".into());
        }
        Action::Merge(a, b) => {
            let a2 = up(a, Some(b))?;
            let b2 = up(b, Some(a2))?;
            Action::Merge(a2, b2)
        }
        other => other,
    };
    Ok((a, moved))
}

/// A move between two store slots of the screen (either may be a page item, or past the last one: the end).
#[cfg(target_arch = "x86")]
fn swap(a: usize, b: usize) -> Result<String, String> {
    use grim_mod_quick_equip::api;
    let n = pages::items().len();
    let r = match (page_item(a), page_item(b)) {
        (None, None) => {
            api::swap_store(a, b);
            Ok(())
        }
        (None, Some(k)) if k < n => pages::exchange(a, k),
        (None, Some(_)) => pages::send(a, None),
        (Some(k), None) => pages::exchange(b, k),
        (Some(j), Some(k)) => {
            pages::swap_items(j, k);
            Ok(())
        }
    };
    api::refresh_bar(pages::screen());
    r.map(|_| String::new()).map_err(String::from)
}

/// An item dropped on a page tab (0 = page 1).
#[cfg(target_arch = "x86")]
fn to_page(from: usize, page: usize) -> Result<String, String> {
    let r = match (page_item(from), page) {
        (None, 0) => Ok(()),
        (Some(k), 0) => match pages::slots().and_then(|s| s.iter().position(pages::Rec::empty)) {
            Some(e) => pages::bring(k, Some(e)).map(|_| ()),
            None => Err("Page 1 is full."),
        },
        (None, p) => pages::send(from, Some(pages::insert_at(p, pages::items().len()))),
        (Some(k), p) => {
            pages::to_page(k, p);
            Ok(())
        }
    };
    grim_mod_quick_equip::api::refresh_bar(pages::screen());
    r.map(|_| String::new()).map_err(String::from)
}

/// Taking off with page 1 full makes room first (the last item that may leave goes to the pages); dropped on a
/// page cell, the item then goes there.
#[cfg(target_arch = "x86")]
fn take_off(game: usize, sel: usize, place: u8, to: Option<usize>) -> Result<String, String> {
    use grim_mod_quick_equip::api;
    let on = pages::ON.load(Ordering::Relaxed);
    if on
        && api::empty_slot().is_none()
        && let Some(c) = pages::room()
    {
        let _ = pages::send(c, None);
    }
    match to.and_then(page_item) {
        Some(k) if on => {
            let e = api::empty_slot();
            let r = api::take_off_to(game, sel, place, e)?;
            if let Some(e) = e {
                let _ = pages::send(e, Some(k));
            }
            Ok(r)
        }
        _ => api::take_off_to(game, sel, place, to),
    }
}

/// SORT on the pages: the page items the view keeps, in the same order as page 1's sort, in their own places; a
/// locked item (2.98) stays where it is.
#[cfg(target_arch = "x86")]
fn sort_pages(things: &[Option<ui::Thing>], view: tabs::View) -> bool {
    let at: Vec<usize> = (0..things.len())
        .filter(|&i| {
            things[i]
                .as_ref()
                .is_some_and(|t| view.keeps(t) && !t.locked)
        })
        .collect();
    let mut by = at.clone();
    by.sort_by_key(|&i| things[i].as_ref().map(tabs::sort_key));
    if by == at {
        return false;
    }
    let old = pages::items();
    if old.len() != things.len() {
        return false;
    }
    let mut v = old.clone();
    for (&to, &from) in at.iter().zip(&by) {
        v[to] = old[from];
    }
    pages::set_items(&v)
}

/// What to do once the screen is closed.
enum After {
    Nothing,
    Workshop(usize),
    Review(usize),
    /// TAKE: the party's item in this store slot goes on the game's pointer.
    Take(usize),
}

/// The character the screen opens on: the one last shown, else the first in the party.
static LAST_SEL: AtomicUsize = AtomicUsize::new(0);
/// The screen's state as last closed (2.102, `keep.rs`): tab, category tab, search and filters, page; kept while
/// the game runs, and with `remember` read from and written to the mods folder's file.
static LAST: Mutex<Option<keep::Kept>> = Mutex::new(None);
/// The setting `remember`.
static REMEMBER: AtomicBool = AtomicBool::new(false);

fn keep_path() -> Option<std::path::PathBuf> {
    Some(grim_runtime::mods_dir()?.join(keep::FILE))
}

/// With `remember`, the state the screen was last closed in (a missing or unreadable file: none).
fn keep_load() -> Option<keep::Kept> {
    use std::io::Read;
    let mut b = Vec::new();
    std::fs::File::open(keep_path()?)
        .ok()?
        .take(keep::MAX_FILE as u64)
        .read_to_end(&mut b)
        .ok()?;
    Some(keep::Kept::parse(&String::from_utf8_lossy(&b)))
}

/// With `remember`, writes the state through a temporary file (a few lines, rewritten in place: bounded).
fn keep_save(k: &keep::Kept) {
    let Some(p) = keep_path() else { return };
    let tmp = p.with_extension("txt.tmp");
    let r = std::fs::write(&tmp, k.to_text()).and_then(|_| std::fs::rename(&tmp, &p));
    if let Err(e) = r {
        note_once(6, &format!("screen state not saved: {e}"));
    }
}

/// Runs the screen on `tab` (None: the tab last shown, the screen's own key), with character `ch` selected
/// (None: the one last shown).
#[cfg(target_arch = "x86")]
fn run(game: usize, tab: Option<ui::Tab>, ch: Option<usize>) -> After {
    use grim_mod_guide::pointer;
    use grim_mod_quick_equip::api;
    use ui::{Action, State};
    use win::*;

    if !api::ready() {
        return After::Nothing;
    }
    let Some(mut g) = Surface::new(ui::W, ui::H, 1.0) else {
        note_once(1, "fonts could not be set up; screen not opened");
        return After::Nothing;
    };
    let names = read::names();
    let mut sel = ch.unwrap_or_else(|| LAST_SEL.load(Ordering::Relaxed));
    // An item already on the game's pointer (picked up from the floor, a chest, the bar) is carried in (2.109).
    let adopted = adopt(game);
    let t0 = std::time::Instant::now();
    let mut model = read::model(game, sel, &names);
    note_once(
        5,
        &format!(
            "first model read in {:.1} ms",
            t0.elapsed().as_secs_f64() * 1000.0
        ),
    );
    sel = model.sel;
    let mut st = State::default();
    let kept = LAST.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
    kept.apply(&mut st, tab, &model.store);
    match &adopted {
        Some(Ok(ad)) => {
            // Carried as if picked up on the screen, on a tab with the party's items.
            if !matches!(st.tab, ui::Tab::Equipment | ui::Tab::Workshop) {
                st.tab = ui::Tab::Equipment;
            }
            st.held = Some(ui::Src::Cell(ad.slot));
            let made_room = match ad.evicted {
                Some(r) => format!(
                    " (the {} went to the pages to make room)",
                    api::label(game, r.id)
                ),
                None => String::new(),
            };
            st.say(format!(
                "Carrying the {}: put it in a cell, on the figure or on a character{made_room}.",
                api::label(game, ad.thing.id)
            ));
        }
        Some(Err(line)) => st.say(line.clone()),
        None => {}
    }
    let mut hits = ui::Hits::default();
    let render = |m: &ui::Model, st: &State, hits: &mut ui::Hits, g: &mut Surface| {
        let Some(pal) = palette() else { return };
        g.set_palette(&pal);
        let t0 = std::time::Instant::now();
        *hits = ui::paint(g.canvas(), m, st);
        let px = g.page(&pal);
        if let Ok(mut p) = PAGE.lock() {
            *p = px;
        }
        if NOTED.load(Ordering::Relaxed) & (1 << 4) == 0 {
            note_once(
                4,
                &format!(
                    "first screen drawn in {:.1} ms",
                    t0.elapsed().as_secs_f64() * 1000.0
                ),
            );
        }
    };
    let mut bars = Bars::new();
    if bars.is_some() {
        st.wide = true;
        GAME_TID.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
        grim_mod_fit_screen::claim(Some(&OVERLAY));
    }
    let mut cost = Cost::default();
    let t0 = std::time::Instant::now();
    render(&model, &st, &mut hits, &mut g);
    let t1 = std::time::Instant::now();
    if let Some(b) = bars.as_mut() {
        b.paint(&model, &st);
    }
    cost.add(t1 - t0, t1.elapsed());
    let mut shown: Option<ui::Src> = None;
    let mut cur_hit: Option<ui::Hit> = None;
    // The help area under the pointer (PLAN 2.92) and the one whose text is shown.
    let mut cur_tip: Option<Tip> = None;
    let mut tipped: Option<Tip> = None;
    // The pointer's last client position over the bars (None: over the picture, at `mouse`).
    let mut bar_xy: Option<(i32, i32)> = None;
    let (sprite, old_shape) = pointer::game::normal_pointer();
    let sprite = sprite.unwrap_or_else(|| pointer::arrow(0, 255));
    let mut mouse = pointer::game::pos();
    if let Ok(mut p) = POINTER.lock() {
        *p = Some(sprite.clone());
    }
    if let Ok(mut m) = MOUSE.lock() {
        *m = mouse;
    }
    OPEN.store(true, Ordering::Relaxed);
    redraw();
    note_once(0, &format!("opened ({} in the party)", model.members.len()));

    let open_vk = OPEN_VK.load(Ordering::Relaxed) as usize;
    let mut open_held = true;
    let mut first_key = true;
    let mut quit: Option<usize> = None;
    let mut after = After::Nothing;
    // The split whose part is carried (PLAN 2.114, `split.rs`).
    let mut parted: Option<split::Parted> = None;
    let pos = |lp: isize| {
        (
            lp as u32 as u16 as i16 as i32,
            (lp as u32 >> 16) as u16 as i16 as i32,
        )
    };
    'outer: loop {
        let mut changed = false;
        let mut moved = false;
        let mut act: Vec<Action> = Vec::new();
        let mut msg = Msg::default();
        // SAFETY: Win32 message calls with a message struct of our own.
        while unsafe { PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) } != 0 {
            // A mouse message: the game pixel it is at (none in a bar), what lies under it and its help.
            let (message, mpos, mhit) = if msg.message == WM_BAR_MOUSE {
                let lp = msg.lparam;
                let (x, y) = pos(lp);
                let (gp, h, t) = bars
                    .as_ref()
                    .map_or((None, None, None), |b| b.at(x, y, &hits));
                cur_tip = t;
                bar_xy = Some((x, y));
                (
                    (msg.wparam & 0xFFFF) as u32,
                    gp.unwrap_or((i32::MAX, i32::MAX)),
                    h,
                )
            } else if (0x200..=0x20E).contains(&msg.message) {
                let p = pos(msg.lparam);
                cur_tip = hits.tip_at(p.0, p.1);
                bar_xy = None;
                (msg.message, p, hits.at(p.0, p.1))
            } else {
                (msg.message, (0, 0), None)
            };
            match message {
                WM_QUIT => {
                    quit = Some(msg.wparam);
                    break 'outer;
                }
                WM_CLOSE => {
                    // SAFETY: as above.
                    unsafe { DispatchMessageW(&msg) };
                    break 'outer;
                }
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    let vk = msg.wparam;
                    if grim_runtime::shot::request(vk as u32, msg.lparam as u32, true) {
                        changed = true;
                        continue;
                    }
                    if st.typing && msg.message == WM_KEYDOWN {
                        // The search box has the keys (the open key included): Esc, Enter, Tab and Backspace
                        // act on it, the rest is translated into WM_CHARs in the player's layout (as the
                        // notebook does); nothing goes to the game or the screen's own keys.
                        open_held = false;
                        first_key = false;
                        if matches!(vk, 0x1B | 0x0D | 0x09 | 0x08) {
                            st.key(&model, vk as u32, false);
                        } else {
                            // SAFETY: as above.
                            unsafe { TranslateMessage(&msg) };
                        }
                        changed = true;
                        continue;
                    }
                    if vk == open_vk && msg.lparam & (1 << 30) != 0 && open_held {
                        continue;
                    }
                    let fresh = msg.lparam & (1 << 30) == 0;
                    open_held = false;
                    first_key = false;
                    if vk == open_vk && fresh {
                        break 'outer;
                    }
                    if msg.message == WM_SYSKEYDOWN {
                        // SAFETY: Alt+F4 and the like go on to the window.
                        unsafe {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                        continue;
                    }
                    if vk as u32 == UNDO_VK
                        && down(0x11)
                        && crate::drop::UNDO.load(Ordering::Relaxed)
                    {
                        // Ctrl+Z (2.103): the last drop taken back.
                        act.push(ui::Action::UndoDrop);
                    } else if let Some(a) = st.key(&model, vk as u32, down(0x10)) {
                        act.push(a);
                    }
                    changed = true;
                }
                WM_KEYUP => {
                    if msg.wparam == open_vk {
                        open_held = false;
                    }
                }
                WM_CHAR => {
                    // Typed into the search box when it has the keys; else (the open key's character from the
                    // game's pump, and any other) nothing to type here.
                    first_key = false;
                    if st.typing
                        && let Some(ch) = char::from_u32(msg.wparam as u32)
                    {
                        st.typed(ch);
                        changed = true;
                    }
                }
                WM_MOUSEMOVE => {
                    mouse = mpos;
                    cur_hit = mhit;
                    moved = true;
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    mouse = mpos;
                    cur_hit = mhit;
                    moved = true;
                    st.left_down(mhit);
                }
                WM_LBUTTONUP => {
                    mouse = mpos;
                    cur_hit = mhit;
                    moved = true;
                    // split-stack's key + click splits a stack here too (2.114).
                    st.split_key = grim_mod_split_stack::api::enabled()
                        && down(grim_mod_split_stack::api::modifier_vk());
                    if let Some(a) = st.left_up(&model, mhit) {
                        act.push(a);
                    }
                    changed = true;
                }
                WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                    mouse = mpos;
                    cur_hit = mhit;
                    moved = true;
                    if let Some(a) = st.right(&model, mhit) {
                        act.push(a);
                    }
                    changed = true;
                }
                // The wheel while the part of a split is carried: one more or one fewer (2.114).
                WM_MOUSEWHEEL if st.carrying_part() => {
                    act.push(Action::SplitMore((msg.wparam >> 16) as u16 as i16 > 0));
                    changed = true;
                }
                // Other buttons and their releases: dropped, so no click reaches the game afterwards.
                n if MOUSE_BUTTONS.contains(&n) || XBUTTONS.contains(&n) => {}
                _ => {
                    // SAFETY: as above; paint, focus and Alt+Tab go on to the window.
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        let _ = first_key;
        for a in act {
            // An item the screen had no room for is still on the game's pointer (2.109): the game's actions,
            // MERGE and Ctrl+Z use that pointer, so nothing that moves items runs until it is put down.
            if api::pointer(game).id != 0
                && !matches!(
                    a,
                    Action::Close
                        | Action::Select(_)
                        | Action::OpenWorkshop
                        | Action::OpenReview
                        | Action::Mark { .. }
                )
            {
                st.say(put_down_first(game));
                changed = true;
                continue;
            }
            // An action on a page item (2.94): the item comes to page 1 first, then the game's routines run.
            let a = match page_first(a) {
                Ok((a, brought)) => {
                    if brought {
                        model = read::model(game, sel, &names);
                    }
                    a
                }
                Err(e) => {
                    st.say(e);
                    model = read::model(game, sel, &names);
                    changed = true;
                    continue;
                }
            };
            let r = match a {
                Action::Close => break 'outer,
                Action::OpenWorkshop => {
                    after = After::Workshop(sel);
                    break 'outer;
                }
                Action::OpenReview => {
                    after = After::Review(sel);
                    break 'outer;
                }
                Action::Sort => {
                    let n = model.store.len().min(api::SLOTS);
                    let swaps = crate::tabs::sort_swaps(&model.store[..n], st.view);
                    for &(a, b) in &swaps {
                        api::swap_store(a, b);
                    }
                    let paged = sort_pages(&model.store[n..], st.view);
                    Ok(if swaps.is_empty() && !paged {
                        "The party's items are in order.".to_string()
                    } else {
                        String::new()
                    })
                }
                Action::AutoStack => {
                    let n = stack::auto_stack(
                        api::SLOTS,
                        api::store,
                        |id| {
                            api::definition_bytes(id)
                                .and_then(|d| stack::Kind::parse(&d))
                                .map(|k| stack::Kind {
                                    plain: grim_mod_game_fixes::plain::is_plain(id),
                                    ..k
                                })
                        },
                        api::charged_stacks_kept(),
                        |i, j| {
                            let _ = api::stack_merge(i, j);
                        },
                    );
                    if n > 0 {
                        api::refresh_bar(game);
                    }
                    grim_runtime::log(&format!("{ID}: AUTO-STACK merged {n} stacks"));
                    Ok(stack::line(n))
                }
                Action::UndoDrop => crate::drop::undo(game),
                Action::AssayAll => {
                    // ASSAY ALL (2.99): the game's identify test per item, no windows, one summary line.
                    if in_combat() {
                        Err("Not in a fight.".to_string())
                    } else {
                        let who = read::display_name(&api::char_name(sel));
                        let skilled = model.snap.skills[assay::ASSAYING].value > 0;
                        // Lines the game sends to the exploring box meanwhile (its refusal, a skill
                        // event) are heard and logged; the summary stands for them on the screen.
                        if let Ok(mut c) = CAUGHT.lock() {
                            c.clear();
                        }
                        CATCH.store(true, Ordering::Relaxed);
                        let r = api::assay_all(game, sel)
                            .map(|(done, tried)| assay::line(&who, &done, tried, skilled));
                        CATCH.store(false, Ordering::Relaxed);
                        let caught = CAUGHT
                            .lock()
                            .map(|mut c| std::mem::take(&mut *c))
                            .unwrap_or_default();
                        if !caught.is_empty() {
                            grim_runtime::log(&format!(
                                "{ID}: ASSAY ALL, the game's lines: {}",
                                caught.join(" | ")
                            ));
                        }
                        r
                    }
                }
                Action::Select(ch) => {
                    sel = ch;
                    st.message.clear();
                    Ok(String::new())
                }
                Action::PutOn { slot } => api::put_on(game, sel, slot),
                Action::TakeOff { place, to } => take_off(game, sel, place, to),
                Action::Swap(a, b) => match parted.filter(|p| p.to == a) {
                    // The part of a split dropped on its stack or a like one joins it (2.114).
                    Some(p) => {
                        parted = None;
                        split::join(game, &p, b).unwrap_or_else(|| swap(a, b))
                    }
                    None => swap(a, b),
                },
                Action::Split(slot) => split::split(game, slot).map(|(p, line)| {
                    st.held = Some(ui::Src::Cell(p.to));
                    st.parted = Some((p.from, p.to));
                    parted = Some(p);
                    line
                }),
                Action::Unsplit => match parted.take() {
                    Some(p) if split::unsplit(game, &p) => Ok(String::new()),
                    Some(_) => {
                        Ok("It stays in its cell (its stack changed meanwhile).".to_string())
                    }
                    None => Ok(String::new()),
                },
                Action::SplitMore(more) => match parted.as_mut() {
                    Some(p) if st.carrying_part() => {
                        let r = split::adjust(game, p, more).map_err(|_| {
                            "The stack or the part changed: the part stays as it is.".to_string()
                        });
                        if r.is_err() {
                            parted = None;
                            st.parted = None;
                        }
                        r
                    }
                    _ => Ok(String::new()),
                },
                Action::ToPage { from, page } => to_page(from, page),
                Action::Craft { k, slot } => {
                    let before = model.store.get(slot).cloned().flatten();
                    api::craft(game, sel, k, slot).map(|line| {
                        let after = read::model(game, sel, &names);
                        let t = after.store.get(slot).cloned().flatten();
                        match (before, t) {
                            (Some(b), Some(t)) if b != t => format!(
                                "{} worked the {}: now {}.",
                                read::display_name(&api::char_name(sel)),
                                t.name,
                                ui::levels_line(&t)
                            ),
                            _ => line,
                        }
                    })
                }
                Action::Merge(a, b) => api::merge(game, sel, a, b),
                Action::Mark { mark, src } => {
                    let t = match src {
                        // A page item (2.94) is marked where it is.
                        ui::Src::Cell(c) if c >= pages::PAGE => pages::items()
                            .get(c - pages::PAGE)
                            .map(|r| api::Thing {
                                id: r.id,
                                charges: r.charges,
                                quantity: r.quantity,
                                flags: r.flags,
                            })
                            .unwrap_or_default(),
                        ui::Src::Cell(c) => api::store(c),
                        ui::Src::Place(p) => api::worn_thing(sel, p),
                    };
                    let name = api::label(game, t.id);
                    match crate::marks::toggle(
                        t.flags,
                        mark,
                        crate::marks::critical_type(t.id),
                        &name,
                    ) {
                        Ok((f, line)) if t.id != 0 => {
                            match src {
                                ui::Src::Cell(c) if c >= pages::PAGE => {
                                    pages::set_flags(c - pages::PAGE, f)
                                }
                                ui::Src::Cell(c) => api::set_store_flags(c, f),
                                ui::Src::Place(p) => api::set_worn_flags(sel, p, f),
                            }
                            grim_runtime::log(&format!("{ID}: {line}"));
                            Ok(line)
                        }
                        Ok(_) => Ok(String::new()),
                        Err(l) => Err(l),
                    }
                }
                Action::Item {
                    act: api::ItemAct::Drop,
                    src,
                } if crate::marks::is_locked(match src {
                    ui::Src::Cell(c) => api::store(c).flags,
                    ui::Src::Place(p) => api::worn_thing(sel, p).flags,
                }) =>
                {
                    Err("LOCKED: unlock it (L) to drop it.".to_string())
                }
                Action::Item {
                    act: api::ItemAct::Take,
                    src,
                } => {
                    // TAKE: a worn item comes off first (the game's take-off and its curse refusal, said on
                    // the screen), then the screen closes and the item goes on the pointer.
                    let slot = match src {
                        ui::Src::Cell(c) => Ok(c),
                        ui::Src::Place(p) => match api::empty_slot() {
                            None => Err("The party's pack is full.".to_string()),
                            Some(e) => api::take_off_to(game, sel, p, Some(e)).map(|_| e),
                        },
                    };
                    match slot {
                        Ok(c) => {
                            after = After::Take(c);
                            break 'outer;
                        }
                        Err(l) => Err(l),
                    }
                }
                Action::Item { act, src } => {
                    // The game's windows (LOOK's description, ASSAY ITEM) run loops of their own that draw the
                    // exploring screen's frame: the screen steps aside while they are up, then comes back.
                    let wide = bars.is_some();
                    OPEN.store(false, Ordering::Relaxed);
                    BYPASS.store(true, Ordering::Relaxed);
                    if wide {
                        grim_mod_fit_screen::claim(None);
                    }
                    if let Ok(mut p) = POINTER.lock() {
                        *p = None;
                    }
                    redraw();
                    if let Ok(mut c) = CAUGHT.lock() {
                        c.clear();
                    }
                    CATCH.store(true, Ordering::Relaxed);
                    let r = match src {
                        ui::Src::Cell(c) => api::item_act(game, sel, act, c, ASSAY_AT),
                        ui::Src::Place(p) => api::worn_act(game, sel, act, p, ASSAY_AT),
                    };
                    CATCH.store(false, Ordering::Relaxed);
                    let iname = match src {
                        ui::Src::Cell(c) => model.store.get(c).cloned().flatten(),
                        ui::Src::Place(p) => model.worn.get(usize::from(p)).cloned().flatten(),
                    }
                    .map(|t| t.name)
                    .unwrap_or_default();
                    let who = api::char_name(sel);
                    let caught: Vec<String> = CAUGHT
                        .lock()
                        .map(|mut c| std::mem::take(&mut *c))
                        .unwrap_or_default()
                        .iter()
                        .map(|t| game_line(t, &who, &iname))
                        .filter(|t| !t.is_empty())
                        .collect();
                    let own = match &r {
                        Ok(l) | Err(l) => l.clone(),
                    };
                    for l in &caught {
                        if !l.eq_ignore_ascii_case(&own) {
                            st.say(l.clone());
                        }
                    }
                    BYPASS.store(false, Ordering::Relaxed);
                    if wide {
                        grim_mod_fit_screen::claim(Some(&OVERLAY));
                    }
                    pointer::game::set_shape(0);
                    if let Ok(mut p) = POINTER.lock() {
                        *p = Some(sprite.clone());
                    }
                    OPEN.store(true, Ordering::Relaxed);
                    r
                }
                Action::Give { ch, slot } => {
                    let name = model.store.get(slot).cloned().flatten().map(|t| t.name);
                    api::put_on(game, ch, slot).map(|line| match (line.is_empty(), name) {
                        (true, Some(n)) => format!(
                            "{} put on the {n}.",
                            read::display_name(&api::char_name(ch))
                        ),
                        (_, _) => line,
                    })
                }
            };
            st.say(match r {
                Ok(s) | Err(s) => s,
            });
            shown = None;
            tipped = None;
            st.tip = None;
            model = read::model(game, sel, &names);
            sel = model.sel;
            changed = true;
        }
        // The part of a split is no longer carried (put down, given, or let go some other way): it stays where
        // it is, as two stacks.
        if !st.carrying_part() {
            st.parted = None;
            parted = None;
        }
        if moved {
            if let Ok(mut m) = MOUSE.lock() {
                *m = mouse;
            }
            let h = cur_hit.filter(|h| matches!(h, ui::Hit::Cell(_) | ui::Hit::Place(_)));
            if h != st.hover {
                st.hover = h;
                changed = true;
            }
            let p = cur_hit.filter(|h| {
                st.held.is_some() && matches!(h, ui::Hit::Page(_) | ui::Hit::Member(_))
            });
            if p != st.point {
                st.point = p;
                changed = true;
            }
        }
        // Help for a stat or bar only while no item is carried or pointed at, so the two never fight.
        let tip = cur_tip.filter(|_| st.shown().is_none());
        if st.shown() != shown || tip != tipped {
            shown = st.shown();
            tipped = tip;
            st.tip = tip;
            st.tip_title.clear();
            (st.item_text, st.item_line) = match (shown, tip) {
                (Some(src), _) => item_info(&model, src),
                (None, Some(t)) => {
                    let h = tip_info(&model, t);
                    st.tip_title = h.title;
                    (h.body, h.short.join("\n"))
                }
                _ => Default::default(),
            };
            changed = true;
        }
        if changed {
            let t0 = std::time::Instant::now();
            render(&model, &st, &mut hits, &mut g);
            let t1 = std::time::Instant::now();
            if let Some(b) = bars.as_mut() {
                b.paint(&model, &st);
            }
            cost.add(t1 - t0, t1.elapsed());
            redraw();
            // The screen may have changed under a still pointer (a key, an action): what it points at, and so
            // the item or help shown, follows at once.
            let (h, t) = match bar_xy {
                Some((x, y)) => bars.as_ref().map_or((None, None), |b| {
                    let (_, h, t) = b.at(x, y, &hits);
                    (h, t)
                }),
                None => (hits.at(mouse.0, mouse.1), hits.tip_at(mouse.0, mouse.1)),
            };
            cur_hit = h;
            cur_tip = t;
            st.point = h.filter(|h| {
                st.held.is_some() && matches!(h, ui::Hit::Page(_) | ui::Hit::Member(_))
            });
            let h = h.filter(|h| matches!(h, ui::Hit::Cell(_) | ui::Hit::Place(_)));
            if h != st.hover {
                st.hover = h;
            }
            if st.shown() != shown || cur_tip.filter(|_| st.shown().is_none()) != tipped {
                continue;
            }
        } else if moved {
            redraw();
        }
        // SAFETY: waits for the next message or 250 ms.
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 250, QS_ALLINPUT) };
    }
    if bars.is_some() {
        grim_mod_fit_screen::claim(None);
        GAME_TID.store(0, Ordering::Relaxed);
    }
    cost.log();
    LAST_SEL.store(sel, Ordering::Relaxed);
    let k = keep::Kept::of(&st, sel);
    if REMEMBER.load(Ordering::Relaxed) && k != kept {
        keep_save(&k);
    }
    if let Ok(mut l) = LAST.lock() {
        *l = Some(k);
    }
    OPEN.store(false, Ordering::Relaxed);
    if let Ok(mut p) = POINTER.lock() {
        *p = None;
    }
    redraw();
    if let Some(old) = old_shape {
        pointer::game::set_shape(old);
    }
    // Still carried, untouched, and the screen closed (its key, CLOSE, WORKSHOP, REVIEW): back on the pointer.
    if let Some(Ok(ad)) = adopted
        && quit.is_none()
        && !matches!(after, After::Take(_))
        && st.held == Some(ui::Src::Cell(ad.slot))
    {
        put_back(game, &ad);
    }
    if quit.is_none() {
        let lp = ((mouse.1 as u32 & 0xFFFF) << 16 | (mouse.0 as u32 & 0xFFFF)) as i32 as isize;
        // SAFETY: a message posted to this (the game's) thread, as the window's procedure posts mouse moves.
        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_MOUSEMOVE, 0, lp) };
    }
    if let Some(code) = quit {
        // SAFETY: hands the quit on to the game's own loop.
        unsafe { PostQuitMessage(code as i32) };
        return After::Nothing;
    }
    after
}

/// An item that was on the game's pointer when the screen opened (PLAN 2.109), taken into store slot `slot`
/// so the screen carries it as its own; `evicted`, the page-1 item that went to the pages to make room.
#[cfg_attr(not(target_arch = "x86"), allow(dead_code))]
struct Adopted {
    slot: usize,
    thing: grim_mod_quick_equip::api::Thing,
    evicted: Option<pages::Rec>,
}

/// The game's pointer item into the first empty page-1 cell, else into the cell the pages make room in (the
/// item that leaves goes to the end of the pages, as on a pickup). None: nothing held; Err: no room (the item
/// stays on the pointer).
#[cfg(target_arch = "x86")]
fn adopt(game: usize) -> Option<Result<Adopted, String>> {
    use grim_mod_quick_equip::api;
    let thing = api::pointer(game);
    if thing.id == 0 {
        return None;
    }
    let name = api::label(game, thing.id);
    let full = format!("No room for the {name} in the party's items: it stays on the pointer.");
    let mut evicted = None;
    let slot = match api::empty_slot() {
        Some(s) => s,
        None => {
            let room = if pages::ON.load(Ordering::Relaxed) {
                pages::room()
            } else {
                None
            };
            let Some(c) = room else {
                return Some(Err(full));
            };
            let Some(r) = pages::slots().map(|s| s[c]) else {
                return Some(Err(full));
            };
            if pages::send(c, None).is_err() {
                return Some(Err(full));
            }
            evicted = Some(r);
            c
        }
    };
    if !api::from_pointer(game, slot) {
        if let Some(r) = evicted {
            bring_back(r, slot);
        }
        return Some(Err(full));
    }
    Some(Ok(Adopted {
        slot,
        thing,
        evicted,
    }))
}

#[cfg(not(target_arch = "x86"))]
fn adopt(_: usize) -> Option<Result<Adopted, String>> {
    None
}

/// The adopted item back on the game's pointer if its cell still holds it as it came, and the item that made
/// room for it back from the pages into that cell: opening and closing the screen changes nothing.
#[cfg(target_arch = "x86")]
fn put_back(game: usize, ad: &Adopted) {
    use grim_mod_quick_equip::api;
    if api::store(ad.slot) != ad.thing || !api::to_pointer(game, ad.slot) {
        grim_runtime::log(&format!(
            "{ID}: the item carried in stays in the party's items"
        ));
        return;
    }
    if let Some(r) = ad.evicted {
        bring_back(r, ad.slot);
    }
}

/// Page item `r` (the last copy equal to it) back into empty page-1 cell `slot`.
#[cfg(target_arch = "x86")]
fn bring_back(r: pages::Rec, slot: usize) {
    let Some(pos) = pages::items().iter().rposition(|x| *x == r.unpaged()) else {
        return;
    };
    if pages::bring(pos, Some(slot)).is_ok() {
        grim_mod_quick_equip::api::refresh_bar(pages::screen());
    }
}

/// The refusal while the game's pointer holds an item the screen could not take in.
#[cfg(target_arch = "x86")]
fn put_down_first(game: usize) -> String {
    use grim_mod_quick_equip::api;
    format!(
        "Put the {} on the pointer down first (close the screen).",
        api::label(game, api::pointer(game).id)
    )
}

#[cfg(not(target_arch = "x86"))]
fn run(_: usize, _: Option<ui::Tab>, _: Option<usize>) -> After {
    After::Nothing
}

// ---- hooks ----

fn rd_va<T: Copy>(va: &AtomicUsize) -> T {
    read(va.load(Ordering::Relaxed))
}

/// Before the exploring pass's own key translation: takes a fresh press of the open key.
fn before_translate() {
    if !ARMED.swap(false, Ordering::Relaxed) {
        return;
    }
    let vk: u32 = rd_va(&KEY_VK_VA);
    let lp: u32 = rd_va(&KEY_LPARAM_VA);
    #[cfg(target_arch = "x86")]
    if vk == UNDO_VK && lp & (1 << 30) == 0 && win::down(0x11) && drop::UNDO.load(Ordering::Relaxed)
    {
        // Ctrl+Z (2.103): the last drop taken back (Z alone stays the game's slide).
        // Taken after the pass, as the open key is.
        let game = GAME.load(Ordering::Relaxed);
        if game != 0 && read::<u8>(game + EXPLORE_READY) == 1 && !in_combat() {
            // SAFETY: the game's stored key, which the translation reads next.
            unsafe { *(KEY_VK_VA.load(Ordering::Relaxed) as *mut u32) = 0 };
            UNDO_PENDING.store(true, Ordering::Relaxed);
        }
        return;
    }
    if vk == 0 || vk != OPEN_VK.load(Ordering::Relaxed) || lp & (1 << 30) != 0 {
        return;
    }
    let game = GAME.load(Ordering::Relaxed);
    if game == 0 || read::<u8>(game + EXPLORE_READY) != 1 || in_combat() {
        return;
    }
    // SAFETY: the game's stored key, which the translation reads next.
    unsafe { *(KEY_VK_VA.load(Ordering::Relaxed) as *mut u32) = 0 };
    PENDING.store(true, Ordering::Relaxed);
}

extern "C" fn translate_detour() {
    guard::call_or(ID, before_translate, || ());
    // SAFETY: the next hook or the original (void, no arguments).
    let next: extern "C" fn() =
        unsafe { std::mem::transmute(TRANSLATE_TRAMP.load(Ordering::Relaxed)) };
    next();
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn explore_detour(game: *mut u8) -> u64 {
    type ExploreFn = unsafe extern "thiscall" fn(*mut u8) -> u64;
    PENDING.store(false, Ordering::Relaxed);
    GAME.store(game as usize, Ordering::Relaxed);
    ARMED.store(true, Ordering::Relaxed);
    // SAFETY: the next hook or the original pass with the same `this`.
    let r = unsafe {
        let next: ExploreFn = std::mem::transmute(EXPLORE_TRAMP.load(Ordering::Relaxed));
        next(game)
    };
    ARMED.store(false, Ordering::Relaxed);
    guard::call_or(ID, || drop::tick(game as usize), || ());
    if UNDO_PENDING.swap(false, Ordering::Relaxed) {
        guard::call_or(
            ID,
            || {
                let line = drop::undo(game as usize).unwrap_or_else(|e| e);
                if !line.is_empty() {
                    marks::say(game as usize, &[&line.to_ascii_uppercase()]);
                }
            },
            || (),
        );
    }
    // SAFETY: a byte of the game object the pass just used.
    if PENDING.swap(false, Ordering::Relaxed) && unsafe { *game.add(EXPLORE_READY) } == 1 {
        let after = guard::call_or(ID, || run(game as usize, None, None), || After::Nothing);
        OPEN.store(false, Ordering::Relaxed);
        // SAFETY: the exploring screen the pass ran on.
        unsafe { then(game as usize, after) };
    }
    r
}

/// Opens what the screen asked for once it closed: the game's own workshop or review screen.
#[cfg(target_arch = "x86")]
unsafe fn then(screen: usize, after: After) {
    match after {
        After::Nothing => {}
        After::Workshop(ch) => {
            type WsFn = unsafe extern "thiscall" fn(usize, u32);
            // SAFETY: the game's Inventory Workshop on the exploring screen, as its icon and key open it; the
            // hook lets it through.
            WS_BYPASS.store(true, Ordering::Relaxed);
            unsafe {
                let ws: WsFn = std::mem::transmute(grim_runtime::va(WORKSHOP));
                ws(screen, ch as u32);
            }
            WS_BYPASS.store(false, Ordering::Relaxed);
        }
        After::Take(slot) => {
            grim_mod_quick_equip::api::to_pointer(screen, slot);
        }
        After::Review(ch) => {
            type ReviewFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
            // SAFETY: the game's review screen, as a portrait click opens it; the hook lets it through.
            BYPASS.store(true, Ordering::Relaxed);
            unsafe {
                let f: ReviewFn = std::mem::transmute(grim_runtime::va(REVIEW));
                f(screen, ch as u32);
            }
            BYPASS.store(false, Ordering::Relaxed);
        }
    }
}

/// The character has points to spend or spells to scribe, or a level waiting (game-fixes `levelup_on_demand`):
/// the review screen is where that is done.
fn owes(ch: usize) -> bool {
    let rec = grim_mod_quick_equip::api::record_of(ch);
    let s = |o: usize| read::<i16>(rec + o) > 0;
    s(0x414)
        || s(0x418)
        || s(0x41A)
        || s(0x41C)
        || s(0x3F8)
        || grim_mod_game_fixes::levelup::due(rec)
}

/// May a game screen's entry open this screen instead? Exploring, not already open, not let through.
fn may_take(on: &AtomicBool) -> bool {
    on.load(Ordering::Relaxed)
        && !BYPASS.load(Ordering::Relaxed)
        && !OPEN.load(Ordering::Relaxed)
        && grim_mod_quick_equip::api::ready()
        && !in_combat()
}

/// After the screen ran inside one of the game's passes: the key and click that opened it are used up.
fn consume_input() {
    // SAFETY: the game's key byte and mouse event, which every pump pass rewrites.
    unsafe {
        *(grim_runtime::va(KEY_BYTE) as *mut u8) = 0;
        *(grim_runtime::va(MOUSE_EVENT) as *mut u8) = 0;
    }
}

/// The screen in place of the game's equipment screen (a hand slot, EQUIP, key-map's `action_equip`).
#[cfg(target_arch = "x86")]
fn equipment_screen(screen: usize, ch: u32) -> After {
    let after = guard::call_or(
        ID,
        || run(screen, Some(ui::Tab::Equipment), Some(ch as usize)),
        || After::Nothing,
    );
    OPEN.store(false, Ordering::Relaxed);
    consume_input();
    after
}

/// inventory-switch's stand-in for the equipment screen: its Tab and hand-slot switches from the workshop land
/// here; the WORKSHOP tab goes back through its switch.
#[cfg(target_arch = "x86")]
extern "C" fn equip_for_switch(screen: usize, ch: u32) -> u32 {
    if !may_take(&TAKE_EQUIP) {
        // SAFETY: the game's own equipment screen, past every hook (as inventory-switch would run it).
        BYPASS.store(true, Ordering::Relaxed);
        unsafe {
            type EqFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
            let f: EqFn = std::mem::transmute(grim_runtime::va(EQ_OPEN));
            f(screen, ch);
        }
        BYPASS.store(false, Ordering::Relaxed);
        return 0;
    }
    match equipment_screen(screen, ch) {
        After::Workshop(c) => c as u32 + 1,
        // SAFETY: the exploring screen the equipment screen was opened on.
        a => {
            unsafe { then(screen, a) };
            0
        }
    }
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn eq_open_detour(screen: usize, ch: u32) -> u64 {
    type EqFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
    // SAFETY: the next hook or the original, same arguments.
    let next = || unsafe {
        let f: EqFn = std::mem::transmute(EQ_TRAMP.load(Ordering::Relaxed));
        f(screen, ch)
    };
    // With inventory-switch's switches on, its chain runs the screen (and calls `equip_for_switch`).
    if BYPASS.load(Ordering::Relaxed)
        || grim_mod_inventory_switch::active()
        || !guard::call_or(ID, || may_take(&TAKE_EQUIP), || false)
    {
        return next();
    }
    let after = equipment_screen(screen, ch);
    // SAFETY: as above.
    unsafe { then(screen, after) };
    0
}

#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn review_detour(screen: usize, ch: u32) -> u64 {
    type ReviewFn = unsafe extern "thiscall" fn(usize, u32) -> u64;
    // SAFETY: the next hook or the original, same arguments.
    let next = || unsafe {
        let f: ReviewFn = std::mem::transmute(REVIEW_TRAMP.load(Ordering::Relaxed));
        f(screen, ch)
    };
    let take = guard::call_or(
        ID,
        || may_take(&TAKE_REVIEW) && ch < 8 && !owes(ch as usize),
        || false,
    );
    if !take {
        return next();
    }
    let after = guard::call_or(
        ID,
        || run(screen, Some(ui::Tab::Stats), Some(ch as usize)),
        || After::Nothing,
    );
    OPEN.store(false, Ordering::Relaxed);
    consume_input();
    // SAFETY: the exploring screen the portrait was clicked on.
    unsafe { then(screen, after) };
    0
}

/// The game's Inventory Workshop (the backpack icon, key-map's inventory key, the panel's small icon): the
/// Workshop tab instead.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn ws_open_detour(screen: usize, ch: u32) {
    type WsFn = unsafe extern "thiscall" fn(usize, u32);
    let take = !WS_BYPASS.swap(false, Ordering::Relaxed)
        && guard::call_or(ID, || may_take(&TAKE_WORKSHOP) && ch < 8, || false);
    if !take {
        // SAFETY: the next hook or the original, same arguments.
        unsafe {
            let f: WsFn = std::mem::transmute(WS_TRAMP.load(Ordering::Relaxed));
            f(screen, ch);
        }
        return;
    }
    let after = guard::call_or(
        ID,
        || run(screen, Some(ui::Tab::Workshop), Some(ch as usize)),
        || After::Nothing,
    );
    OPEN.store(false, Ordering::Relaxed);
    consume_input();
    // SAFETY: the exploring screen the icon was clicked on.
    unsafe { then(screen, after) };
}

/// A line the game showed, as it reads: its `[sub]` and `[itm]` fields filled, spaces tidied.
#[cfg_attr(not(target_arch = "x86"), allow(dead_code))]
fn game_line(raw: &str, who: &str, item: &str) -> String {
    raw.replace("[sub]", who)
        .replace("[itm]", item)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The message box's show-a-line: heard while an item button's action runs, then on to the game.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn msg_show_detour(
    o: usize,
    text: usize,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
) -> u32 {
    type MsgFn = unsafe extern "thiscall" fn(usize, usize, u32, u32, u32, u32) -> u32;
    if CATCH.load(Ordering::Relaxed) && text != 0 {
        // SAFETY: the text the game is about to show (a C string).
        let t = unsafe { std::ffi::CStr::from_ptr(text as *const std::ffi::c_char) };
        if let Ok(mut v) = CAUGHT.lock()
            && v.len() < 16
        {
            v.push(grim_runtime::text::decode(t.to_bytes()));
        }
    }
    // SAFETY: the next hook or the original, same arguments.
    unsafe {
        let f: MsgFn = std::mem::transmute(MSG_TRAMP.load(Ordering::Relaxed));
        f(o, text, a, b, c, d)
    }
}

/// The text box setter: the craft calls' stand-in box keeps its text, every other box goes on to the game.
#[cfg(target_arch = "x86")]
unsafe extern "thiscall" fn line_set_detour(this: usize, gstr: usize) -> u64 {
    type SetFn = unsafe extern "thiscall" fn(usize, usize) -> u64;
    if guard::call_or(
        ID,
        || grim_mod_quick_equip::api::craft_line(this, gstr),
        || false,
    ) {
        return 0;
    }
    // SAFETY: the next hook or the original, same arguments.
    unsafe {
        let f: SetFn = std::mem::transmute(LINE_TRAMP.load(Ordering::Relaxed));
        f(this, gstr)
    }
}

#[cfg(target_arch = "x86")]
fn install(ctx: &mut ModCtx) -> Result<(), String> {
    // SAFETY: the detours have the exact signatures of what they replace and call the next in the chain.
    unsafe {
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?;
        SET_DIB_ORIG.store(o, Ordering::Relaxed);
        let t = ctx.hook(
            KEY_TRANSLATE,
            &KEY_TRANSLATE_PROLOGUE,
            translate_detour as *const () as usize,
        )?;
        TRANSLATE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            EXPLORE_PASS,
            &EXPLORE_PASS_PROLOGUE,
            explore_detour as *const () as usize,
        )?;
        EXPLORE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            EQ_OPEN,
            &OPEN_PROLOGUE,
            eq_open_detour as *const () as usize,
        )?;
        EQ_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(REVIEW, &OPEN_PROLOGUE, review_detour as *const () as usize)?;
        REVIEW_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            WORKSHOP,
            &OPEN_PROLOGUE,
            ws_open_detour as *const () as usize,
        )?;
        WS_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            LINE_SET,
            &OPEN_PROLOGUE,
            line_set_detour as *const () as usize,
        )?;
        LINE_TRAMP.store(t, Ordering::Relaxed);
        let t = ctx.hook(
            MSG_SHOW,
            &MSG_SHOW_PROLOGUE,
            msg_show_detour as *const () as usize,
        )?;
        MSG_TRAMP.store(t, Ordering::Relaxed);
    }
    // Junk and lock marks (2.97, 2.98): the floor drop's lock test and SELL JUNK.
    crate::marks::install(ctx);
    // UNDO of the last drop (2.103): cleared by a save or a load.
    crate::drop::install(ctx);
    if TAKE_EQUIP.load(Ordering::Relaxed) {
        grim_mod_inventory_switch::set_equip_screen(equip_for_switch);
    }
    if pages::ON.load(Ordering::Relaxed) {
        pages::install(ctx)?;
    }
    Ok(())
}

#[cfg(not(target_arch = "x86"))]
fn install(_: &mut ModCtx) -> Result<(), String> {
    Err("the game is 32-bit only".into())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    let name = ctx
        .settings()
        .get("key")
        .and_then(|v| v.as_str())
        .unwrap_or("I")
        .to_string();
    let vk = match grim_mod_guide::parse_key(&name) {
        Some(vk) => vk,
        None => {
            ctx.log(&format!("key \"{name}\" not understood; using I"));
            0x49
        }
    };
    OPEN_VK.store(vk, Ordering::Relaxed);
    TAKE_EQUIP.store(ctx.bool("equipment_screen"), Ordering::Relaxed);
    TAKE_REVIEW.store(ctx.bool("review_screen"), Ordering::Relaxed);
    TAKE_WORKSHOP.store(ctx.bool("workshop_screen"), Ordering::Relaxed);
    STATS_ON.store(
        ctx.settings()
            .get("stats")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        Ordering::Relaxed,
    );
    KEY_VK_VA.store(ctx.va(KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(KEY_LPARAM), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
    pages::ON.store(ctx.bool("pages"), Ordering::Relaxed);
    pages::WEIGHT.store(ctx.bool("page_weight"), Ordering::Relaxed);
    #[cfg(target_arch = "x86")]
    {
        drop::CONFIRM.store(ctx.bool("drop_confirm"), Ordering::Relaxed);
        drop::UNDO.store(ctx.bool("drop_undo"), Ordering::Relaxed);
        drop::THRESHOLD.store(
            ctx.int("drop_confirm_value")
                .unwrap_or(100)
                .clamp(0, 1_000_000) as u32,
            Ordering::Relaxed,
        );
    }
    REMEMBER.store(ctx.bool("remember"), Ordering::Relaxed);
    if ctx.bool("remember")
        && let Some(k) = keep_load()
    {
        LAST_SEL.store(k.sel, Ordering::Relaxed);
        if let Ok(mut l) = LAST.lock() {
            *l = Some(k);
        }
    }
    install(ctx)?;
    ctx.log(&format!(
        "character screen on key {}",
        name.trim().to_ascii_uppercase()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_lines_read_as_shown() {
        assert_eq!(
            game_line("[sub]  CANNOT USE  [itm]", "FLINT", "Longsword"),
            "FLINT CANNOT USE Longsword"
        );
    }

    #[test]
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["key"].as_str(), Some("I"));
        assert_eq!(t["equipment_screen"].as_bool(), Some(true));
        assert_eq!(t["review_screen"].as_bool(), Some(true));
        assert_eq!(t["workshop_screen"].as_bool(), Some(true));
        assert_eq!(t["remember"].as_bool(), Some(false));
        assert_eq!(t["page_weight"].as_bool(), Some(false));
        assert_eq!(grim_mod_guide::parse_key("I"), Some(0x49));
    }
}

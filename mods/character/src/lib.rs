//! character: the character screen (PLAN 2.84, user s88/s91).
//!
//! Press **I** while exploring (the setting `key`) and a screen of tabs opens over the picture: Equipment (the
//! figure with the ten places beside the party's 100 items), Stats, Skills, Spells, Conditions (and the
//! resistances), Party (everyone's worn gear) and Workshop. Items move by drag and drop or by click and click;
//! a right-click puts an item on or takes it off. Every move goes through the game's own routines (quick-equip's
//! [`grim_mod_quick_equip::api`]): its equip check, curses, the spell some items cast when put on, the hands, the
//! two-handed rule. Built like the guide's page: the key is taken in the exploring pass's key translation, the
//! screen runs its own message loop on the game's thread after the pass, and is laid on a copy of the game's
//! frame on its way to the window, so fit-screen scales it with the picture.

#![cfg_attr(not(target_arch = "x86"), allow(dead_code, unused_imports))]

pub mod ui;

use grim_runtime::addr::{
    EXPLORE_PASS, EXPLORE_PASS_PROLOGUE, EXPLORE_READY, KEY_LPARAM, KEY_TRANSLATE,
    KEY_TRANSLATE_PROLOGUE, KEY_VK, PARTY_PTR,
};
use grim_runtime::{ModCtx, ModDef, guard};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

const ID: &str = "character";

pub static MOD: ModDef = ModDef {
    id: "character",
    about: "The character screen: I while exploring opens equipment, stats, skills, conditions and the party's gear on one tabbed screen; drag items onto the figure.",
    enabled: true,
    defaults: "# The key that opens the character screen while exploring: a letter A..Z, a digit 0..9 or F1..F12.\n\
               # I is the game's own Inventory Workshop key; the screen's WORKSHOP tab opens the game's workshop.\n\
               # Escape (or the key again) closes it. The key is taken before key-map's, so don't list it there.\n\
               key = \"I\"",
    init,
};

const PARTY_COMBAT: usize = 0x4C10;
/// The Inventory Workshop (thiscall: the exploring screen, character to select; `ret 4`).
const WORKSHOP: u32 = 0x0059_7210;

static OPEN_VK: AtomicU32 = AtomicU32::new(0x49);
static KEY_VK_VA: AtomicUsize = AtomicUsize::new(0);
static KEY_LPARAM_VA: AtomicUsize = AtomicUsize::new(0);
static PARTY_VA: AtomicUsize = AtomicUsize::new(0);
static TRANSLATE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static EXPLORE_TRAMP: AtomicUsize = AtomicUsize::new(0);
static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static GAME: AtomicUsize = AtomicUsize::new(0);
static PENDING: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static PAGE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static FRAME: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LAST_FULL: Mutex<Option<[usize; 12]>> = Mutex::new(None);
static NOTED: AtomicU32 = AtomicU32::new(0);
static POINTER: Mutex<Option<grim_mod_guide::pointer::Sprite>> = Mutex::new(None);
static MOUSE: Mutex<(i32, i32)> = Mutex::new((i32::MAX, i32::MAX));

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
            Font::Title => 0,
            Font::Head => 1,
            Font::Body => 2,
            Font::Bold => 3,
            Font::Small => 4,
        }
    }

    pub struct Gdi {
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
        pub fn new() -> Option<Gdi> {
            // SAFETY: plain GDI calls; everything made here is freed in `drop`.
            unsafe {
                let dc = CreateCompatibleDC(0);
                if dc == 0 {
                    return None;
                }
                let bih = BitmapInfoHeader {
                    size: 40,
                    width: W,
                    height: -H,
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
            let (x0, y0) = (x.max(0), y.max(0));
            let (x1, y1) = ((x + w).min(W), (y + h).min(H));
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            let v = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
            // SAFETY: queued text lands first; then our section's rows inside the bounds checked above.
            unsafe {
                GdiFlush();
                for yy in y0..y1 {
                    let row = self.bits.add((yy * W) as usize);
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
                TextOutW(self.dc, x, y, w.as_ptr(), w.len() as i32);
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
            m.insert(key, sz.cx);
            sz.cx
        }

        fn line_h(&self, f: Font) -> i32 {
            self.heights[slot(f)]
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

// ---- the model, read from the game ----

#[cfg(target_arch = "x86")]
mod read {
    use super::ui::{Member, Model, Names, Row, Thing};
    use grim_mod_info::snap::{Snap, read::snap};
    use grim_mod_quick_equip::api;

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

    fn thing(screen: usize, sel: usize, t: api::Thing) -> Option<Thing> {
        if t.id == 0 {
            return None;
        }
        let d = api::definition(t.id);
        let mut detail = Vec::new();
        let mut place = 0;
        if let Some(d) = d {
            place = d.location;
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
        Some(Thing {
            id: t.id,
            name: api::label(screen, t.id),
            quantity: t.quantity,
            charges: t.charges,
            place,
            wearable: place != 0 && api::may_wear(sel, t.id),
            detail: detail.join(" · "),
        })
    }

    /// "ROBIN HOOD" -> "Robin Hood" (the records hold names in capitals).
    fn display_name(n: &str) -> String {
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
        m.worn = (0..=10u8)
            .map(|p| {
                if p == 0 {
                    None
                } else {
                    thing(
                        screen,
                        sel,
                        api::Thing {
                            id: api::worn_at(sel, p),
                            ..Default::default()
                        },
                    )
                }
            })
            .collect();
        m.store = (0..api::SLOTS)
            .map(|i| thing(screen, sel, api::store(i)))
            .collect();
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

/// What to do once the screen is closed.
enum After {
    Nothing,
    Workshop(usize),
}

/// The character the screen opens on: the one last shown, else the first in the party.
static LAST_SEL: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "x86")]
fn run(game: usize) -> After {
    use grim_mod_guide::pointer;
    use grim_mod_quick_equip::api;
    use ui::{Action, State};
    use win::*;

    if !api::ready() {
        return After::Nothing;
    }
    let Some(mut g) = gdi::Gdi::new() else {
        note_once(1, "fonts could not be set up; screen not opened");
        return After::Nothing;
    };
    let names = read::names();
    let mut sel = LAST_SEL.load(Ordering::Relaxed);
    let mut model = read::model(game, sel, &names);
    sel = model.sel;
    let mut st = State::default();
    let mut hits = ui::Hits::default();
    let render = |m: &ui::Model, st: &State, hits: &mut ui::Hits, g: &mut gdi::Gdi| {
        let Some(pal) = palette() else { return };
        let t0 = std::time::Instant::now();
        *hits = ui::paint(g, m, st);
        let px = g.to_palette(&pal);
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
    render(&model, &st, &mut hits, &mut g);
    let (sprite, old_shape) = pointer::game::normal_pointer();
    let sprite = sprite.unwrap_or_else(|| pointer::arrow(0, 255));
    let mut mouse = pointer::game::pos();
    if let Ok(mut p) = POINTER.lock() {
        *p = Some(sprite);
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
            match msg.message {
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
                    if let Some(a) = st.key(&model, vk as u32, down(0x10)) {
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
                    // The open key's character from the game's pump, and any other: nothing to type here.
                    first_key = false;
                }
                WM_MOUSEMOVE => {
                    mouse = pos(msg.lparam);
                    moved = true;
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    mouse = pos(msg.lparam);
                    moved = true;
                    st.left_down(hits.at(mouse.0, mouse.1));
                }
                WM_LBUTTONUP => {
                    mouse = pos(msg.lparam);
                    moved = true;
                    if let Some(a) = st.left_up(&model, hits.at(mouse.0, mouse.1)) {
                        act.push(a);
                    }
                    changed = true;
                }
                WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                    mouse = pos(msg.lparam);
                    moved = true;
                    if let Some(a) = st.right(&model, hits.at(mouse.0, mouse.1)) {
                        act.push(a);
                    }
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
            let r = match a {
                Action::Close => break 'outer,
                Action::OpenWorkshop => {
                    after = After::Workshop(sel);
                    break 'outer;
                }
                Action::Select(ch) => {
                    sel = ch;
                    st.message.clear();
                    Ok(String::new())
                }
                Action::PutOn { slot } => api::put_on(game, sel, slot),
                Action::TakeOff { place, to } => api::take_off_to(game, sel, place, to),
                Action::Swap(a, b) => {
                    api::swap_store(a, b);
                    Ok(String::new())
                }
            };
            st.message = match r {
                Ok(s) | Err(s) => s,
            };
            model = read::model(game, sel, &names);
            sel = model.sel;
            changed = true;
        }
        if moved {
            if let Ok(mut m) = MOUSE.lock() {
                *m = mouse;
            }
            let h = hits.at(mouse.0, mouse.1);
            let h = h.filter(|h| matches!(h, ui::Hit::Cell(_) | ui::Hit::Place(_)));
            if h != st.hover {
                st.hover = h;
                changed = true;
            }
        }
        if changed {
            render(&model, &st, &mut hits, &mut g);
            redraw();
        } else if moved {
            redraw();
        }
        // SAFETY: waits for the next message or 250 ms.
        unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 250, QS_ALLINPUT) };
    }
    LAST_SEL.store(sel, Ordering::Relaxed);
    OPEN.store(false, Ordering::Relaxed);
    if let Ok(mut p) = POINTER.lock() {
        *p = None;
    }
    redraw();
    if let Some(old) = old_shape {
        pointer::game::set_shape(old);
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

#[cfg(not(target_arch = "x86"))]
fn run(_: usize) -> After {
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
    // SAFETY: a byte of the game object the pass just used.
    if PENDING.swap(false, Ordering::Relaxed) && unsafe { *game.add(EXPLORE_READY) } == 1 {
        let after = guard::call_or(ID, || run(game as usize), || After::Nothing);
        OPEN.store(false, Ordering::Relaxed);
        if let After::Workshop(ch) = after {
            type WsFn = unsafe extern "thiscall" fn(usize, u32);
            // SAFETY: the game's Inventory Workshop on the exploring screen, as its icon and key open it.
            unsafe {
                let ws: WsFn = std::mem::transmute(grim_runtime::va(WORKSHOP));
                ws(game as usize, ch as u32);
            }
        }
    }
    r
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
    KEY_VK_VA.store(ctx.va(KEY_VK), Ordering::Relaxed);
    KEY_LPARAM_VA.store(ctx.va(KEY_LPARAM), Ordering::Relaxed);
    PARTY_VA.store(ctx.va(PARTY_PTR), Ordering::Relaxed);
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
    fn defaults_parse() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        assert_eq!(t["key"].as_str(), Some("I"));
        assert_eq!(grim_mod_guide::parse_key("I"), Some(0x49));
    }
}

//! Letters the game's fonts lack, drawn at Fastgraph/Fonts' print (docs/re/text-drawing.md).
//!
//! Fastgraph/Fonts keeps its state in globals: the text cursor (x 0x6B6E18, y 0x6B6E24: the top of the line; the
//! print adds the font's cell height and draws each glyph with its lower-left corner there), the selected font
//! (handle 0x6B603A, cell height 0x6B6032, extra spacing 0x6B6036, underline offset 0x6B6042), the justification
//! (bytes 0x6B6046 horizontal, 0x6B6047 vertical, −1 = none), the clip rectangle 0x6B6E48..0x6B6E54 and the
//! buffer's size 0x6B6E1C × 0x6B6E28. A glyph is a one-bit bitmap drawn by 0x626F9C (cdecl: bits, bytes a row,
//! rows), which clips and writes the current colour into the active virtual buffer.
//!
//! The hooks print a string themselves when it holds a byte outside ASCII, and by default every string in a game
//! font of cell 10 or more once the language's text has such letters (`own_font`, [`own_font`]; item 2.118): the
//! same cursor, justification, spacing, clipping, underline and colour escapes as the original, the letters from
//! GDI. Width 0x623490 and height 0x6230F8 answer for such strings the same way, so the game's own layout (the
//! message pane wraps by width) fits them. Each letter is rendered once per cell height (no anti-aliasing: the
//! game's picture is 8-bit) and kept, so a string's width is the sum of its letters' and a line printed in pieces
//! (keyword highlighting) lines up.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use grim_runtime::{ModCtx, guard};

use crate::glyphs::{
    Key, OWN_ALL, OWN_LINE, OWN_NEEDED, Piece, TINY_CELL, Tok, block_face, fit_box, justify,
    needs_own_font, ornaments, own_font, pieces, starts_rtl, tokens,
};

// ---- addresses (build 4388404, preferred base 0x400000) ----

/// Print 0x622E1C (cdecl: string, length; draws unclipped, to the whole buffer).
const PRINT: u32 = 0x0062_2E1C;
/// Clipped print 0x623504 (cdecl: string, length).
const PRINT_CLIP: u32 = 0x0062_3504;
const PRINT_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x0C];
/// Width 0x623490 (cdecl: string, length → pixels).
const WIDTH: u32 = 0x0062_3490;
/// Height 0x6230F8 (cdecl: string, length → the tallest glyph).
const HEIGHT: u32 = 0x0062_30F8;
const MEASURE_OLD: [u8; 5] = [0x55, 0x8B, 0xEC, 0x57, 0x56];
/// Picture-font text 0x4E2220 (cdecl: string, x, y, font, mode: −1 the picture's colours, else one colour for
/// all letters, as for a shadow): gkernel's second text routine, for the titles,
/// buttons and lists drawn in letters cut from a picture (one cell per letter, upper case only; a letter outside
/// the font's range is drawn as a space).
const PICTURE_TEXT: u32 = 0x004E_2220;
const PICTURE_TEXT_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x68];
/// The picture fonts: a pointer to records of 0x22 bytes (+0 the picture's virtual buffer, +4 first letter,
/// +5 last letter, +0xE cell width, +0x12 cell height, +0x1A cells a row, +0x1E advance).
const PICTURE_FONTS: u32 = 0x006C_3A54;
/// Fastgraph's virtual buffers by handle h: pixels `[0x6B9928 + 4h]`, row bytes `[+0x1000]`, rows `[+0x800]`
/// (bottom-up).
const VB_PIXELS: u32 = 0x006B_9928;
/// The game's palette, 256 × (r, g, b), as it sets it with 0x625FE4 [?].
const PALETTE: u32 = 0x006C_3700;
/// One-bit bitmap at the cursor 0x626F9C (cdecl: bits, bytes a row, rows).
const DRAW_MAP: u32 = 0x0062_6F9C;
const DRAW_MAP_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x1C];
/// Colour 0x623994 (cdecl: colour value).
const SET_COLOUR: u32 = 0x0062_3994;
const SET_COLOUR_OLD: [u8; 6] = [0x55, 0x8B, 0xEC, 0x8B, 0x45, 0x08];
/// Filled rectangle 0x627C28 (cdecl: left, right, top, bottom), the print's underline.
const RECT: u32 = 0x0062_7C28;
const RECT_OLD: [u8; 7] = [0x55, 0x8B, 0xEC, 0x53, 0x8B, 0x45, 0x08];
/// FTopicBox (topicbox.cpp): set text 0x6145C0 (thiscall: box; stack: the text; `ret 4`), which wraps it to the
/// box's width into the line list, and draw 0x6147B0 (thiscall: box), which prints the lines unwrapped.
const BOX_TEXT: u32 = 0x0061_45C0;
const BOX_DRAW: u32 = 0x0061_47B0;
const BOX_OLD: [u8; 5] = [0x55, 0x8B, 0xEC, 0x6A, 0xFF];
/// The spell window's description box (0x60B2C4), the one we size: width, height and font (0, the tiny one).
const SPELL_BOX: [i32; 3] = [0xE0, 0xC8, 0];
/// Box fields: width, height, font, number of wrapped lines, space between lines, inner margin.
const BOX_WIDTH: usize = 0x24;
const BOX_FONT: usize = 0xB5;
const BOX_HEIGHT: usize = 0x28;
const BOX_LINES: usize = 0x9D;
const BOX_LEADING: usize = 0xBD;
const BOX_MARGIN: usize = 0xD1;
/// The space between lines in a box we sized.
const FIT_LEADING: i32 = 1;

const CUR_X: u32 = 0x006B_6E18;
const CUR_Y: u32 = 0x006B_6E24;
const BUF_W: u32 = 0x006B_6E1C;
const BUF_H: u32 = 0x006B_6E28;
const CLIP: u32 = 0x006B_6E48;
const FONT: u32 = 0x006B_603A;
/// The selected font's descent: the print draws each glyph's bottom row this far under the cursor's y.
const DESCENT: u32 = 0x006B_6032;
/// The selected font's glyph data (+0 advance widths, +0x60 heights, +0xC0 glyphs; a 256-glyph font, type bit
/// 0x8000 at 0x6B603E: +0x100 heights, +0x200 glyphs).
const FONT_DATA: u32 = 0x006B_602E;
const FONT_TYPE: u32 = 0x006B_603E;
const SPACING: u32 = 0x006B_6036;
const UNDERLINE: u32 = 0x006B_6042;
const JUSTIFY: u32 = 0x006B_6046;
const BITS: u32 = 0x006B_6DF0;
const COLOURS: u32 = 0x006B_7080;

/// The cell height letters are measured at when the text is loaded (re-wrapping happens before any font is known).
pub const MEASURE_H: i32 = 16;
/// Right-to-left runs kept rendered before the store is emptied.
const RUNS_KEPT: usize = 512;

static ORIG_PRINT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PRINT_CLIP: AtomicUsize = AtomicUsize::new(0);
static ORIG_WIDTH: AtomicUsize = AtomicUsize::new(0);
static ORIG_HEIGHT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PICTURE: AtomicUsize = AtomicUsize::new(0);
static VA_PFONTS: AtomicUsize = AtomicUsize::new(0);
static VA_VB: AtomicUsize = AtomicUsize::new(0);
static VA_PALETTE: AtomicUsize = AtomicUsize::new(0);
static VA: [AtomicUsize; 18] = [const { AtomicUsize::new(0) }; 18];
static TRACE: AtomicBool = AtomicBool::new(false);
/// `own_font`: [`OWN_LINE`], [`OWN_NEEDED`] or [`OWN_ALL`].
static MODE: AtomicU8 = AtomicU8::new(OWN_NEEDED);
static STATE: Mutex<Option<State>> = Mutex::new(None);
static FONT_NAME: Mutex<String> = Mutex::new(String::new());
/// Letter size in percent of the game font's tallest glyph.
static SIZE: AtomicUsize = AtomicUsize::new(100);
/// The letter height for the tiny game font while a text box we fitted ([`box_text_detour`]) is wrapped or drawn;
/// 0: none.
static BOX_H: AtomicUsize = AtomicUsize::new(0);
/// Set when a string in the tiny font holds letters it lacks.
static TINY_FOREIGN: AtomicBool = AtomicBool::new(false);
static ORIG_BOX_TEXT: AtomicUsize = AtomicUsize::new(0);
static ORIG_BOX_DRAW: AtomicUsize = AtomicUsize::new(0);
/// The text boxes whose letters we sized.
static BOXES: Mutex<Vec<Fitted>> = Mutex::new(Vec::new());
/// Bold: 0 off, 1 on, 2 as heavy as the game's font.
static BOLD: AtomicUsize = AtomicUsize::new(2);

/// How a letter is rendered: GDI cell height and weight.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Style {
    h: i32,
    bold: bool,
}

#[derive(Clone, Copy)]
enum V {
    DrawMap,
    SetColour,
    Rect,
    CurX,
    CurY,
    BufW,
    BufH,
    Clip,
    Font,
    Descent,
    FontData,
    FontType,
    Spacing,
    Underline,
    Justify,
    Bits,
    Colours,
}

fn va(v: V) -> usize {
    VA[v as usize].load(Ordering::Relaxed)
}

unsafe fn rd32(v: V) -> i32 {
    // SAFETY: a Fastgraph global (dword) of the running game.
    unsafe { *(va(v) as *const i32) }
}

unsafe fn wr32(v: V, x: i32) {
    // SAFETY: as rd32.
    unsafe { *(va(v) as *mut i32) = x }
}

/// A letter as drawn: a one-bit bitmap in Fastgraph's layout, placed `ox` from the pen.
struct Glyph {
    adv: i32,
    /// Rows of the bitmap below the baseline (the bitmap's bottom row is this far under it).
    below: i32,
    ox: i32,
    bpr: i32,
    rows: i32,
    bits: Vec<u8>,
}

mod gdi {
    #[repr(C)]
    pub struct BitmapInfoHeader {
        pub size: u32,
        pub width: i32,
        pub height: i32,
        pub planes: u16,
        pub bit_count: u16,
        pub compression: u32,
        pub size_image: u32,
        pub xppm: i32,
        pub yppm: i32,
        pub clr_used: u32,
        pub clr_important: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct Size {
        pub cx: i32,
        pub cy: i32,
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        pub fn CreateCompatibleDC(dc: isize) -> isize;
        pub fn CreateDIBSection(
            dc: isize,
            bmi: *const BitmapInfoHeader,
            usage: u32,
            bits: *mut *mut u8,
            section: isize,
            offset: u32,
        ) -> isize;
        pub fn SelectObject(dc: isize, obj: isize) -> isize;
        pub fn DeleteObject(obj: isize) -> i32;
        pub fn CreateFontW(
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
        pub fn SetTextColor(dc: isize, c: u32) -> u32;
        pub fn SetBkMode(dc: isize, mode: i32) -> i32;
        pub fn TextOutW(dc: isize, x: i32, y: i32, s: *const u16, n: i32) -> i32;
        pub fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, size: *mut Size) -> i32;
        pub fn GetGlyphIndicesW(dc: isize, s: *const u16, n: i32, out: *mut u16, fl: u32) -> u32;
        pub fn GdiFlush() -> i32;
        pub fn GetTextMetricsW(dc: isize, tm: *mut i32) -> i32;
    }
    pub const NONANTIALIASED_QUALITY: u32 = 3;
    pub const DEFAULT_CHARSET: u32 = 1;
    pub const GGI_MARK_NONEXISTING_GLYPHS: u32 = 1;
}

/// Uniscribe (usp10.dll, loaded when a right-to-left string is first drawn): orders and joins a run as a whole
/// (bidirectional text, Arabic joining), with its own font fallback.
mod usp {
    use std::sync::OnceLock;

    type Analyse = unsafe extern "system" fn(
        isize,
        *const u16,
        i32,
        i32,
        i32,
        u32,
        i32,
        *const u8,
        *const u16,
        *const i32,
        *const u8,
        *const u8,
        *mut isize,
    ) -> i32;
    type Out = unsafe extern "system" fn(isize, i32, i32, u32, *const u8, i32, i32, i32) -> i32;
    type Size = unsafe extern "system" fn(isize) -> *const [i32; 2];
    type Free = unsafe extern "system" fn(*mut isize) -> i32;

    pub struct Usp {
        analyse: Analyse,
        out: Out,
        size: Size,
        free: Free,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> isize;
        fn GetProcAddress(m: isize, name: *const u8) -> usize;
    }

    const SSA_FALLBACK: u32 = 0x20;
    const SSA_GLYPHS: u32 = 0x80;

    fn get() -> Option<&'static Usp> {
        static U: OnceLock<Option<Usp>> = OnceLock::new();
        U.get_or_init(|| {
            // SAFETY: loading a system DLL on the game thread (not under the loader lock), then its exports by
            // name with the documented signatures.
            unsafe {
                let name: Vec<u16> = "usp10.dll".encode_utf16().chain(Some(0)).collect();
                let m = LoadLibraryW(name.as_ptr());
                if m == 0 {
                    return None;
                }
                let f = |n: &[u8]| {
                    let a = GetProcAddress(m, n.as_ptr());
                    (a != 0).then_some(a)
                };
                Some(Usp {
                    analyse: std::mem::transmute::<usize, Analyse>(f(b"ScriptStringAnalyse\0")?),
                    out: std::mem::transmute::<usize, Out>(f(b"ScriptStringOut\0")?),
                    size: std::mem::transmute::<usize, Size>(f(b"ScriptString_pSize\0")?),
                    free: std::mem::transmute::<usize, Free>(f(b"ScriptStringFree\0")?),
                })
            }
        })
        .as_ref()
    }

    /// Draws `s` at (x, y) on `dc` (its font selected) laid out by Uniscribe, right-to-left as a paragraph when
    /// `rtl`. Returns the width, or `None` (no Uniscribe, or it failed: nothing drawn) . `draw` false: width only.
    pub fn run(dc: isize, s: &[u16], x: i32, y: i32, rtl: bool, draw: bool) -> Option<i32> {
        let u = get()?;
        if s.is_empty() {
            return Some(0);
        }
        // SCRIPT_STATE: uBidiLevel in the low 5 bits.
        let state: u16 = rtl as u16;
        let mut ssa: isize = 0;
        // SAFETY: as documented: the string and state outlive the call; the analysis is freed below.
        unsafe {
            let hr = (u.analyse)(
                dc,
                s.as_ptr(),
                s.len() as i32,
                (s.len() * 3 / 2 + 16) as i32,
                -1,
                SSA_GLYPHS | SSA_FALLBACK,
                0,
                std::ptr::null(),
                &state,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                &mut ssa,
            );
            if hr < 0 || ssa == 0 {
                return None;
            }
            let p = (u.size)(ssa);
            let w = if p.is_null() { 0 } else { (*p)[0] };
            if draw {
                (u.out)(ssa, x, y, 0, std::ptr::null(), 0, 0, 0);
            }
            (u.free)(&mut ssa);
            Some(w)
        }
    }
}

/// Faces tried after the chosen one, for scripts it lacks (all present in Windows; Proton's prefix has Tahoma,
/// Arial, Microsoft YaHei, MS Gothic, Malgun Gothic, Nirmala UI and SimSun).
const FALLBACKS: &[&str] = &[
    "Georgia",
    "Tahoma",
    "Arial",
    "Segoe UI",
    "Nirmala UI",
    "Microsoft YaHei",
    "MS Gothic",
    "Malgun Gothic",
    "SimSun",
];
/// The fallbacks made for East Asian scripts: their Latin, Cyrillic and punctuation are full-width or
/// monospaced, so they are taken for other scripts only where no other face has any of the block.
const CJK_FACES: &[&str] = &["Microsoft YaHei", "MS Gothic", "Malgun Gothic", "SimSun"];

struct State {
    dc: isize,
    faces: Vec<Vec<u16>>,
    /// Per face: one of [`CJK_FACES`].
    cjk: Vec<bool>,
    fonts: HashMap<(usize, Style), isize>,
    /// Bold or not, per game font handle (the `auto` guess).
    heavy: HashMap<i32, bool>,
    /// The face for each 128-letter block, and for single letters the block's face lacks.
    face_of_block: HashMap<u32, usize>,
    face_of: HashMap<char, usize>,
    dib: isize,
    bits: *mut u8,
    dib_w: i32,
    dib_h: i32,
    glyphs: HashMap<(Key, Style), Glyph>,
    /// Runs kept (right-to-left strings), emptied when it grows past `RUNS_KEPT`.
    runs: usize,
}

// SAFETY: the GDI handles and the DIB's pixels are used only under the STATE lock.
unsafe impl Send for State {}

impl State {
    fn new(font: &str) -> Option<State> {
        // SAFETY: plain GDI call.
        let dc = unsafe { gdi::CreateCompatibleDC(0) };
        if dc == 0 {
            return None;
        }
        let mut faces: Vec<Vec<u16>> = Vec::new();
        let mut cjk = Vec::new();
        for f in std::iter::once(font).chain(FALLBACKS.iter().copied()) {
            let w: Vec<u16> = f.encode_utf16().chain(Some(0)).collect();
            if !f.is_empty() && !faces.contains(&w) {
                faces.push(w);
                cjk.push(CJK_FACES.iter().any(|c| c.eq_ignore_ascii_case(f)));
            }
        }
        Some(State {
            dc,
            faces,
            cjk,
            fonts: HashMap::new(),
            heavy: HashMap::new(),
            face_of_block: HashMap::new(),
            face_of: HashMap::new(),
            dib: 0,
            bits: std::ptr::null_mut(),
            dib_w: 0,
            dib_h: 0,
            glyphs: HashMap::new(),
            runs: 0,
        })
    }

    fn font(&mut self, face: usize, st: Style) -> isize {
        if let Some(&f) = self.fonts.get(&(face, st)) {
            return f;
        }
        // SAFETY: the face name is NUL-terminated; the font is kept for the session.
        let f = unsafe {
            gdi::CreateFontW(
                st.h,
                0,
                0,
                0,
                if st.bold { 700 } else { 400 },
                0,
                0,
                0,
                gdi::DEFAULT_CHARSET,
                0,
                0,
                gdi::NONANTIALIASED_QUALITY,
                0,
                self.faces[face].as_ptr(),
            )
        };
        self.fonts.insert((face, st), f);
        f
    }

    /// Which of the code points in `cps` face `i` has.
    fn has(&mut self, i: usize, st: Style, cps: &[u16]) -> Vec<bool> {
        let f = self.font(i, st);
        let mut idx = vec![0u16; cps.len()];
        // SAFETY: our DC and font; as many indices out as letters in.
        let ok = unsafe {
            gdi::SelectObject(self.dc, f);
            gdi::GetGlyphIndicesW(
                self.dc,
                cps.as_ptr(),
                cps.len() as i32,
                idx.as_mut_ptr(),
                gdi::GGI_MARK_NONEXISTING_GLYPHS,
            )
        };
        idx.iter().map(|&g| ok != u32::MAX && g != 0xFFFF).collect()
    }

    /// The face for `c`: one face per block of 128 letters ([`block_face`]: a script isn't drawn in a mix of
    /// faces), and for a letter that face lacks, the first face that has it (the chosen one if none has: GDI
    /// then draws its box).
    fn face_for(&mut self, c: char, st: Style) -> usize {
        if let Some(&f) = self.face_of.get(&c) {
            return f;
        }
        let mut u = [0u16; 2];
        let s = c.encode_utf16(&mut u);
        let mut pick = 0;
        if s.len() == 1 {
            let block = c as u32 >> 7;
            let bf = match self.face_of_block.get(&block) {
                Some(&f) => f,
                None => {
                    let cps: Vec<u16> = (block << 7..(block + 1) << 7).map(|x| x as u16).collect();
                    let counts: Vec<usize> = (0..self.faces.len())
                        .map(|i| self.has(i, st, &cps).iter().filter(|&&b| b).count())
                        .collect();
                    let f = block_face(&counts, &self.cjk);
                    self.face_of_block.insert(block, f);
                    f
                }
            };
            pick = bf;
            if !self.has(bf, st, s)[0] {
                for i in 0..self.faces.len() {
                    if self.has(i, st, s)[0] {
                        pick = i;
                        break;
                    }
                }
            }
        }
        self.face_of.insert(c, pick);
        pick
    }

    fn surface(&mut self, w: i32, h: i32) -> bool {
        if w <= self.dib_w && h <= self.dib_h && self.dib != 0 {
            return true;
        }
        let (w, h) = (w.max(self.dib_w).max(64), h.max(self.dib_h).max(32));
        let bih = gdi::BitmapInfoHeader {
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
        // SAFETY: plain GDI calls on our DC; the old bitmap is deleted once deselected.
        unsafe {
            let bmp = gdi::CreateDIBSection(self.dc, &bih, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                return false;
            }
            gdi::SelectObject(self.dc, bmp);
            if self.dib != 0 {
                gdi::DeleteObject(self.dib);
            }
            self.dib = bmp;
        }
        self.bits = bits;
        self.dib_w = w;
        self.dib_h = h;
        true
    }

    fn render(&mut self, key: &Key, st: Style) -> Glyph {
        let h = st.h;
        let empty = |adv| Glyph {
            adv,
            below: 0,
            ox: 0,
            bpr: 0,
            rows: 0,
            bits: Vec::new(),
        };
        let (s, lead): (Vec<u16>, char) = match key {
            Key::Char(c) => (c.encode_utf16(&mut [0; 2]).to_vec(), *c),
            Key::Run(r) => (
                r.encode_utf16().collect(),
                r.chars().find(|c| !c.is_ascii()).unwrap_or(' '),
            ),
        };
        let face = self.face_for(lead, st);
        let font = self.font(face, st);
        let mut sz = gdi::Size::default();
        let mut tm = [0i32; 16];
        // SAFETY: our DC and font; the UTF-16 buffer outlives the call; TEXTMETRICW fits in 64 bytes.
        unsafe {
            gdi::SelectObject(self.dc, font);
            gdi::GetTextExtentPoint32W(self.dc, s.as_ptr(), s.len() as i32, &mut sz);
            if let Key::Run(r) = key
                && let Some(w) = usp::run(self.dc, &s, 0, 0, starts_rtl(r), false)
            {
                sz.cx = w;
            }
            gdi::GetTextMetricsW(self.dc, tm.as_mut_ptr());
        }
        let below = (tm[0] - tm[1]).max(0);
        let adv = sz.cx.max(0);
        if *key == Key::Char(' ') || h <= 0 {
            return empty(adv);
        }
        let pad = h;
        let w = adv + 2 * pad;
        if !self.surface(w, h) {
            return empty(adv);
        }
        let stride = self.dib_w as usize * 4;
        // SAFETY: the DIB holds dib_w × dib_h 32-bit pixels; GDI is flushed before the pixels are read.
        let px = unsafe {
            std::ptr::write_bytes(self.bits, 0, stride * self.dib_h as usize);
            gdi::SelectObject(self.dc, font);
            gdi::SetBkMode(self.dc, 1);
            gdi::SetTextColor(self.dc, 0x00FF_FFFF);
            let laid = match key {
                Key::Run(r) => usp::run(self.dc, &s, pad, 0, starts_rtl(r), true).is_some(),
                Key::Char(_) => false,
            };
            if !laid {
                gdi::TextOutW(self.dc, pad, 0, s.as_ptr(), s.len() as i32);
            }
            gdi::GdiFlush();
            std::slice::from_raw_parts(self.bits, stride * self.dib_h as usize)
        };
        let on = |x: i32, y: i32| px[y as usize * stride + x as usize * 4 + 1] > 0x7F;
        let (mut x0, mut x1) = (i32::MAX, -1);
        for y in 0..h {
            for x in 0..w {
                if on(x, y) {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                }
            }
        }
        if x1 < 0 {
            return empty(adv);
        }
        let gw = x1 - x0 + 1;
        let bpr = (gw + 7) / 8;
        let mut bits = vec![0u8; (bpr * h) as usize];
        // Fastgraph's bitmaps run from the bottom row up.
        for r in 0..h {
            let y = h - 1 - r;
            for x in 0..gw {
                if on(x0 + x, y) {
                    bits[(r * bpr + x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
        }
        Glyph {
            adv,
            below,
            ox: x0 - pad,
            bpr,
            rows: h,
            bits,
        }
    }

    fn glyph(&mut self, key: &Key, st: Style) -> &Glyph {
        let k = (key.clone(), st);
        if !self.glyphs.contains_key(&k) {
            if let Key::Run(_) = key {
                self.runs += 1;
                if self.runs > RUNS_KEPT {
                    self.glyphs.retain(|(k, _), _| matches!(k, Key::Char(_)));
                    self.runs = 1;
                }
            }
            let g = self.render(key, st);
            self.glyphs.insert(k.clone(), g);
        }
        &self.glyphs[&k]
    }

    /// The style for the selected game font.
    fn style(&mut self) -> Style {
        // SAFETY: Fastgraph's globals of the selected font.
        let (cell, handle, fitted) = unsafe { (cell(), rd32(V::Font), box_height(game_cell())) };
        // A fitted box's height already counts `size`.
        let h = fitted.unwrap_or((cell * SIZE.load(Ordering::Relaxed) as i32 + 50) / 100);
        let bold = match BOLD.load(Ordering::Relaxed) {
            0 => false,
            1 => true,
            // SAFETY: as above.
            _ => *self
                .heavy
                .entry(handle)
                .or_insert_with(|| unsafe { heavy() }),
        };
        Style { h: h.max(1), bold }
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut g = STATE.try_lock().ok()?;
    if g.is_none() {
        let name = FONT_NAME.lock().map(|n| n.clone()).unwrap_or_default();
        *g = Some(State::new(&name)?);
    }
    g.as_mut().map(f)
}

/// Width of `s` in our letters at the loading cell height (used to wrap messages when an entry is loaded).
pub fn measure(s: &str) -> u32 {
    with_state(|st| {
        s.chars()
            .map(|c| {
                let style = Style {
                    h: MEASURE_H,
                    bold: BOLD.load(Ordering::Relaxed) != 0,
                };
                st.glyph(&Key::Char(c), style).adv.max(0) as u32
            })
            .sum()
    })
    .unwrap_or_else(|| grim_text::wrap::columns(s) * 8)
}

/// The letter height for a game font of cell `cell` in the text box being wrapped or drawn, if we sized it.
fn box_height(cell: i32) -> Option<i32> {
    let h = BOX_H.load(Ordering::Relaxed) as i32;
    (h > 0 && cell < TINY_CELL).then_some(h)
}

/// The cell our letters stand in: the selected font's, or the one chosen for the box ([`box_height`]).
unsafe fn cell() -> i32 {
    // SAFETY: as `game_cell`.
    let c = unsafe { game_cell() };
    box_height(c).unwrap_or(c)
}

/// The selected font's tallest glyph: the height our letters are rendered at.
unsafe fn game_cell() -> i32 {
    // SAFETY: the selected font's data, as the print reads it.
    unsafe {
        let data = rd32(V::FontData) as usize;
        if data == 0 {
            return 0;
        }
        let wide = rd32(V::FontType) & 0x8000 != 0;
        let (at, n) = if wide { (0x100, 256) } else { (0x60, 96) };
        (0..n)
            .map(|i| *((data + at + i) as *const u8) as i32)
            .max()
            .unwrap_or(0)
    }
}

/// Whether the selected game font is a heavy one: its `l` has strokes two pixels wide or more on average.
unsafe fn heavy() -> bool {
    // SAFETY: the selected font's data, laid out as the print reads it.
    unsafe {
        let data = rd32(V::FontData) as usize;
        if data == 0 {
            return false;
        }
        let wide = rd32(V::FontType) & 0x8000 != 0;
        let slot = (rd32(V::FontType) & 0x7FFF) as usize;
        let (heights, glyphs, i) = if wide {
            (0x100, 0x200, b'l' as usize)
        } else {
            (0x60, 0xC0, (b'l' - 0x20) as usize)
        };
        let adv = *((data + i) as *const u8) as usize;
        let h = *((data + heights + i) as *const u8) as usize;
        let bpr = adv.div_ceil(8);
        if bpr == 0 || h == 0 || bpr * h > slot {
            return false;
        }
        let g = std::slice::from_raw_parts((data + glyphs + i * slot) as *const u8, bpr * h);
        let (mut on, mut runs) = (0, 0);
        for row in g.chunks(bpr) {
            let mut prev = false;
            for x in 0..adv {
                let b = row[x / 8] & (0x80 >> (x % 8)) != 0;
                on += b as usize;
                runs += (b && !prev) as usize;
                prev = b;
            }
        }
        runs > 0 && on * 10 >= runs * 18
    }
}

fn ours(s: *const u8, n: i32) -> Option<&'static [u8]> {
    if s.is_null() || n <= 0 {
        return None;
    }
    // SAFETY: the caller's string of n bytes.
    let b = unsafe { std::slice::from_raw_parts(s, n as usize) };
    // SAFETY: a Fastgraph global.
    if unsafe { rd32(V::Font) } == 0 {
        return None;
    }
    // SAFETY: the selected font's data. Its cell is read on each call (a scan of 96 bytes; a cache would have to
    // follow fonts the game loads into a freed handle).
    let cell = unsafe { game_cell() };
    if cell < TINY_CELL {
        if needs_own_font(b) {
            TINY_FOREIGN.store(true, Ordering::Relaxed);
        }
        if box_height(cell).is_some() {
            return Some(b);
        }
    }
    // SAFETY: as above.
    let orn = ornaments(cell, cell == 15 && unsafe { heavy() });
    own_font(
        MODE.load(Ordering::Relaxed),
        cell,
        orn,
        crate::load::has_letters(),
        b,
    )
    .then_some(b)
}

/// The colour value the print sets for escape colour `c` (as 0x622E1C converts it for the buffer's depth).
unsafe fn colour_value(c: u8) -> u32 {
    // SAFETY: Fastgraph globals: the depth byte and the colour table.
    unsafe {
        let bits = *(va(V::Bits) as *const i8);
        if bits <= 8 {
            c as u32
        } else if bits < 0x11 {
            *((va(V::Colours) + 2 * c as usize) as *const u16) as u32
        } else {
            (*((va(V::Colours) + 4 * c as usize) as *const u32)).swap_bytes()
        }
    }
}

type PrintFn = unsafe extern "C" fn(*const u8, i32) -> i32;
type MapFn = unsafe extern "C" fn(*const u8, i32, i32) -> i32;
type ColourFn = unsafe extern "C" fn(u32) -> i32;
type RectFn = unsafe extern "C" fn(i32, i32, i32, i32) -> i32;

unsafe fn print(b: &[u8], clipped: bool) -> Option<()> {
    with_state(|st| {
        // SAFETY: Fastgraph's globals and routines, on the game thread that prints.
        unsafe {
            let cell = cell();
            let style = st.style();
            let descent = rd32(V::Descent);
            let spacing = rd32(V::Spacing);
            let ps = pieces(&tokens(b, crate::load::page()));
            let mut width = 0;
            for p in &ps {
                if let Piece::Draw(k, n) = p {
                    width += st.glyph(k, style).adv + spacing * n;
                }
            }
            let (x0, y0) = (rd32(V::CurX), rd32(V::CurY));
            let jh = *(va(V::Justify) as *const i8);
            let jv = *((va(V::Justify) + 1) as *const i8);
            // As the print: the cursor's y is the baseline, the glyphs' bottom row `descent` under it.
            let (mut x, yb) = justify(x0, y0 + descent, jh, jv, width, cell, descent);
            let base = yb - descent;
            let clip = va(V::Clip) as *mut [i32; 4];
            let saved = *clip;
            if !clipped {
                *clip = [0, rd32(V::BufW) - 1, 0, rd32(V::BufH) - 1];
            }
            let map: MapFn = std::mem::transmute(va(V::DrawMap));
            let set_colour: ColourFn = std::mem::transmute(va(V::SetColour));
            let rect: RectFn = std::mem::transmute(va(V::Rect));
            let uy = base + rd32(V::Underline);
            let mut under: Option<i32> = None;
            for p in ps {
                match p {
                    Piece::Draw(k, n) => {
                        let g = st.glyph(&k, style);
                        if !g.bits.is_empty() {
                            wr32(V::CurX, x + g.ox);
                            wr32(V::CurY, base + g.below);
                            map(g.bits.as_ptr(), g.bpr, g.rows);
                        }
                        x += g.adv + spacing * n;
                    }
                    Piece::Esc(Tok::Char(_)) => {}
                    Piece::Esc(Tok::Underline) => match under.take() {
                        None => under = Some(x),
                        Some(from) => {
                            rect(from, x - spacing - 1, uy, uy);
                        }
                    },
                    Piece::Esc(Tok::Colour(c)) => {
                        set_colour(colour_value(c));
                    }
                }
            }
            wr32(V::CurX, x);
            wr32(V::CurY, y0);
            *clip = saved;
        }
    })
}

/// The exe's label `s` translated (`grim_text::exe`), if it is one.
fn label(s: *const u8, n: i32) -> Option<Vec<u8>> {
    if s.is_null() || n <= 0 {
        return None;
    }
    // SAFETY: the caller's string of n bytes.
    let b = unsafe { std::slice::from_raw_parts(s, n as usize) };
    crate::load::labels()?.get(b)
}

unsafe fn print_hook(s: *const u8, n: i32, orig: &AtomicUsize, clipped: bool) -> i32 {
    // SAFETY: the original's own arguments.
    unsafe {
        let f: PrintFn = std::mem::transmute(orig.load(Ordering::Relaxed));
        if let Some(t) = label(s, n) {
            return print_inner(t.as_ptr(), t.len() as i32, f, clipped);
        }
        print_inner(s, n, f, clipped)
    }
}

/// [`print_hook`] after the label check.
unsafe fn print_inner(s: *const u8, n: i32, f: PrintFn, clipped: bool) -> i32 {
    // SAFETY: the original's own arguments (or a translated label's).
    unsafe {
        if TRACE.load(Ordering::Relaxed) && !s.is_null() && n > 0 {
            let b = std::slice::from_raw_parts(s, n as usize);
            trace_print(b, clipped);
        }
        let Some(b) = ours(s, n) else {
            return f(s, n);
        };
        match guard::call(crate::MOD.id, || print(b, clipped)) {
            Some(Some(())) => 0,
            _ => f(s, n),
        }
    }
}

/// Trace (`GRIM_TRANSLATION_TRACE`): each game font with a string drawn in it, once per (font, string start).
unsafe fn trace_print(b: &[u8], clipped: bool) {
    static SEEN: Mutex<Vec<(i32, Vec<u8>)>> = Mutex::new(Vec::new());
    // SAFETY: Fastgraph globals, read on the game thread that prints.
    let (font, ty) = unsafe { (rd32(V::Font), rd32(V::FontType)) };
    let head = b[..b.len().min(16)].to_vec();
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.len() > 4000 || seen.iter().any(|(f, h)| *f == font && *h == head) {
        return;
    }
    seen.push((font, head));
    // SAFETY: the selected font's data.
    let (cell, heavy) = unsafe { (cell(), heavy()) };
    grim_runtime::log(&format!(
        "translation: trace font {font} type {ty:#x} cell {cell} heavy {heavy} clip {clipped} {:?}",
        String::from_utf8_lossy(&b[..b.len().min(40)])
    ));
}

unsafe extern "C" fn print_detour(s: *const u8, n: i32) -> i32 {
    // SAFETY: as the original.
    unsafe { print_hook(s, n, &ORIG_PRINT, false) }
}

unsafe extern "C" fn print_clip_detour(s: *const u8, n: i32) -> i32 {
    // SAFETY: as the original.
    unsafe { print_hook(s, n, &ORIG_PRINT_CLIP, true) }
}

unsafe extern "C" fn width_detour(s: *const u8, n: i32) -> i32 {
    // SAFETY: as the original.
    unsafe {
        let f: PrintFn = std::mem::transmute(ORIG_WIDTH.load(Ordering::Relaxed));
        if let Some(t) = label(s, n) {
            return width_inner(t.as_ptr(), t.len() as i32, f);
        }
        width_inner(s, n, f)
    }
}

/// [`width_detour`] after the label check.
unsafe fn width_inner(s: *const u8, n: i32, f: PrintFn) -> i32 {
    // SAFETY: the original's own arguments (or a translated label's).
    unsafe {
        let Some(b) = ours(s, n) else {
            return f(s, n);
        };
        let w = guard::call(crate::MOD.id, || {
            with_state(|st| {
                let style = st.style();
                let spacing = rd32(V::Spacing);
                pieces(&tokens(b, crate::load::page()))
                    .into_iter()
                    .filter_map(|p| match p {
                        Piece::Draw(k, n) => Some(st.glyph(&k, style).adv + spacing * n),
                        Piece::Esc(_) => None,
                    })
                    .sum::<i32>()
            })
        });
        match w {
            Some(Some(w)) => {
                if TRACE.load(Ordering::Relaxed) {
                    trace_width(b, w, f(s, n));
                }
                w
            }
            _ => f(s, n),
        }
    }
}

/// Trace (`GRIM_TRANSLATION_TRACE`): lines our font measures wider than the game's, once per line start.
fn trace_width(b: &[u8], ours: i32, game: i32) {
    static SEEN: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
    if b.len() < 12 || ours <= game {
        return;
    }
    let head = b[..b.len().min(24)].to_vec();
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.len() > 300 || seen.contains(&head) {
        return;
    }
    seen.push(head);
    grim_runtime::log(&format!(
        "translation: trace width ours {ours} game {game} ({}%) {:?}",
        ours * 100 / game.max(1),
        String::from_utf8_lossy(&b[..b.len().min(60)])
    ));
}

/// A text box whose letters we sized: its address, how many lines it held then, and the letter height.
#[derive(Clone, Copy)]
struct Fitted {
    this: usize,
    lines: i32,
    h: i32,
}

type BoxTextFn = unsafe extern "thiscall" fn(usize, usize) -> u64;
type BoxDrawFn = unsafe extern "thiscall" fn(usize) -> u64;

unsafe fn field(this: usize, off: usize) -> i32 {
    // SAFETY: a dword of the caller's live box (the class packs its fields).
    unsafe { ((this + off) as *const i32).read_unaligned() }
}

/// The spell window's description, printed in the tiny game font: at 5 pixels our letters can't be read, so the
/// text is wrapped again at the largest letter height that fits the box. By `own_font`'s rule, every description
/// once the language has letters the game's fonts lack, so one spell isn't tiny and the next large; with "line"
/// only a text that holds such letters. Any other box goes to the original.
unsafe extern "thiscall" fn box_text_detour(this: usize, text: usize) -> u64 {
    // SAFETY: the original's own arguments. It empties the line list first, so it can be called again.
    unsafe {
        let f: BoxTextFn = std::mem::transmute(ORIG_BOX_TEXT.load(Ordering::Relaxed));
        TINY_FOREIGN.store(false, Ordering::Relaxed);
        let mut r = f(this, text);
        if [BOX_WIDTH, BOX_HEIGHT, BOX_FONT].map(|o| field(this, o)) != SPELL_BOX {
            return r;
        }
        let ours = TINY_FOREIGN.load(Ordering::Relaxed)
            || (MODE.load(Ordering::Relaxed) != OWN_LINE && crate::load::has_letters());
        let mut fitted = None;
        if ours {
            // The draw takes 2 pixels and the margin off each side.
            let room = field(this, BOX_HEIGHT) - 2 * (2 + field(this, BOX_MARGIN).max(0));
            let h = fit_box(
                room,
                FIT_LEADING,
                SIZE.load(Ordering::Relaxed) as i32,
                |h| {
                    BOX_H.store(h as usize, Ordering::Relaxed);
                    r = f(this, text);
                    field(this, BOX_LINES)
                },
            );
            BOX_H.store(0, Ordering::Relaxed);
            fitted = Some(Fitted {
                this,
                lines: field(this, BOX_LINES),
                h,
            });
        }
        if let Ok(mut b) = BOXES.lock() {
            b.retain(|x| x.this != this);
            // Closed boxes are never reported; far fewer than this are open at once.
            if b.len() >= 32 {
                b.remove(0);
            }
            b.extend(fitted);
        }
        r
    }
}

unsafe extern "thiscall" fn box_draw_detour(this: usize) -> u64 {
    // SAFETY: the original's own argument; the leading is put back after the draw.
    unsafe {
        let f: BoxDrawFn = std::mem::transmute(ORIG_BOX_DRAW.load(Ordering::Relaxed));
        // Another size or number of lines: a new box at an old one's address, or lines set some other way.
        if [BOX_WIDTH, BOX_HEIGHT, BOX_FONT].map(|o| field(this, o)) != SPELL_BOX {
            return f(this);
        }
        let fitted = BOXES.lock().ok().and_then(|b| {
            b.iter()
                .find(|x| x.this == this && x.lines == field(this, BOX_LINES))
                .copied()
        });
        let Some(x) = fitted else {
            return f(this);
        };
        let leading = (this + BOX_LEADING) as *mut i32;
        let old = leading.read_unaligned();
        leading.write_unaligned(FIT_LEADING);
        BOX_H.store(x.h as usize, Ordering::Relaxed);
        let r = f(this);
        BOX_H.store(0, Ordering::Relaxed);
        leading.write_unaligned(old);
        r
    }
}

unsafe extern "C" fn height_detour(s: *const u8, n: i32) -> i32 {
    // SAFETY: as the original.
    unsafe {
        let f: PrintFn = std::mem::transmute(ORIG_HEIGHT.load(Ordering::Relaxed));
        match ours(s, n) {
            Some(_) => cell(),
            None => f(s, n),
        }
    }
}

/// The colours of a picture font's letters, from its `A`: (rim, fill). The rim is the most frequent colour of
/// the stroke pixels next to a transparent one; the fill the colour inside the strokes with the most count ×
/// brightness (the game's palette at 0x6C3700), so a bright gradient wins over dark shading.
unsafe fn picture_colours(rec: usize) -> Option<(u8, u8)> {
    // SAFETY: the picture font's record, its virtual buffer and the palette, read as the game reads them.
    unsafe {
        let h = *(rec as *const i32);
        let first = *((rec + 4) as *const i8) as i32;
        let (cw, ch) = (*((rec + 0xE) as *const i32), *((rec + 0x12) as *const i32));
        let cols = *((rec + 0x1A) as *const i32);
        if !(0..256).contains(&h) || cw <= 0 || ch <= 0 || cols <= 0 {
            return None;
        }
        let vb = VA_VB.load(Ordering::Relaxed) + 4 * h as usize;
        let px = *(vb as *const usize);
        let row_bytes = *((vb + 0x1000) as *const i32);
        let rows = *((vb + 0x800) as *const i32);
        if px == 0 || row_bytes <= 0 || rows <= 0 {
            return None;
        }
        let i = (b'A' as i32 - first).max(0);
        let (x0, y0) = ((i % cols) * cw, (i / cols) * ch);
        let at = |x: i32, y: i32| -> u8 {
            if x < x0 || y < y0 || x >= (x0 + cw).min(row_bytes) || y >= (y0 + ch).min(rows) {
                return 0;
            }
            *((px + ((rows - 1 - y) * row_bytes) as usize + x as usize) as *const u8)
        };
        let (mut rim, mut fill) = ([0u32; 256], [0u32; 256]);
        for y in y0..(y0 + ch).min(rows) {
            for x in x0..(x0 + cw).min(row_bytes) {
                let v = at(x, y);
                if v == 0 {
                    continue;
                }
                let inside = at(x - 1, y) != 0
                    && at(x + 1, y) != 0
                    && at(x, y - 1) != 0
                    && at(x, y + 1) != 0;
                let t = if inside { &mut fill } else { &mut rim };
                t[v as usize] += 1;
            }
        }
        let pal = VA_PALETTE.load(Ordering::Relaxed);
        let lum = |v: usize| {
            let p = (pal + v * 3) as *const u8;
            (*p as u32 * 3 + *p.add(1) as u32 * 6 + *p.add(2) as u32) / 10 + 1
        };
        let r = (1..256).max_by_key(|&v| rim[v]).filter(|&v| rim[v] > 0)?;
        let f = (1..256)
            .max_by_key(|&v| fill[v] * lum(v))
            .filter(|&v| fill[v] > 0)
            .unwrap_or(r);
        if TRACE.load(Ordering::Relaxed) {
            grim_runtime::log(&format!(
                "translation: trace picture font {h}: cell {cw}x{ch}, rim {r}, fill {f}"
            ));
        }
        Some((r as u8, f as u8))
    }
}

type PictureFn = unsafe extern "C" fn(*const u8, i32, i32, u32, i32) -> i32;

unsafe extern "C" fn picture_detour(s: *const u8, x: i32, y: i32, font: u32, mode: i32) -> i32 {
    // SAFETY: the original's own arguments; the picture font record as gkernel reads it.
    unsafe {
        let f: PictureFn = std::mem::transmute(ORIG_PICTURE.load(Ordering::Relaxed));
        if s.is_null() {
            return f(s, x, y, font, mode);
        }
        let b = std::ffi::CStr::from_ptr(s.cast()).to_bytes();
        if let Some(mut t) = label(s, b.len() as i32) {
            t.push(0);
            return picture_inner(t.as_ptr(), x, y, font, mode, f);
        }
        picture_inner(s, x, y, font, mode, f)
    }
}

/// [`picture_detour`] after the label check.
unsafe fn picture_inner(s: *const u8, x: i32, y: i32, font: u32, mode: i32, f: PictureFn) -> i32 {
    // SAFETY: the original's own arguments (or a translated label's, NUL-terminated).
    unsafe {
        let b = std::ffi::CStr::from_ptr(s.cast()).to_bytes();
        let table = *(VA_PFONTS.load(Ordering::Relaxed) as *const usize);
        if !needs_own_font(b) || table == 0 {
            return f(s, x, y, font, mode);
        }
        let rec = table + font as usize * 0x22;
        let adv = *((rec + 0x1E) as *const i32);
        let ch = *((rec + 0x12) as *const i32);
        let done = guard::call(crate::MOD.id, || {
            // Mode −1: the picture's own colours; else one colour for every letter (the game's shadow pass).
            let (rim, fill) = if mode == -1 {
                picture_colours(rec)?
            } else {
                (mode as u8, mode as u8)
            };
            if TRACE.load(Ordering::Relaxed) {
                grim_runtime::log(&format!(
                    "translation: trace picture {:02X?} at {x},{y} font {font} mode {mode}",
                    b
                ));
            }
            let mut x = x;
            for t in tokens(b, crate::load::page()) {
                let Tok::Char(c) = t else { continue };
                if c.is_ascii() {
                    let one = [c as u8, 0];
                    f(one.as_ptr(), x, y, font, mode);
                } else {
                    let up = c.to_uppercase().next().unwrap_or(c);
                    with_state(|st| {
                        let g = st.glyph(&Key::Char(up), Style { h: ch, bold: true });
                        if !g.bits.is_empty() {
                            let map: MapFn = std::mem::transmute(va(V::DrawMap));
                            let set_colour: ColourFn = std::mem::transmute(va(V::SetColour));
                            let clip = va(V::Clip) as *mut [i32; 4];
                            let saved = *clip;
                            // The colour: dword 0x6B6DEC and the 8-bit bytes 0x6B6E38/39 (0x623994 sets them).
                            let saved_colour = *((va(V::Bits) - 4) as *const u32);
                            let saved_byte = *((va(V::CurX) + 0x20) as *const u16);
                            *clip = [0, rd32(V::BufW) - 1, 0, rd32(V::BufH) - 1];
                            // The rim one pixel around, then the fill: as the picture's letters look.
                            let (gx, gy) = (x + (adv - g.adv) / 2 + g.ox, y + ch - 1);
                            set_colour(rim as u32);
                            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                                wr32(V::CurX, gx + dx);
                                wr32(V::CurY, gy + dy);
                                map(g.bits.as_ptr(), g.bpr, g.rows);
                            }
                            set_colour(fill as u32);
                            wr32(V::CurX, gx);
                            wr32(V::CurY, gy);
                            map(g.bits.as_ptr(), g.bpr, g.rows);
                            *((va(V::Bits) - 4) as *mut u32) = saved_colour;
                            *((va(V::CurX) + 0x20) as *mut u16) = saved_byte;
                            *clip = saved;
                        }
                    });
                }
                x += adv;
            }
            Some(())
        });
        match done {
            Some(Some(())) => 0,
            _ => f(s, x, y, font, mode),
        }
    }
}

pub fn install(
    ctx: &mut ModCtx,
    font: String,
    mode: u8,
    size: u32,
    bold: u8,
) -> Result<(), String> {
    SIZE.store(size as usize, Ordering::Relaxed);
    BOLD.store(bold as usize, Ordering::Relaxed);
    *FONT_NAME.lock().unwrap_or_else(|e| e.into_inner()) = if font.is_empty() {
        "Georgia".into()
    } else {
        font
    };
    MODE.store(mode, Ordering::Relaxed);
    TRACE.store(
        std::env::var_os("GRIM_TRANSLATION_TRACE").is_some(),
        Ordering::Relaxed,
    );
    crate::expect_bytes(ctx, DRAW_MAP, &DRAW_MAP_OLD)?;
    crate::expect_bytes(ctx, SET_COLOUR, &SET_COLOUR_OLD)?;
    crate::expect_bytes(ctx, RECT, &RECT_OLD)?;
    let addrs = [
        (V::DrawMap, DRAW_MAP),
        (V::SetColour, SET_COLOUR),
        (V::Rect, RECT),
        (V::CurX, CUR_X),
        (V::CurY, CUR_Y),
        (V::BufW, BUF_W),
        (V::BufH, BUF_H),
        (V::Clip, CLIP),
        (V::Font, FONT),
        (V::Descent, DESCENT),
        (V::FontData, FONT_DATA),
        (V::FontType, FONT_TYPE),
        (V::Spacing, SPACING),
        (V::Underline, UNDERLINE),
        (V::Justify, JUSTIFY),
        (V::Bits, BITS),
        (V::Colours, COLOURS),
    ];
    VA_PFONTS.store(ctx.va(PICTURE_FONTS), Ordering::Relaxed);
    VA_VB.store(ctx.va(VB_PIXELS), Ordering::Relaxed);
    VA_PALETTE.store(ctx.va(PALETTE), Ordering::Relaxed);
    for (v, a) in addrs {
        VA[v as usize].store(ctx.va(a), Ordering::Relaxed);
    }
    // SAFETY: each detour has its original's cdecl signature.
    unsafe {
        ORIG_PRINT.store(
            ctx.hook(PRINT, &PRINT_OLD, print_detour as *const () as usize)?,
            Ordering::Relaxed,
        );
        ORIG_PRINT_CLIP.store(
            ctx.hook(
                PRINT_CLIP,
                &PRINT_OLD,
                print_clip_detour as *const () as usize,
            )?,
            Ordering::Relaxed,
        );
        ORIG_WIDTH.store(
            ctx.hook(WIDTH, &MEASURE_OLD, width_detour as *const () as usize)?,
            Ordering::Relaxed,
        );
        ORIG_PICTURE.store(
            ctx.hook(
                PICTURE_TEXT,
                &PICTURE_TEXT_OLD,
                picture_detour as *const () as usize,
            )?,
            Ordering::Relaxed,
        );
        ORIG_HEIGHT.store(
            ctx.hook(HEIGHT, &MEASURE_OLD, height_detour as *const () as usize)?,
            Ordering::Relaxed,
        );
        ORIG_BOX_TEXT.store(
            ctx.hook(BOX_TEXT, &BOX_OLD, box_text_detour as *const () as usize)?,
            Ordering::Relaxed,
        );
        ORIG_BOX_DRAW.store(
            ctx.hook(BOX_DRAW, &BOX_OLD, box_draw_detour as *const () as usize)?,
            Ordering::Relaxed,
        );
    }
    ctx.log(match mode {
        OWN_ALL => "every text drawn in our font, but the tiny one's",
        OWN_LINE => "lines with letters outside ASCII drawn in our font",
        _ => "every text drawn in our font if the language has letters outside ASCII, but the tiny one's",
    });
    Ok(())
}

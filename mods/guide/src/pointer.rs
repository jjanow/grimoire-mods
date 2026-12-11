//! The pointer over the page (2.68). The game hides the system cursor (`ShowCursor(FALSE)` after creating its
//! window) and draws its own pointer, a sprite, into its 8-bit picture, but only in its own loop: while the
//! page's loop runs, the game draws nothing, so the pointer stayed where it was in the last frame, under the page.
//! The page draws the game's own pointer art itself, onto its copy of the frame, where the mouse is.
//!
//! The game's pointer (finput.cpp): three Fastgraph virtual buffers of 0x80×0x24 made at 0x4B8AE0, handles at
//! 0x6B4ADC (what lies under the pointer), 0x6B4AE0, 0x6B4AE4 (the pointer's picture, drawn by 0x4B9010 from
//! shape 0x6C3100; 0x4B91E0 sets the shape). The shape's rectangle (left, top, right, bottom; right and bottom
//! exclusive) is 0x6C30D0, or 0x6C30E0 while 0x6C3134 is set. 0x4B98B0 saves what lies under the pointer
//! (0x4B9220, screen -> 0x6B4ADC at the same rectangle) and draws the picture with Fastgraph's transparent
//! transfer 0x625640 (0x4B9780), its top-left at the pointer position 0x6C311C/0x6C3120, then keeps that
//! position at 0x6C3124/0x6C3128. Neither is done when the position is past x 0x3FF or y 0x2FF (fit-screen's
//! "parked" (2048, 2048) hides it). Fastgraph's buffer tables, per handle h: pixels `[0x6B9928 + 4h]`, row bytes
//! `[0x6BA928 + 4h]`, rows `[0x6BA128 + 4h]`, bits per pixel (low byte) `[0x6B9D28 + 4h]`; rows bottom-up (row
//! y at `(rows - 1 - y) * row bytes`); a colour is transparent where the byte table 0x6B6F80 is nonzero.

/// A small picture: `w * h` pixels, top row first; None is transparent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Option<u8>>,
}

/// The game draws its pointer only up to here (0x4B9220, 0x4B9780).
pub const MAX_X: i32 = 0x3FF;
pub const MAX_Y: i32 = 0x2FF;

impl Sprite {
    /// Calls `put(x, y, colour)` for each opaque pixel with its top-left at (x, y), inside the 1024×768 picture.
    /// Nothing at all past the game's own limits (its pointer is hidden there).
    pub fn plot(&self, x: i32, y: i32, mut put: impl FnMut(i32, i32, u8)) {
        if x > MAX_X || y > MAX_Y {
            return;
        }
        for r in 0..self.h {
            for c in 0..self.w {
                let (gx, gy) = (x + c, y + r);
                if !(0..1024).contains(&gx) || !(0..768).contains(&gy) {
                    continue;
                }
                if let Some(v) = self.px[(r * self.w + c) as usize] {
                    put(gx, gy, v);
                }
            }
        }
    }
}

/// Our own arrow, when the game's pointer can't be read: `X` outline, `.` fill.
const ARROW: [&str; 17] = [
    "X",
    "XX",
    "X.X",
    "X..X",
    "X...X",
    "X....X",
    "X.....X",
    "X......X",
    "X.......X",
    "X........X",
    "X.........X",
    "X......XXXXX",
    "X...X..X",
    "X..XX..X",
    "X.X  X..X",
    "XX   X..X",
    "      XX",
];

/// The fallback arrow in the given palette indices.
pub fn arrow(outline: u8, fill: u8) -> Sprite {
    let w = ARROW.iter().map(|l| l.len()).max().unwrap_or(1) as i32;
    let h = ARROW.len() as i32;
    let mut px = vec![None; (w * h) as usize];
    for (r, l) in ARROW.iter().enumerate() {
        for (c, b) in l.bytes().enumerate() {
            px[r * w as usize + c] = match b {
                b'X' => Some(outline),
                b'.' => Some(fill),
                _ => None,
            };
        }
    }
    Sprite { w, h, px }
}

/// A rectangle (left, top, right, bottom; right and bottom exclusive) of a Fastgraph buffer given as its row
/// bytes, rows and pixel reader (`at(offset)`, offset from the buffer's start). None if it doesn't fit.
pub fn cut(
    rect: [i32; 4],
    stride: i32,
    rows: i32,
    at: impl Fn(usize) -> u8,
    transparent: impl Fn(u8) -> bool,
) -> Option<Sprite> {
    let [l, t, r, b] = rect;
    let (w, h) = (r - l, b - t);
    if l < 0 || t < 0 || w <= 0 || h <= 0 || r > stride || b > rows {
        return None;
    }
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in t..b {
        let row = (rows - 1 - y) as usize * stride as usize;
        for x in l..r {
            let v = at(row + x as usize);
            px.push((!transparent(v)).then_some(v));
        }
    }
    Some(Sprite { w, h, px })
}

#[cfg(target_arch = "x86")]
pub mod game {
    use super::{Sprite, cut};

    const UNDER: u32 = 0x006B_4ADC;
    const PICTURE: u32 = 0x006B_4AE4;
    const READY: u32 = 0x006C_30F1;
    const SHOWN: u32 = 0x006C_30FC;
    const RECT: u32 = 0x006C_30D0;
    const RECT_HELD: u32 = 0x006C_30E0;
    const WHICH: u32 = 0x006C_3134;
    const SHAPE: u32 = 0x006C_3100;
    pub const POS_X: u32 = 0x006C_311C;
    pub const POS_Y: u32 = 0x006C_3120;
    const DRAWN_X: u32 = 0x006C_3124;
    const DRAWN_Y: u32 = 0x006C_3128;
    const FG_PIXELS: u32 = 0x006B_9928;
    const FG_STRIDE: u32 = 0x006B_A928;
    const FG_ROWS: u32 = 0x006B_A128;
    const FG_BITS: u32 = 0x006B_9D28;
    const FG_CLEAR: u32 = 0x006B_6F80;
    /// Sets the pointer's shape (cdecl: shape, redraw the picture buffer); 0 is the normal pointer.
    const SET_SHAPE: u32 = 0x004B_91E0;

    fn rd<T: Copy>(addr: u32) -> T {
        // SAFETY: the game's own globals (fixed addresses in the checked build).
        unsafe { (grim_runtime::va(addr) as *const T).read_unaligned() }
    }

    fn ready() -> bool {
        rd::<u8>(READY) != 0
    }

    /// The pointer's latest position (game pixels).
    pub fn pos() -> (i32, i32) {
        (rd(POS_X), rd(POS_Y))
    }

    fn rect() -> [i32; 4] {
        rd(if rd::<i32>(WHICH) == 0 {
            RECT
        } else {
            RECT_HELD
        })
    }

    /// The rectangle `rect` of Fastgraph buffer `handle`; `keep_all`: no transparent colour.
    fn buffer(handle: i32, rect: [i32; 4], keep_all: bool) -> Option<Sprite> {
        let h = usize::try_from(handle).ok().filter(|&h| h < 256)?;
        let base: usize = rd(FG_PIXELS + 4 * h as u32);
        let stride: i32 = rd(FG_STRIDE + 4 * h as u32);
        let rows: i32 = rd(FG_ROWS + 4 * h as u32);
        let bits = rd::<u8>(FG_BITS + 4 * h as u32) as i8;
        // The pointer buffers are 0x80 × 0x24, one byte a pixel.
        if base == 0
            || !(1..9).contains(&bits)
            || !(0x80..=0x400).contains(&stride)
            || !(0x24..=0x100).contains(&rows)
        {
            return None;
        }
        let clear = grim_runtime::va(FG_CLEAR);
        cut(
            rect,
            stride,
            rows,
            // SAFETY: inside the buffer (cut checks the rectangle against its row bytes and rows).
            |o| unsafe { *((base + o) as *const u8) },
            // SAFETY: a 256-byte table.
            |v| !keep_all && unsafe { *((clear + v as usize) as *const u8) } != 0,
        )
    }

    /// The game's pointer picture (None if it can't be read), after making it the normal pointer; and the shape
    /// it had before (None if the game's pointer isn't set up, nothing changed then).
    pub fn normal_pointer() -> (Option<Sprite>, Option<u32>) {
        if !ready() {
            return (None, None);
        }
        let old: u32 = rd(SHAPE);
        set_shape(0);
        (buffer(rd(PICTURE), rect(), false), Some(old))
    }

    /// Back to the shape the game had.
    pub fn set_shape(shape: u32) {
        // SAFETY: the game's own cdecl routine on the game's thread (the page's loop runs there).
        let f: extern "C" fn(u32, u32) =
            unsafe { std::mem::transmute(grim_runtime::va(SET_SHAPE)) };
        f(shape, 1);
    }

    /// What lies under the pointer the game drew last, and where: lays the stale pointer out of the page's copy
    /// of the frame. None when the game shows no pointer.
    pub fn under() -> Option<(i32, i32, Sprite)> {
        if !ready() || rd::<u32>(SHOWN) == 0 {
            return None;
        }
        let (x, y): (i32, i32) = (rd(DRAWN_X), rd(DRAWN_Y));
        if x > super::MAX_X || y > super::MAX_Y {
            return None;
        }
        Some((x, y, buffer(rd(UNDER), rect(), true)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_reads_bottom_up_rows_with_transparency() {
        // A 4 × 3 buffer, rows bottom-up: memory row 0 is y 2.
        let mem: Vec<u8> = vec![
            20, 21, 22, 23, // y 2
            10, 11, 0, 13, // y 1
            0, 1, 2, 3, // y 0
        ];
        let s = cut([1, 0, 3, 2], 4, 3, |o| mem[o], |v| v == 0).unwrap();
        assert_eq!((s.w, s.h), (2, 2));
        assert_eq!(s.px, vec![Some(1), Some(2), Some(11), None]);
        assert!(cut([0, 0, 5, 1], 4, 3, |o| mem[o], |_| false).is_none());
        assert!(cut([2, 1, 2, 2], 4, 3, |o| mem[o], |_| false).is_none());
        assert!(cut([0, 2, 1, 4], 4, 3, |o| mem[o], |_| false).is_none());
    }

    #[test]
    fn plot_clips_and_follows_the_games_limits() {
        let s = Sprite {
            w: 2,
            h: 2,
            px: vec![Some(1), None, Some(3), Some(4)],
        };
        let mut got = Vec::new();
        s.plot(10, 20, |x, y, v| got.push((x, y, v)));
        assert_eq!(got, vec![(10, 20, 1), (10, 21, 3), (11, 21, 4)]);
        got.clear();
        s.plot(1023, 767, |x, y, v| got.push((x, y, v)));
        assert_eq!(got, vec![(1023, 767, 1)]);
        got.clear();
        s.plot(-1, 0, |x, y, v| got.push((x, y, v)));
        assert_eq!(got, vec![(0, 1, 4)]);
        got.clear();
        // fit-screen parks the game's pointer at (2048, 2048) while the mouse is in a side bar: no pointer.
        s.plot(2048, 2048, |x, y, v| got.push((x, y, v)));
        s.plot(1024, 10, |x, y, v| got.push((x, y, v)));
        assert!(got.is_empty());
    }

    #[test]
    fn arrow_has_an_outline_and_a_fill() {
        let a = arrow(7, 9);
        assert_eq!(a.px[0], Some(7));
        assert!(a.px.contains(&Some(9)));
        assert_eq!(a.px.len(), (a.w * a.h) as usize);
    }
}

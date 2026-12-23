//! The game's pointer picture, so the grid marks leave it bright (PLAN 2.83). The game draws its pointer
//! sprite into the frame before presenting it (0x4B98B0: saves what lies under the pointer at 0x6B4ADC, then
//! draws the picture buffer 0x6B4AE4 with Fastgraph's transparent transfer), and the marks dim the frame copy
//! after that, so a dimmed cell would darken the pointer too. The picture's opaque pixels (a colour is
//! transparent where the byte table 0x6B6F80 is nonzero) are the ones to leave alone. The same buffers and
//! tables the guide mod reads (mods/guide/src/pointer.rs; docs/re/guide-reader.md).

const READY: u32 = 0x006C_30F1;
const SHOWN: u32 = 0x006C_30FC;
/// The picture's rectangle (left, top, right, bottom; right and bottom exclusive), or the held one while
/// 0x6C3134 is set.
const RECT: u32 = 0x006C_30D0;
const RECT_HELD: u32 = 0x006C_30E0;
const WHICH: u32 = 0x006C_3134;
/// Fastgraph handle of the pointer's picture (drawn by 0x4B9010 from shape 0x6C3100).
const PICTURE: u32 = 0x006B_4AE4;
/// Where the picture was last drawn (the game's own limits: nothing past x 0x3FF or y 0x2FF).
const DRAWN_X: u32 = 0x006C_3124;
const DRAWN_Y: u32 = 0x006C_3128;
/// Fastgraph's per-handle tables (guide-reader.md) and the transparency table.
const FG_PIXELS: u32 = 0x006B_9928;
const FG_STRIDE: u32 = 0x006B_A928;
const FG_ROWS: u32 = 0x006B_A128;
const FG_BITS: u32 = 0x006B_9D28;
const FG_CLEAR: u32 = 0x006B_6F80;

/// The game's caption box (the item name shown above-right of a resting pointer): drawn in the same step as the
/// pointer (0x4B98B0 -> 0x4B9680) while 0x6C30F2 is set, its top-left at 0x6C28C4/0x6C28C8, its size that of the
/// rectangle 0x6C28A4 (left, top, right, bottom), placed by 0x4B9DE0; 0x4B9910 clears the flag when it times out.
const CAPTION_SHOWN: u32 = 0x006C_30F2;
const CAPTION_RECT: u32 = 0x006C_28A4;
const CAPTION_X: u32 = 0x006C_28C4;
const CAPTION_Y: u32 = 0x006C_28C8;

fn rd<T: Copy>(addr: u32) -> T {
    // SAFETY: the game's own globals (fixed addresses in the checked build).
    unsafe { (grim_runtime::va(addr) as *const T).read_unaligned() }
}

/// The pointer picture over the frame: where its top-left is drawn and which pixels of it are opaque
/// (row-major, `w` bytes a row). None when the game shows no pointer or the picture can't be read; then the
/// marks dim over it as before.
pub fn mask() -> Option<Pointer> {
    if rd::<u8>(READY) == 0 || rd::<u32>(SHOWN) == 0 {
        return None;
    }
    let x = rd::<i32>(DRAWN_X);
    let y = rd::<i32>(DRAWN_Y);
    if x > 0x3FF || y > 0x2FF {
        return None;
    }
    let rect: [i32; 4] = rd(if rd::<i32>(WHICH) == 0 {
        RECT
    } else {
        RECT_HELD
    });
    let handle = rd::<i32>(PICTURE);
    let handle = usize::try_from(handle).ok().filter(|&h| h < 256)?;
    let base: usize = rd(FG_PIXELS + 4 * handle as u32);
    let stride: i32 = rd(FG_STRIDE + 4 * handle as u32);
    let rows: i32 = rd(FG_ROWS + 4 * handle as u32);
    // The pointer's buffers are 0x80 × 0x24, one byte a pixel.
    if base == 0
        || rd::<u8>(FG_BITS + 4 * handle as u32) != 8
        || !(0x80..=0x400).contains(&stride)
        || !(0x24..=0x100).contains(&rows)
    {
        return None;
    }
    let len = rows as usize * stride as usize;
    let mem =
        // SAFETY: the buffer holds `rows` rows of `stride` bytes from `base` (bounds checked above).
        unsafe { std::slice::from_raw_parts(base as *const u8, len) };
    let clear =
        // SAFETY: a 256-byte table at a fixed address in the checked build.
        unsafe { std::slice::from_raw_parts(grim_runtime::va(FG_CLEAR) as *const u8, 256) };
    let op = cut(rect, stride, rows, mem, clear)?;
    let w = (rect[2] - rect[0]) as usize;
    Some(Pointer { x, y, w, op })
}

/// The game's caption box in the frame (game pixels: x, y, width, height), or None when none is shown.
pub fn caption() -> Option<[i32; 4]> {
    if rd::<u8>(READY) == 0 || rd::<u8>(CAPTION_SHOWN) == 0 {
        return None;
    }
    let [l, t, r, b]: [i32; 4] = rd(CAPTION_RECT);
    let (w, h) = (r - l, b - t);
    if !(1..=1024).contains(&w) || !(1..=768).contains(&h) {
        return None;
    }
    Some([rd(CAPTION_X), rd(CAPTION_Y), w, h])
}

/// The opaque pixels of a rectangle (left, top, right, bottom; right and bottom exclusive) of a bottom-up
/// Fastgraph buffer, row-major; None if the rectangle doesn't fit.
fn cut(rect: [i32; 4], stride: i32, rows: i32, mem: &[u8], clear: &[u8]) -> Option<Vec<u8>> {
    let [l, t, r, b] = rect;
    let (w, h) = (r - l, b - t);
    if l < 0 || t < 0 || w <= 0 || h <= 0 || r > stride || b > rows {
        return None;
    }
    let mut op = vec![0u8; w as usize * h as usize];
    for yy in t..b {
        let row = (rows - 1 - yy) as usize * stride as usize;
        for xx in l..r {
            let v = *mem.get(row + xx as usize)?;
            if clear.get(v as usize).copied().unwrap_or(0) == 0 {
                op[(yy - t) as usize * w as usize + (xx - l) as usize] = 1;
            }
        }
    }
    Some(op)
}

/// The game's pointer picture: its drawn top-left and the opaque pixels of it.
pub struct Pointer {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub op: Vec<u8>,
}

impl Pointer {
    /// Whether the game's pointer covers the game pixel (gx, gy) in this frame.
    pub fn covers(&self, gx: i32, gy: i32) -> bool {
        let (dx, dy) = (gx - self.x, gy - self.y);
        if !(0..self.w as i32).contains(&dx) || dy < 0 {
            return false;
        }
        let o = dy as usize * self.w + dx as usize;
        o < self.op.len() && self.op[o] != 0
    }

    /// In the pointer's box or up to `m` pixels around it: for telling what lies under it, where the picture's own
    /// edge must not count either.
    pub fn near(&self, gx: i32, gy: i32, m: i32) -> bool {
        let h = self.op.len().checked_div(self.w).unwrap_or(0) as i32;
        gx >= self.x - m
            && gy >= self.y - m
            && gx < self.x + self.w as i32 + m
            && gy < self.y + h + m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ptr() -> Pointer {
        Pointer {
            x: 10,
            y: 20,
            w: 2,
            op: vec![1, 0, 0, 1],
        }
    }

    #[test]
    fn covers_only_the_opaque_pixels() {
        let p = ptr();
        assert!(p.covers(10, 20));
        assert!(p.covers(11, 21));
        assert!(!p.covers(11, 20));
        assert!(!p.covers(10, 21));
        assert!(!p.covers(9, 20));
        assert!(!p.covers(10, 19));
        assert!(!p.covers(12, 20));
        assert!(!p.covers(10, 22));
    }

    #[test]
    fn cut_reads_bottom_up_rows_and_skips_transparent() {
        // A 4 × 3 buffer, rows bottom-up: memory row 0 is y 2. Colour 0 is transparent.
        let mem: Vec<u8> = vec![
            20, 21, 22, 23, // y 2
            10, 0, 12, 13, // y 1
            0, 1, 2, 0, // y 0
        ];
        let clear: Vec<u8> = (0u8..=255).map(|v| u8::from(v == 0)).collect();
        let op = cut([1, 0, 3, 2], 4, 3, &mem, &clear).unwrap();
        // Row y 0: (1, 0) and (2, 0) opaque. Row y 1: (1, 1) is colour 0 (transparent), (2, 1) opaque.
        assert_eq!(op, vec![1, 1, 0, 1]);
        assert!(cut([0, 0, 5, 1], 4, 3, &mem, &clear).is_none());
        assert!(cut([2, 1, 2, 2], 4, 3, &mem, &clear).is_none());
    }
}

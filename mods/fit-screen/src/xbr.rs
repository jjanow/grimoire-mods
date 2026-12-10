//! The `xbr` filter: Hyllian's xBR-lv2 edge rules (corner C, AA blending), evaluated straight at the output
//! resolution instead of at a whole multiple, then blended across source-pixel boundaries with the `sharp` weights.
//! Where no edge rule fires the result is `sharp`'s, bit for bit.
//!
//! Ported from `edge-smoothing/xbr/shaders/xbr-lv2-standalone.slang` in libretro/slang-shaders (commit 259ff81f),
//! which carries this notice:
//!
//! Hyllian's xBR-lv2 Shader
//!
//! Copyright (C) 2011-2022 Hyllian - sergiogdb@gmail.com
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
//! documentation files (the "Software"), to deal in the Software without restriction, including without limitation
//! the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
//! permit persons to whom the Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all copies or substantial portions of
//! the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
//! THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//! CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
//! IN THE SOFTWARE.
//!
//! Incorporates some of the ideas from SABR shader. Thanks to Joshua Street.

use super::{GH, GW, lerp};

/// An `axis()` table entry: the two source pixels an output pixel blends and the weight of the second.
type Tap = (u16, u16, u16);

/// Colour distance as in the shader (`dot(abs(A - B), Y)`, Rec. 2020 luma weights), in units of 1/(255·10 000).
fn ydist(c0: u32, c1: u32) -> u32 {
    let ch = |s: u32| ((c0 >> s) & 0xFF).abs_diff((c1 >> s) & 0xFF);
    2627 * ch(16) + 6780 * ch(8) + 593 * ch(0)
}

/// `XBR_EQ_THRESHOLD` 0.32 in [`ydist`] units.
const EQ: u32 = 816_000;

/// The 5×5 neighbourhood (corners unused) as grid indices `(y + 2) * 5 + x + 2`; per corner direction (0 down-right,
/// 1 up-right, 2 up-left, 3 down-left) the shader's names rotated into it.
#[derive(Clone, Copy)]
struct Names {
    b: usize,
    c: usize,
    d: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    i4: usize,
    i5: usize,
    h5: usize,
    f4: usize,
}

const fn grid(x: i32, y: i32) -> usize {
    ((y + 2) * 5 + x + 2) as usize
}

/// Rotates an offset of the down-right frame `k` quarter turns (F → B → D → H).
const fn rot(x: i32, y: i32, k: usize) -> (i32, i32) {
    match k {
        0 => (x, y),
        1 => (y, -x),
        2 => (-x, -y),
        _ => (-y, x),
    }
}

const fn at(x: i32, y: i32, k: usize) -> usize {
    let (x, y) = rot(x, y, k);
    grid(x, y)
}

const fn names(k: usize) -> Names {
    Names {
        b: at(0, -1, k),
        c: at(1, -1, k),
        d: at(-1, 0, k),
        f: at(1, 0, k),
        g: at(-1, 1, k),
        h: at(0, 1, k),
        i: at(1, 1, k),
        i4: at(2, 1, k),
        i5: at(1, 2, k),
        h5: at(0, 2, k),
        f4: at(2, 0, k),
    }
}

const DIRS: [Names; 4] = [names(0), names(1), names(2), names(3)];
// Per-pixel rule bits, 4 per direction (the line kinds): edri (45° inner), edr (45°), edr_l (30°), edr_u (60°).
const EDRI: u32 = 1;
const EDR: u32 = 2;
const EDR_L: u32 = 4;
const EDR_U: u32 = 8;

// The shader's lines per direction and kind: `AO * fy + B * fx` against `C`, blended over `DELTA * aa_factor`
// (Co + Ci, Co, Cx, Cy; Bo, Bo, Bx, By; 1, 1, deltaL, deltaU of the shader, regrouped per direction).
const AO: [f32; 4] = [1.0, -1.0, -1.0, 1.0];
const B: [[f32; 4]; 4] = [
    [1.0, 1.0, 0.5, 2.0],
    [1.0, 1.0, 2.0, 0.5],
    [-1.0, -1.0, -0.5, -2.0],
    [-1.0, -1.0, -2.0, -0.5],
];
const C: [[f32; 4]; 4] = [
    [1.75, 1.5, 1.0, 2.0],
    [0.75, 0.5, 1.0, 0.0],
    [-0.25, -0.5, -0.5, -1.0],
    [0.75, 0.5, 0.0, 0.5],
];
const DELTA: [[f32; 4]; 4] = [
    [1.0, 1.0, 0.5, 1.0],
    [1.0, 1.0, 1.0, 0.5],
    [1.0, 1.0, 0.5, 1.0],
    [1.0, 1.0, 1.0, 0.5],
];

/// One axis: per output pixel and each of the `sharp` table's two source pixels, its terms of the 16 line tests
/// (x: `0.5 + (B * fx - C) / delta`, y: `AO * fy / delta`), so a test is `clamp(x + y, 0, 1)`.
struct Terms {
    a: Vec<[f32; 16]>,
    b: Vec<[f32; 16]>,
}

impl Terms {
    fn new(tab: &[(u16, u16, u16)], src: i32, aa: f32, x: bool) -> Terms {
        let s = tab.len() as f64 / src as f64;
        let at = |i: usize, p: u16| {
            let f = ((i as f64 + 0.5) / s - p as f64).clamp(0.0, 0.999_99) as f32;
            let mut t = [0f32; 16];
            for k in 0..4 {
                for l in 0..4 {
                    let d = DELTA[k][l] * aa;
                    t[k * 4 + l] = if x {
                        0.5 + (B[k][l] * f - C[k][l]) / d
                    } else {
                        AO[k] * f / d
                    };
                }
            }
            t
        };
        Terms {
            a: tab.iter().enumerate().map(|(i, e)| at(i, e.0)).collect(),
            b: tab.iter().enumerate().map(|(i, e)| at(i, e.1)).collect(),
        }
    }
}

pub(crate) struct Xbr {
    /// [`ydist`] between palette entries.
    dist: Vec<u32>,
    /// Rule bits per game pixel, top row first.
    rules: Vec<u32>,
    /// Per game pixel, the palette index each direction blends towards (direction k in byte k).
    tgt: Vec<u32>,
    cols: Terms,
    rows: Terms,
}

impl Xbr {
    pub(crate) fn new(cols: &[(u16, u16, u16)], rows: &[(u16, u16, u16)]) -> Xbr {
        // The shader's `aa_factor`: two output pixels in source units (from the width, as there).
        let aa = 2.0 * GW as f32 / cols.len().max(1) as f32;
        Xbr {
            dist: vec![0; 256 * 256],
            rules: vec![0; (GW * GH) as usize],
            tgt: vec![0; (GW * GH) as usize],
            cols: Terms::new(cols, GW, aa, true),
            rows: Terms::new(rows, GH, aa, false),
        }
    }

    pub(crate) fn palette(&mut self, pal: &[u32; 256]) {
        for (a, &ca) in pal.iter().enumerate() {
            for (b, &cb) in pal.iter().enumerate() {
                self.dist[a << 8 | b] = ydist(ca, cb);
            }
        }
    }

    /// Recomputes the rules of game pixels `x0..=x1` × `y0..=y1` from `seen` (1024×768 palette indices).
    pub(crate) fn rules(&mut self, seen: &[u8], (x0, x1): (i32, i32), (y0, y1): (i32, i32)) {
        let w = GW as usize;
        let (y0, y1) = (y0 as usize, y1 as usize);
        let dist = &self.dist;
        let rows: Vec<_> = self.rules[y0 * w..(y1 + 1) * w]
            .chunks_mut(w)
            .zip(self.tgt[y0 * w..(y1 + 1) * w].chunks_mut(w))
            .enumerate()
            .map(|(k, r)| (y0 + k, r))
            .collect();
        let work = (x1 - x0 + 1) as usize * (y1 - y0 + 1) * 4;
        par(rows, work, |(y, (rule, tgt))| {
            let y = y as i32;
            let mut n = [0u8; 25];
            for x in x0..=x1 {
                let p = y as usize * w + x as usize;
                // No rule can fire where E has the colour of its left or right neighbour and of the one above or
                // below (every direction then has E = F or E = H): most of the picture.
                let at = |dx: i32, dy: i32| {
                    seen[(y + dy).clamp(0, GH - 1) as usize * w
                        + (x + dx).clamp(0, GW - 1) as usize]
                };
                let e = (seen[p] as usize) << 8;
                let same = |dx, dy| dist[e | at(dx, dy) as usize] == 0;
                let (l, r, u, d) = (same(-1, 0), same(1, 0), same(0, -1), same(0, 1));
                let xu = x as usize;
                if (l || u) && (r || d) && (l || d) && (r || u) {
                    (rule[xu], tgt[xu]) = (0, 0);
                    continue;
                }
                for dy in -2..=2 {
                    let row = (y + dy).clamp(0, GH - 1) as usize * w;
                    for dx in -2..=2 {
                        n[grid(dx, dy)] = seen[row + (x + dx).clamp(0, GW - 1) as usize];
                    }
                }
                (rule[xu], tgt[xu]) = rule_of(dist, &n);
            }
        });
    }
}

/// The rule bits and targets of the pixel in the middle of neighbourhood `n`, with colour distances `dist`.
fn rule_of(dist: &[u32], n: &[u8; 25]) -> (u32, u32) {
    let d = |p: usize, q: usize| dist[(n[p] as usize) << 8 | n[q] as usize];
    let e = grid(0, 0);
    // irlv0: E differs from F and from H.
    let mut irlv0 = [false; 4];
    for (k, m) in DIRS.iter().enumerate() {
        irlv0[k] = d(e, m.f) != 0 && d(e, m.h) != 0;
    }
    if irlv0 == [false; 4] {
        return (0, 0);
    }
    let eq = |p, q| d(p, q) <= EQ;
    let mut edri = [false; 4];
    let mut lt = [false; 4];
    for (k, m) in DIRS.iter().enumerate() {
        if !irlv0[k] {
            continue;
        }
        let wd1 = d(e, m.c) + d(e, m.g) + d(m.i, m.h5) + d(m.i, m.f4) + 4 * d(m.h, m.f);
        let wd2 = d(m.h, m.d) + d(m.h, m.i5) + d(m.f, m.i4) + d(m.f, m.b) + 4 * d(e, m.i);
        edri[k] = wd1 <= wd2;
        lt[k] = wd1 < wd2;
    }
    let (mut r, mut t) = (0, 0);
    for (k, m) in DIRS.iter().enumerate() {
        let (next, prev) = (edri[(k + 1) % 4], edri[(k + 3) % 4]);
        let mut bits = 0;
        if edri[k] {
            bits |= EDRI;
        }
        // Corner C.
        let irlv1 = irlv0[k]
            && (!eq(m.f, m.b) && !eq(m.f, m.c)
                || !eq(m.h, m.d) && !eq(m.h, m.g)
                || eq(e, m.i)
                    && (!eq(m.f, m.f4) && !eq(m.f, m.i4) || !eq(m.h, m.h5) && !eq(m.h, m.i5))
                || eq(e, m.g)
                || eq(e, m.c));
        if lt[k] && irlv1 && !(next && prev) {
            bits |= EDR;
            let (fg, hc) = (d(m.f, m.g), d(m.h, m.c));
            // lv2_cf = XBR_LV2_COEFFICIENT 0.3 + 2.
            if 23 * fg <= 10 * hc && d(e, m.g) != 0 && d(m.d, m.g) != 0 && !next && eq(e, m.c) {
                bits |= EDR_L;
            }
            if 23 * hc <= 10 * fg && d(e, m.c) != 0 && d(m.b, m.c) != 0 && !prev && eq(e, m.g) {
                bits |= EDR_U;
            }
        }
        // px: towards F if it is at least as close to E as H is.
        let to = if d(e, m.f) <= d(e, m.h) {
            n[m.f]
        } else {
            n[m.h]
        };
        r |= bits << (4 * k);
        t |= (to as u32) << (8 * k);
    }
    (r, t)
}

impl Xbr {
    /// The colour of game pixel `p` (index in `seen`) at the position whose line-test terms are `tx`, `ty`.
    #[inline]
    fn sample(
        &self,
        seen: &[u8],
        pal: &[u32; 256],
        p: usize,
        tx: &[f32; 16],
        ty: &[f32; 16],
    ) -> u32 {
        let e = pal[seen[p] as usize];
        let r = self.rules[p];
        if r == 0 {
            return e;
        }
        let tgt = self.tgt[p];
        let mut res = [e; 4];
        let (mut hits, mut last) = (0, e);
        for (k, out) in res.iter_mut().enumerate() {
            let b = r >> (4 * k) & 0xF;
            if b == 0 {
                continue;
            }
            let mut m: f32 = 0.0;
            for l in 0..4 {
                if b >> l & 1 != 0 {
                    m = m.max(tx[k * 4 + l] + ty[k * 4 + l]);
                }
            }
            let w = (m.clamp(0.0, 1.0) * 256.0 + 0.5) as u32;
            if w != 0 {
                let t = pal[(tgt >> (8 * k) & 0xFF) as usize];
                *out = if w >= 256 { t } else { lerp(e, t, w) };
                hits += 1;
                last = *out;
            }
        }
        if hits <= 1 {
            return last;
        }
        // The shader keeps, of each opposite pair and then of the two winners, the colour furthest from E.
        let far = |p: u32, q: u32| if ydist(e, p) <= ydist(e, q) { q } else { p };
        far(far(res[0], res[2]), far(res[1], res[3]))
    }

    /// Recomputes picture pixels `i0..i1` × `j0..j1` into `buf` (the client area, bottom-up, `cw` wide, `ch` tall,
    /// the picture at `dx`, `dy`), with the `sharp` tables `cols` and `rows`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &self,
        seen: &[u8],
        pal: &[u32; 256],
        (cols, rows): (&[Tap], &[Tap]),
        buf: &mut [u32],
        (cw, ch, dx, dy): (usize, usize, usize, usize),
        (i0, i1): (usize, usize),
        (j0, j1): (usize, usize),
    ) {
        let w = GW as usize;
        // The picture's rows j0..j1 as slices of buf (bottom-up: client row r is chunk ch - 1 - r).
        let lines: Vec<(usize, &mut [u32])> = buf
            .chunks_mut(cw)
            .enumerate()
            .filter_map(|(k, line)| {
                let j = (ch - 1 - k).checked_sub(dy)?;
                (j0..j1)
                    .contains(&j)
                    .then(|| (j, &mut line[dx + i0..dx + i1]))
            })
            .collect();
        par(lines, (i1 - i0) * (j1 - j0), |(j, line)| {
            let (ra, rb, wy) = rows[j];
            let (pa, pb) = (ra as usize * w, rb as usize * w);
            let (ya, yb) = (&self.rows.a[j], &self.rows.b[j]);
            let wy = wy as u32;
            for ((d, &(ca, cb, wx)), (xa, xb)) in line
                .iter_mut()
                .zip(&cols[i0..i1])
                .zip(self.cols.a[i0..i1].iter().zip(&self.cols.b[i0..i1]))
            {
                let wx = wx as u32;
                let (ca, cb) = (ca as usize, cb as usize);
                let row = |p: usize, ty: &[f32; 16]| {
                    let a = self.sample(seen, pal, p + ca, xa, ty);
                    if wx == 0 {
                        a
                    } else {
                        lerp(a, self.sample(seen, pal, p + cb, xb, ty), wx)
                    }
                };
                let top = row(pa, ya);
                *d = if wy == 0 {
                    top
                } else {
                    lerp(top, row(pb, yb), wy)
                };
            }
        });
    }
}

/// Below this many pixels of work, one thread.
const PAR_MIN: usize = 64 * 1024;

/// Runs `f` on every item, on up to 8 threads when `work` is large (whole pictures, colour fades).
/// `threads` (not in the defaults; for measuring): the most threads `par` uses, 0 for the default.
pub(crate) static MAX_THREADS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

fn par<T: Send>(items: Vec<T>, work: usize, f: impl Fn(T) + Sync) {
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let n = *THREADS.get_or_init(|| {
        let m = MAX_THREADS.load(std::sync::atomic::Ordering::Relaxed);
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(if m == 0 { 8 } else { m })
    });
    if n <= 1 || work < PAR_MIN || items.len() < 2 {
        items.into_iter().for_each(f);
        return;
    }
    // Every n-th item to each thread: the busy part of the picture (the 3D view) is spread over all of them.
    let mut parts: Vec<Vec<T>> = (0..n).map(|_| Vec::new()).collect();
    for (k, it) in items.into_iter().enumerate() {
        parts[k % n].push(it);
    }
    let f = &f;
    std::thread::scope(|s| {
        let mut parts = parts.into_iter();
        let mine = parts.next().unwrap_or_default();
        for p in parts {
            s.spawn(move || p.into_iter().for_each(f));
        }
        mine.into_iter().for_each(f);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scales a `w`×`h` picture (palette indices, top row first, in the top-left of a 1024×768 frame) by `k` with the
    /// xbr filter and returns the `w*k`×`h*k` output, top row first.
    fn scale(pic: &[&[u8]], k: i32) -> Vec<Vec<u32>> {
        let (w, h) = (pic[0].len(), pic.len());
        let mut seen = vec![0u8; (GW * GH) as usize];
        for (y, r) in pic.iter().enumerate() {
            seen[y * GW as usize..][..w].copy_from_slice(r);
        }
        let mut pal = [0u32; 256];
        pal[1] = 0xFF_FFFF;
        pal[2] = 0x20_4080;
        let cols = crate::axis(GW, GW * k, crate::Filter::Xbr);
        let rows = crate::axis(GH, GH * k, crate::Filter::Xbr);
        let mut x = Xbr::new(&cols, &rows);
        x.palette(&pal);
        x.rules(&seen, (0, w as i32 + 2), (0, h as i32 + 2));
        let (ow, oh) = (w * k as usize, h * k as usize);
        let mut buf = vec![0u32; ow * oh];
        x.render(
            &seen,
            &pal,
            (&cols, &rows),
            &mut buf,
            (ow, oh, 0, 0),
            (0, ow),
            (0, oh),
        );
        // Bottom-up → top row first.
        buf.chunks(ow).rev().map(|r| r.to_vec()).collect()
    }

    #[test]
    fn flat_area_stays_flat() {
        let row: &[u8] = &[2; 8];
        let out = scale(&[row; 8], 3);
        // Away from the square's lower-right corner (where it meets the black frame around it).
        assert!(
            out[..18]
                .iter()
                .all(|r| r[..18].iter().all(|&c| c == 0x20_4080))
        );
    }

    #[test]
    fn straight_edge_stays_straight() {
        // Left half white, right half black: every output row the same, a hard step at x = 12.
        let row: &[u8] = &[1, 1, 1, 1, 0, 0, 0, 0];
        let out = scale(&[row; 8], 3);
        for r in &out[..18] {
            assert_eq!(r, &out[0]);
        }
        assert!(out[0][..12].iter().all(|&c| c == 0xFF_FFFF));
        assert!(out[0][12..].iter().all(|&c| c == 0));
    }

    #[test]
    fn diagonal_is_smoothed_and_symmetric() {
        // A white staircase below the main diagonal: nearest scaling gives k×k steps; xbr cuts the corners, so
        // pixels that were all black or all white in a step get mixed values.
        let pic: Vec<Vec<u8>> = (0..10)
            .map(|y| (0..10).map(|x| (x <= y) as u8).collect())
            .collect();
        let refs: Vec<&[u8]> = pic.iter().map(|r| r.as_slice()).collect();
        let k = 4;
        let out = scale(&refs, k);
        // Inside the picture (away from its edges), a corner of a step is changed from what nearest gives.
        let mut changed = 0;
        for y in 8..24 {
            for x in 8..24 {
                let nearest = if (x / k) <= (y / k) { 0xFF_FFFF } else { 0 };
                if out[y as usize][x as usize] != nearest {
                    changed += 1;
                }
            }
        }
        assert!(changed > 8, "{changed}");
        // The other three orientations give the mirrored output.
        let n = 10usize;
        let mirror = |f: &dyn Fn(usize, usize) -> (usize, usize)| -> Vec<Vec<u32>> {
            let p: Vec<Vec<u8>> = (0..n)
                .map(|y| {
                    (0..n)
                        .map(|x| {
                            let (sx, sy) = f(x, y);
                            pic[sy][sx]
                        })
                        .collect()
                })
                .collect();
            let r: Vec<&[u8]> = p.iter().map(|r| r.as_slice()).collect();
            scale(&r, k)
        };
        let s = n * k as usize;
        let hflip = mirror(&|x, y| (n - 1 - x, y));
        let vflip = mirror(&|x, y| (x, n - 1 - y));
        let both = mirror(&|x, y| (n - 1 - x, n - 1 - y));
        // Compare inside a margin of 2 source pixels, where the picture's edge (clamped) matches its mirror.
        let m = 2 * k as usize;
        for y in m..s - m {
            for x in m..s - m {
                let o = out[y][x];
                assert_eq!(hflip[y][s - 1 - x], o, "hflip {x},{y}");
                assert_eq!(vflip[s - 1 - y][x], o, "vflip {x},{y}");
                assert_eq!(both[s - 1 - y][s - 1 - x], o, "both {x},{y}");
            }
        }
    }

    #[test]
    fn rotations_match_the_shader_names() {
        // Direction 1 (up-right): F is B (0,-1), H is F (1,0), I is C (1,-1), I4 is C1 (1,-2), I5 is C4 (2,-1).
        let m = DIRS[1];
        assert_eq!((m.f, m.h, m.i), (grid(0, -1), grid(1, 0), grid(1, -1)));
        assert_eq!(
            (m.i4, m.i5, m.h5, m.f4),
            (grid(1, -2), grid(2, -1), grid(2, 0), grid(0, -2))
        );
        // Direction 2 (up-left): F is D, H is B, I is A.
        let m = DIRS[2];
        assert_eq!((m.f, m.h, m.i), (grid(-1, 0), grid(0, -1), grid(-1, -1)));
        // Direction 3 (down-left): F is H, H is D, I is G.
        let m = DIRS[3];
        assert_eq!((m.f, m.h, m.i), (grid(0, 1), grid(-1, 0), grid(-1, 1)));
    }
}

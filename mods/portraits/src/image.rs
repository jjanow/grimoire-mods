//! Turns a picture file (BMP or PNG, any size and colour depth) into the game's portrait format: 70 × 70 palette
//! indices, rows bottom-up, behind a 9-byte header (docs/re/portraits.md). Pure code, tested on the host.

/// Portrait size in pixels.
pub const W: usize = 70;
pub const H: usize = 70;
/// Header: word width, word height, word and word hot spot, one zero byte.
pub const HEADER: usize = 9;
pub const SIZE: usize = HEADER + W * H;
/// Largest picture decoded (pixels); a 32-bit game has little room to spare.
pub const MAX_PIXELS: u64 = 4096 * 4096;

/// A decoded picture, 8-bit RGBA, top row first.
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// Decodes a BMP or PNG file.
pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    if bytes.starts_with(b"BM") {
        decode_bmp(bytes)
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        decode_png(bytes)
    } else {
        Err("not a BMP or PNG file".into())
    }
}

fn u16_at(b: &[u8], o: usize) -> Result<u16, String> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| "file cut short".to_string())
}

fn u32_at(b: &[u8], o: usize) -> Result<u32, String> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "file cut short".to_string())
}

/// One channel taken out through a bit mask and scaled to 0..255.
fn channel(v: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 255;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    (((v & mask) >> shift) as u64 * 255 / max as u64) as u8
}

/// Uncompressed Windows bitmaps: 1, 4, 8, 16, 24 and 32 bits, bottom-up or top-down, bit-field masks.
fn decode_bmp(b: &[u8]) -> Result<Rgba, String> {
    let data = u32_at(b, 10)? as usize;
    let dib = u32_at(b, 14)? as usize;
    let (w, h, bpp, comp, ncol, pal_entry) = if dib == 12 {
        (
            i64::from(u16_at(b, 18)?),
            i64::from(u16_at(b, 20)?),
            u16_at(b, 24)?,
            0,
            0,
            3,
        )
    } else if dib >= 40 {
        (
            i64::from(u32_at(b, 18)? as i32),
            i64::from(u32_at(b, 22)? as i32),
            u16_at(b, 28)?,
            u32_at(b, 30)?,
            u32_at(b, 46)? as usize,
            4,
        )
    } else {
        return Err(format!("unknown BMP header ({dib} bytes)"));
    };
    let top_down = h < 0;
    let (w, h) = (w, h.abs());
    if w <= 0 || h == 0 || (w as u64) * (h as u64) > MAX_PIXELS {
        return Err(format!("picture size {w} x {h} not supported"));
    }
    let (w, h) = (w as usize, h as usize);
    // Masks: BI_BITFIELDS (3) and BI_ALPHABITFIELDS (6) give them after the 40-byte header (or inside a V4/V5).
    let (mut rm, mut gm, mut bm, mut am) = match bpp {
        16 => (0x7C00, 0x03E0, 0x001F, 0),
        32 => (0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0),
        _ => (0, 0, 0, 0),
    };
    match comp {
        0 => {}
        3 | 6 if bpp == 16 || bpp == 32 => {
            rm = u32_at(b, 54)?;
            gm = u32_at(b, 58)?;
            bm = u32_at(b, 62)?;
            if comp == 6 || dib >= 56 {
                am = u32_at(b, 66)?;
            }
        }
        1 | 2 => return Err("compressed (RLE) BMP not supported; save it uncompressed".into()),
        c => return Err(format!("BMP compression {c} not supported")),
    }
    let palette: Vec<[u8; 4]> = if bpp <= 8 {
        let n = if ncol == 0 || ncol > 1 << bpp {
            1 << bpp
        } else {
            ncol
        };
        let start = 14 + dib;
        (0..n)
            .map(|i| {
                let o = start + i * pal_entry;
                b.get(o..o + 3)
                    .map(|c| [c[2], c[1], c[0], 255])
                    .ok_or_else(|| "palette cut short".to_string())
            })
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    let stride = (w * bpp as usize).div_ceil(32) * 4;
    if !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) {
        return Err(format!("{bpp}-bit BMP not supported"));
    }
    let end = stride.checked_mul(h).and_then(|n| n.checked_add(data));
    if end.is_none_or(|e| e > b.len()) {
        return Err("pixel data cut short".into());
    }
    let mut px = vec![[0u8; 4]; w * h];
    for y in 0..h {
        let src_row = if top_down { y } else { h - 1 - y };
        let row = &b[data + src_row * stride..data + (src_row + 1) * stride];
        for x in 0..w {
            px[y * w + x] = match bpp {
                1 | 4 | 8 => {
                    let bit = x * bpp as usize;
                    let byte = row[bit / 8];
                    let idx = (byte >> (8 - bpp as usize - bit % 8)) & ((1u16 << bpp) - 1) as u8;
                    *palette.get(idx as usize).unwrap_or(&[0, 0, 0, 255])
                }
                24 => [row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255],
                16 | 32 => {
                    let v = if bpp == 16 {
                        u32::from(u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]))
                    } else {
                        u32::from_le_bytes([
                            row[x * 4],
                            row[x * 4 + 1],
                            row[x * 4 + 2],
                            row[x * 4 + 3],
                        ])
                    };
                    let a = if am == 0 { 255 } else { channel(v, am) };
                    [channel(v, rm), channel(v, gm), channel(v, bm), a]
                }
                _ => unreachable!(),
            };
        }
    }
    // A 32-bit picture whose alpha is 0 everywhere has no alpha at all.
    if am != 0 && px.iter().all(|p| p[3] == 0) {
        px.iter_mut().for_each(|p| p[3] = 255);
    }
    Ok(Rgba { w, h, px })
}

/// PNG through the `png` crate: every colour type and depth, interlaced or not, expanded to 8-bit RGBA.
fn decode_png(b: &[u8]) -> Result<Rgba, String> {
    let mut dec = png::Decoder::new_with_limits(
        std::io::Cursor::new(b),
        png::Limits {
            bytes: (MAX_PIXELS * 8) as usize,
        },
    );
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| format!("PNG: {e}"))?;
    let (w, h) = (r.info().width as usize, r.info().height as usize);
    if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_PIXELS {
        return Err(format!("picture size {w} x {h} not supported"));
    }
    let mut buf = vec![0; r.output_buffer_size().ok_or("PNG: too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| format!("PNG: {e}"))?;
    let line = info.line_size;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * line..];
        for x in 0..w {
            px.push(match info.color_type {
                png::ColorType::Rgba => {
                    [row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]]
                }
                png::ColorType::Rgb => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255],
                png::ColorType::GrayscaleAlpha => {
                    [row[x * 2], row[x * 2], row[x * 2], row[x * 2 + 1]]
                }
                png::ColorType::Grayscale => [row[x], row[x], row[x], 255],
                png::ColorType::Indexed => return Err("PNG: palette not expanded".into()),
            });
        }
    }
    Ok(Rgba { w, h, px })
}

/// Scales the picture to 70 × 70 (top row first, RGB 0..255 as floats), over black where it is transparent.
/// `crop`: fill the square, cutting the longer side's edges; otherwise the whole picture with black bars.
pub fn fit(img: &Rgba, crop: bool) -> Vec<[f32; 3]> {
    let (sw, sh) = (img.w as f32, img.h as f32);
    // The source rectangle shown and where it lands in the square.
    let (sx0, sy0, sws, shs, dx0, dy0, dws, dhs) = if crop {
        let side = sw.min(sh);
        (
            (sw - side) / 2.0,
            (sh - side) / 2.0,
            side,
            side,
            0.0,
            0.0,
            W as f32,
            H as f32,
        )
    } else if sw >= sh {
        let dh = H as f32 * sh / sw;
        (0.0, 0.0, sw, sh, 0.0, (H as f32 - dh) / 2.0, W as f32, dh)
    } else {
        let dw = W as f32 * sw / sh;
        (0.0, 0.0, sw, sh, (W as f32 - dw) / 2.0, 0.0, dw, H as f32)
    };
    let fx = sws / dws;
    let fy = shs / dhs;
    // Samples per output pixel and axis: enough to cover a shrunk picture, one for an enlarged one.
    let nx = (fx.ceil() as usize).clamp(1, 16);
    let ny = (fy.ceil() as usize).clamp(1, 16);
    let sample = |x: f32, y: f32| -> [f32; 4] {
        // Bilinear, coordinates in source pixels (centres at +0.5).
        let x = (x - 0.5).clamp(0.0, sw - 1.0);
        let y = (y - 0.5).clamp(0.0, sh - 1.0);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1));
        let (tx, ty) = (x - x0 as f32, y - y0 as f32);
        let p = |xx: usize, yy: usize| img.px[yy * img.w + xx];
        let mut out = [0.0; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let a = f32::from(p(x0, y0)[c]) * (1.0 - tx) + f32::from(p(x1, y0)[c]) * tx;
            let b = f32::from(p(x0, y1)[c]) * (1.0 - tx) + f32::from(p(x1, y1)[c]) * tx;
            *o = a * (1.0 - ty) + b * ty;
        }
        out
    };
    let mut out = vec![[0.0f32; 3]; W * H];
    for y in 0..H {
        for x in 0..W {
            let (px, py) = (x as f32 + 0.5 - dx0, y as f32 + 0.5 - dy0);
            if px < 0.0 || py < 0.0 || px > dws || py > dhs {
                continue;
            }
            let mut acc = [0.0f32; 3];
            for j in 0..ny {
                for i in 0..nx {
                    let ux = (x as f32 - dx0 + (i as f32 + 0.5) / nx as f32) * fx + sx0;
                    let uy = (y as f32 - dy0 + (j as f32 + 0.5) / ny as f32) * fy + sy0;
                    let s = sample(ux, uy);
                    let a = s[3] / 255.0;
                    for c in 0..3 {
                        acc[c] += s[c] * a;
                    }
                }
            }
            let n = (nx * ny) as f32;
            out[y * W + x] = [acc[0] / n, acc[1] / n, acc[2] / n];
        }
    }
    out
}

/// Maps the colours to the allowed palette entries (nearest colour, Floyd–Steinberg dithering if `dither`).
/// `palette` is 8-bit RGB. Returns palette indices, top row first. Panics if no entry is allowed.
pub fn quantize(
    rgb: &[[f32; 3]],
    palette: &[[u8; 3]; 256],
    allowed: &[bool; 256],
    dither: bool,
) -> Vec<u8> {
    let cands: Vec<(u8, [f32; 3])> = (0..256)
        .filter(|&i| allowed[i])
        .map(|i| {
            let c = palette[i];
            (i as u8, [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])])
        })
        .collect();
    assert!(!cands.is_empty());
    let nearest = |c: [f32; 3]| -> (u8, [f32; 3]) {
        let mut best = (cands[0].0, cands[0].1, f32::MAX);
        for &(i, p) in &cands {
            let (dr, dg, db) = (c[0] - p[0], c[1] - p[1], c[2] - p[2]);
            let rm = (c[0] + p[0]) / 2.0;
            let d = (2.0 + rm / 256.0) * dr * dr
                + 4.0 * dg * dg
                + (2.0 + (255.0 - rm) / 256.0) * db * db;
            if d < best.2 {
                best = (i, p, d);
            }
        }
        (best.0, best.1)
    };
    let mut work = rgb.to_vec();
    let mut out = vec![0u8; W * H];
    for y in 0..H {
        let rev = y % 2 == 1;
        for k in 0..W {
            let x = if rev { W - 1 - k } else { k };
            let c = work[y * W + x].map(|v| v.clamp(0.0, 255.0));
            let (i, p) = nearest(c);
            out[y * W + x] = i;
            if !dither {
                continue;
            }
            let e = [c[0] - p[0], c[1] - p[1], c[2] - p[2]];
            let dir: isize = if rev { -1 } else { 1 };
            let mut spread = |dx: isize, dy: usize, f: f32| {
                let nx = x as isize + dx;
                let ny = y + dy;
                if nx >= 0 && (nx as usize) < W && ny < H {
                    let t = &mut work[ny * W + nx as usize];
                    for c in 0..3 {
                        t[c] += e[c] * f;
                    }
                }
            };
            spread(dir, 0, 7.0 / 16.0);
            spread(-dir, 1, 3.0 / 16.0);
            spread(0, 1, 5.0 / 16.0);
            spread(dir, 1, 1.0 / 16.0);
        }
    }
    out
}

/// The game's portrait data from indices (top row first): header, then rows bottom-up.
pub fn bitmap(indices: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIZE);
    out.extend_from_slice(&(W as u16).to_le_bytes());
    out.extend_from_slice(&(H as u16).to_le_bytes());
    out.extend_from_slice(&[0; 5]);
    for y in (0..H).rev() {
        out.extend_from_slice(&indices[y * W..(y + 1) * W]);
    }
    out
}

/// The whole chain: file bytes to the game's portrait data.
pub fn convert(
    file: &[u8],
    palette: &[[u8; 3]; 256],
    allowed: &[bool; 256],
    crop: bool,
    dither: bool,
) -> Result<(Vec<u8>, usize, usize), String> {
    let img = decode(file)?;
    let rgb = fit(&img, crop);
    let idx = quantize(&rgb, palette, allowed, dither);
    Ok((bitmap(&idx), img.w, img.h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grey ramp palette: entry i = (i, i, i).
    fn grey() -> [[u8; 3]; 256] {
        let mut p = [[0u8; 3]; 256];
        for (i, c) in p.iter_mut().enumerate() {
            *c = [i as u8; 3];
        }
        p
    }

    fn bmp24(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let stride = (w * 3).div_ceil(4) * 4;
        let size = 54 + stride * h;
        let mut b = Vec::new();
        b.extend_from_slice(b"BM");
        b.extend_from_slice(&(size as u32).to_le_bytes());
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&54u32.to_le_bytes());
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(w as i32).to_le_bytes());
        b.extend_from_slice(&(h as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&24u16.to_le_bytes());
        b.extend_from_slice(&[0; 24]);
        for y in (0..h).rev() {
            let mut row = Vec::new();
            for x in 0..w {
                let [r, g, bb] = f(x, y);
                row.extend_from_slice(&[bb, g, r]);
            }
            row.resize(stride, 0);
            b.extend_from_slice(&row);
        }
        b
    }

    fn bmp8(w: usize, h: usize, top_down: bool, f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let stride = w.div_ceil(4) * 4;
        let data = 54 + 256 * 4;
        let mut b = Vec::new();
        b.extend_from_slice(b"BM");
        b.extend_from_slice(&((data + stride * h) as u32).to_le_bytes());
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&(data as u32).to_le_bytes());
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(w as i32).to_le_bytes());
        let hh = if top_down { -(h as i32) } else { h as i32 };
        b.extend_from_slice(&hh.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&8u16.to_le_bytes());
        b.extend_from_slice(&[0; 24]);
        for i in 0..256u32 {
            // Entry i = red i.
            b.extend_from_slice(&[0, 0, i as u8, 0]);
        }
        for k in 0..h {
            let y = if top_down { k } else { h - 1 - k };
            let mut row: Vec<u8> = (0..w).map(|x| f(x, y)).collect();
            row.resize(stride, 0);
            b.extend_from_slice(&row);
        }
        b
    }

    fn png_rgba(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            let mut wr = e.write_header().unwrap();
            let f = &f;
            let data: Vec<u8> = (0..h)
                .flat_map(|y| (0..w).flat_map(move |x| f(x, y)))
                .collect();
            wr.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn bmp_24_orientation_and_colour() {
        // Top half red, bottom half blue.
        let b = bmp24(10, 6, |_, y| if y < 3 { [255, 0, 0] } else { [0, 0, 255] });
        let img = decode(&b).unwrap();
        assert_eq!((img.w, img.h), (10, 6));
        assert_eq!(img.px[0], [255, 0, 0, 255]);
        assert_eq!(img.px[5 * 10 + 9], [0, 0, 255, 255]);
    }

    #[test]
    fn bmp_8_both_directions() {
        for td in [false, true] {
            let b = bmp8(5, 4, td, |x, y| (x + 10 * y) as u8);
            let img = decode(&b).unwrap();
            assert_eq!(img.px[0], [0, 0, 0, 255]);
            assert_eq!(img.px[3 * 5 + 4], [34, 0, 0, 255], "top_down {td}");
        }
    }

    #[test]
    fn png_with_alpha() {
        let p = png_rgba(4, 4, |x, _| {
            if x < 2 {
                [200, 100, 50, 255]
            } else {
                [255, 255, 255, 0]
            }
        });
        let img = decode(&p).unwrap();
        assert_eq!((img.w, img.h), (4, 4));
        assert_eq!(img.px[0], [200, 100, 50, 255]);
        assert_eq!(img.px[3][3], 0);
        // Transparent goes black.
        let rgb = fit(&img, true);
        assert!(rgb[W - 1][0] < 1.0);
        assert!((rgb[0][0] - 200.0).abs() < 1.0);
    }

    #[test]
    fn rejects() {
        assert!(decode(b"GIF89a").is_err());
        assert!(decode(b"BM").is_err());
        let mut b = bmp24(4, 4, |_, _| [0; 3]);
        b[30] = 1; // RLE8
        assert!(decode(&b).is_err());
        let b = bmp24(4, 4, |_, _| [0; 3]);
        assert!(decode(&b[..b.len() - 4]).is_err());
        // A bogus pixel offset or height must not wrap past the length check.
        let mut b = bmp24(4, 4, |_, _| [0; 3]);
        b[10..14].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert!(decode(&b).is_err());
        let mut b = bmp24(4, 4, |_, _| [0; 3]);
        b[22..26].copy_from_slice(&4000i32.to_le_bytes());
        assert!(decode(&b).is_err());
    }

    #[test]
    fn scale_and_layout() {
        // A 700 x 350 picture: left half white, right half black; cropped, the middle square shows both halves.
        let b = bmp24(700, 350, |x, _| if x < 350 { [255; 3] } else { [0; 3] });
        let img = decode(&b).unwrap();
        let rgb = fit(&img, true);
        assert!(rgb[10 * W + 5][0] > 250.0);
        assert!(rgb[10 * W + 64][0] < 5.0);
        // Fitted instead: bars above and below.
        let rgb = fit(&img, false);
        assert!(rgb[2 * W + 5][0] < 1.0);
        assert!(rgb[35 * W + 5][0] > 250.0);
        // A tiny picture is enlarged.
        let b = bmp24(2, 2, |x, _| if x == 0 { [255; 3] } else { [0; 3] });
        let rgb = fit(&decode(&b).unwrap(), true);
        assert!(rgb[35 * W][0] > 250.0 && rgb[35 * W + 69][0] < 5.0);
    }

    #[test]
    fn quantize_respects_allowed() {
        let pal = grey();
        let mut allowed = [false; 256];
        allowed[10] = true;
        allowed[200] = true;
        let rgb = vec![[120.0f32; 3]; W * H];
        for dither in [false, true] {
            let q = quantize(&rgb, &pal, &allowed, dither);
            assert!(q.iter().all(|&i| i == 10 || i == 200));
            if dither {
                // Dithering mixes both to approximate 120.
                let n200 = q.iter().filter(|&&i| i == 200).count();
                assert!(n200 > W * H / 4 && n200 < W * H * 3 / 4);
            }
        }
    }

    #[test]
    fn bitmap_is_bottom_up() {
        let mut idx = vec![1u8; W * H];
        idx[..W].fill(7); // top row
        let b = bitmap(&idx);
        assert_eq!(b.len(), SIZE);
        assert_eq!(&b[..4], &[70, 0, 70, 0]);
        assert_eq!(b[HEADER], 1);
        assert_eq!(b[SIZE - 1], 7);
    }

    #[test]
    fn convert_end_to_end() {
        let p = png_rgba(30, 50, |x, y| [(x * 8) as u8, (y * 5) as u8, 0, 255]);
        let pal = grey();
        let mut allowed = [true; 256];
        allowed[0] = false;
        let (b, w, h) = convert(&p, &pal, &allowed, true, true).unwrap();
        assert_eq!((w, h, b.len()), (30, 50, SIZE));
        assert!(b[HEADER..].iter().all(|&i| i != 0));
    }
}

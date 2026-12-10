//! `screenshot` (Pause, Scroll Lock): saves the game's picture as a PNG in `screenshots` next to the game's exe
//! (community R13; docs/re/key-map.md).
//!
//! The key is taken in the key translation of every screen (each loop's pump runs it), and in the notebook's own
//! loop (`grim_runtime::shot`, which redraws its page). The game sends a frame only when something on it changed,
//! so every whole frame that goes to the window is kept (the 1024×768 picture cut from the 8-bit DIB, about 0.8 MB
//! copied, with that call's colour table), and a press saves the kept one as an indexed PNG: what the window shows
//! at that moment. The hooks on `SetDIBitsToDevice` and `StretchDIBits` sit below info's and the notebook's (they
//! lay their panel and page on a copy of the frame and pass the copy on) and above fast-blit and fit-screen (which
//! cut and scale it), so the picture is what the player sees, at the game's resolution, whatever the window size.
//! Encoding and writing run on a thread of their own.

use grim_runtime::shot::PENDING;
use grim_runtime::{ModCtx, guard, toml};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{ID, vk_of};

/// The game's picture.
pub const W: usize = 1024;
pub const H: usize = 768;

/// Reads the `screenshot` setting: the virtual keys, and problems as log lines.
pub fn keys(settings: &toml::Table) -> (Vec<u8>, Vec<String>) {
    let mut notes = Vec::new();
    let list = match settings.get("screenshot") {
        Some(toml::Value::String(s)) => s.clone(),
        Some(_) => {
            notes.push("screenshot: not a text of key names; off".into());
            String::new()
        }
        None => String::new(),
    };
    let mut keys = Vec::new();
    for name in list.split([' ', ',']).filter(|s| !s.is_empty()) {
        match vk_of(name) {
            Some(vk) if !keys.contains(&vk) => keys.push(vk),
            Some(_) => {}
            None => notes.push(format!("screenshot: unknown key name {name:?}, skipped")),
        }
    }
    (keys, notes)
}

/// Copies the picture from a frame call into `out` (rows top first): an 8-bit bottom-up DIB (`bw` × `bh`, rows
/// padded to 4 bytes), the picture's left column `sx` and top memory row `top` (rows go down to `top` − 767).
/// False (and `out` untouched) if the picture is not inside the DIB.
pub fn crop_into(
    out: &mut Vec<u8>,
    bits: &[u8],
    bw: usize,
    bh: usize,
    sx: usize,
    top: usize,
) -> bool {
    let stride = bw.div_ceil(4) * 4;
    if sx + W > bw || top >= bh || top + 1 < H || bits.len() < stride * bh {
        return false;
    }
    out.clear();
    for r in 0..H {
        let row = (top - r) * stride + sx;
        out.extend_from_slice(&bits[row..row + W]);
    }
    true
}

/// An indexed 8-bit PNG of the picture; `pal` holds 256 colours as red, green, blue.
pub fn encode(pixels: &[u8], pal: &[[u8; 3]; 256]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, W as u32, H as u32);
    e.set_color(png::ColorType::Indexed);
    e.set_depth(png::BitDepth::Eight);
    e.set_palette(pal.iter().flatten().copied().collect::<Vec<u8>>());
    e.set_compression(png::Compression::Fast);
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(pixels).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// `Grimoire 2026-12-09 14-03-22.png`, then ` (2)`, ` (3)` ... for more in the same second.
pub fn file_name(stamp: [u16; 6], n: u32) -> String {
    let [y, mo, d, h, mi, s] = stamp;
    let more = if n > 1 {
        format!(" ({n})")
    } else {
        String::new()
    };
    format!("Grimoire {y:04}-{mo:02}-{d:02} {h:02}-{mi:02}-{s:02}{more}.png")
}

/// Writes the file under a new name (never over another).
fn save(dir: &Path, stamp: [u16; 6], png: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for n in 1..1000 {
        let p = dir.join(file_name(stamp, n));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
        {
            Ok(mut f) => {
                f.write_all(png)
                    .map_err(|e| format!("{}: {e}", p.display()))?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    Err("no free file name".into())
}

/// Local time: year, month, day, hour, minute, second.
fn now() -> [u16; 6] {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(t: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        // SAFETY: plain Win32 call filling our struct.
        unsafe { GetLocalTime(&mut t) };
        [t.year, t.month, t.day, t.hour, t.minute, t.second]
    }
    #[cfg(not(windows))]
    {
        [1970, 1, 1, 0, 0, 0]
    }
}

/// Reads an 8-bit DIB's header: width, height (bottom-up only) and its colour table as red, green, blue.
///
/// # Safety
/// `bmi` points to a valid BITMAPINFO (the game passes it to gdi32 in the same call).
unsafe fn read_bmi(bmi: usize) -> Option<(usize, usize, [[u8; 3]; 256])> {
    let p = bmi as *const u8;
    // SAFETY: per the contract; unaligned reads of the header's fixed fields.
    let (hsize, bw, bh, bpp, comp, used) = unsafe {
        (
            (p as *const u32).read_unaligned(),
            (p.add(4) as *const i32).read_unaligned(),
            (p.add(8) as *const i32).read_unaligned(),
            (p.add(14) as *const u16).read_unaligned(),
            (p.add(16) as *const u32).read_unaligned(),
            (p.add(32) as *const u32).read_unaligned(),
        )
    };
    if bpp != 8 || comp != 0 || !(40..=124).contains(&hsize) || used > 256 || bw <= 0 || bh <= 0 {
        return None;
    }
    let n = if used == 0 { 256 } else { used as usize };
    let mut pal = [[0u8; 3]; 256];
    for (k, e) in pal.iter_mut().enumerate().take(n) {
        // SAFETY: gdi32 reads the same table in this call; RGBQUAD is blue, green, red, 0.
        let q = unsafe { p.add(hsize as usize + 4 * k) };
        // SAFETY: as above.
        *e = unsafe { [*q.add(2), *q.add(1), *q] };
    }
    Some((bw as usize, bh as usize, pal))
}

/// The picture as last sent to the window (rows top first) and its colours; empty before the first frame.
struct Shown {
    pixels: Vec<u8>,
    pal: [[u8; 3]; 256],
}
static SHOWN: Mutex<Shown> = Mutex::new(Shown {
    pixels: Vec::new(),
    pal: [[0; 3]; 256],
});

/// A frame call: a whole picture is kept (the game sends a frame only when something on it changed, so the last
/// one is what the window shows), then saved if a screenshot is pending. The picture is the left 1024 columns and
/// the bottom 768 rows of the source rectangle (the game sends 1025×769 with the extra row above the window's top
/// and the extra column right of its edge: destination 0,−1 windowed). `sx`, `sy`: the source rectangle's left
/// column and bottom row (a bottom-up DIB counts rows from the bottom), `sw` × `sh` its size.
fn frame(bits: usize, bmi: usize, usage: u32, (sx, sy, sw, sh): (i32, i32, i32, i32)) {
    if bits == 0 || bmi == 0 || usage != 0 || sx < 0 || sy < 0 || sw < W as i32 || sh < H as i32 {
        return;
    }
    // SAFETY: the BITMAPINFO gdi32 gets in this call.
    let Some((bw, bh, pal)) = (unsafe { read_bmi(bmi) }) else {
        return;
    };
    let stride = bw.div_ceil(4) * 4;
    // SAFETY: a bottom-up 8-bit DIB of `bh` rows holds `stride * bh` bytes; gdi32 reads them in this call.
    let src = unsafe { std::slice::from_raw_parts(bits as *const u8, stride * bh) };
    let top = (sy as usize) + H - 1;
    let Ok(mut shown) = SHOWN.lock() else {
        return;
    };
    if crop_into(&mut shown.pixels, src, bw, bh, sx as usize, top) {
        shown.pal = pal;
        drop(shown);
        if PENDING.load(Ordering::Relaxed) {
            take();
        }
    }
}

/// Saves the picture last sent to the window, if a screenshot is pending (encoding and writing on a thread).
pub fn take() {
    if !PENDING.swap(false, Ordering::Relaxed) {
        return;
    }
    let (pixels, pal) = match SHOWN.lock() {
        Ok(s) if s.pixels.len() == W * H => (s.pixels.clone(), s.pal),
        _ => {
            grim_runtime::log(&format!("{ID}: screenshot: no picture yet"));
            return;
        }
    };
    let stamp = now();
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.join("screenshots")))
    else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("grim-screenshot".into())
        .spawn(move || {
            let r = encode(&pixels, &pal).and_then(|png| save(&dir, stamp, &png));
            match r {
                Ok(p) => grim_runtime::log(&format!(
                    "{ID}: screenshot saved: screenshots\\{}",
                    p.file_name().unwrap_or_default().to_string_lossy()
                )),
                Err(e) => grim_runtime::log(&format!("{ID}: screenshot not saved: {e}")),
            }
        });
}

static SET_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);
static STRETCH_DIB_ORIG: AtomicUsize = AtomicUsize::new(0);

type SetDibFn =
    extern "system" fn(isize, i32, i32, u32, u32, i32, i32, u32, u32, usize, usize, u32) -> i32;
type StretchDibFn = extern "system" fn(
    isize,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    i32,
    usize,
    usize,
    u32,
    u32,
) -> i32;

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
    if start == 0 && w <= i32::MAX as u32 && h <= i32::MAX as u32 {
        // SAFETY: the BITMAPINFO of this call; all lines must be given (as fit-screen asks).
        let all = unsafe { read_bmi_height(bmi) } == Some(lines as usize);
        if all {
            guard::call(ID, || frame(bits, bmi, usage, (sx, sy, w as i32, h as i32)));
        }
    }
    // SAFETY: what the import slot held before our hook; same signature.
    let orig: SetDibFn = unsafe { std::mem::transmute(SET_DIB_ORIG.load(Ordering::Relaxed)) };
    orig(dc, x, y, w, h, sx, sy, start, lines, bits, bmi, usage)
}

/// The DIB's height from its BITMAPINFO (bottom-up only).
///
/// # Safety
/// `bmi` is null or points to a valid BITMAPINFO.
unsafe fn read_bmi_height(bmi: usize) -> Option<usize> {
    if bmi == 0 {
        return None;
    }
    // SAFETY: per the contract.
    let h = unsafe { ((bmi + 8) as *const i32).read_unaligned() };
    (h > 0).then_some(h as usize)
}

#[allow(clippy::too_many_arguments)]
extern "system" fn stretch_dib_detour(
    dc: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    bits: usize,
    bmi: usize,
    usage: u32,
    rop: u32,
) -> i32 {
    // The game's wrapper 0x625EEC gives the same source rectangle as for `SetDIBitsToDevice` (0x625E7C).
    guard::call(ID, || frame(bits, bmi, usage, (sx, sy, sw, sh)));
    // SAFETY: what the import slot held before our hook; same signature.
    let orig: StretchDibFn =
        unsafe { std::mem::transmute(STRETCH_DIB_ORIG.load(Ordering::Relaxed)) };
    orig(dc, x, y, w, h, sx, sy, sw, sh, bits, bmi, usage, rop)
}

/// Sets the keys and hooks the two frame calls (only with a key set).
pub fn install(ctx: &mut ModCtx, keys: &[u8]) -> Result<(), String> {
    if keys.is_empty() {
        return Ok(());
    }
    // SAFETY: the detours have the exact signatures of the functions they replace.
    unsafe {
        let o = ctx.hook_import(
            "GDI32.dll",
            "SetDIBitsToDevice",
            set_dib_detour as *const () as usize,
        )?;
        SET_DIB_ORIG.store(o, Ordering::Relaxed);
        let o = ctx.hook_import(
            "GDI32.dll",
            "StretchDIBits",
            stretch_dib_detour as *const () as usize,
        )?;
        STRETCH_DIB_ORIG.store(o, Ordering::Relaxed);
    }
    for &vk in keys {
        grim_runtime::shot::KEYS[vk as usize].store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_takes_the_shown_picture() {
        // A 1152×804 bottom-up DIB as the game's: vb row v (from the top) is memory row 803 − v. The game sends
        // vb rows 0..=768 at window rows −1..=767 (source bottom row 35, 769 rows), so the window shows vb rows
        // 1..=768: the picture's top is memory row 35 + 767 = 802.
        let (bw, bh) = (1152, 804);
        let mut bits = vec![0u8; bw * bh];
        for v in 0..bh {
            for c in 0..bw {
                bits[(bh - 1 - v) * bw + c] = ((v * 7 + c) % 251) as u8;
            }
        }
        let mut p = Vec::new();
        assert!(crop_into(&mut p, &bits, bw, bh, 0, 35 + H - 1));
        assert_eq!(p.len(), W * H);
        // Window row 0 = vb row 1.
        assert_eq!(p[0], 7);
        assert_eq!(p[5 * W + 9], 51);
        assert_eq!(p[(H - 1) * W + W - 1], ((H * 7 + W - 1) % 251) as u8);
        assert!(!crop_into(&mut p, &bits, bw, bh, 200, 802));
        assert!(!crop_into(&mut p, &bits, bw, bh, 0, 700));
        assert_eq!(p.len(), W * H);
    }

    #[test]
    fn png_round_trip() {
        let pixels: Vec<u8> = (0..W * H).map(|i| (i % 256) as u8).collect();
        let mut pal = [[0u8; 3]; 256];
        for (i, p) in pal.iter_mut().enumerate() {
            *p = [i as u8, 255 - i as u8, (i * 3) as u8];
        }
        let png = encode(&pixels, &pal).unwrap();
        let mut d = png::Decoder::new(std::io::Cursor::new(png));
        d.set_transformations(png::Transformations::EXPAND);
        let mut r = d.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (W as u32, H as u32));
        assert_eq!(info.color_type, png::ColorType::Rgb);
        let px = |i: usize| &buf[i * 3..i * 3 + 3];
        assert_eq!(px(0), &pal[0]);
        assert_eq!(px(W + 7), &pal[(W + 7) % 256]);
    }

    #[test]
    fn names() {
        assert_eq!(
            file_name([2026, 12, 9, 7, 3, 22], 1),
            "Grimoire 2026-12-09 07-03-22.png"
        );
        assert_eq!(
            file_name([2026, 12, 9, 7, 3, 22], 2),
            "Grimoire 2026-12-09 07-03-22 (2).png"
        );
        /// Removes the test's own folder when the test ends, passed or not: the two files it wrote, then the
        /// folder (empty by then).
        struct Cleanup(PathBuf, Vec<PathBuf>);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for f in &self.1 {
                    let _ = std::fs::remove_file(f);
                }
                let _ = std::fs::remove_dir(&self.0);
            }
        }
        let dir = std::env::temp_dir().join(format!("grim-shot-test-{}", std::process::id()));
        let mut c = Cleanup(dir.clone(), Vec::new());
        c.1.push(dir.join(file_name([2026, 1, 2, 3, 4, 5], 1)));
        c.1.push(dir.join(file_name([2026, 1, 2, 3, 4, 5], 2)));
        let a = save(&dir, [2026, 1, 2, 3, 4, 5], b"a").unwrap();
        let b = save(&dir, [2026, 1, 2, 3, 4, 5], b"b").unwrap();
        assert_ne!(a, b);
        assert_eq!(c.1, [a.clone(), b]);
        assert_eq!(std::fs::read(&a).unwrap(), b"a");
        drop(c);
        assert!(!dir.exists());
    }
}

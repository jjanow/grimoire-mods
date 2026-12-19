//! The game's own interface art for the panels, read at run time from the player's copy of the game (the data pack
//! BUNDLE-Z.RSF beside Grimoire.exe; format docs/re/data-pack.md, pieces docs/re/side-panels.md "Look"). Nothing
//! of the game's is stored in this repo: the pieces are named, found in the pack, decoded and kept in memory.
//!
//! Pieces: the stone wall, the cracked-earth fill and the red leather of the brown window set (GUIWAD2.DAT, the
//! set the exploring screen and Quest Notes window use), the HPS/SPI/VIT/MAG bar gradients (GUI014.BMP), the
//! parchment (GUI072.BMP), the palette (TRUERGB.PAL) and the bitmap fonts (*.FGF). Any piece missing or not the
//! expected size: no art, the panels draw flat colours and GDI text instead. F3's map icons (MAPPAK.DAT,
//! MCGPAK.DAT) for the map panel are optional: without them only that panel falls back to plain lines.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

/// An RGB picture (0x00RRGGBB, top row first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Img {
    pub fn at(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.w + x) as usize]
    }
}

/// A bitmap font (FGF): 96 characters from the space, one coverage byte (0 or 255) a pixel at 1×.
#[derive(Clone, Debug)]
pub struct Font {
    /// Cell height.
    pub h: i32,
    /// Advance widths.
    pub adv: [u8; 96],
    /// Each glyph's top row below the cell's top (from the second table: the glyph's height, all glyphs ending on
    /// the same row).
    pub top: [u8; 96],
    /// Glyph masks, `h` rows of `width(k)` bytes each.
    glyphs: Vec<Vec<u8>>,
    /// Stored width of each glyph (whole bytes of bits).
    gw: [u8; 96],
}

impl Font {
    /// Glyph index of a character (`?` for one the font lacks; a few typographic ones mapped to ASCII).
    pub fn index(c: char) -> usize {
        let c = match c {
            '×' => 'x',
            '▼' | '↓' => 'v',
            '·' | '•' => '-',
            '–' | '—' => '-',
            '‘' | '’' => '\'',
            '“' | '”' => '"',
            c => c,
        };
        let u = c as u32;
        if (32..128).contains(&u) {
            (u - 32) as usize
        } else {
            ('?' as u32 - 32) as usize
        }
    }
    /// `s` with the symbols the mods' texts use spelt in ASCII (the fonts hold only ASCII).
    pub fn ascii(s: &str) -> std::borrow::Cow<'_, str> {
        if s.is_ascii() {
            return std::borrow::Cow::Borrowed(s);
        }
        let mut o = String::with_capacity(s.len() + 8);
        for c in s.chars() {
            match c {
                '…' => o.push_str("..."),
                '→' => o.push_str("->"),
                '≤' => o.push_str("<="),
                '≥' => o.push_str(">="),
                '≠' => o.push_str("!="),
                '±' => o.push_str("+-"),
                '−' => o.push('-'),
                '\u{A7}' => o.push('S'),
                c => o.push(c),
            }
        }
        std::borrow::Cow::Owned(o)
    }
    pub fn glyph(&self, k: usize) -> (&[u8], i32) {
        (&self.glyphs[k], i32::from(self.gw[k]))
    }

    /// Decodes an FGF file: byte 0 bytes a row (at most), byte 1 cell height, 96 advance widths, 96 baseline
    /// heights, then 96 slots of `bytes × height`, each glyph's rows packed `ceil(width / 8)` bytes, high bit first.
    /// Only the glyph's own rows (its height from the second table) count: the slot's other bytes are leftovers.
    pub fn parse(d: &[u8]) -> Option<Font> {
        let (bpr, h) = (usize::from(*d.first()?), usize::from(*d.get(1)?));
        if bpr == 0 || h == 0 || d.len() != 2 + 96 * 2 + 96 * bpr * h {
            return None;
        }
        let adv: [u8; 96] = d[2..98].try_into().ok()?;
        let base: [u8; 96] = d[98..194].try_into().ok()?;
        // Glyphs end on the same row: the tallest one's height is that row (some lower-case letters are taller
        // than the capitals). Stored from their top row.
        let cap = base[1..95].iter().copied().max()?.min(h as u8);
        let mut top = [0u8; 96];
        let mut gw = [0u8; 96];
        let mut glyphs = Vec::with_capacity(96);
        for k in 0..96 {
            top[k] = cap.saturating_sub(base[k]);
            let rs = (usize::from(adv[k]).div_ceil(8)).clamp(1, bpr);
            gw[k] = (rs * 8) as u8;
            let slot = &d[194 + k * bpr * h..194 + (k + 1) * bpr * h];
            let mut g = vec![0u8; rs * 8 * h];
            for r in 0..h.min(usize::from(base[k])) {
                for b in 0..rs * 8 {
                    if slot[r * rs + b / 8] >> (7 - b % 8) & 1 != 0 {
                        g[r * rs * 8 + b] = 255;
                    }
                }
            }
            glyphs.push(g);
        }
        Some(Font {
            h: h as i32,
            adv,
            top,
            glyphs,
            gw,
        })
    }
}

/// Fonts the panels use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// INFOFONT: the heavy one (titles, names).
    Text,
    /// DATA: the light one the name plates use (plain text).
    Data,
    /// PARCHMNT: the Quest Notes' handwriting.
    Parch,
    /// BANNER: the screens' gothic titles ("INVENTORY WORKSHOP"); from the window kit ([`kit`]), INFOFONT
    /// without it.
    Banner,
}

pub struct Art {
    pub wall: Img,
    pub earth: Img,
    pub leather: Img,
    /// Four 8-row bands (black, six gradient rows, black): hit points, spirit, vitality, magic.
    pub bars: Img,
    pub parch: Img,
    pub text: Font,
    pub data: Font,
    pub parchf: Font,
    /// The game palette (TRUERGB.PAL, 8-bit RGB).
    pub pal: [u32; 256],
    /// F3's map icons; None if they can't be read (the map panel then draws plain lines).
    pub map: Option<MapIcons>,
}

/// F3's map icons (docs/re/side-panels-data.md section 4, "Icons"): MAPPAK.DAT, 16 × 16 one-bit masks drawn in one
/// colour (walls, doors, stairs, the cell markers; record 0x29 bytes, 0x5337F0), and MCGPAK.DAT, 16 × 16 pictures
/// in palette indices, 0 clear (the party arrow, the route, the breadcrumbs, footnotes, havens; record 0x109 bytes,
/// 0x4B4BC0). Both stored with a 9-byte header and the rows bottom-up; kept here top row first.
pub struct MapIcons {
    /// Bit 15 - x of row y: ink.
    pub masks: Vec<[u16; 16]>,
    /// Palette index of (x, y) at `16·y + x`; 0 clear.
    pub pics: Vec<[u8; 256]>,
}

pub const ICON: usize = 16;

impl MapIcons {
    pub fn parse(mappak: &[u8], mcgpak: &[u8]) -> Option<MapIcons> {
        let head =
            |r: &[u8], bpp: u8| r[0] == 16 && r[1] == 0 && r[2] == 16 && r[3] == 0 && r[8] == bpp;
        let mut masks = Vec::new();
        for r in mappak.as_chunks::<0x29>().0 {
            if !head(r, 1) {
                return None;
            }
            let mut m = [0u16; 16];
            for (y, row) in m.iter_mut().enumerate() {
                let o = 9 + (15 - y) * 2;
                *row = u16::from_be_bytes([r[o], r[o + 1]]);
            }
            masks.push(m);
        }
        let mut pics = Vec::new();
        for r in mcgpak.as_chunks::<0x109>().0 {
            if !head(r, 0) {
                return None;
            }
            let mut p = [0u8; 256];
            for y in 0..16 {
                p[y * 16..y * 16 + 16].copy_from_slice(&r[9 + (15 - y) * 16..9 + (16 - y) * 16]);
            }
            pics.push(p);
        }
        (!masks.is_empty() && !pics.is_empty()).then_some(MapIcons { masks, pics })
    }
}

impl Art {
    pub fn font(&self, f: Face) -> &Font {
        match f {
            Face::Text => &self.text,
            Face::Data => &self.data,
            Face::Parch => &self.parchf,
            Face::Banner => kit().and_then(|k| k.banner.as_ref()).unwrap_or(&self.text),
        }
    }
}

/// A picture with its see-through pixels (palette index 0): RGB and a coverage mask (255 opaque, 0 clear).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub img: Img,
    pub mask: Vec<u8>,
}

/// The game's window pieces, for screens drawn in its style (the character screen, PLAN 2.96; docs/re/
/// character-screen.md "Game look"). Optional: loaded on first use, apart from [`Art`], so side-panels' look
/// never depends on it; any piece missing or not its expected size, and there is no kit.
pub struct Kit {
    /// GUIWAD2 piece 3: the stone the Inventory Workshop's grid cells look cut from (64×64).
    pub stone: Img,
    /// GUI064: a gold frame with a gem in each corner and a demon head at the top (140×140); looks like the review
    /// screen's border.
    pub frame: Sprite,
    /// GUI068: a small gold frame with gems (78×80).
    pub frame_small: Sprite,
    /// The Inventory Workshop's craft buttons (128×98), as the game shows them (rig s100): GUI085 black, a craft
    /// that can't be used; GUI084 dark red, one that can; GUI086 red, the craft picked (after a click on it).
    pub button_dead: Sprite,
    pub button: Sprite,
    pub button_on: Sprite,
    /// BANNER.FGF, the screens' gothic titles.
    pub banner: Option<Font>,
}

static KIT: OnceLock<Option<Kit>> = OnceLock::new();

/// The window kit, loaded on first use; None if it can't be read (logged once).
pub fn kit() -> Option<&'static Kit> {
    KIT.get_or_init(|| {
        let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        match load_kit(&dir) {
            Ok(k) => Some(k),
            Err(e) => {
                grim_runtime::log(&format!(
                    "{}: the game's window pieces could not be read ({e}); plain frames instead",
                    crate::ID
                ));
                None
            }
        }
    })
    .as_ref()
}

/// A picture in the pack's format with its index-0 pixels clear.
pub(crate) fn sprite(d: &[u8], pal: &[u32; 256]) -> Option<(Sprite, usize)> {
    let (img, n) = picture(d, pal)?;
    let (w, h) = (img.w as usize, img.h as usize);
    let mut mask = vec![0u8; w * h];
    for y in 0..h {
        let src = &d[9 + (h - 1 - y) * w..9 + (h - y) * w];
        for (x, &b) in src.iter().enumerate() {
            mask[y * w + x] = if b == 0 { 0 } else { 255 };
        }
    }
    Some((Sprite { img, mask }, n))
}

fn load_kit(dir: &Path) -> Result<Kit, String> {
    let mut pack = Pack::open(dir)?;
    let pal = palette(&pack.read("TRUERGB.PAL")?)?;
    let wad = pack.read("GUIWAD2.DAT")?;
    let mut o = 0;
    let mut stone = None;
    for i in 0..4 {
        let (sp, n) = sprite(&wad[o..], &pal).ok_or("GUIWAD2.DAT: bad picture")?;
        if i == 3 {
            stone = Some(sp.img);
        }
        o += n;
    }
    let stone = stone
        .filter(|p| p.w == 64 && p.h == 64)
        .ok_or("GUIWAD2.DAT: piece 3 not 64x64")?;
    let mut bmp = |name: &str, w: i32, h: i32| -> Result<Sprite, String> {
        match sprite(&pack.read(name)?, &pal) {
            Some((s, _)) if s.img.w == w && s.img.h == h => Ok(s),
            _ => Err(format!("{name}: not a {w}x{h} picture")),
        }
    };
    let frame = bmp("GUI064.BMP", 140, 140)?;
    let frame_small = bmp("GUI068.BMP", 78, 80)?;
    let button_dead = bmp("GUI085.BMP", 128, 98)?;
    let button = bmp("GUI084.BMP", 128, 98)?;
    let button_on = bmp("GUI086.BMP", 128, 98)?;
    let banner = pack.read("BANNER.FGF").ok().and_then(|d| Font::parse(&d));
    Ok(Kit {
        stone,
        frame,
        frame_small,
        button_dead,
        button,
        button_on,
        banner,
    })
}

static ART: OnceLock<Option<Art>> = OnceLock::new();

/// The art, loaded on first use from the game's folder (the folder of the running exe); None if it can't be read.
pub fn get() -> Option<&'static Art> {
    ART.get_or_init(|| {
        let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        match load(&dir) {
            Ok(a) => Some(a),
            Err(e) => {
                grim_runtime::log(&format!(
                    "{}: the game's art could not be read ({e}); flat colours instead",
                    crate::ID
                ));
                None
            }
        }
    })
    .as_ref()
}

/// The data pack beside the exe: its entry table and the XOR keys from the exe.
pub(crate) struct Pack {
    f: std::fs::File,
    keys: Vec<Vec<u8>>,
    list: Vec<(String, u32, u32)>,
}

impl Pack {
    pub(crate) fn open(dir: &Path) -> Result<Pack, String> {
        let exe =
            std::fs::read(dir.join("Grimoire.exe")).map_err(|e| format!("Grimoire.exe: {e}"))?;
        let keys = exe_keys(&exe).ok_or("no pack keys in the exe")?;
        let mut f = std::fs::File::open(dir.join("BUNDLE-Z.RSF"))
            .map_err(|e| format!("BUNDLE-Z.RSF: {e}"))?;
        let list = entries(&mut f).map_err(|e| format!("pack table: {e}"))?;
        Ok(Pack { f, keys, list })
    }

    /// An entry's bytes, decoded.
    pub(crate) fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let &(_, size, offs) = self
            .list
            .iter()
            .find(|e| e.0 == name)
            .ok_or_else(|| format!("{name} not in the pack"))?;
        let mut d = vec![0u8; size as usize];
        self.f
            .seek(SeekFrom::Start(u64::from(offs)))
            .and_then(|_| self.f.read_exact(&mut d))
            .map_err(|e| format!("{name}: {e}"))?;
        let k = &self.keys[size as usize % 4];
        for (i, b) in d.iter_mut().enumerate() {
            *b ^= k[i % k.len()];
        }
        Ok(d)
    }
}

/// TRUERGB.PAL: 256 entries of 6-bit RGB, as 8-bit 0x00RRGGBB.
pub(crate) fn palette(raw: &[u8]) -> Result<[u32; 256], String> {
    if raw.len() != 768 {
        return Err("TRUERGB.PAL: not 768 bytes".into());
    }
    let mut pal = [0u32; 256];
    for (i, c) in pal.iter_mut().enumerate() {
        let v = |k: usize| {
            let v = u32::from(raw[i * 3 + k] & 0x3F);
            (v << 2) | (v >> 4)
        };
        *c = v(0) << 16 | v(1) << 8 | v(2);
    }
    Ok(pal)
}

/// The four XOR keys: pointer table at 0x6B5620 in the exe (preferred base), each to a NUL-ended string.
fn exe_keys(exe: &[u8]) -> Option<Vec<Vec<u8>>> {
    const KEY_TABLE: u32 = 0x006B_5620;
    let u16at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32at = |o: usize| {
        exe.get(o..o + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let pe = u32at(0x3C)? as usize;
    let nsec = usize::from(u16at(pe + 6)?);
    let opt = usize::from(u16at(pe + 20)?);
    let base = u32at(pe + 24 + 28)?;
    let off = |va: u32| -> Option<usize> {
        (0..nsec).find_map(|i| {
            let o = pe + 24 + opt + i * 40;
            let (vsize, rva, rsize, raw) = (
                u32at(o + 8)?,
                u32at(o + 12)?,
                u32at(o + 16)?,
                u32at(o + 20)?,
            );
            let r = va.checked_sub(base)?;
            (r >= rva && r < rva + vsize.max(rsize)).then(|| (r - rva + raw) as usize)
        })
    };
    let mut keys = Vec::new();
    for i in 0..4 {
        let p = u32at(off(KEY_TABLE + 4 * i)?)?;
        let o = off(p)?;
        let end = exe[o..].iter().position(|&b| b == 0)?;
        let k = exe[o..o + end].to_vec();
        if k.is_empty() {
            return None;
        }
        keys.push(k);
    }
    Some(keys)
}

/// The pack's entry table: (name, size, file offset).
fn entries(f: &mut std::fs::File) -> std::io::Result<Vec<(String, u32, u32)>> {
    let mut hdr = [0u8; 0xB4];
    f.read_exact(&mut hdr)?;
    let nt = i16::from_le_bytes([hdr[0xA6], hdr[0xA7]]).max(0) as usize;
    let ne = i16::from_le_bytes([hdr[0xA8], hdr[0xA9]]).max(0) as usize;
    f.seek(SeekFrom::Current((nt * 8) as i64))?;
    let mut t = vec![0u8; ne * 0x1A];
    f.read_exact(&mut t)?;
    Ok(t.chunks(0x1A)
        .map(|e| {
            let name = e[..13].split(|&b| b == 0).next().unwrap_or(&[]);
            let name = String::from_utf8_lossy(name).to_ascii_uppercase();
            let size = u32::from_le_bytes([e[0xE], e[0xF], e[0x10], e[0x11]]);
            let offs = u32::from_le_bytes([e[0x12], e[0x13], e[0x14], e[0x15]]);
            (name, size, offs)
        })
        .collect())
}

/// Decodes a picture in the pack's format: width, height (words), three more words and a byte, then the
/// palette indices, rows bottom-up. Returns it and the bytes it took.
fn picture(d: &[u8], pal: &[u32; 256]) -> Option<(Img, usize)> {
    let w = usize::from(u16::from_le_bytes([*d.first()?, *d.get(1)?]));
    let h = usize::from(u16::from_le_bytes([*d.get(2)?, *d.get(3)?]));
    let n = 9 + w * h;
    if w == 0 || h == 0 || d.len() < n {
        return None;
    }
    let mut px = vec![0u32; w * h];
    for y in 0..h {
        let src = &d[9 + (h - 1 - y) * w..9 + (h - y) * w];
        for (x, &b) in src.iter().enumerate() {
            px[y * w + x] = pal[usize::from(b)];
        }
    }
    Some((
        Img {
            w: w as i32,
            h: h as i32,
            px,
        },
        n,
    ))
}

fn load(dir: &Path) -> Result<Art, String> {
    let mut pack = Pack::open(dir)?;
    let mut read = |name: &str| pack.read(name);
    let pal = palette(&read("TRUERGB.PAL")?)?;
    let pic = |d: &[u8], w: i32, h: i32, what: &str| -> Result<Img, String> {
        match picture(d, &pal) {
            Some((img, _)) if img.w == w && img.h == h => Ok(img),
            _ => Err(format!("{what}: not a {w}x{h} picture")),
        }
    };
    // The window set: a run of pictures; 0 the wall, 1 the earth, 4 the leather.
    let wad = read("GUIWAD2.DAT")?;
    let mut set = Vec::new();
    let mut o = 0;
    while o < wad.len() && set.len() < 5 {
        let (img, n) = picture(&wad[o..], &pal).ok_or("GUIWAD2.DAT: bad picture")?;
        set.push(img);
        o += n;
    }
    let want = [(0, 64, 64), (1, 128, 128), (4, 64, 64)];
    for (i, w, h) in want {
        if set.get(i).is_none_or(|p| p.w != w || p.h != h) {
            return Err(format!("GUIWAD2.DAT: piece {i} not {w}x{h}"));
        }
    }
    let leather = set.swap_remove(4);
    let earth = set.swap_remove(1);
    let wall = set.swap_remove(0);
    let bars = pic(&read("GUI014.BMP")?, 46, 32, "GUI014.BMP")?;
    let parch = pic(&read("GUI072.BMP")?, 640, 480, "GUI072.BMP")?;
    let map = match (read("MAPPAK.DAT"), read("MCGPAK.DAT")) {
        (Ok(a), Ok(b)) => MapIcons::parse(&a, &b),
        _ => None,
    };
    if map.is_none() {
        grim_runtime::log(&format!(
            "{}: F3's map icons could not be read; the map panel draws plain lines",
            crate::ID
        ));
    }
    let mut font = |n: &str| Font::parse(&read(n)?).ok_or_else(|| format!("{n}: not a font"));
    Ok(Art {
        pal,
        map,
        wall,
        earth,
        leather,
        bars,
        parch,
        text: font("INFOFONT.FGF")?,
        data: font("DATA.FGF")?,
        parchf: font("PARCHMNT.FGF")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_layout() {
        // Two-byte rows, height 2; 'A' (index 33) 9 wide: rows of two bytes; 'I' 6 wide: rows of one byte.
        let (bpr, h) = (2usize, 2usize);
        let mut d = vec![bpr as u8, h as u8];
        let mut adv = [4u8; 96];
        adv[33] = 9;
        adv[41] = 6;
        let mut base = [2u8; 96];
        base[41] = 1;
        d.extend_from_slice(&adv);
        d.extend_from_slice(&base);
        let mut g = vec![0u8; 96 * bpr * h];
        // 'A': row 0 = 1000_0000 0000_0000, row 1 = 0000_0000 1000_0000.
        g[33 * 4] = 0x80;
        g[33 * 4 + 3] = 0x80;
        // 'I': rows packed one byte each, one row high: row 0 = 0x80; its second row is a leftover.
        g[41 * 4] = 0x80;
        g[41 * 4 + 1] = 0x40;
        d.extend_from_slice(&g);
        let f = Font::parse(&d).unwrap();
        let (a, aw) = f.glyph(33);
        assert_eq!(aw, 16);
        assert_eq!((a[0], a[16 + 8]), (255, 255));
        let (i, iw) = f.glyph(41);
        assert_eq!(iw, 8);
        assert_eq!((i[0], i[8 + 1]), (255, 0));
        assert_eq!((f.top[33], f.top[41]), (0, 1));
        assert!(Font::parse(&d[..d.len() - 1]).is_none());
        assert_eq!(Font::index('×'), Font::index('x'));
        assert_eq!(Font::index('é'), Font::index('?'));
        assert_eq!(Font::ascii("a ≠ b … c → d"), "a != b ... c -> d");
    }

    /// The real pack, when this machine has the game (skipped otherwise).
    #[test]
    fn loads_from_the_game() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let dir = Path::new(&home)
            .join(".local/share/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar");
        if !dir.join("BUNDLE-Z.RSF").exists() {
            return;
        }
        let a = load(&dir).unwrap();
        assert_eq!((a.wall.w, a.earth.w, a.parch.h), (64, 128, 480));
        // The bars' second row is a bright red.
        assert_eq!(a.bars.at(20, 1) >> 16, 255);
        assert_eq!(a.text.h, 17);
        // F3's icons: 85 masks, 60 pictures; the party arrow for north (7) points up: its head (the widest row)
        // lies in the upper half.
        let m = a.map.as_ref().unwrap();
        assert_eq!((m.masks.len(), m.pics.len()), (85, 60));
        let width = |y: usize| {
            m.pics[7][y * 16..y * 16 + 16]
                .iter()
                .filter(|&&v| v != 0)
                .count()
        };
        let widest = (0..16).max_by_key(|&y| (width(y), 16 - y)).unwrap();
        assert!(widest < 8, "north arrow upside down (widest row {widest})");
    }
}

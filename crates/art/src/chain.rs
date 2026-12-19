//! The game's window border (the gold chain of the Inventory Workshop, the message box and the equipment screen)
//! and the dragons of the 3D view's trim, read at run time from the player's copy (docs/re/panel-art.md).
//!
//! The border pieces come from the widget set the player's game uses: `GUIWAD<n>.DAT`, n = 1 + the dword at
//! offset 0x20 of `game.cfg` (4, the gold set GUIWAD5, in a stock config); piece 11 the horizontal edge, 12 the
//! vertical edge, 13 the corner. The dragons are the side strips of `VPTRIM.BMP` (580×450): the 20 columns each
//! side outside the 540-wide view, the part the equipment screen leaves showing. Optional apart from the rest of
//! the art: anything missing and there is no chain (the screens keep their earlier frames).

use crate::art::{self, Img, Sprite};
use std::path::Path;
use std::sync::OnceLock;

/// The border pieces at the game's size, and the dragon strips.
pub struct Chain {
    /// Which `GUIWAD` (1..=5) they came from.
    pub set: u8,
    /// Piece 11: the horizontal edge (128×16 in every set), repeated along the top and bottom from the left end.
    pub h: Sprite,
    /// Piece 12: the vertical edge (16×128), repeated down both sides from the top.
    pub v: Sprite,
    /// Piece 13: the corner (18×18), also centred on the top edge.
    pub corner: Sprite,
    /// The view trim's left and right strips (20×450 each), None without `VPTRIM.BMP`.
    pub dragons: Option<(Sprite, Sprite)>,
}

/// The trim's size and the view inside it (the strips are the columns left and right of the view).
const TRIM: (i32, i32) = (580, 450);
const VIEW_X: (i32, i32) = (20, 560);

static CHAIN: OnceLock<Option<Chain>> = OnceLock::new();

/// The chain, loaded on first use; None if it can't be read (logged once).
pub fn chain() -> Option<&'static Chain> {
    CHAIN
        .get_or_init(|| {
            let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
            match load(&dir) {
                Ok(c) => Some(c),
                Err(e) => {
                    grim_runtime::log(&format!(
                        "{}: the game's chain border could not be read ({e}); gold frames instead",
                        crate::ID
                    ));
                    None
                }
            }
        })
        .as_ref()
}

/// The widget set the game loads (`game.cfg` dword +0x20, 0-based); the gold set 5 when the file is missing or
/// the value out of range.
pub fn set_of(cfg: Option<&[u8]>) -> u8 {
    cfg.and_then(|d| d.get(0x20..0x24))
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .filter(|&v| v < 5)
        .map_or(5, |v| v as u8 + 1)
}

/// Pieces 11, 12 and 13 of a widget set (its pictures back to back), checked for their shapes: a long
/// horizontal edge, a long vertical edge as thick as the horizontal one is high, a square corner.
pub fn parse_set(wad: &[u8], pal: &[u32; 256]) -> Option<(Sprite, Sprite, Sprite)> {
    let mut o = 0;
    let mut pieces = Vec::new();
    while pieces.len() < 14 {
        let (sp, n) = art::sprite(wad.get(o..)?, pal)?;
        pieces.push(sp);
        o += n;
    }
    let corner = pieces.pop()?;
    let v = pieces.pop()?;
    let h = pieces.pop()?;
    let ok = h.img.w >= 2 * h.img.h
        && v.img.h >= 2 * v.img.w
        && h.img.h == v.img.w
        && corner.img.w == corner.img.h
        && corner.img.w >= h.img.h;
    ok.then_some((h, v, corner))
}

/// Columns x0..x1 of a sprite.
fn cut(sp: &Sprite, x0: i32, x1: i32) -> Sprite {
    let (w, h) = (x1 - x0, sp.img.h);
    let mut px = Vec::with_capacity((w * h) as usize);
    let mut mask = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let r = (y * sp.img.w + x0) as usize..(y * sp.img.w + x1) as usize;
        px.extend_from_slice(&sp.img.px[r.clone()]);
        mask.extend_from_slice(&sp.mask[r]);
    }
    Sprite {
        img: Img { w, h, px },
        mask,
    }
}

/// The trim's two strips, if it has the expected size.
pub fn parse_trim(bmp: &[u8], pal: &[u32; 256]) -> Option<(Sprite, Sprite)> {
    let (t, _) = art::sprite(bmp, pal)?;
    if (t.img.w, t.img.h) != TRIM {
        return None;
    }
    Some((cut(&t, 0, VIEW_X.0), cut(&t, VIEW_X.1, TRIM.0)))
}

fn load(dir: &Path) -> Result<Chain, String> {
    let set = set_of(std::fs::read(dir.join("game.cfg")).ok().as_deref());
    let mut pack = art::Pack::open(dir)?;
    let pal = art::palette(&pack.read("TRUERGB.PAL")?)?;
    let name = format!("GUIWAD{set}.DAT");
    let (h, v, corner) =
        parse_set(&pack.read(&name)?, &pal).ok_or_else(|| format!("{name}: not a widget set"))?;
    let dragons = match pack.read("VPTRIM.BMP") {
        Ok(d) => parse_trim(&d, &pal),
        Err(_) => None,
    };
    if dragons.is_none() {
        grim_runtime::log(&format!(
            "{}: VPTRIM.BMP could not be read; no dragons",
            crate::ID
        ));
    }
    Ok(Chain {
        set,
        h,
        v,
        corner,
        dragons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_from_config() {
        let mut cfg = vec![0u8; 0x80];
        assert_eq!(set_of(None), 5);
        assert_eq!(set_of(Some(&cfg[..0x22])), 5);
        cfg[0x20] = 4;
        assert_eq!(set_of(Some(&cfg)), 5);
        cfg[0x20] = 1;
        assert_eq!(set_of(Some(&cfg)), 2);
        cfg[0x20] = 0;
        assert_eq!(set_of(Some(&cfg)), 1);
        cfg[0x20] = 7;
        assert_eq!(set_of(Some(&cfg)), 5);
    }

    /// A made-up set: 11 filler pictures, then the three pieces.
    fn pic(w: u16, h: u16, v: u8) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend_from_slice(&w.to_le_bytes());
        d.extend_from_slice(&h.to_le_bytes());
        d.extend_from_slice(&[0; 5]);
        d.extend(std::iter::repeat_n(v, usize::from(w) * usize::from(h)));
        d
    }

    #[test]
    fn pieces_by_shape() {
        let pal = [0u32; 256];
        let mut wad: Vec<u8> = (0..11).flat_map(|_| pic(4, 4, 1)).collect();
        wad.extend(pic(32, 4, 2));
        wad.extend(pic(4, 32, 3));
        wad.extend(pic(6, 6, 0));
        let (h, v, c) = parse_set(&wad, &pal).unwrap();
        assert_eq!((h.img.w, v.img.h, c.img.w), (32, 32, 6));
        assert!(c.mask.iter().all(|&m| m == 0));
        // Edges swapped: not a set.
        let mut bad: Vec<u8> = (0..11).flat_map(|_| pic(4, 4, 1)).collect();
        bad.extend(pic(4, 32, 2));
        bad.extend(pic(32, 4, 3));
        bad.extend(pic(6, 6, 0));
        assert!(parse_set(&bad, &pal).is_none());
        assert!(parse_set(&wad[..wad.len() - 1], &pal).is_none());
    }

    #[test]
    fn trim_strips() {
        let pal = [0u32; 256];
        let mut d = pic(580, 450, 9);
        // Column 0 of the bottom stored row (the picture's last row) clear.
        d[9] = 0;
        let (l, r) = parse_trim(&d, &pal).unwrap();
        assert_eq!((l.img.w, l.img.h, r.img.w), (20, 450, 20));
        assert_eq!((l.mask[449 * 20], l.mask[0]), (0, 255));
        assert!(parse_trim(&pic(10, 10, 1), &pal).is_none());
    }

    /// The real pack, when this machine has the game (skipped otherwise).
    #[test]
    fn loads_from_the_game() {
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let game = "steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar";
        // Steam's own folder, or the Flatpak's (its data folder written in parts).
        let flatpak = [
            ".var",
            "app",
            "com.valvesoftware.Steam",
            ".local/share/Steam",
        ]
        .iter()
        .collect::<std::path::PathBuf>();
        let Some(dir) = [Path::new(".local/share/Steam").to_path_buf(), flatpak]
            .iter()
            .map(|s| Path::new(&home).join(s).join(game))
            .find(|d| d.join("BUNDLE-Z.RSF").exists())
        else {
            return;
        };
        let mut pack = art::Pack::open(&dir).unwrap();
        let pal = art::palette(&pack.read("TRUERGB.PAL").unwrap()).unwrap();
        for n in 1..=5 {
            let (h, v, c) =
                parse_set(&pack.read(&format!("GUIWAD{n}.DAT")).unwrap(), &pal).unwrap();
            assert_eq!((h.img.w, h.img.h, v.img.w, v.img.h), (128, 16, 16, 128));
            assert_eq!((c.img.w, c.img.h), (18, 18));
        }
        let (l, r) = parse_trim(&pack.read("VPTRIM.BMP").unwrap(), &pal).unwrap();
        // The dragons fill most of each strip.
        let cover = |s: &Sprite| s.mask.iter().filter(|&&m| m != 0).count() * 100 / s.mask.len();
        assert!(
            cover(&l) > 50 && cover(&r) > 50,
            "{} {}",
            cover(&l),
            cover(&r)
        );
    }
}

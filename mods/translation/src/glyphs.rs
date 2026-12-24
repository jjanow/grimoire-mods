//! What a string the game prints is made of, for the drawing hooks: letters (UTF-8 decoded) and Fastgraph/Fonts'
//! escapes (byte 0x7F, then 0x5F to switch underlining or a colour number). Portable, so it is tested on the host.

use grim_text::codepage::CodePage;

/// One step of a printed string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tok {
    Char(char),
    /// 0x7F 0x5F: underline on / off.
    Underline,
    /// 0x7F c: colour c.
    Colour(u8),
}

/// `own_font`: our font only for strings with letters the game's fonts lack (the look before 2.118).
pub const OWN_LINE: u8 = 0;
/// `own_font = "needed"`: every game font but the tiny one when the language has letters outside ASCII.
pub const OWN_NEEDED: u8 = 1;
/// `own_font = "all"`: every game font but the tiny one, whatever the language.
pub const OWN_ALL: u8 = 2;
/// Game fonts with a cell lower than this keep their own letters (the 5-pixel font of the portrait cards'
/// HPS/SPI/VIT/MAG and the version line; the next smallest font is 14 pixels high).
pub const TINY_CELL: i32 = 10;

/// The largest letter height at which a text fills no more than `room` pixels, `lines_at(h)` being its number of
/// wrapped lines at height `h` and `gap` the space between lines: from the game's 14-pixel font's (times `size`
/// percent) down to 8, which is taken even if the text is too long for it. The last call of `lines_at` is for the
/// height returned.
pub fn fit_box(room: i32, gap: i32, size: i32, mut lines_at: impl FnMut(i32) -> i32) -> i32 {
    const MIN: i32 = 8;
    let mut h = (14 * size / 100).max(MIN);
    loop {
        // The first line's baseline is a line below the top; under the last one, room for its descenders.
        if lines_at(h) * (h + gap) + h / 4 <= room || h == MIN {
            return h;
        }
        h -= 1;
    }
}

/// The bytes a game font draws as ornaments rather than as the ASCII sign, by its cell height and weight. The
/// 14-pixel light font (the fight box's "[ V E R S U S ]" and "* REMAINING *") has figures for `[` `]` `*` and
/// marks for `{` `|` `~`; the 15-pixel light list font marks for `{` `|`. The other fonts draw them as signs
/// (`*` a plain star), so their lines with such bytes follow the rest of the box.
pub fn ornaments(cell: i32, heavy: bool) -> &'static [u8] {
    match (cell, heavy) {
        (14, false) => b"*[]{}|~",
        (15, false) => b"{|",
        _ => b"",
    }
}

/// Whether string `s`, printed in a game font of cell height `cell`, is drawn in our font. The choice goes by
/// font rather than by line, so every line of a box (all printed in one game font) gets the same typeface; a
/// string the game's font can't draw is always ours, and an otherwise plain one with one of the font's
/// `ornaments` always the game's, so its ornaments stay.
pub fn own_font(
    mode: u8,
    cell: i32,
    ornaments: &[u8],
    language_has_letters: bool,
    s: &[u8],
) -> bool {
    if needs_own_font(s) {
        return true;
    }
    if cell < TINY_CELL || s.iter().any(|b| ornaments.contains(b)) {
        return false;
    }
    match mode {
        OWN_ALL => true,
        OWN_NEEDED => language_has_letters,
        _ => false,
    }
}

/// Whether `s` holds a byte the game's fonts can't draw (outside ASCII), escapes not counted.
pub fn needs_own_font(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        if s[i] == 0x7F {
            i += 2;
            continue;
        }
        if s[i] >= 0x80 {
            return true;
        }
        i += 1;
    }
    false
}

/// Splits `s` into letters and escapes: through the language's code page if it has one, else as UTF-8. Bytes that
/// aren't valid UTF-8: a sequence cut at either end of `s` (the
/// game prints some lines in pieces) is left out; any other bad byte reads as its Latin-1 letter, so stray
/// single-byte text still shows something.
pub fn tokens(s: &[u8], page: Option<&CodePage>) -> Vec<Tok> {
    let mut out = Vec::with_capacity(s.len());
    if let Some(p) = page {
        let mut i = 0;
        while i < s.len() {
            if s[i] == 0x7F {
                match s.get(i + 1) {
                    Some(0x5F) => out.push(Tok::Underline),
                    Some(&c) => out.push(Tok::Colour(c)),
                    None => {}
                }
                i += 2;
            } else {
                out.push(Tok::Char(p.letter(s[i])));
                i += 1;
            }
        }
        return out;
    }
    let mut i = 0;
    while i < s.len() {
        let b = s[i];
        if b == 0x7F {
            match s.get(i + 1) {
                Some(0x5F) => out.push(Tok::Underline),
                Some(&c) => out.push(Tok::Colour(c)),
                None => {}
            }
            i += 2;
            continue;
        }
        if b < 0x80 {
            out.push(Tok::Char(b as char));
            i += 1;
            continue;
        }
        let len = match b {
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 0,
        };
        if (0x80..0xC0).contains(&b) && out.is_empty() {
            // The tail of a letter cut off before this piece.
            i += 1;
            continue;
        }
        if len > 0 {
            if i + len > s.len() {
                // Cut off at the end of this piece.
                if s[i + 1..].iter().all(|&c| (0x80..0xC0).contains(&c)) {
                    break;
                }
            } else if let Ok(t) = std::str::from_utf8(&s[i..i + len])
                && let Some(c) = t.chars().next()
            {
                out.push(Tok::Char(c));
                i += len;
                continue;
            }
        }
        out.push(Tok::Char(b as char));
        i += 1;
    }
    out
}

/// Right-to-left letters (Hebrew, Arabic, Syriac, Thaana, N'Ko and their presentation forms).
pub fn is_rtl(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Whether the first letter with a direction (Latin, Cyrillic, Hebrew, Arabic ...; not digits or punctuation)
/// is right-to-left: the run is then laid out as a right-to-left paragraph.
pub fn starts_rtl(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).is_some_and(is_rtl)
}

/// What gets one bitmap: a letter, or a whole run of letters (a string with right-to-left letters is drawn by
/// runs between escapes, so GDI orders and joins them; such runs don't add up piece by piece).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Char(char),
    Run(String),
}

/// A printed string as bitmaps and escapes: (key, letters it stands for) or an escape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Draw(Key, i32),
    Esc(Tok),
}

pub fn pieces(toks: &[Tok]) -> Vec<Piece> {
    let rtl = toks.iter().any(|t| matches!(t, Tok::Char(c) if is_rtl(*c)));
    let mut out = Vec::new();
    let mut run = String::new();
    let mut n = 0;
    for t in toks {
        match *t {
            Tok::Char(c) if rtl => {
                run.push(c);
                n += 1;
            }
            Tok::Char(c) => out.push(Piece::Draw(Key::Char(c), 1)),
            esc => {
                if !run.is_empty() {
                    out.push(Piece::Draw(Key::Run(std::mem::take(&mut run)), n));
                    n = 0;
                }
                out.push(Piece::Esc(esc));
            }
        }
    }
    if !run.is_empty() {
        out.push(Piece::Draw(Key::Run(run), n));
    }
    out
}

/// The face for a block of letters from each face's count of them (`faces[0]` is the chosen font): the chosen
/// font if it has nearly all any face has; else the first other face with the most, East Asian faces (`cjk`) only
/// where no other face has any; else the chosen font.
pub fn block_face(counts: &[usize], cjk: &[bool]) -> usize {
    let best = counts.iter().copied().max().unwrap_or(0);
    if best == 0 {
        return 0;
    }
    if counts[0] * 20 >= best * 19 {
        return 0;
    }
    let pick = |east: bool| {
        let m = (0..counts.len())
            .filter(|&i| cjk[i] == east)
            .map(|i| counts[i])
            .max()
            .unwrap_or(0);
        (m > 0).then(|| (0..counts.len()).find(|&i| cjk[i] == east && counts[i] == m))?
    };
    pick(false).or_else(|| pick(true)).unwrap_or(0)
}

/// Fastgraph/Fonts' justification of a printed string (0x622E1C): the cursor moves left by
/// `(h + 1) × (width − 1) / 2` for a horizontal justification `h` ≥ 0 (−1: none), and down by
/// `(v + 1) × (tallest − 1 − cell) / 2` (signed) for a vertical one.
pub fn justify(x: i32, y: i32, h: i8, v: i8, width: i32, tallest: i32, cell: i32) -> (i32, i32) {
    let mut x = x;
    let mut y = y;
    if h >= 0 {
        x -= ((((h as i32) + 1) * (width - 1)) as u32 >> 1) as i32;
    }
    if v >= 0 {
        y += (((v as i32) + 1) * ((tallest - 1) - cell)) >> 1;
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_font_by_font() {
        let accented = "D\u{e9}j\u{e0}".as_bytes();
        for mode in [OWN_LINE, OWN_NEEDED, OWN_ALL] {
            // Letters the game lacks: ours in every font, the tiny one too.
            assert!(own_font(mode, 15, b"", false, accented));
            assert!(own_font(mode, 5, b"", true, accented));
            // The tiny font keeps the game's letters otherwise.
            assert!(!own_font(mode, 5, b"", true, b"HPS"));
        }
        // "line": plain lines stay in the game's font, so one box can mix.
        assert!(!own_font(OWN_LINE, 15, b"", true, b"plain"));
        // "needed": a box's plain lines follow its accented ones when the language has such letters.
        assert!(own_font(OWN_NEEDED, 15, b"", true, b"plain"));
        assert!(!own_font(OWN_NEEDED, 15, b"", false, b"plain"));
        // "all": every font but the tiny one.
        assert!(own_font(OWN_ALL, 15, b"", false, b"plain"));
        assert!(own_font(OWN_ALL, TINY_CELL, b"", false, b"plain"));
        assert!(!own_font(OWN_ALL, TINY_CELL - 1, b"", false, b"plain"));
        // A font's ornaments keep the game's font in a plain line, not in one with letters the game lacks.
        let fight = ornaments(14, false);
        assert!(!own_font(OWN_ALL, 14, fight, true, b"[ V E R S U S ]"));
        assert!(!own_font(OWN_NEEDED, 14, fight, true, b"* REMAINING *"));
        let restant = "* RESTANT \u{c9} *".as_bytes();
        assert!(own_font(OWN_NEEDED, 14, fight, true, restant));
        // In the message box's font `*` is a plain star: the line follows the box.
        let message = ornaments(15, true);
        assert!(own_font(
            OWN_NEEDED,
            15,
            message,
            true,
            b"* YOU ARE AT THE FORGE *"
        ));
        assert!(!own_font(
            OWN_NEEDED,
            15,
            ornaments(15, false),
            true,
            b"{ mark"
        ));
        // Escapes alone don't count as letters.
        assert!(!own_font(OWN_LINE, 15, b"", true, &[0x7F, 0x85, b'a']));
    }

    fn chars(t: &[Tok]) -> String {
        t.iter()
            .filter_map(|t| match t {
                Tok::Char(c) => Some(*c),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn decodes_utf8_and_escapes() {
        let s = "Привет \u{7f}\u{5f}é\u{7f}\u{5f}".as_bytes();
        let t = tokens(s, None);
        assert_eq!(chars(&t), "Привет é");
        assert!(t.contains(&Tok::Underline));
        let t = tokens(b"a\x7f\x0cb", None);
        assert_eq!(t, [Tok::Char('a'), Tok::Colour(0x0C), Tok::Char('b')]);
        assert!(needs_own_font("é".as_bytes()));
        assert!(!needs_own_font(b"plain \x7f\xc3 text"));
    }

    #[test]
    fn code_page_bytes() {
        let p = CodePage::for_texts(["Привет"]).unwrap();
        let b = p.encode("При\u{7f}\u{5f}вет");
        let t = tokens(&b, Some(&p));
        assert_eq!(chars(&t), "Привет");
        assert!(t.contains(&Tok::Underline));
        assert!(needs_own_font(&b));
    }

    #[test]
    fn cut_letters_are_left_out() {
        let s = "абв".as_bytes();
        assert_eq!(chars(&tokens(&s[..3], None)), "а");
        assert_eq!(chars(&tokens(&s[3..], None)), "в");
        assert_eq!(chars(&tokens(&s[1..5], None)), "б");
        // Not UTF-8: Latin-1.
        assert_eq!(chars(&tokens(b"Caf\xe9 ok", None)), "Café ok");
        assert_eq!(chars(&tokens(b"\xff", None)), "\u{ff}");
    }

    #[test]
    fn paragraph_direction() {
        assert!(starts_rtl("12: שלום world"));
        assert!(!starts_rtl("Hebrew: שלום"));
        assert!(!starts_rtl("..."));
    }

    #[test]
    fn rtl_strings_go_by_runs() {
        let p = pieces(&tokens("ab".as_bytes(), None));
        assert_eq!(
            p,
            [
                Piece::Draw(Key::Char('a'), 1),
                Piece::Draw(Key::Char('b'), 1)
            ]
        );
        let p = pieces(&tokens("x שלום\u{7f}\u{5f}y".as_bytes(), None));
        assert_eq!(
            p,
            [
                Piece::Draw(Key::Run("x שלום".into()), 6),
                Piece::Esc(Tok::Underline),
                Piece::Draw(Key::Run("y".into()), 1)
            ]
        );
    }

    #[test]
    fn faces_per_block() {
        // Counts seen on the rig (Proton's prefix): chosen Tahoma, then Georgia, Tahoma, Arial, Segoe UI,
        // Nirmala UI, YaHei, MS Gothic, Malgun, SimSun.
        let cjk = [
            false, false, false, false, false, false, true, true, true, true,
        ];
        // Cyrillic: Tahoma lacks some, Georgia has the most of the non-East-Asian faces.
        assert_eq!(
            block_face(&[77, 92, 77, 92, 92, 0, 66, 124, 66, 66], &cjk),
            1
        );
        // Basic Latin: the chosen font.
        assert_eq!(
            block_face(&[96, 95, 96, 95, 96, 0, 95, 95, 95, 95], &cjk),
            0
        );
        // Punctuation: never MS Gothic while another face has some.
        assert_eq!(
            block_face(&[15, 24, 15, 39, 28, 20, 35, 82, 35, 35], &cjk),
            3
        );
        // CJK: the first East Asian face with the most.
        assert_eq!(block_face(&[0, 0, 0, 0, 0, 0, 128, 83, 128, 128], &cjk), 6);
        assert_eq!(block_face(&[0; 10], &cjk), 0);
    }

    #[test]
    fn box_letters_fit() {
        // A text of `px` pixels at height 10, in a box 220 wide and 196 high.
        let fit = |px: i32| {
            let mut last = 0;
            let h = fit_box(196, 1, 115, |h| {
                last = h;
                (px * h / 10 + 219) / 220
            });
            assert_eq!(h, last);
            h
        };
        assert_eq!(fit(600), 16);
        let long = fit(3000);
        assert!((9..14).contains(&long), "{long}");
        assert_eq!(fit(90_000), 8);
    }

    #[test]
    fn justifies_like_fastgraph() {
        assert_eq!(justify(100, 50, -1, -1, 41, 14, 14), (100, 50));
        assert_eq!(justify(100, 50, 0, -1, 41, 14, 14), (80, 50));
        assert_eq!(justify(100, 50, 1, -1, 41, 14, 14), (60, 50));
        assert_eq!(justify(100, 50, -1, 0, 41, 14, 14), (100, 49));
    }
}

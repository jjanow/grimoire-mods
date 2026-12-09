//! The slot list `mods\portraits\slots.txt`: which picture file each custom portrait number shows. A saved game
//! keeps only the number, so a file keeps its slot for good: new files are added at the end, a removed file's
//! line stays (the character then shows a stock portrait until the file is back). Pure code, tested on the host.

/// The first portrait number used (docs/re/portraits.md, "Index range").
pub const FIRST: u32 = 42;
/// Slots available: 42..=81.
pub const MAX: usize = 40;

pub const FILE: &str = "slots.txt";

pub const HEADER: &str = "\
# Custom portraits: one picture file per line. A character keeps the line's NUMBER (line 1 = slot 1), so
# don't reorder or delete lines once a character uses them; the mod adds new files at the end.
# A line whose file is gone shows a stock portrait instead. 40 slots at most.
";

/// The file names in slot order.
pub fn parse(text: &str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .take(MAX)
        .collect()
}

/// The text of slots.txt: UTF-8 (a BOM dropped), UTF-16 with a BOM (as Notepad may save it), else Latin-1.
pub fn text(bytes: &[u8]) -> String {
    if let Some(b) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(b).into_owned();
    }
    let utf16 = |b: &[u8], be: bool| {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| {
                if be {
                    u16::from_be_bytes(c)
                } else {
                    u16::from_le_bytes(c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(b) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(b, false);
    }
    if let Some(b) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(b, true);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Whether a file name comes back unchanged from a line of slots.txt.
pub fn listable(name: &str) -> bool {
    !name.starts_with('#') && name.trim() == name && !name.contains(['\n', '\r'])
}

/// Adds the files not listed yet (case-insensitive, as Windows names are), in the order given, while there is
/// room. Returns the names added and the names left out for lack of room.
pub fn add(slots: &mut Vec<String>, files: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut added, mut left) = (Vec::new(), Vec::new());
    for f in files {
        if slots.iter().any(|s| s.eq_ignore_ascii_case(f)) {
            continue;
        }
        if slots.len() < MAX {
            slots.push(f.clone());
            added.push(f.clone());
        } else {
            left.push(f.clone());
        }
    }
    (added, left)
}

/// The file's text.
pub fn render(slots: &[String]) -> String {
    let mut s = HEADER.to_string();
    for n in slots {
        s.push_str(n);
        s.push('\n');
    }
    s
}

/// Whether a file name is a picture the mod reads.
pub fn is_picture(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".png") || l.ends_with(".bmp")
}

/// Portrait number of slot `k` (0-based), and back.
pub fn number(k: usize) -> u32 {
    FIRST + k as u32
}

pub fn slot(number: u32) -> Option<usize> {
    (FIRST..FIRST + MAX as u32)
        .contains(&number)
        .then(|| (number - FIRST) as usize)
}

pub const README: &str = "\
Custom portraits (grimoire-mods, portraits mod)
===============================================

Put your own pictures in this folder (PNG or BMP, any size; square ones look best) and pick them in the game:
right-click a character's portrait, CHANGE PORTRAIT, then the \"More\" button (it replaces \"Suggest\" while this
folder holds pictures) switches between the game's portraits and yours. Pick one and click OK. The same window
opens when you create a character in the Library and when you click the portrait on the review screen.

- Pictures are scaled to the game's 70 x 70 portrait and their colours matched to the game's palette.
- Each picture gets a fixed number, listed in slots.txt. Saved games keep that number, so don't reorder or
  delete lines in slots.txt once a character uses them. If a picture is missing, the character shows one of the
  game's portraits instead; put the file back and the picture returns.
- Up to 40 pictures. New files are picked up the next time the portrait window opens (no restart needed).
- Settings: [portraits] in grimoire-mods.toml (crop or fit, dithering).
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_add() {
        let mut s = parse("# c\n\n a.png \nB.bmp\n");
        assert_eq!(s, vec!["a.png", "B.bmp"]);
        let (added, left) = add(&mut s, &["b.BMP".into(), "c.png".into()]);
        assert_eq!(added, vec!["c.png"]);
        assert!(left.is_empty());
        assert_eq!(parse(&render(&s)), s);
    }

    #[test]
    fn encodings() {
        let names = vec!["a.png".to_string(), "b.bmp".to_string()];
        let plain = render(&names);
        assert_eq!(parse(&text(plain.as_bytes())), names);
        let mut bom = b"\xEF\xBB\xBF".to_vec();
        bom.extend_from_slice(plain.replace('\n', "\r\n").as_bytes());
        assert_eq!(parse(&text(&bom)), names);
        assert_eq!(parse(&format!("\u{feff}{plain}")), names);
        let mut u16le = vec![0xFF, 0xFE];
        u16le.extend(plain.encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(parse(&text(&u16le)), names);
        let mut u16be = vec![0xFE, 0xFF];
        u16be.extend(plain.encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(parse(&text(&u16be)), names);
        // Not UTF-8: read as Latin-1.
        assert_eq!(parse(&text(b"caf\xe9.png\n")), vec!["caf\u{e9}.png"]);
        assert!(listable("a b.png"));
        assert!(!listable("#a.png") && !listable(" a.png") && !listable("a.png "));
    }

    #[test]
    fn full() {
        let mut s: Vec<String> = (0..MAX).map(|i| format!("{i}.png")).collect();
        let (added, left) = add(&mut s, &["x.png".into()]);
        assert!(added.is_empty());
        assert_eq!(left, vec!["x.png"]);
        let many: String = (0..50).map(|i| format!("{i}.png\n")).collect();
        assert_eq!(parse(&many).len(), MAX);
    }

    #[test]
    fn numbers() {
        assert_eq!(number(0), 42);
        assert_eq!(number(MAX - 1), 81);
        assert_eq!(slot(42), Some(0));
        assert_eq!(slot(81), Some(39));
        assert_eq!(slot(41), None);
        assert_eq!(slot(82), None);
        assert!(is_picture("Me.PNG") && is_picture("a.bmp") && !is_picture("slots.txt"));
    }
}

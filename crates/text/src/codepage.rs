//! A language's single-byte code page, chosen from the letters its translation uses.
//!
//! The game handles text as bytes: it cuts strings by byte count (three-letter abbreviations, fixed fields), counts
//! bytes as letters and indexes tables by byte. In UTF-8 every letter outside ASCII takes two to four bytes, so such
//! code cuts letters in half and lines grow. Most languages use fewer than 127 letters outside ASCII; they get one
//! byte each, by a fixed rule, so the same letter keeps its byte from one launch (and one edit of the files) to the
//! next:
//!
//! - the first Windows code page (1252, 1250, 1251, 1253 .. 1258) that holds every letter: the bytes Windows itself
//!   uses for that language, so letters typed under a matching Windows locale (and Latin-1 letters typed under
//!   Proton, for 1252) arrive as the same bytes;
//! - else a page of the language's own: letters of Latin-1 (U+00A0..U+00FE) at their own byte, the rest sorted by
//!   code point into the free bytes from 0x80, then their other case while there is room.
//!
//! Byte 0xFF is never given out (the game's char −1): a code page's letter there moves to its first undefined byte.
//! A language with more letters (Chinese, Japanese, Korean) stays in UTF-8.

use std::collections::{BTreeSet, HashMap};

use crate::winpages::PAGES;

/// The first byte given out.
pub const FIRST: u8 = 0x80;
/// How many letters fit (0x80..=0xFE).
pub const SLOTS: usize = 0x7F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodePage {
    /// Where the bytes come from: a Windows code page's name, or `own`.
    pub name: &'static str,
    /// The letter of each byte 0x80..=0xFF (an unused byte: its Latin-1 letter).
    by_byte: Vec<char>,
    map: HashMap<char, u8>,
    /// Letters the translation uses.
    used: usize,
    /// The byte the Windows code page's letter at 0xFF moved to (typed under that Windows locale it arrives as
    /// 0xFF).
    pub moved_ff: Option<u8>,
}

fn latin1(b: u8) -> char {
    b as char
}

impl CodePage {
    /// The code page for these texts, or `None` if their letters outside ASCII don't fit one byte each.
    pub fn for_texts<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<CodePage> {
        let mut need = BTreeSet::new();
        for t in texts {
            need.extend(t.chars().filter(|c| !c.is_ascii()));
            if need.len() > SLOTS {
                return None;
            }
        }
        Self::windows(&need).or_else(|| Self::own(&need))
    }

    fn windows(need: &BTreeSet<char>) -> Option<CodePage> {
        'pages: for (name, table) in PAGES {
            let mut by_byte: Vec<char> = (0x80..=0xFFu8).map(latin1).collect();
            let mut map = HashMap::new();
            for (i, &v) in table.iter().enumerate() {
                if let Some(c) = char::from_u32(v as u32).filter(|_| v != 0) {
                    by_byte[i] = c;
                    map.insert(c, FIRST + i as u8);
                }
            }
            // The letter at 0xFF moves to the first undefined byte.
            let last = by_byte[0x7F];
            let mut moved_ff = None;
            if table[0x7F] != 0 {
                map.remove(&last);
                by_byte[0x7F] = 'ÿ';
                if let Some(free) = table.iter().position(|&v| v == 0) {
                    by_byte[free] = last;
                    map.insert(last, FIRST + free as u8);
                    moved_ff = Some(FIRST + free as u8);
                }
            }
            for c in need {
                if !map.contains_key(c) {
                    continue 'pages;
                }
            }
            return Some(CodePage {
                name,
                by_byte,
                map,
                used: need.len(),
                moved_ff,
            });
        }
        None
    }

    fn own(need: &BTreeSet<char>) -> Option<CodePage> {
        let partners: BTreeSet<char> = need
            .iter()
            .flat_map(|c| c.to_uppercase().chain(c.to_lowercase()))
            .filter(|o| !o.is_ascii() && !need.contains(o))
            .collect();
        let latin = |c: &char| ('\u{A0}'..='\u{FE}').contains(c);
        let mut by_byte: Vec<char> = (0x80..=0xFFu8).map(latin1).collect();
        let mut map = HashMap::new();
        // Latin-1 letters at their own byte (the language's and their other case).
        for &c in need.iter().chain(&partners).filter(|c| latin(c)) {
            map.insert(c, c as u8);
        }
        let used: Vec<u8> = map.values().copied().collect();
        let mut free = (FIRST..FIRST + SLOTS as u8).filter(move |b| !used.contains(b));
        let mut place = |c: char, map: &mut HashMap<char, u8>| -> bool {
            match free.next() {
                Some(b) => {
                    by_byte[(b - FIRST) as usize] = c;
                    map.insert(c, b);
                    true
                }
                None => false,
            }
        };
        for &c in need.iter().filter(|c| !latin(c)) {
            if !place(c, &mut map) {
                return None;
            }
        }
        // The other case while there is room: the game upper-cases names and titles.
        for &c in partners.iter().filter(|c| !latin(c)) {
            if !place(c, &mut map) {
                break;
            }
        }
        Some(CodePage {
            name: "own",
            by_byte,
            map,
            used: need.len(),
            moved_ff: None,
        })
    }

    /// Letters the translation uses outside ASCII.
    pub fn len(&self) -> usize {
        self.used
    }

    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// `s` in this code page (a letter it lacks becomes `?`).
    pub fn encode(&self, s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| {
                if c.is_ascii() {
                    c as u8
                } else {
                    self.map.get(&c).copied().unwrap_or(b'?')
                }
            })
            .collect()
    }

    /// The letter for byte `b` (ASCII as itself).
    pub fn letter(&self, b: u8) -> char {
        if b >= FIRST {
            self.by_byte[(b - FIRST) as usize]
        } else {
            b as char
        }
    }

    /// The byte of letter `c`, if the page has it.
    pub fn byte_of(&self, c: char) -> Option<u8> {
        self.map.get(&c).copied()
    }

    /// Byte `b` in upper (`up`) or lower case: the page's byte for the other case of its letter, if the page has
    /// that letter (else `b`).
    pub fn case(&self, b: u8, up: bool) -> u8 {
        if b < FIRST {
            return b;
        }
        let c = self.letter(b);
        let m: Vec<char> = if up {
            c.to_uppercase().collect()
        } else {
            c.to_lowercase().collect()
        };
        match m.as_slice() {
            [o] => self.byte_of(*o).unwrap_or(b),
            _ => b,
        }
    }

    pub fn decode(&self, b: &[u8]) -> String {
        b.iter().map(|&x| self.letter(x)).collect()
    }

    /// The letters of bytes 0x80..=0xFF, in byte order.
    pub fn letters(&self) -> &[char] {
        &self.by_byte
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_pages_by_language() {
        let fr = CodePage::for_texts(["Éléphant à côté", "Größe"]).unwrap();
        assert!(fr.name.contains("1252"));
        assert_eq!(fr.encode("é"), [0xE9]);
        assert_eq!(fr.letter(0xE9), 'é');
        let ru = CodePage::for_texts(["Привет, мир"]).unwrap();
        assert!(ru.name.contains("1251"));
        assert_eq!(ru.encode("П"), [0xCF]);
        // я sits at 0xFF in windows-1251: moved to the undefined byte 0x98.
        assert_eq!(ru.encode("я"), [0x98]);
        assert_eq!(ru.moved_ff, Some(0x98));
        assert_eq!(ru.letter(0xFF), 'ÿ');
        assert_eq!(ru.decode(&ru.encode("Привет!")), "Привет!");
        assert_eq!(ru.case(ru.encode("п")[0], true), ru.encode("П")[0]);
        assert_eq!(
            ru.encode("ж"),
            "ж".chars()
                .map(|c| ru.byte_of(c).unwrap())
                .collect::<Vec<_>>()
        );
        let pl = CodePage::for_texts(["Łódź, zażółć gęślą jaźń"]).unwrap();
        assert!(pl.name.contains("1250"));
        assert_eq!(
            CodePage::for_texts(["Ελληνικά"]).unwrap().name,
            "windows-1253 (Greek)"
        );
    }

    #[test]
    fn own_page_is_stable_and_case_aware() {
        // Cyrillic and Greek together fit no Windows page.
        let a = CodePage::for_texts(["Привет", "αβγ", "é"]).unwrap();
        let b = CodePage::for_texts(["αβγ", "é", "Привет"]).unwrap();
        assert_eq!(a.name, "own");
        assert_eq!(a, b);
        assert_eq!(a.encode("é"), [0xE9]);
        let p = a.encode("П")[0];
        assert!((0x80..0xFF).contains(&p));
        assert_eq!(a.case(a.encode("в")[0], true), a.encode("В")[0]);
        assert_eq!(a.decode(&a.encode("Привет αβγ")), "Привет αβγ");
        assert!(a.encode("Привет αβγé").iter().all(|&b| b != 0xFF));
    }

    #[test]
    fn too_many_letters_stay_utf8() {
        let many: String = (0x4E00u32..0x4E00 + 128)
            .filter_map(char::from_u32)
            .collect();
        assert!(CodePage::for_texts([many.as_str()]).is_none());
        let fits: String = (0x4E00u32..0x4E00 + 127)
            .filter_map(char::from_u32)
            .collect();
        let cp = CodePage::for_texts([fits.as_str()]).unwrap();
        assert!(cp.encode(&fits).iter().all(|&b| (0x80..0xFF).contains(&b)));
    }
}

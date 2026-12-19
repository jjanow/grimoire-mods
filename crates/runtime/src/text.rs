//! The game's strings as text, for mods that show or read them (side panels, info, fast-combat ...).
//!
//! Without a translation the game's text is ASCII. The translation mod may give the game its strings in UTF-8 or
//! in the language's own single-byte code page (`grim_text::codepage`); it registers the page here, and the
//! English of the strings it replaced, so a mod that sorts lines by the game's English words still can.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

static PAGE: OnceLock<Vec<char>> = OnceLock::new();
static ENGLISH: RwLock<Option<HashMap<Vec<u8>, Vec<u8>>>> = RwLock::new(None);

/// The translation's single-byte code page: byte 0x80 + i is `letters[i]`. Set once.
pub fn set_code_page(letters: Vec<char>) {
    let _ = PAGE.set(letters);
}

/// Records that the game's string `translated` stands for `english`.
pub fn add_english(translated: Vec<u8>, english: Vec<u8>) {
    let mut g = ENGLISH.write().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new)
        .insert(translated, english);
}

/// A game string as text: through the translation's code page if there is one, else UTF-8 where it is valid,
/// else Latin-1 (one letter a byte).
pub fn decode(b: &[u8]) -> String {
    if let Some(p) = PAGE.get() {
        return b
            .iter()
            .map(|&x| {
                if x >= 0x80 {
                    p.get((x - 0x80) as usize).copied().unwrap_or(x as char)
                } else {
                    x as char
                }
            })
            .collect();
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&x| x as char).collect(),
    }
}

/// The English of a game string the translation replaced (the string itself otherwise).
pub fn english(b: &[u8]) -> Vec<u8> {
    let g = ENGLISH.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .and_then(|m| m.get(b).cloned())
        .unwrap_or_else(|| b.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_without_a_page() {
        assert_eq!(decode(b"plain"), "plain");
        assert_eq!(decode("é".as_bytes()), "é");
        assert_eq!(decode(b"Caf\xe9"), "Café");
        add_english("Кинжал".as_bytes().to_vec(), b"Dagger".to_vec());
        assert_eq!(english("Кинжал".as_bytes()), b"Dagger");
        assert_eq!(english(b"Sword"), b"Sword");
    }
}

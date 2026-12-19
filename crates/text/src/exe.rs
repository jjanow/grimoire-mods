//! The labels built into `Grimoire.exe` (buttons, headings, screen names): by address only, so no game text is
//! kept here; the export and the mod read each label from the player's own exe. A translation replaces a label
//! where the game draws it (Fastgraph/Fonts' print, the picture fonts) and measures it; the exe's own string and
//! any comparison the game makes with it stay English. A label ending in a space, `: ` or `(` is also replaced at
//! the start of a longer string whose rest is short and has no lower case (`LEVEL ` in `LEVEL 3`).
//!
//! Picked from the upper-case strings the code refers to (s103): what the screens show, not the editor's
//! messages, script keywords or file names `[?]` (a label built at run time with sprintf is not covered).

/// The entry name translations use (`EXE:<index into UI>`).
pub const NAME: &str = "EXE";

/// Addresses (build 4388404, preferred base) of the labels, in a fixed order: the index is the id.
pub const UI: &[u32] = &[
    0x0067_A800, // CAST
    0x0067_AA34, // EXIT
    0x0067_AA7C, // SAVE
    0x0067_AA84, // LOAD
    0x0067_AF78, // CHG
    0x0067_AF80, // QTY
    0x0067_AF94, // COST
    0x0067_AFA8, // FORGE
    0x0067_AFB0, // ENCHANT
    0x0067_AFBC, // POISON
    0x0067_AFC4, // SHARPEN
    0x0067_AFD0, // CURSED
    0x0067_AFE8, // SAVE (item card)
    0x0067_B000, // EQUIP TO
    0x0067_B00C, // ITEM NOT EQUIPPED
    0x0067_B028, // RANGE
    0x0067_B034, // DMG
    0x0067_B03C, // POWER
    0x0067_B048, // INDESTRUCTIBLE!
    0x0067_B05C, // FRAGILE!
    0x0067_B068, // MERGED
    0x0067_B074, // ORIGINAL ISSUE
    0x0067_B08C, // HITVS
    0x0067_B094, // TOHIT
    0x0067_E3EC, // MOUSE SPEED
    0x0067_E3FC, // MUSIC
    0x0067_E404, // SOUND EFFECTS
    0x0067_E414, // CUSTOM WIDGET SET
    0x0067_E448, // CANCEL
    0x0067_E450, // DEFAULT
    0x0067_E45C, // ACCEPT
    0x0068_3AF8, // SPELLS
    0x0068_3E5C, // LOADING
    0x0068_7298, // LIBRARY INDEX
    0x0068_7DFC, // SCRIBE
    0x0068_90C8, // IDENTIFY
    0x0068_BFCC, // LEVEL
    0x0068_CB60, // ARMOR
    0x0068_CBC4, // QUANTITY (
    0x0068_CC70, // GRIMOIRE HELP
    0x0068_CCA8, // TAKE ITEM
    0x0068_CCB4, // LEAVE ITEM
    0x0068_CCC4, // TAKE ALL ITEMS
    0x0068_CCE0, // BUY ITEM
    0x0068_CCEC, // EXIT BUY
    0x0068_CD1C, // PULL KNOB
    0x0068_CD28, // REFUND
    0x0068_CD30, // EXIT VENDING
    0x0068_CD44, // CONTINUE
    0x0068_CD78, // SAVE GAME TO FILE
    0x0068_CDB4, // BERSERK!
    0x0068_CE14, // LOCATION:
    0x0068_CF00, // CONSOLE COMMAND
    0x0068_CF34, // QUICKSAVE
    0x0068_D648, // EMPTY SLOT
    0x0068_DBA8, // CHOOSE SPELL
    0x0068_E8E4, // NO SKILL REQUIRED
];

/// Whether a label also replaces the start of a longer string.
pub fn is_prefix(label: &[u8]) -> bool {
    label.ends_with(b" ") || label.ends_with(b"(")
}

/// A label as it must look to be taken: printable ASCII, at least two letters.
pub fn plausible(label: &[u8]) -> bool {
    label.len() >= 2
        && label.len() <= 40
        && label.iter().all(|&c| (0x20..0x7F).contains(&c))
        && label.iter().filter(|c| c.is_ascii_uppercase()).count() >= 2
}

/// Labels and their translations: replaces a whole string, or the start of one for a prefix label.
#[derive(Debug, Default, Clone)]
pub struct Labels {
    whole: std::collections::HashMap<Vec<u8>, Vec<u8>>,
    prefix: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Labels {
    pub fn add(&mut self, english: Vec<u8>, translated: Vec<u8>) {
        if is_prefix(&english) {
            self.prefix.push((english.clone(), translated.clone()));
        }
        self.whole.insert(english, translated);
    }

    pub fn is_empty(&self) -> bool {
        self.whole.is_empty()
    }

    pub fn len(&self) -> usize {
        self.whole.len()
    }

    /// `s` with its label translated, if it is one or starts with a prefix label.
    pub fn get(&self, s: &[u8]) -> Option<Vec<u8>> {
        if let Some(t) = self.whole.get(s) {
            return Some(t.clone());
        }
        self.prefix.iter().find_map(|(e, t)| {
            let rest = s.strip_prefix(e.as_slice())?;
            // A number, a name in capitals ...: not the start of a sentence in another string.
            if rest.len() > 24 || rest.iter().any(u8::is_ascii_lowercase) {
                return None;
            }
            let mut o = t.clone();
            o.extend_from_slice(rest);
            Some(o)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_whole_and_prefix() {
        let mut l = Labels::default();
        l.add(b"BUY ITEM".to_vec(), b"KAUFEN".to_vec());
        l.add(b"LEVEL ".to_vec(), b"STUFE ".to_vec());
        assert_eq!(l.get(b"BUY ITEM").unwrap(), b"KAUFEN");
        assert_eq!(l.get(b"LEVEL 3").unwrap(), b"STUFE 3");
        assert!(l.get(b"BUY ITEMS").is_none());
        assert!(l.get(b"LEVEL with the ground").is_none());
        assert!(plausible(b"EXIT BUY") && !plausible(b"x") && !plausible(b"caf\xe9"));
        assert_eq!(UI.len(), 57);
    }
}

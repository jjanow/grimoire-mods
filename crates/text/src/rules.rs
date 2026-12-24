//! Which strings a translation leaves alone (the export marks them; the import keeps the English for the sure
//! ones), and which entries are messages wrapped by hand.

/// Why a string is marked do-not-translate (`None`: translate it). MASTER `@PASSWORDS` is translatable: the
/// import adds the translated answers to the English ones (`build::merge_words`). A reason starting with `[?]` is a guess: the
/// export leaves its msgstr empty (PROBABLY DO NOT TRANSLATE) and the import takes a translation if one is given.
pub fn no_translate(
    entry: &str,
    group: Option<&str>,
    is_group_name: bool,
    s: &str,
) -> Option<&'static str> {
    if is_group_name {
        return Some("a group label the game looks text up by");
    }
    if group.is_none() || is_end_label(s) {
        return Some("the file's own label");
    }
    if is_markup(s) {
        return Some("a layout code (page break, spacing)");
    }
    if s.starts_with("<I>") {
        return Some("a picture's file name");
    }
    if entry == "MASTER.TXT" {
        match group {
            Some("@CHEATS") => {
                return Some(
                    "compared with what the player types (console cheats, stored reversed)",
                );
            }
            Some("@NPCTRIGS") => {
                return Some("[?] dialogue trigger words, not traced whether shown or typed");
            }
            Some("@GLOBALS" | "@SCENES" | "@SEFX" | "@LIGHTING" | "@LOGICFLAGS") => {
                return Some(
                    "[?] reads like an internal name, not shown to the player as far as known",
                );
            }
            _ => {}
        }
    }
    None
}

/// A sure do-not-translate (not a `[?]` guess): the import always keeps the English.
pub fn keep_english(why: Option<&str>) -> bool {
    why.is_some_and(|w| !w.starts_with("[?]"))
}

/// Entries whose groups are messages wrapped by hand over several strings (the import joins and re-wraps them);
/// the others are tables of standalone strings.
pub fn is_messages(entry: &str) -> bool {
    matches!(
        entry,
        "GAMETEXT.TXT" | "ID.TXT" | "SUPERID.TXT" | "RACEDESC.TXT" | "RACEENCY.TXT"
    ) || entry.starts_with("NPC")
}

/// Tables whose strings the game wraps itself, a `\n` starting a new line (the spell window's description box).
pub fn is_wrapped_by_game(entry: &str) -> bool {
    entry == "SPELLTXT.TXT"
}

/// `*GAMETEXT`, `*ENDTEXT`: the files' start and end labels.
pub fn is_end_label(s: &str) -> bool {
    s.len() > 1 && s.starts_with('*') && s[1..].bytes().all(|b| b.is_ascii_uppercase())
}

/// A string that is only a layout code: `[pag]`, `[new]`, `<S>`, ...
pub fn is_markup(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 5 && b[0] == b'[' && b[4] == b']' && b[1..4].iter().all(u8::is_ascii_lowercase))
        || (b.len() >= 3
            && b.len() <= 4
            && b[0] == b'<'
            && b[b.len() - 1] == b'>'
            && b[1..b.len() - 1].iter().all(u8::is_ascii_uppercase))
}

/// The `[xyz]` codes in `s` (the game fills them in or acts on them), in order.
pub fn codes(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 5 <= b.len() {
        if b[i] == b'[' && b[i + 4] == b']' && b[i + 1..i + 4].iter().all(u8::is_ascii_lowercase) {
            out.push(&s[i..i + 5]);
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks() {
        assert!(is_end_label("*GAMETEXT") && is_end_label("*ENDTEXT"));
        assert!(!is_end_label("*ZAP*") && !is_end_label("* KEEP OUT *"));
        assert!(no_translate("GAMETEXT.TXT", Some("@CHEATS"), false, "YZZYX").is_none());
        assert!(keep_english(no_translate(
            "MASTER.TXT",
            Some("@CHEATS"),
            false,
            "YZZYX"
        )));
        assert!(!keep_english(no_translate(
            "MASTER.TXT",
            Some("@NPCTRIGS"),
            false,
            "WHO"
        )));
        assert!(is_markup("[pag]") && is_markup("<BC>") && is_markup("<S>"));
        assert!(!is_markup("<BC>Text") && !is_markup("[Global, x]"));
        assert!(is_messages("GAMETEXT.TXT") && is_messages("NPC001.TXT"));
        assert!(!is_messages("MASTER.TXT"));
    }

    #[test]
    fn finds_codes() {
        assert_eq!(
            codes("[npc] gives [itm] to [sub]."),
            ["[npc]", "[itm]", "[sub]"]
        );
        assert_eq!(codes("a [b] [Pag] [new]"), ["[new]"]);
        assert!(codes("").is_empty());
    }
}

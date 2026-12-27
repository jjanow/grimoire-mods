//! An entry with a translation applied.
//!
//! - **Tables** (MASTER, SPELLTXT, the `.LST` pages ...): each translated string replaces the English at its index,
//!   a `\n` in it as a space, but in SPELLTXT, whose box starts a new line there.
//! - **Messages** (GAMETEXT, ID, SUPERID, RACEDESC, RACEENCY, the NPC files; [`rules::is_messages`]): a group (one
//!   message: its label, then one string per line of the box) counts as translated once any of its lines that
//!   isn't a sure do-not-translate has a msgstr. Then its lines are rebuilt from the translation: layout codes
//!   (`[pag]` ...) stay where they are and split paragraphs, an empty msgstr is left out (the message gets fewer
//!   lines) and also splits paragraphs, a `\n` inside a msgstr starts a new line. A paragraph whose lines all fit
//!   the entry's width (its widest English line, as `measure` measures; a few stray ones in ID.TXT don't count) is kept as written; otherwise its lines
//!   are joined and wrapped again to 95 % of that width (the measure is not the box's own font).
//! - A message with fewer lines than the English keeps its place (the group's count shrinks, the unused strings
//!   become empty); one with more lines moves to the end of the string table (label and lines) and its group
//!   points there. Every string index of the English stays valid, so code that reads a string by its index (not
//!   through the group) still finds text.
//! - Sure do-not-translate strings (labels, layout codes, picture names, cheat words, passwords) always keep the
//!   English; a different msgstr there is reported.

use std::collections::HashMap;

use crate::entry::{Entry, latin1};
use crate::mlb::Mlb;
use crate::rules::{codes, is_markup, is_messages, is_wrapped_by_game, keep_english, no_translate};
use crate::wrap;

/// What applying a translation did, and what looks wrong in it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    /// Strings (tables) or messages taking a translation.
    pub translated: usize,
    /// Messages whose lines were joined and wrapped again.
    pub rewrapped: usize,
    /// Messages moved to the end of the table (more lines than the English).
    pub moved: usize,
    /// Ids whose msgstr was ignored: a sure do-not-translate string given a different text.
    pub kept_english: Vec<usize>,
    /// Ids (the message's label for messages) whose `[xyz]` codes differ from the English.
    pub codes_differ: Vec<usize>,
    /// Ids not in the entry.
    pub unknown: Vec<usize>,
    /// Messages (their label's id) translated in part: their lines without a msgstr are left out.
    pub partial: Vec<usize>,
}

/// One line of a message being rebuilt.
enum Line {
    /// Kept as is (a layout code), and a paragraph break.
    Fixed(Vec<u8>),
    /// A translated line.
    Text(String),
    /// Left out, and a paragraph break.
    Gap,
}

fn sorted_codes(s: &str) -> Vec<&str> {
    let mut c = codes(s);
    c.sort_unstable();
    c
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\t' || c == '\r' { ' ' } else { c })
        .collect()
}

/// The lines of a rebuilt message: paragraphs kept as written where every line fits `width`, else joined and
/// wrapped to `target`; layout codes kept in place. Returns the lines and whether any paragraph was re-wrapped.
fn lay_out(
    items: Vec<Line>,
    width: u32,
    target: u32,
    measure: &dyn Fn(&str) -> u32,
) -> (Vec<Vec<u8>>, bool) {
    let mut built: Vec<Vec<u8>> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut rewrapped = false;
    let mut flush = |para: &mut Vec<String>, built: &mut Vec<Vec<u8>>| {
        if para.is_empty() {
            return;
        }
        if para.iter().all(|l| measure(l) <= width) {
            built.extend(para.drain(..).map(String::into_bytes));
        } else {
            let refs: Vec<&str> = para.iter().map(String::as_str).collect();
            let joined = wrap::join(&refs);
            built.extend(
                wrap::wrap(&joined, target, measure)
                    .into_iter()
                    .map(String::into_bytes),
            );
            para.clear();
            rewrapped = true;
        }
    };
    for it in items {
        match it {
            Line::Text(t) => para.push(t),
            Line::Fixed(b) => {
                flush(&mut para, &mut built);
                built.push(b);
            }
            Line::Gap => flush(&mut para, &mut built),
        }
    }
    flush(&mut para, &mut built);
    (built, rewrapped)
}

/// The lines of one translated text (a msgstr, lines split at `\n`): layout codes and empty lines break
/// paragraphs.
fn items_of(t: &str) -> Vec<Line> {
    t.split('\n')
        .map(|part| {
            let p = part.trim_end();
            if p.trim().is_empty() {
                Line::Gap
            } else if is_markup(p.trim()) {
                Line::Fixed(p.trim().as_bytes().to_vec())
            } else {
                Line::Text(p.to_string())
            }
        })
        .collect()
}

/// `t`'s line breaks as the game's own wrap (0x619D20) takes them: it cuts a text at spaces, `-` and `\n`, and a
/// `\n` puts the word before it on a new line, so each break goes behind the first word of the line it starts. A
/// first word with a `-` would be cut there: an empty word in front of it takes the break (the line then starts
/// with a space). Empty lines are left out.
fn game_breaks(t: &str) -> String {
    let mut out = String::with_capacity(t.len() + 8);
    for part in t.split('\n').map(str::trim).filter(|p| !p.is_empty()) {
        if out.is_empty() {
            out.push_str(part);
            continue;
        }
        if !out.ends_with('\n') {
            out.push(' ');
        }
        let (word, rest) = part.split_once(' ').unwrap_or((part, ""));
        if word.contains('-') {
            out.push('\n');
            out.push_str(part);
        } else {
            out.push_str(word);
            out.push('\n');
            out.push_str(rest.trim_start());
        }
    }
    out
}

/// `english`'s comma-separated words with `translated`'s added (each also without its accents, so it can be
/// typed on any keyboard), in `case` (upper or lower case, as the English list is), none twice.
pub fn merge_words(english: &str, translated: &str, upper: bool) -> String {
    let mut out: Vec<String> = english.split(',').map(str::to_string).collect();
    for w in translated.split(',') {
        let w = w.trim();
        if w.is_empty() {
            continue;
        }
        let w = if upper {
            w.to_uppercase()
        } else {
            w.to_lowercase()
        };
        let plain = if upper {
            fold(&w)
        } else {
            fold(&w).to_lowercase()
        };
        // As the game's typed-line filter leaves them: letters and spaces only (D'ACCORD is typed DACCORD).
        let letters = |s: &str| -> String {
            s.chars()
                .filter(|c| c.is_alphabetic() || *c == ' ')
                .collect()
        };
        let (wl, pl) = (letters(&w), letters(&plain));
        for v in [w, plain, wl, pl] {
            if !v.is_empty() && !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out.join(",")
}

/// Upper case without accents (Latin letters with diacritics to their base letters, combining marks dropped):
/// how a word may be typed on a keyboard without those letters.
pub fn fold(s: &str) -> String {
    const MAP: &[(&str, &str)] = &[
        ("ÀÁÂÃÄÅĀĂĄǍ", "A"),
        ("ÇĆĈĊČ", "C"),
        ("ĎĐ", "D"),
        ("ÈÉÊËĒĔĖĘĚ", "E"),
        ("ĜĞĠĢ", "G"),
        ("ĤĦ", "H"),
        ("ÌÍÎÏĨĪĬĮİ", "I"),
        ("Ĵ", "J"),
        ("Ķ", "K"),
        ("ĹĻĽĿŁ", "L"),
        ("ÑŃŅŇ", "N"),
        ("ÒÓÔÕÖØŌŎŐ", "O"),
        ("ŔŖŘ", "R"),
        ("ŚŜŞŠȘ", "S"),
        ("ŢŤŦȚ", "T"),
        ("ÙÚÛÜŨŪŬŮŰŲ", "U"),
        ("Ŵ", "W"),
        ("ÝŶŸ", "Y"),
        ("ŹŻŽ", "Z"),
        ("Æ", "AE"),
        ("Œ", "OE"),
        ("Þ", "TH"),
    ];
    let mut o = String::with_capacity(s.len());
    for c in s.to_uppercase().chars() {
        if wrap::is_combining(c) {
            continue;
        }
        match MAP.iter().find(|(from, _)| from.contains(c)) {
            Some((_, to)) => o.push_str(to),
            None => o.push(c),
        }
    }
    o
}

/// Of an entry with `lines` lines, how many of the widest say nothing about its box. ID.TXT (item descriptions, 3 184
/// lines) has a few far wider than the rest: three run off the parchment in English too (items 588, 796 and 760),
/// two reach its torn edge (item 166). One in 500 leaves those out; the next is as wide as in the other entries.
fn stray_lines(name: &str, lines: usize) -> usize {
    if name == "ID.TXT" { lines / 500 } else { 0 }
}

/// The entry's width for messages: its widest line that a translation may replace, but for the [`stray_lines`].
pub fn message_width(name: &str, e: &Entry, measure: &dyn Fn(&str) -> u32) -> u32 {
    let gof = e.group_of();
    let mut w = Vec::new();
    for (i, s) in e.strings.iter().enumerate() {
        let Some((_, first)) = gof[i] else { continue };
        let s = latin1(s);
        let label = latin1(&e.strings[first]);
        if no_translate(name, Some(&label), i == first, &s).is_none() {
            w.push(measure(&s));
        }
    }
    w.sort_unstable_by(|a, b| b.cmp(a));
    w.get(stray_lines(name, w.len())).copied().unwrap_or(0)
}

/// Applies `tr` (string index → msgstr; empty strings may be left out) to entry `name`. `measure` gives a line's
/// width in the unit the wrap works in (pixels in the game).
pub fn apply(
    name: &str,
    e: &Entry,
    tr: &HashMap<usize, String>,
    measure: &dyn Fn(&str) -> u32,
) -> (Entry, Report) {
    let mut out = e.clone();
    let mut rep = Report::default();
    let gof = e.group_of();
    let why = |i: usize| {
        let s = latin1(&e.strings[i]);
        match gof[i] {
            Some((_, first)) => {
                let label = latin1(&e.strings[first]);
                no_translate(name, Some(&label), i == first, &s)
            }
            None => no_translate(name, None, false, &s),
        }
    };
    let mut ids: Vec<usize> = tr.keys().copied().collect();
    ids.sort_unstable();
    for &i in &ids {
        let t = &tr[&i];
        if i >= e.strings.len() {
            rep.unknown.push(i);
        } else if keep_english(why(i)) && !t.is_empty() && t.as_bytes() != e.strings[i].as_slice() {
            rep.kept_english.push(i);
        }
    }
    if !is_messages(name) {
        for &i in &ids {
            let t = &tr[&i];
            if i >= e.strings.len() || t.is_empty() {
                continue;
            }
            // Passwords: the translated answers are accepted as well as the English ones.
            if name == "MASTER.TXT"
                && gof[i].is_some_and(|(_, f)| f != i && e.strings[f] == b"@PASSWORDS")
            {
                let en = latin1(&e.strings[i]);
                let merged = merge_words(&en, &clean(t).replace('\n', ","), true);
                if merged != en {
                    out.strings[i] = merged.into_bytes();
                    rep.translated += 1;
                    rep.kept_english.retain(|&k| k != i);
                }
                continue;
            }
            if keep_english(why(i)) {
                continue;
            }
            let t = clean(t);
            let t = if is_wrapped_by_game(name) {
                game_breaks(&t)
            } else {
                t.replace('\n', " ")
            };
            if sorted_codes(&t) != sorted_codes(&latin1(&e.strings[i])) {
                rep.codes_differ.push(i);
            }
            if t.as_bytes() != e.strings[i].as_slice() {
                out.strings[i] = t.into_bytes();
                rep.translated += 1;
            }
        }
        out.fix_longest();
        return (out, rep);
    }
    let width = message_width(name, e, measure);
    // Re-wrapped lines aim a little short of the widest English line: the measure isn't the box's own font.
    let target = width * 95 / 100;
    for (g, &(first, count)) in e.groups.iter().enumerate() {
        let lines = first + 1..first + count;
        let touched = lines
            .clone()
            .any(|i| !keep_english(why(i)) && tr.get(&i).is_some_and(|t| !t.is_empty()));
        if !touched {
            continue;
        }
        if lines
            .clone()
            .any(|i| !keep_english(why(i)) && tr.get(&i).is_none_or(|t| t.trim().is_empty()))
        {
            rep.partial.push(first);
        }
        let mut items = Vec::new();
        let (mut en, mut new) = (String::new(), String::new());
        for i in lines.clone() {
            let english = &e.strings[i];
            en.push_str(&latin1(english));
            en.push(' ');
            if keep_english(why(i)) {
                items.push(Line::Fixed(english.clone()));
                continue;
            }
            let t = clean(tr.get(&i).map_or("", String::as_str));
            if t.trim().is_empty() {
                items.push(Line::Gap);
                continue;
            }
            new.push_str(&t);
            new.push(' ');
            items.extend(items_of(&t));
        }
        // Layout codes inside lines count; whole-line codes are kept by position anyway.
        if sorted_codes(&new) != {
            let mut c = sorted_codes(&en);
            let fixed: Vec<String> = lines
                .clone()
                .filter(|&i| keep_english(why(i)))
                .map(|i| latin1(&e.strings[i]))
                .collect();
            for f in &fixed {
                if let Some(p) = c.iter().position(|x| x == f) {
                    c.remove(p);
                }
            }
            c
        } {
            rep.codes_differ.push(first);
        }
        let (built, rewrapped) = lay_out(items, width, target, measure);
        rep.translated += 1;
        if rewrapped {
            rep.rewrapped += 1;
        }
        let new_count = built.len() + 1;
        if new_count <= count {
            for (k, i) in lines.enumerate() {
                out.strings[i] = built.get(k).cloned().unwrap_or_default();
            }
            out.groups[g] = (first, new_count);
        } else {
            let at = out.strings.len();
            out.strings.push(e.strings[first].clone());
            out.strings.extend(built);
            out.groups[g] = (at, new_count);
            rep.moved += 1;
        }
    }
    out.fix_longest();
    (out, rep)
}

/// `NPCWORDS.MLB` with a translation applied (`tr`: index `record × fields + field` → msgstr; see
/// [`crate::mlb::Mlb::index`]). SYNONYMS: the translated words are added to the English ones (with their
/// accent-free spellings), so both are understood. VERBOSE and BRIEF: rebuilt as messages (lines split at `\n`
/// in the msgstr, CR LF in the table), re-wrapped to the widest English line of either where a paragraph doesn't
/// fit. Other fields keep the English.
pub fn apply_mlb(
    m: &Mlb,
    tr: &HashMap<usize, String>,
    measure: &dyn Fn(&str) -> u32,
) -> (Mlb, Report) {
    let mut out = m.clone();
    let mut rep = Report::default();
    let syn = m.field("SYNONYMS");
    let texts: Vec<usize> = ["VERBOSE", "BRIEF"]
        .iter()
        .filter_map(|f| m.field(f))
        .collect();
    let width = m
        .records
        .iter()
        .flat_map(|(_, v)| texts.iter().map(move |&f| &v[f]))
        .flat_map(|t| {
            latin1(t)
                .split("\r\n")
                .map(|l| measure(l.trim_end()))
                .collect::<Vec<_>>()
        })
        .max()
        .unwrap_or(0);
    let target = width * 95 / 100;
    let total = m.records.len() * m.fields.len();
    let mut ids: Vec<usize> = tr.keys().copied().collect();
    ids.sort_unstable();
    for i in ids {
        let t = clean(&tr[&i]);
        if i >= total {
            rep.unknown.push(i);
            continue;
        }
        if t.trim().is_empty() {
            continue;
        }
        let (r, f) = (i / m.fields.len(), i % m.fields.len());
        let en = latin1(&m.records[r].1[f]);
        if Some(f) == syn {
            let merged = merge_words(&en, &t.replace('\n', ","), false);
            if merged != en {
                out.records[r].1[f] = merged.into_bytes();
                rep.translated += 1;
            }
        } else if texts.contains(&f) {
            if sorted_codes(&t) != sorted_codes(&en) {
                rep.codes_differ.push(i);
            }
            let (lines, rewrapped) = lay_out(items_of(&t), width, target, measure);
            let joined = lines.join(&b"\r\n"[..]);
            if joined != m.records[r].1[f] {
                out.records[r].1[f] = joined;
                rep.translated += 1;
                rep.rewrapped += rewrapped as usize;
            }
        } else if t.as_bytes() != m.records[r].1[f].as_slice() {
            rep.kept_english.push(i);
        }
    }
    (out, rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(strings: &[&str], groups: &[(usize, usize)]) -> Entry {
        let mut e = Entry {
            longest: 0,
            strings: strings.iter().map(|s| s.as_bytes().to_vec()).collect(),
            groups: groups.to_vec(),
        };
        e.fix_longest();
        e
    }

    fn text(e: &Entry, g: usize) -> Vec<String> {
        let (f, c) = e.groups[g];
        e.strings[f + 1..f + c]
            .iter()
            .map(|s| String::from_utf8(s.clone()).unwrap())
            .collect()
    }

    fn tr(p: &[(usize, &str)]) -> HashMap<usize, String> {
        p.iter().map(|&(i, s)| (i, s.to_string())).collect()
    }

    fn gametext() -> Entry {
        entry(
            &[
                "*GAMETEXT",
                "@00001",
                "Trespassers Will be Carefully",
                "Questioned and then Eaten",
                "@00002",
                "A short line",
                "[pag]",
                "Second page",
                "@00003",
                "Untouched message",
            ],
            &[(1, 3), (4, 4), (8, 2)],
        )
    }

    #[test]
    fn untranslated_is_unchanged() {
        let e = gametext();
        let (o, r) = apply("GAMETEXT.TXT", &e, &HashMap::new(), &wrap::columns);
        assert_eq!(o, e);
        assert_eq!(o.to_bytes(), e.to_bytes());
        assert_eq!(r, Report::default());
        // The export pre-fills sure do-not-translate strings with the English: still unchanged.
        let t = tr(&[(0, "*GAMETEXT"), (1, "@00001"), (6, "[pag]")]);
        let (o, r) = apply("GAMETEXT.TXT", &e, &t, &wrap::columns);
        assert_eq!(o, e);
        assert!(r.kept_english.is_empty());
    }

    #[test]
    fn longer_message_moves_and_wraps() {
        let e = gametext();
        let t = tr(&[
            (2, "Eindringlinge werden sorgfältig befragt"),
            (3, "und danach ohne jede Eile gefressen, ganz gewiss"),
        ]);
        let (o, r) = apply("GAMETEXT.TXT", &e, &t, &wrap::columns);
        assert_eq!(r.translated, 1);
        assert_eq!(r.rewrapped, 1);
        assert_eq!(r.moved, 1);
        let lines = text(&o, 0);
        assert!(lines.len() > 2, "{lines:?}");
        assert!(lines.iter().all(|l| wrap::columns(l) <= 29), "{lines:?}");
        assert_eq!(
            lines.join(" "),
            "Eindringlinge werden sorgfältig befragt und danach ohne jede Eile gefressen, ganz gewiss"
        );
        // Moved: the label is copied to the end, the old strings stay.
        let (f, _) = o.groups[0];
        assert_eq!(f, 10);
        assert_eq!(o.strings[f], b"@00001");
        assert_eq!(o.strings[2], e.strings[2]);
        // Other groups untouched.
        assert_eq!(o.groups[1..], e.groups[1..]);
        assert!(o.longest as usize >= "Eindringlinge werden".len());
        let back = Entry::parse(&o.to_bytes().unwrap()).unwrap();
        assert_eq!(back, o);
    }

    #[test]
    fn fitting_lines_kept_as_written_and_pages_kept() {
        let e = gametext();
        let t = tr(&[(5, "Kurz"), (7, "Zweite\nSeite"), (6, "[pag]")]);
        let (o, r) = apply("GAMETEXT.TXT", &e, &t, &wrap::columns);
        assert_eq!(r.rewrapped, 0);
        assert_eq!(text(&o, 1), ["Kurz", "[pag]", "Zweite", "Seite"]);
        assert_eq!(r.moved, 1);
    }

    #[test]
    fn stray_wide_item_lines_do_not_set_the_width() {
        // 1 000 lines of 30 letters and one of 76, as item 796 has.
        let (usual, stray) = ("x".repeat(30), "y".repeat(76));
        let mut strings = vec!["@00001", stray.as_str(), "@00002"];
        strings.extend(std::iter::repeat_n(usual.as_str(), 1000));
        let e = entry(&strings, &[(0, 2), (2, 1001)]);
        assert_eq!(message_width("ID.TXT", &e, &wrap::columns), 30);
        assert_eq!(message_width("GAMETEXT.TXT", &e, &wrap::columns), 76);
        let t = tr(&[(
            3,
            "Tu spoczywam, biedna dusza, na tyle nierozumna, by wejść",
        )]);
        let (o, r) = apply("ID.TXT", &e, &t, &wrap::columns);
        assert_eq!(r.rewrapped, 1);
        assert_eq!(
            text(&o, 1),
            [
                "Tu spoczywam, biedna dusza,",
                "na tyle nierozumna, by wejść"
            ]
        );
    }

    #[test]
    fn empty_lines_drop_and_shorter_messages_stay() {
        let e = gametext();
        let t = tr(&[(2, "Betreten verboten")]);
        let (o, r) = apply("GAMETEXT.TXT", &e, &t, &wrap::columns);
        assert_eq!(r.partial, [1]);
        assert_eq!(text(&o, 0), ["Betreten verboten"]);
        assert_eq!(o.groups[0], (1, 2));
        assert_eq!(o.strings[3], b"");
        assert_eq!(r.moved, 0);
    }

    #[test]
    fn tables_by_index_and_do_not_translate() {
        let e = entry(
            &[
                "@ITEMS",
                "Dagger",
                "Sword",
                "@CHEATS",
                "YZZYX",
                "@NPCTRIGS",
                "WHO",
            ],
            &[(0, 3), (3, 2), (5, 2)],
        );
        let t = tr(&[
            (1, "Кинжал"),
            (4, "ABC"),
            (6, "КТО"),
            (0, "@ПРЕДМЕТЫ"),
            (99, "x"),
        ]);
        let (o, r) = apply("MASTER.TXT", &e, &t, &wrap::columns);
        assert_eq!(o.strings[1], "Кинжал".as_bytes());
        assert_eq!(o.strings[2], b"Sword");
        assert_eq!(o.strings[4], b"YZZYX");
        assert_eq!(o.strings[0], b"@ITEMS");
        // A [?] guess takes the translation.
        assert_eq!(o.strings[6], "КТО".as_bytes());
        assert_eq!(r.kept_english, [0, 4]);
        assert_eq!(r.unknown, [99]);
        assert_eq!(r.translated, 2);
        assert_eq!(o.longest as usize, "Кинжал".len());
    }

    #[test]
    fn spell_descriptions_keep_line_breaks() {
        let e = entry(&["@SPELLTEXT", "Heals. Success varies."], &[(0, 2)]);
        let t = tr(&[(1, "Leczy.\nSkuteczność różna.")]);
        let (o, _) = apply("SPELLTXT.TXT", &e, &t, &wrap::columns);
        assert_eq!(o.strings[1], "Leczy. Skuteczność\nróżna.".as_bytes());
        assert_eq!(game_breaks("a b\n\nc\nd e\n"), "a b c\nd\ne");
        assert_eq!(game_breaks("a\nx-y z"), "a \nx-y z");
        let (o, _) = apply("MASTER.TXT", &e, &t, &wrap::columns);
        assert_eq!(o.strings[1], "Leczy. Skuteczność różna.".as_bytes());
    }

    #[test]
    fn reports_codes() {
        let e = entry(
            &["@A", "[npc] gives you [itm].", "@B", "Hi [sub]"],
            &[(0, 2), (2, 2)],
        );
        let t = tr(&[(1, "[npc] gibt dir etwas."), (3, "Hallo [sub]")]);
        let (_, r) = apply("MASTER.TXT", &e, &t, &wrap::columns);
        assert_eq!(r.codes_differ, [1]);
        let g = entry(&["@00001", "Hi [npc],", "how are you"], &[(0, 3)]);
        let (_, r) = apply(
            "GAMETEXT.TXT",
            &g,
            &tr(&[(1, "Hallo,"), (2, "wie geht's")]),
            &wrap::columns,
        );
        assert_eq!(r.codes_differ, [0]);
    }

    #[test]
    fn passwords_add_translated_answers() {
        let e = entry(&["@PASSWORDS", "YES,YAY,OK", "GRIEF"], &[(0, 3)]);
        let t = tr(&[(1, "oui,d'accord"), (2, "Chagrin, Peiné")]);
        let (o, r) = apply("MASTER.TXT", &e, &t, &wrap::columns);
        assert_eq!(o.strings[1], b"YES,YAY,OK,OUI,D'ACCORD,DACCORD");
        assert_eq!(o.strings[2], "GRIEF,CHAGRIN,PEINÉ,PEINE".as_bytes());
        assert!(r.kept_english.is_empty());
        assert_eq!(fold("Größe Œuvre e\u{301}"), "GROSSE OEUVRE E");
    }

    #[test]
    fn mlb_topics_and_answers() {
        let m = Mlb::parse(&crate::mlb::sample()).unwrap();
        let t = tr(&[
            (4, "krone,capitaine krone,hauptmann"),
            (
                5,
                "Le capitaine Krone commande d'une main de fer la garnison de Mantor, et bien plus encore.",
            ),
            (0, "QUI"),
        ]);
        let (o, r) = apply_mlb(&m, &t, &wrap::columns);
        assert_eq!(
            o.records[1].1[1],
            b"krone,captain krone,capitaine krone,hauptmann"
        );
        let v = String::from_utf8(o.records[1].1[2].clone()).unwrap();
        assert!(v.contains("\r\n"), "{v}");
        assert!(v.split("\r\n").all(|l| wrap::columns(l) <= 33), "{v}");
        assert_eq!(o.records[0].1[0], b"WHO");
        assert_eq!(r.kept_english, [0]);
        assert_eq!(r.translated, 2);
        // Untranslated: unchanged bytes.
        let (o, _) = apply_mlb(&m, &HashMap::new(), &wrap::columns);
        assert_eq!(o.to_bytes(), crate::mlb::sample());
    }

    #[test]
    fn cjk_wraps_by_measure() {
        let e = entry(&["@00001", "One two three four five", "six"], &[(0, 3)]);
        let t = tr(&[(1, "一二三四五六七八九十一二三四五六七八九十"), (2, "")]);
        let (o, _) = apply("NPC001.TXT", &e, &t, &wrap::columns);
        let l = text(&o, 0);
        assert!(
            l.len() >= 2 && l.iter().all(|x| wrap::columns(x) <= 23),
            "{l:?}"
        );
    }
}

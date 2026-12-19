//! Reading gettext `.po` files: the subset `export-text` writes (msgctxt, msgid, msgstr, continuation lines,
//! `#` comments) and what PO editors add (`#,` flags, `#|` previous strings, plural forms are not used).
//! A unit flagged `fuzzy` counts as untranslated, as gettext's own tools treat it.

/// One entry of a PO file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Unit {
    /// msgctxt: the id `ENTRY:index` for the game's strings (`None` for the header).
    pub ctx: Option<String>,
    pub id: String,
    pub text: String,
    pub fuzzy: bool,
    /// 1-based line of the unit's msgid (for messages).
    pub line: usize,
}

impl Unit {
    /// The `ENTRY:index` id split, if the context is one.
    pub fn key(&self) -> Option<(&str, usize)> {
        let c = self.ctx.as_deref()?;
        let (e, i) = c.rsplit_once(':')?;
        Some((e, i.parse().ok()?))
    }
}

/// Unquotes one PO string literal (`"..."`, C escapes). Text outside the quotes is ignored.
fn unquote(q: &str) -> String {
    let q = q.trim();
    let q = q
        .strip_prefix('"')
        .and_then(|q| q.strip_suffix('"'))
        .unwrap_or(q);
    let mut o = String::with_capacity(q.len());
    let mut it = q.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => o.push('\n'),
                Some('t') => o.push('\t'),
                Some('r') => o.push('\r'),
                Some('a') => o.push('\u{7}'),
                Some(x) => o.push(x),
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}

/// Parses a PO file's text. A BOM is skipped; units without msgstr are dropped.
pub fn parse(po: &str) -> Vec<Unit> {
    #[derive(Clone, Copy, PartialEq)]
    enum F {
        None,
        Ctx,
        Id,
        Str,
        Skip,
    }
    let po = po.strip_prefix('\u{feff}').unwrap_or(po);
    let mut out = Vec::new();
    let mut cur = Unit::default();
    let mut have_str = false;
    let mut field = F::None;
    let mut fuzzy = false;
    let flush = |cur: &mut Unit, have_str: &mut bool, fuzzy: &mut bool, out: &mut Vec<Unit>| {
        if *have_str {
            let mut u = std::mem::take(cur);
            u.fuzzy = *fuzzy;
            out.push(u);
        } else {
            *cur = Unit::default();
        }
        *have_str = false;
        *fuzzy = false;
    };
    for (n, raw) in po.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() {
            continue;
        }
        if l.starts_with('"') {
            let v = unquote(l);
            match field {
                F::Ctx => cur.ctx.get_or_insert_with(String::new).push_str(&v),
                F::Id => cur.id.push_str(&v),
                F::Str => cur.text.push_str(&v),
                F::None | F::Skip => {}
            }
            continue;
        }
        if let Some(c) = l.strip_prefix('#') {
            // A comment ends the unit before it (comments come first in a unit).
            if have_str {
                flush(&mut cur, &mut have_str, &mut fuzzy, &mut out);
            }
            if let Some(flags) = c.strip_prefix(',')
                && flags.split(',').any(|f| f.trim() == "fuzzy")
            {
                fuzzy = true;
            }
            field = F::None;
            continue;
        }
        let (name, rest) = l
            .split_once([' ', '\t', '"'])
            .map_or((l, ""), |(a, _)| (a, &l[a.len()..]));
        match name {
            "msgctxt" => {
                if have_str {
                    flush(&mut cur, &mut have_str, &mut fuzzy, &mut out);
                }
                cur.ctx = Some(unquote(rest));
                field = F::Ctx;
            }
            "msgid" => {
                if have_str {
                    flush(&mut cur, &mut have_str, &mut fuzzy, &mut out);
                }
                cur.id = unquote(rest);
                cur.line = n + 1;
                field = F::Id;
            }
            "msgstr" => {
                cur.text = unquote(rest);
                have_str = true;
                field = F::Str;
            }
            // msgid_plural, msgstr[n]: not used by the game's text; skipped.
            _ => field = F::Skip,
        }
    }
    flush(&mut cur, &mut have_str, &mut fuzzy, &mut out);
    out
}

/// A header field (`Language`, `X-Grimoire-Entry`, ...) of a parsed file, from its header unit (empty msgid,
/// no context).
pub fn header<'a>(units: &'a [Unit], name: &str) -> Option<&'a str> {
    let h = units.iter().find(|u| u.ctx.is_none() && u.id.is_empty())?;
    h.text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim().eq_ignore_ascii_case(name)).then(|| v.trim())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PO: &str = "# Grimoire game text\n\
msgid \"\"\n\
msgstr \"\"\n\
\"Language: de\\n\"\n\
\"X-Grimoire-Entry: GAMETEXT.TXT\\n\"\n\
\n\
#. @00001 line 1 of 2\n\
msgctxt \"GAMETEXT.TXT:2\"\n\
msgid \"Trespassers Will be Carefully\"\n\
msgstr \"Eindringlinge werden \"\n\
\"sorgfältig\"\n\
\n\
#, fuzzy\n\
msgctxt \"GAMETEXT.TXT:3\"\n\
msgid \"Questioned and then Eaten\"\n\
msgstr \"befragt und dann gefressen\"\n\
\n\
msgctxt \"GAMETEXT.TXT:5\"\n\
msgid \"Say \\\"hi\\\"\\\\\"\n\
msgstr \"\"\n";

    #[test]
    fn parses_units() {
        let u = parse(PO);
        assert_eq!(u.len(), 4);
        assert_eq!(header(&u, "language"), Some("de"));
        assert_eq!(header(&u, "X-Grimoire-Entry"), Some("GAMETEXT.TXT"));
        assert_eq!(u[1].key(), Some(("GAMETEXT.TXT", 2)));
        assert_eq!(u[1].text, "Eindringlinge werden sorgfältig");
        assert!(!u[1].fuzzy && u[2].fuzzy);
        assert_eq!(u[3].id, "Say \"hi\"\\");
        assert_eq!(u[3].text, "");
        assert_eq!(u[1].line, 9);
    }

    #[test]
    fn crlf_bom_and_previous_strings() {
        let po = "\u{feff}msgctxt \"A:1\"\r\n#| msgid \"old\"\r\nmsgid \"x\"\r\nmsgstr \"y\"\r\n";
        let u = parse(po);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].key(), Some(("A", 1)));
        assert_eq!(u[0].text, "y");
    }
}

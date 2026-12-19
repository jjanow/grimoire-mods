//! Display columns and greedy wrapping of a paragraph to a width. The width is whatever the caller measures in
//! (pixels inside the game, columns in tests and the manager's check); breaks fall at spaces and between the
//! characters of East Asian wide scripts (CJK, kana, Hangul), never before closing punctuation.

/// East Asian wide or fullwidth: two columns, and a line may break before or after it.
pub fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD)
}

/// A combining mark (drawn on the character before it): no columns of its own.
pub fn is_combining(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Punctuation that must not start a line (it stays with the character before it).
fn closes(c: char) -> bool {
    matches!(
        c,
        '、' | '。'
            | '，'
            | '．'
            | '：'
            | '；'
            | '！'
            | '？'
            | '）'
            | '」'
            | '』'
            | '】'
            | '〕'
            | '〉'
            | '》'
            | '’'
            | '”'
            | 'ー'
            | 'ぁ'
            | 'ぃ'
            | 'ぅ'
            | 'ぇ'
            | 'ぉ'
            | 'っ'
            | 'ゃ'
            | 'ゅ'
            | 'ょ'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | '…'
            | ','
            | '.'
            | '!'
            | '?'
            | ')'
            | ':'
            | ';'
    )
}

/// Columns `s` takes in a fixed-width view: wide characters 2, combining marks 0, the rest 1.
pub fn columns(s: &str) -> u32 {
    s.chars()
        .map(|c| {
            if is_wide(c) {
                2
            } else if is_combining(c) {
                0
            } else {
                1
            }
        })
        .sum()
}

/// The pieces a line may break between: (text, a space before it).
fn pieces(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut cur = String::new();
    let mut space = false;
    let mut after_wide = false;
    for c in text.chars() {
        if c == ' ' {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), space));
            }
            space = true;
            after_wide = false;
            continue;
        }
        if closes(c) || is_combining(c) {
            if cur.is_empty()
                && !space
                && let Some(last) = out.last_mut()
            {
                last.0.push(c);
                continue;
            }
            cur.push(c);
            continue;
        }
        if (is_wide(c) || after_wide) && !cur.is_empty() {
            out.push((std::mem::take(&mut cur), space));
            space = false;
        }
        cur.push(c);
        after_wide = is_wide(c);
    }
    if !cur.is_empty() {
        out.push((cur, space));
    }
    out
}

/// Wraps one paragraph greedily to `width` as measured by `measure`. A piece wider than the width stays whole on
/// its own line. Runs of spaces collapse to one; an empty paragraph gives no lines.
pub fn wrap(text: &str, width: u32, measure: &dyn Fn(&str) -> u32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for (p, space) in pieces(text) {
        let mut cand = line.clone();
        if space && !cand.is_empty() {
            cand.push(' ');
        }
        cand.push_str(&p);
        if !line.is_empty() && measure(&cand) > width {
            lines.push(std::mem::take(&mut line));
            line = p;
        } else {
            line = cand;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Joins lines of one paragraph: a space between them, none where both sides are wide characters.
pub fn join(lines: &[&str]) -> String {
    let mut o = String::new();
    for l in lines {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        if let (Some(a), Some(b)) = (o.chars().last(), l.chars().next())
            && !(is_wide(a) && is_wide(b))
        {
            o.push(' ');
        }
        o.push_str(l);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(s: &str) -> u32 {
        columns(s)
    }

    #[test]
    fn counts_columns() {
        assert_eq!(columns("Привет"), 6);
        assert_eq!(columns("日本語"), 6);
        assert_eq!(columns("e\u{301}"), 1);
    }

    #[test]
    fn wraps_words() {
        let w = wrap("the quick brown fox jumps over the lazy dog", 15, &cols);
        assert_eq!(w, ["the quick brown", "fox jumps over", "the lazy dog"]);
        assert!(w.iter().all(|l| columns(l) <= 15));
        assert_eq!(wrap("a  b", 10, &cols), ["a b"]);
        assert!(wrap("", 10, &cols).is_empty());
        // A word wider than the line stays whole.
        assert_eq!(wrap("abcdefghij xy", 4, &cols), ["abcdefghij", "xy"]);
    }

    #[test]
    fn wraps_cjk_between_characters_not_before_punctuation() {
        let w = wrap("日本語の文章です。次の行", 8, &cols);
        assert!(w.iter().all(|l| columns(l) <= 8), "{w:?}");
        assert!(w.iter().all(|l| !l.starts_with('。')), "{w:?}");
        assert_eq!(w.concat(), "日本語の文章です。次の行");
        // Latin inside CJK stays a word.
        let w = wrap("これはGrimoireです", 6, &cols);
        assert!(w.contains(&"Grimoire".to_string()), "{w:?}");
    }

    #[test]
    fn joins_lines() {
        assert_eq!(
            join(&["Trespassers Will be", " Carefully "]),
            "Trespassers Will be Carefully"
        );
        assert_eq!(join(&["日本", "語"]), "日本語");
        assert_eq!(join(&["日本", "abc"]), "日本 abc");
    }
}

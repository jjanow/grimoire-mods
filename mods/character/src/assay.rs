//! ASSAY ALL (PLAN 2.99): the selected character tries the game's ASSAY on every party item not identified (the
//! pack, then what every member wears), through quick-equip's `api::assay_all` (the game's identify test
//! 0x58F710 per item, no ASSAY ITEM windows), and the screen says one summary line. Notes:
//! docs/re/character-screen.md, "ASSAY ALL".

/// Skill 6 (Assaying) in the character's skill table.
pub const ASSAYING: usize = 6;

/// How many identified names the line lists before "...".
const NAMES: usize = 3;

/// The summary: "3 of 7 identified: Longsword, Ring, Wand ..." (the first three types, copies counted).
/// `skilled`: the character's Assaying is above 0 (without it only a known type, the character's own item or
/// the party's Identify / Magic Moth can succeed; the line says so when nothing did).
pub fn line(who: &str, done: &[String], tried: usize, skilled: bool) -> String {
    if tried == 0 {
        return "Nothing in the party is unidentified.".into();
    }
    let mut s = format!("{who}: {} of {tried} identified", done.len());
    if !done.is_empty() {
        // Copies of one type once, with their count: "Pill (2)".
        let mut names: Vec<(&str, usize)> = Vec::new();
        for d in done {
            match names.iter_mut().find(|(n, _)| *n == d.as_str()) {
                Some((_, k)) => *k += 1,
                None => names.push((d.as_str(), 1)),
            }
        }
        let shown: Vec<String> = names
            .iter()
            .take(NAMES)
            .map(|&(n, k)| {
                if k > 1 {
                    format!("{n} ({k})")
                } else {
                    n.to_string()
                }
            })
            .collect();
        s.push_str(": ");
        s.push_str(&shown.join(", "));
        if names.len() > NAMES {
            s.push_str(" ...");
            return s;
        }
    } else if !skilled {
        s.push_str(&format!(" ({who} has no Assaying)"));
    }
    s.push('.');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn lines() {
        assert_eq!(
            line("Flint", &[], 0, true),
            "Nothing in the party is unidentified."
        );
        assert_eq!(
            line("Flint", &v(&["Longsword"]), 3, true),
            "Flint: 1 of 3 identified: Longsword."
        );
        assert_eq!(
            line("Flint", &v(&["A", "B", "C", "D"]), 7, true),
            "Flint: 4 of 7 identified: A, B, C ..."
        );
        assert_eq!(line("Flint", &[], 2, true), "Flint: 0 of 2 identified.");
        assert_eq!(
            line(
                "Galen",
                &v(&["Pill", "Pill", "Wand", "Orb", "Robe"]),
                9,
                true
            ),
            "Galen: 5 of 9 identified: Pill (2), Wand, Orb ..."
        );
        assert_eq!(
            line("Flint", &[], 2, false),
            "Flint: 0 of 2 identified (Flint has no Assaying)."
        );
    }
}

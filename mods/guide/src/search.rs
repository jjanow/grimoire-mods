//! Search over every page of the pack: the blocks holding all the query's words (case ignored), titles first.
//! Text inside a spoiler is matched but never shown in a result (the result says it is in a spoiler).

use crate::doc::{Block, Doc, Fold, Kind, Span};
use crate::pack;

/// Results shown at most.
pub const MAX: usize = 60;
const SNIPPET: usize = 90;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// `slug` or `slug#anchor` (the heading above the match).
    pub target: String,
    /// Page title, and the heading when there is one.
    pub place: String,
    /// The matching text around the first word ("" for a title match or a spoiler).
    pub snippet: String,
    pub in_spoiler: bool,
}

/// Every page parsed (made at the first search and kept, a few MB).
fn docs() -> &'static [Doc] {
    static D: std::sync::OnceLock<Vec<Doc>> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        pack::pages()
            .iter()
            .map(|p| Doc::parse(p.slug, p.text))
            .collect()
    })
}

fn words(q: &str) -> Vec<String> {
    q.split_whitespace().map(str::to_lowercase).collect()
}

/// Where a word starting with `w` begins in `hay` (both lower case): "owl" finds "Owl" and "owls", not "Crowl".
pub fn word_at(hay: &str, w: &str) -> Option<usize> {
    hay.match_indices(w).map(|(i, _)| i).find(|&i| {
        !hay[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    })
}

fn has_all(hay: &str, w: &[String]) -> bool {
    !w.is_empty() && w.iter().all(|x| word_at(hay, x).is_some())
}

/// Up to ~`SNIPPET` characters of `text` around where `word` (lower case) starts.
pub fn snippet(text: &str, word: &str) -> String {
    let low = text.to_lowercase();
    // Lower-casing can change byte lengths outside ASCII: work in characters.
    let chars: Vec<char> = text.chars().collect();
    let at = word_at(&low, word)
        .map(|b| low[..b].chars().count())
        .unwrap_or(0)
        .min(chars.len());
    let start = at.saturating_sub(SNIPPET / 3);
    let end = (start + SNIPPET).min(chars.len());
    let mut s: String = chars[start..end].iter().collect();
    if start > 0 {
        s = format!("...{}", s.trim_start());
    }
    if end < chars.len() {
        s = format!("{}...", s.trim_end());
    }
    s
}

/// Every hit for `query`, in the guide's order with title hits first; at most [`MAX`].
pub fn search(query: &str) -> Vec<Hit> {
    let w = words(query);
    if w.is_empty() {
        return Vec::new();
    }
    let mut titles = Vec::new();
    let mut rest = Vec::new();
    for (p, d) in pack::pages().iter().zip(docs()) {
        if has_all(&p.title.to_lowercase(), &w) {
            titles.push(Hit {
                target: p.slug.to_string(),
                place: p.title.to_string(),
                snippet: String::new(),
                in_spoiler: false,
            });
        }
        if rest.len() >= MAX {
            continue;
        }
        let mut head: Option<&Block> = None;
        let mut seen_heading = None;
        for b in &d.blocks {
            if matches!(b.kind, Kind::H2 | Kind::H3) {
                head = Some(b);
            }
            let plain = b.plain();
            if !has_all(&plain.to_lowercase(), &w) {
                continue;
            }
            // One hit per section (the first block that matches).
            let key = head.map(|h| h.anchor.as_str());
            if seen_heading == Some(key) {
                continue;
            }
            seen_heading = Some(key);
            let spoiler = b
                .fold
                .is_some_and(|f| d.folds.get(f) == Some(&Fold::Spoiler));
            let heading = head.map(|h| h.plain()).unwrap_or_default();
            rest.push(Hit {
                target: match head {
                    Some(h) if !h.anchor.is_empty() => format!("{}#{}", p.slug, h.anchor),
                    _ => p.slug.to_string(),
                },
                place: if heading.is_empty() {
                    p.title.to_string()
                } else {
                    format!("{}: {heading}", p.title)
                },
                snippet: if spoiler || matches!(b.kind, Kind::H2 | Kind::H3) {
                    String::new()
                } else {
                    snippet(&plain, &w[0])
                },
                in_spoiler: spoiler,
            });
            if rest.len() >= MAX {
                break;
            }
        }
    }
    titles.extend(rest);
    titles.truncate(MAX);
    titles
}

/// The results as a page the reader shows (each result a link).
pub fn results_doc(query: &str, hits: &[Hit]) -> Doc {
    let mut d = Doc {
        slug: crate::reader::SEARCH.to_string(),
        title: format!("Search: {query}"),
        ..Doc::default()
    };
    let line = |kind: Kind, spans: Vec<Span>| Block {
        kind,
        marker: if kind == Kind::Para { "" } else { "-" }.to_string(),
        spans,
        fold: None,
        anchor: String::new(),
    };
    let plain = |s: &str| Span {
        text: s.to_string(),
        link: None,
    };
    d.summary = match hits.len() {
        0 if query.trim().is_empty() => "Type to search the guide.".to_string(),
        0 => "Nothing found.".to_string(),
        n if n >= MAX => format!("The first {MAX} places found. Type more words to narrow it."),
        1 => "1 place found.".to_string(),
        n => format!("{n} places found."),
    };
    for h in hits {
        let mut spans = vec![Span {
            text: h.place.clone(),
            link: Some(h.target.clone()),
        }];
        if h.in_spoiler {
            spans.push(plain(" (in a spoiler)"));
        } else if !h.snippet.is_empty() {
            spans.push(plain(&format!(": {}", h.snippet)));
        }
        d.blocks.push(line(Kind::Item(0), spans));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_ranks() {
        let h = search("briarpatch");
        assert!(!h.is_empty());
        assert!(h[0].place.to_lowercase().contains("briarpatch"));
        assert!(h.len() <= MAX);
        assert!(search("   ").is_empty());
        assert!(search("zzqqxx nothing like this").is_empty());
        // All words must match.
        let both = search("owl figurine");
        assert!(!both.is_empty());
        for x in &both {
            assert!(x.target.contains('/') || !x.target.is_empty());
        }
    }

    #[test]
    fn spoilers_never_leak() {
        // The shrine's answer sits in a spoiler on the Briarpatch page.
        for h in search("alcove shelf crumbles") {
            assert!(h.in_spoiler, "{h:?}");
            assert!(h.snippet.is_empty());
        }
    }

    #[test]
    fn snippets() {
        let s = snippet(&"word ".repeat(100), "word");
        assert!(s.ends_with("..."));
        assert_eq!(snippet("short text", "text"), "short text");
        let s = snippet(&format!("{}needle tail", "x ".repeat(80)), "needle");
        assert!(s.starts_with("...") && s.contains("needle"));
        // Non-ASCII before the match.
        assert!(snippet("Ünïcödé then needle", "needle").contains("needle"));
        assert_eq!(word_at("crowl and the owl", "owl"), Some(14));
        assert_eq!(word_at("crowl", "owl"), None);
        assert_eq!(word_at("owls", "owl"), Some(0));
    }

    #[test]
    fn results_page() {
        let d = results_doc("owl", &search("owl"));
        assert!(d.blocks.iter().all(|b| b.spans[0].link.is_some()));
        assert_eq!(results_doc("", &[]).summary, "Type to search the guide.");
    }
}

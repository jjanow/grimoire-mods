//! A page of the text pack as blocks (the format: tools/guide/build_guide.py, "The reader's format"): headings
//! with their anchors, paragraphs, list items, table rows and code lines, each made of spans (plain text or a
//! link), and the hints and spoilers that hide some of them. No Windows calls here: tested on the host.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    H2,
    H3,
    Para,
    /// A list item at a depth (0 = top level).
    Item(u8),
    /// A table row; `true` for the header row.
    Row(bool),
    Code,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    /// A link's target: `slug` or `slug#anchor`.
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    /// A list item's marker ("-" or "3."), else empty.
    pub marker: String,
    pub spans: Vec<Span>,
    /// The hint or spoiler the block is inside (an index into `Doc::folds`).
    pub fold: Option<usize>,
    /// A heading's anchor.
    pub anchor: String,
}

impl Block {
    /// The block's text without its links' targets.
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    /// Shown, under a "Hint" label.
    Hint,
    /// Folded until opened.
    Spoiler,
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub part: String,
    pub blocks: Vec<Block>,
    pub folds: Vec<Fold>,
}

/// Splits a line into spans: `[[target|text]]` is a link, everything else plain text.
pub fn spans(s: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        let inner = &rest[i + 2..i + j];
        let Some((target, text)) = inner.split_once('|') else {
            break;
        };
        if i > 0 {
            out.push(Span {
                text: rest[..i].to_string(),
                link: None,
            });
        }
        out.push(Span {
            text: text.to_string(),
            link: Some(target.to_string()),
        });
        rest = &rest[i + j + 2..];
    }
    if !rest.is_empty() {
        out.push(Span {
            text: rest.to_string(),
            link: None,
        });
    }
    out
}

impl Doc {
    pub fn parse(slug: &str, text: &str) -> Doc {
        let mut d = Doc {
            slug: slug.to_string(),
            ..Doc::default()
        };
        let mut fold: Option<usize> = None;
        for line in text.lines() {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            if let Some(v) = line.strip_prefix("@title ") {
                d.title = v.to_string();
                continue;
            }
            if let Some(v) = line.strip_prefix("@summary ") {
                d.summary = v.to_string();
                continue;
            }
            if let Some(v) = line.strip_prefix("@part ") {
                d.part = v.to_string();
                continue;
            }
            match line {
                "[HINT]" | "[SPOILER]" => {
                    d.folds.push(if line == "[HINT]" {
                        Fold::Hint
                    } else {
                        Fold::Spoiler
                    });
                    fold = Some(d.folds.len() - 1);
                    continue;
                }
                "[/HINT]" | "[/SPOILER]" => {
                    fold = None;
                    continue;
                }
                _ => {}
            }
            let mut b = Block {
                kind: Kind::Para,
                marker: String::new(),
                spans: Vec::new(),
                fold,
                anchor: String::new(),
            };
            let body: &str;
            if let Some(h) = line
                .strip_prefix("### ")
                .map(|h| (Kind::H3, h))
                .or_else(|| line.strip_prefix("## ").map(|h| (Kind::H2, h)))
            {
                b.kind = h.0;
                let (anchor, text) = match h.1.strip_prefix('{').and_then(|r| r.split_once("} ")) {
                    Some((a, t)) => (a, t),
                    None => ("", h.1),
                };
                b.anchor = anchor.to_string();
                body = text;
            } else if let Some(r) = line.strip_prefix("|! ") {
                b.kind = Kind::Row(true);
                body = r;
            } else if let Some(r) = line.strip_prefix("| ") {
                b.kind = Kind::Row(false);
                body = r;
            } else if let Some(r) = line.strip_prefix("` ").or(line.strip_prefix('`')) {
                b.kind = Kind::Code;
                b.spans.push(Span {
                    text: r.to_string(),
                    link: None,
                });
                d.blocks.push(b);
                continue;
            } else if let Some((depth, marker, r)) = item(line) {
                b.kind = Kind::Item(depth);
                b.marker = marker.to_string();
                body = r;
            } else {
                body = line;
            }
            b.spans = spans(body);
            d.blocks.push(b);
        }
        d
    }

    /// The block a heading's anchor names.
    pub fn anchor(&self, anchor: &str) -> Option<usize> {
        if anchor.is_empty() {
            return None;
        }
        self.blocks.iter().position(|b| b.anchor == anchor)
    }
}

/// A list item: (depth, marker, text) for "- x", "  - x", "3. x".
fn item(line: &str) -> Option<(u8, &str, &str)> {
    let t = line.trim_start_matches(' ');
    let depth = ((line.len() - t.len()) / 2).min(6) as u8;
    let (marker, rest) = t.split_once(' ')?;
    let ok = marker == "-"
        || marker.len() >= 2
            && marker.ends_with('.')
            && marker[..marker.len() - 1]
                .bytes()
                .all(|c| c.is_ascii_digit());
    ok.then_some((depth, marker, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "@title Mill\n@summary The mill.\n@part The journey\nIntro with [[regions/a/b#c|a link]] in it.\n\
                        ## {doors} The doors\n- one\n  - two\n3. three\n|! A | B\n| 1 | 2\n[HINT]\nLook up.\n[/HINT]\n\
                        [SPOILER]\nThe answer.\n### {deep} Deeper\n[/SPOILER]\n` code line\nEnd.\n";

    #[test]
    fn parses_every_kind() {
        let d = Doc::parse("mill", PAGE);
        assert_eq!(d.title, "Mill");
        assert_eq!(d.summary, "The mill.");
        assert_eq!(d.part, "The journey");
        let k: Vec<Kind> = d.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(
            k,
            [
                Kind::Para,
                Kind::H2,
                Kind::Item(0),
                Kind::Item(1),
                Kind::Item(0),
                Kind::Row(true),
                Kind::Row(false),
                Kind::Para,
                Kind::Para,
                Kind::H3,
                Kind::Code,
                Kind::Para
            ]
        );
        assert_eq!(d.blocks[0].spans.len(), 3);
        assert_eq!(d.blocks[0].spans[1].link.as_deref(), Some("regions/a/b#c"));
        assert_eq!(d.blocks[0].plain(), "Intro with a link in it.");
        assert_eq!(d.blocks[1].anchor, "doors");
        assert_eq!(d.blocks[1].plain(), "The doors");
        assert_eq!(d.blocks[4].marker, "3.");
        assert_eq!(d.folds, [Fold::Hint, Fold::Spoiler]);
        assert_eq!(d.blocks[7].fold, Some(0));
        assert_eq!(d.blocks[8].fold, Some(1));
        assert_eq!(d.blocks[9].fold, Some(1));
        assert_eq!(d.blocks[10].fold, None);
        assert_eq!(d.blocks[10].plain(), "code line");
        assert_eq!(d.anchor("deep"), Some(9));
        assert_eq!(d.anchor(""), None);
    }

    #[test]
    fn spans_edge_cases() {
        assert_eq!(spans("plain").len(), 1);
        assert_eq!(spans("[[a|b]]").len(), 1);
        assert_eq!(spans("x [[a|b]] y [[c|d]]").len(), 4);
        // Unclosed markup stays text.
        assert_eq!(spans("x [[a|b").len(), 1);
    }

    #[test]
    fn every_pack_page_parses() {
        for p in crate::pack::pages() {
            let d = Doc::parse(p.slug, p.text);
            assert!(!d.title.is_empty(), "{}", p.slug);
            assert!(!d.blocks.is_empty(), "{}", p.slug);
            for b in &d.blocks {
                for s in &b.spans {
                    if let Some(l) = &s.link {
                        let (slug, anchor) = l.split_once('#').unwrap_or((l, ""));
                        let t = crate::pack::page(slug)
                            .unwrap_or_else(|| panic!("{}: link to {l}", p.slug));
                        if !anchor.is_empty() {
                            assert!(t.text.contains(&format!("{{{anchor}}}")), "{}: {l}", p.slug);
                        }
                    }
                }
            }
        }
    }
}

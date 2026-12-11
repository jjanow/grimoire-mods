//! Lays a [`Doc`] out in lines for a width: word wrap with a measuring callback (each painter measures in its own
//! font), hints under a label, spoilers folded to one line until opened, and every link and spoiler line a
//! target the reader can focus (keys) or click (mouse). Host-tested; the painters only draw the runs.

use crate::doc::{Doc, Fold, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    H2,
    H3,
    Body,
    /// A table's header row.
    Bold,
    Link,
    /// The summary, list markers, notes.
    Dim,
    /// The "Hint" label.
    Hint,
    /// A spoiler's fold line.
    Fold,
    Code,
}

/// The painter's font metrics.
pub trait Measure {
    /// Width in pixels of `s` in `style`.
    fn width(&self, s: &str, style: Style) -> i32;
    /// Line height in pixels for `style`.
    fn line_h(&self, style: Style) -> i32;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// `slug` or `slug#anchor`.
    Link(String),
    /// A spoiler (index into `Doc::folds`): opens or closes it.
    Fold(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub x: i32,
    pub w: i32,
    pub text: String,
    pub style: Style,
    pub target: Option<usize>,
}

/// The band behind a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    None,
    Hint,
    Spoiler,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub y: i32,
    pub h: i32,
    pub runs: Vec<Run>,
    pub band: Band,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub lines: Vec<Line>,
    pub targets: Vec<Target>,
    /// The first line of each target.
    pub target_line: Vec<usize>,
    /// The y of each block's first line (`None` while folded away).
    pub block_y: Vec<Option<i32>>,
    pub height: i32,
}

/// The words on the fold lines (the page says "Enter", the pane "click").
#[derive(Clone, Copy, Debug)]
pub struct Labels {
    pub show: &'static str,
    pub hide: &'static str,
    pub hint: &'static str,
}

impl Layout {
    /// The line at y (pixels from the layout's top).
    pub fn line_at(&self, y: i32) -> Option<usize> {
        self.lines.iter().position(|l| y >= l.y && y < l.y + l.h)
    }

    /// The target under (x, y).
    pub fn target_at(&self, x: i32, y: i32) -> Option<usize> {
        let l = &self.lines[self.line_at(y)?];
        l.runs
            .iter()
            .find(|r| r.target.is_some() && x >= r.x && x < r.x + r.w.max(1))
            .and_then(|r| r.target)
            .or_else(|| {
                // A fold line is a target across its whole width.
                l.runs
                    .iter()
                    .find(|r| r.style == Style::Fold)
                    .and_then(|r| r.target)
            })
    }

    /// The y of a target's first line.
    pub fn target_y(&self, t: usize) -> i32 {
        self.lines[self.target_line[t]].y
    }
}

/// Indent of hint and spoiler contents, and per list level.
fn indent(m: &dyn Measure) -> i32 {
    m.width("MM", Style::Body).max(8)
}

struct Builder<'a> {
    m: &'a dyn Measure,
    width: i32,
    out: Layout,
    y: i32,
}

impl Builder<'_> {
    fn target(&mut self, t: Target) -> usize {
        self.out.targets.push(t);
        self.out.target_line.push(self.out.lines.len());
        self.out.targets.len() - 1
    }

    /// Word-wraps `parts` (text, style, target) from x `x0`, continuation lines at `x1`, inside [.., width).
    fn wrap(&mut self, parts: &[(String, Style, Option<usize>)], x0: i32, x1: i32, band: Band) {
        let h = parts
            .iter()
            .map(|p| self.m.line_h(p.1))
            .max()
            .unwrap_or_else(|| self.m.line_h(Style::Body));
        let mut line = Line {
            y: self.y,
            h,
            runs: Vec::new(),
            band,
        };
        let mut x = x0;
        let mut trail = false;
        for (pi, (text, style, target)) in parts.iter().enumerate() {
            let space = self.m.width(" ", *style);
            let lead = text.starts_with(' ') || trail;
            trail = text.ends_with(' ');
            for (wi, word) in text.split(' ').filter(|w| !w.is_empty()).enumerate() {
                let w = self.m.width(word, *style);
                let gap = if line.runs.is_empty() || (wi == 0 && !lead && pi > 0) {
                    0
                } else {
                    space
                };
                if !line.runs.is_empty() && x + gap + w > self.width {
                    let y = line.y + line.h;
                    let done = std::mem::replace(
                        &mut line,
                        Line {
                            y,
                            h,
                            runs: Vec::new(),
                            band,
                        },
                    );
                    self.out.lines.push(done);
                    x = x1;
                }
                let gap = if line.runs.is_empty() { 0 } else { gap };
                // The same part continues the last run (one run per part and line).
                match line.runs.last_mut() {
                    Some(r) if r.style == *style && r.target == *target && x == r.x + r.w => {
                        if gap > 0 {
                            r.text.push(' ');
                        }
                        r.text.push_str(word);
                        r.w += gap + w;
                    }
                    _ => line.runs.push(Run {
                        x: x + gap,
                        w,
                        text: word.to_string(),
                        style: *style,
                        target: *target,
                    }),
                }
                x += gap + w;
            }
        }
        if line.runs.is_empty() {
            line.runs.push(Run {
                x: x0,
                w: 0,
                text: String::new(),
                style: Style::Body,
                target: None,
            });
        }
        self.y = line.y + line.h;
        self.out.lines.push(line);
    }

    fn gap(&mut self, px: i32) {
        self.y += px;
    }
}

/// Lays out `doc` at `width` pixels with the spoilers in `open` (by fold index; missing = closed).
pub fn layout(doc: &Doc, open: &[bool], width: i32, m: &dyn Measure, labels: Labels) -> Layout {
    let mut b = Builder {
        m,
        width: width.max(40),
        out: Layout::default(),
        y: 0,
    };
    let body_h = m.line_h(Style::Body);
    let ind = indent(m);
    if !doc.summary.is_empty() {
        b.wrap(&[(doc.summary.clone(), Style::Dim, None)], 0, 0, Band::None);
        b.gap(body_h / 2);
    }
    let mut cur_fold: Option<usize> = None;
    let mut prev: Option<Kind> = None;
    for blk in &doc.blocks {
        if blk.fold != cur_fold {
            if cur_fold.is_some() {
                b.gap(body_h / 3);
            }
            cur_fold = blk.fold;
            if let Some(f) = blk.fold {
                b.gap(body_h / 4);
                match doc.folds.get(f) {
                    Some(Fold::Spoiler) => {
                        let t = b.target(Target::Fold(f));
                        let is_open = open.get(f).copied().unwrap_or(false);
                        let label = if is_open { labels.hide } else { labels.show };
                        let band = if is_open { Band::Spoiler } else { Band::None };
                        b.wrap(&[(label.to_string(), Style::Fold, Some(t))], 0, ind, band);
                    }
                    _ => b.wrap(
                        &[(labels.hint.to_string(), Style::Hint, None)],
                        0,
                        0,
                        Band::Hint,
                    ),
                }
            }
            prev = None;
        }
        let (folded, band) = match blk.fold.and_then(|f| doc.folds.get(f).map(|k| (f, k))) {
            Some((f, Fold::Spoiler)) => (!open.get(f).copied().unwrap_or(false), Band::Spoiler),
            Some((_, Fold::Hint)) => (false, Band::Hint),
            None => (false, Band::None),
        };
        if folded {
            b.out.block_y.push(None);
            continue;
        }
        let base = if blk.fold.is_some() { ind / 2 } else { 0 };
        // Space between blocks: more above a heading, none between list items or table rows.
        let together = matches!(
            (prev, blk.kind),
            (Some(Kind::Item(_)), Kind::Item(_))
                | (Some(Kind::Row(_)), Kind::Row(_))
                | (Some(Kind::Code), Kind::Code)
        );
        if prev.is_some() && !together {
            b.gap(match blk.kind {
                Kind::H2 => body_h,
                Kind::H3 => body_h * 2 / 3,
                _ => body_h / 3,
            });
        }
        b.out.block_y.push(Some(b.y));
        let style = match blk.kind {
            Kind::H2 => Style::H2,
            Kind::H3 => Style::H3,
            Kind::Row(true) => Style::Bold,
            Kind::Code => Style::Code,
            _ => Style::Body,
        };
        let mut parts: Vec<(String, Style, Option<usize>)> = Vec::new();
        let (x0, x1) = match blk.kind {
            Kind::Item(d) => {
                let x = base + i32::from(d) * ind;
                let mk = format!("{} ", if blk.marker == "-" { "*" } else { &blk.marker });
                let mw = m.width(&mk, Style::Dim);
                parts.push((mk, Style::Dim, None));
                (x, x + mw)
            }
            Kind::Row(_) => (base, base + ind),
            _ => (base, base),
        };
        for s in &blk.spans {
            match &s.link {
                Some(l) => {
                    let t = b.target(Target::Link(l.clone()));
                    parts.push((s.text.clone(), Style::Link, Some(t)));
                }
                None => parts.push((s.text.clone(), style, None)),
            }
        }
        b.wrap(&parts, x0, x1, band);
        prev = Some(blk.kind);
    }
    b.out.height = b.y;
    b.out
}

/// A fixed-width measure for tests and host builds: every character `cw` wide, lines `lh` high (headings 1.5×).
pub struct Mono {
    pub cw: i32,
    pub lh: i32,
}

impl Measure for Mono {
    fn width(&self, s: &str, _: Style) -> i32 {
        s.chars().count() as i32 * self.cw
    }
    fn line_h(&self, st: Style) -> i32 {
        if matches!(st, Style::H2 | Style::H3) {
            self.lh * 3 / 2
        } else {
            self.lh
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: Labels = Labels {
        show: "Spoiler: show",
        hide: "Spoiler: hide",
        hint: "Hint",
    };
    const M: Mono = Mono { cw: 10, lh: 20 };

    fn doc() -> Doc {
        Doc::parse(
            "t",
            "@title T\n## {a} Head\nOne two three four five six seven eight nine ten [[x#y|a link here]] end.\n\
             [HINT]\nThink.\n[/HINT]\n[SPOILER]\nSecret one.\nSecret two.\n[/SPOILER]\n- item one\n- item two\n",
        )
    }

    fn text(l: &Layout) -> Vec<String> {
        l.lines
            .iter()
            .map(|l| {
                l.runs
                    .iter()
                    .map(|r| r.text.as_str())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect()
    }

    #[test]
    fn wraps_and_folds() {
        let d = doc();
        let l = layout(&d, &[], 200, &M, L);
        let t = text(&l);
        assert_eq!(t[0], "Head");
        // 20 characters a line.
        assert!(
            l.lines
                .iter()
                .all(|ln| ln.runs.iter().all(|r| r.x + r.w <= 200 || r.x == 0))
        );
        assert!(t.iter().any(|s| s.contains("a link")));
        assert!(t.contains(&"Hint".to_string()));
        assert!(t.contains(&"Think.".to_string()));
        assert!(t.contains(&"Spoiler: show".to_string()));
        assert!(!t.iter().any(|s| s.contains("Secret")));
        assert_eq!(l.targets[0], Target::Link("x#y".into()));
        assert_eq!(l.targets[1], Target::Fold(1));
        assert_eq!(l.block_y.len(), d.blocks.len());
        assert!(l.block_y[4].is_none());

        let l2 = layout(&d, &[false, true], 200, &M, L);
        let t2 = text(&l2);
        assert!(t2.contains(&"Spoiler: hide".to_string()));
        assert!(t2.contains(&"Secret one.".to_string()));
        assert!(l2.height > l.height);
        assert!(t2.iter().any(|s| s.starts_with("*|item one")));
    }

    #[test]
    fn link_split_over_lines_keeps_one_target() {
        let d = Doc::parse("t", "aaaaaaaaaaaaaaa [[p|bb cc dd ee]]\n");
        let l = layout(&d, &[], 200, &M, L);
        let runs: Vec<&Run> = l
            .lines
            .iter()
            .flat_map(|l| &l.runs)
            .filter(|r| r.target == Some(0))
            .collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(l.targets.len(), 1);
        // The click finds it on both lines.
        assert_eq!(l.target_at(runs[1].x + 1, l.lines[1].y + 1), Some(0));
        assert_eq!(l.target_at(195, l.lines[0].y + 1), None);
    }

    #[test]
    fn punctuation_after_link_stays_attached() {
        let d = Doc::parse("t", "see [[p|this]]. Next\n");
        let l = layout(&d, &[], 400, &M, L);
        let t = text(&l);
        assert_eq!(t[0], "see|this|. Next");
        let r = &l.lines[0].runs;
        assert_eq!(r[2].x, r[1].x + r[1].w);
    }
}

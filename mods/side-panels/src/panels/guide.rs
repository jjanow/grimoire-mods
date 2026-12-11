//! The guide pane (PLAN 2.54 option 1): the published guide's page for the area the party is in, at the area's
//! section, on parchment. The area is the party block's area byte (`G + 0xA387`, the number the map panel's title
//! looks the area's name up by); the guide crate's pack maps it to a page and heading (built from the sections
//! that draw each area's map). The text, parser and layout are the guide crate's, so the pane works with the
//! guide mod switched off.
//!
//! Mouse: the wheel scrolls (3 lines a notch); a left click on a spoiler line opens or closes it (spoilers start
//! folded), on a link shows that page in the pane; a right click goes back to the party's area. A new area brings
//! the pane back to it.

use grim_mod_guide::doc::Doc;
use grim_mod_guide::layout::{self, Band, Labels, Layout, Measure, Style, Target};
use grim_mod_guide::pack::{self, AreaRef};

use super::{
    Area, LEAVE, Metrics, View, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN,
};
use crate::draw::{self, Canvas, Face, Text};
use crate::game;

// Inks on the parchment (as the info panel's).
const BODY: u32 = 0x3C_2414;
const HEAD: u32 = 0x1E_0E04;
const LINK: u32 = 0x14_3C78;
const LINK_HOT: u32 = 0x00_58C8;
const FOLD: u32 = 0x8A_2410;
const HINT: u32 = 0x2A_5A20;
const DIM: u32 = 0x7A_6048;
const HINT_BAND: u32 = 0x6A_8A50;
const SPOIL_BAND: u32 = 0x9A_5040;

const AREA: usize = 0xA387;

pub const LABELS: Labels = Labels {
    show: "Spoiler: click to show",
    hide: "Spoiler (click hides it)",
    hint: "Hint",
};

/// Font, boldness and size for a style at body size `size`.
fn font(st: Style, size: i32) -> (Option<Face>, bool, i32) {
    match st {
        Style::H2 => (None, true, size * 6 / 5),
        Style::H3 | Style::Bold => (None, true, size),
        _ => (Some(Face::Parch), false, size),
    }
}

/// Measures in the panel's fonts.
struct M(i32);

impl Measure for M {
    fn width(&self, s: &str, st: Style) -> i32 {
        let (f, b, sz) = font(st, self.0);
        draw::text_width_in(f, sz, b, s)
    }
    fn line_h(&self, st: Style) -> i32 {
        font(st, self.0).2 * 6 / 5
    }
}

fn ink(st: Style) -> u32 {
    match st {
        Style::H2 | Style::H3 | Style::Bold => HEAD,
        Style::Link => LINK,
        Style::Dim => DIM,
        Style::Hint => HINT,
        Style::Fold => FOLD,
        Style::Body | Style::Code => BODY,
    }
}

pub struct GuidePane {
    /// The area last seen (`None` before the first poll).
    area: Option<u8>,
    here: Option<AreaRef>,
    doc: Option<Doc>,
    /// Showing a page reached by a link (not the area's).
    away: bool,
    open: Vec<bool>,
    lay: Option<(i32, i32, Layout)>,
    scroll: i32,
    pending_anchor: String,
    view_h: i32,
    hover: Option<usize>,
}

impl GuidePane {
    pub fn new() -> GuidePane {
        GuidePane {
            area: None,
            here: None,
            doc: None,
            away: false,
            open: Vec::new(),
            lay: None,
            scroll: 0,
            pending_anchor: String::new(),
            view_h: 1,
            hover: None,
        }
    }

    fn load(&mut self, target: &str) -> bool {
        let (slug, anchor) = target.split_once('#').unwrap_or((target, ""));
        let Some(p) = pack::page(slug) else {
            return false;
        };
        if self.doc.as_ref().is_none_or(|d| d.slug != slug) {
            let d = Doc::parse(p.slug, p.text);
            self.open = vec![false; d.folds.len()];
            self.doc = Some(d);
            self.lay = None;
        }
        self.scroll = 0;
        self.hover = None;
        self.pending_anchor = anchor.to_string();
        true
    }

    fn go_here(&mut self) {
        self.away = false;
        match self.here {
            Some(a) => {
                let t = if a.anchor.is_empty() {
                    a.slug.to_string()
                } else {
                    format!("{}#{}", a.slug, a.anchor)
                };
                self.load(&t);
            }
            None => {
                self.doc = None;
                self.lay = None;
            }
        }
    }

    fn layout(&mut self, w: i32, size: i32) -> Option<&Layout> {
        let d = self.doc.as_ref()?;
        if self.lay.as_ref().is_none_or(|l| (l.0, l.1) != (w, size)) {
            self.lay = Some((w, size, layout::layout(d, &self.open, w, &M(size), LABELS)));
        }
        self.lay.as_ref().map(|l| &l.2)
    }

    fn line_h(&self) -> i32 {
        self.lay.as_ref().map_or(16, |l| M(l.1).line_h(Style::Body))
    }

    fn clamp(&mut self) {
        let h = self.lay.as_ref().map_or(0, |l| l.2.height);
        self.scroll = self
            .scroll
            .clamp(0, (h - self.view_h + self.line_h()).max(0));
    }
}

impl View for GuidePane {
    fn title(&self) -> String {
        match (&self.doc, self.here) {
            (Some(d), _) if self.away => d.title.to_uppercase(),
            (_, Some(a)) => a.name.to_uppercase(),
            _ => "GUIDE".to_string(),
        }
    }

    fn surface(&self) -> crate::skin::Surface {
        crate::skin::Surface::Parchment
    }

    fn poll(&mut self) -> bool {
        let Some(g) = game::party_block() else {
            return false;
        };
        // SAFETY: a byte of the party block (allocated once).
        let area: u8 = unsafe { game::rd(g + AREA) };
        if self.area == Some(area) {
            return false;
        }
        self.area = Some(area);
        self.here = pack::area(area);
        self.go_here();
        true
    }

    fn paint(&mut self, c: &mut Canvas, a: Area, m: Metrics) {
        let size = m.body;
        self.view_h = a.h;
        let Some(_) = self.layout(a.w, size) else {
            let msg = if self.area.unwrap_or(0) == 0 {
                "No area."
            } else {
                "The guide has no page for this area."
            };
            c.text(&[Text::new(a.x, a.y, size, DIM, msg).parch().width(a.w)]);
            return;
        };
        // A page just loaded: start at its section (a section inside a spoiler stays folded: the pane never
        // shows an answer unasked).
        let anchor = std::mem::take(&mut self.pending_anchor);
        if let (Some(d), Some((_, _, lay))) = (&self.doc, &self.lay)
            && let Some(b) = d.anchor(&anchor)
            && let Some(y) = lay.block_y[b]
        {
            self.scroll = y;
        }
        self.clamp();
        let lh = self.line_h();
        let (scroll, hover) = (self.scroll, self.hover);
        let lay = &self.lay.as_ref().expect("made above").2;
        let more = lay.height > scroll + a.h;
        // Keep the bottom line for the hint when there is more below.
        let bottom = if more || scroll > 0 {
            a.y + a.h - lh
        } else {
            a.y + a.h
        };
        let mut texts: Vec<Text> = Vec::new();
        for l in &lay.lines {
            let y = a.y + l.y - scroll;
            if y < a.y || y + l.h > bottom {
                continue;
            }
            match l.band {
                Band::Hint => c.tint(a.x - 3, y, a.w + 6, l.h, HINT_BAND, 40),
                Band::Spoiler => c.tint(a.x - 3, y, a.w + 6, l.h, SPOIL_BAND, 40),
                Band::None => {}
            }
            for r in &l.runs {
                if r.text.is_empty() {
                    continue;
                }
                let (f, b, sz) = font(r.style, size);
                let hot = r.target.is_some() && r.target == hover;
                let col = if hot && r.style == Style::Link {
                    LINK_HOT
                } else {
                    ink(r.style)
                };
                let mut t = Text::new(a.x + r.x, y, sz, col, &r.text).width(r.w + sz);
                t.face = f;
                t.bold = b || (hot && r.style == Style::Fold);
                texts.push(t);
            }
        }
        if more || scroll > 0 {
            let hint = match (more, self.away) {
                (true, true) => "more below (wheel); right click: back",
                (true, false) => "more below (wheel)",
                (false, true) => "right click: back to the area",
                (false, false) => "top above (wheel)",
            };
            texts.push(
                Text::new(a.x, a.y + a.h - lh, size * 4 / 5, DIM, hint)
                    .width(a.w)
                    .right(),
            );
        }
        c.text(&texts);
    }

    fn mouse(&mut self, msg: u32, wp: usize, x: i32, y: i32, a: Area) -> bool {
        match msg {
            WM_MOUSEWHEEL => {
                let delta = i32::from((wp >> 16) as u16 as i16);
                let notches = if delta.abs() < 120 {
                    delta.signum()
                } else {
                    delta / 120
                };
                let before = self.scroll;
                self.scroll -= notches * 3 * self.line_h();
                self.clamp();
                self.scroll != before
            }
            WM_MOUSEMOVE | LEAVE => {
                let t = if msg == LEAVE {
                    None
                } else {
                    self.target_at(x, y, a)
                };
                let changed = t != self.hover;
                self.hover = t;
                changed
            }
            WM_LBUTTONDOWN => {
                let Some(t) = self.target_at(x, y, a) else {
                    return false;
                };
                let Some(target) = self.lay.as_ref().and_then(|l| l.2.targets.get(t).cloned())
                else {
                    return false;
                };
                match target {
                    Target::Fold(f) => {
                        if let Some(o) = self.open.get_mut(f) {
                            *o = !*o;
                        }
                        self.lay = None;
                    }
                    Target::Link(l) => {
                        if self.load(&l) {
                            self.away = true;
                        }
                    }
                }
                true
            }
            WM_RBUTTONDOWN if self.away => {
                self.go_here();
                true
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        *self = GuidePane::new();
    }
}

impl GuidePane {
    fn target_at(&self, x: i32, y: i32, a: Area) -> Option<usize> {
        let lay = &self.lay.as_ref()?.2;
        if x < a.x || y < a.y || x >= a.x + a.w || y >= a.y + a.h {
            return None;
        }
        lay.target_at(x - a.x, y - a.y + self.scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_pack() {
        let mut p = GuidePane::new();
        p.here = pack::area(5);
        p.go_here();
        let d = p.doc.as_ref().unwrap();
        assert_eq!(d.slug, pack::area(5).unwrap().slug);
        assert_eq!(p.title(), "SHRINE OF THE RAPTOR");
        // A link leads away; a right click comes back.
        assert!(p.load("how-to-use"));
        p.away = true;
        assert_ne!(p.title(), "SHRINE OF THE RAPTOR");
        let a = Area {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        };
        assert!(p.mouse(WM_RBUTTONDOWN, 0, 1, 1, a));
        assert_eq!(p.title(), "SHRINE OF THE RAPTOR");
    }
}

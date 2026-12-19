//! The panels' names, the settings that list them, and where each one goes in the bars. Pure code, tested on the
//! host.

use grim_mod_fit_screen::Layout;
use grim_runtime::toml;

/// A bar narrower than this (client pixels) shows no panels.
pub const MIN_BAR: i32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Party,
    Map,
    Log,
    Info,
    Guide,
    /// The quick-use bar (PLAN 2.101): a fixed height, the others share the rest.
    Quick,
}

impl Panel {
    pub const ALL: [Panel; 6] = [
        Panel::Party,
        Panel::Map,
        Panel::Log,
        Panel::Info,
        Panel::Guide,
        Panel::Quick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Panel::Party => "party",
            Panel::Map => "map",
            Panel::Log => "log",
            Panel::Info => "info",
            Panel::Guide => "guide",
            Panel::Quick => "quick",
        }
    }
}

/// A bar's panel list from the settings: a TOML array of names, or one string with the names separated by commas
/// or spaces (what the manager's text field writes). Empty: no panels.
pub fn parse(key: &str, v: Option<&toml::Value>) -> Result<Vec<Panel>, String> {
    let names: Vec<String> = match v {
        None => Vec::new(),
        Some(toml::Value::String(s)) => s
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect(),
        Some(toml::Value::Array(a)) => a
            .iter()
            .map(|e| {
                e.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{key}: {e} is not a panel name"))
            })
            .collect::<Result<_, _>>()?,
        Some(other) => {
            return Err(format!(
                "{key} = {other}: give panel names, e.g. \"party, map\""
            ));
        }
    };
    names
        .iter()
        .map(|n| {
            let low = n.to_ascii_lowercase();
            Panel::ALL
                .into_iter()
                .find(|p| p.name() == low)
                .ok_or_else(|| {
                    format!(
                        "{key}: unknown panel \"{n}\"; use party, map, log, info, guide or quick"
                    )
                })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// One panel's place: client pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub side: Side,
    /// Its place in its bar's list (the view that goes with it).
    pub idx: usize,
    pub panel: Panel,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Slot {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Sizes that follow the picture's height: (margin, title font, body font) in pixels.
pub fn metrics(l: &Layout) -> (i32, i32, i32) {
    ((l.dh / 96).max(4), (l.dh / 45).max(12), (l.dh / 60).max(10))
}

/// The side bars: (side, x, width), only those at least [`MIN_BAR`] wide. Bars above and below the picture
/// (`scale = "integer"` or `"off"`) get no panels.
pub fn bars(l: &Layout) -> Vec<(Side, i32, i32)> {
    let right = l.dx + l.dw;
    [(Side::Left, 0, l.dx), (Side::Right, right, l.cw - right)]
        .into_iter()
        .filter(|&(_, _, w)| w >= MIN_BAR)
        .collect()
}

/// Every panel's place: each bar's list stacked top to bottom, equal heights, a margin around each.
pub fn slots(l: &Layout, left: &[Panel], right: &[Panel]) -> Vec<Slot> {
    let (m, _, _) = metrics(l);
    let quick_h = quick_height(l);
    let mut out = Vec::new();
    for (side, x0, bw) in bars(l) {
        let list = if side == Side::Left { left } else { right };
        let n = list.len() as i32;
        if n == 0 {
            continue;
        }
        let fixed = list.iter().filter(|&&p| p == Panel::Quick).count() as i32;
        let free = n - fixed;
        let rest = l.ch - (n + 1) * m - fixed * quick_h;
        let h = if free > 0 { rest / free } else { quick_h };
        if h < 2 * m {
            continue;
        }
        let mut y = m;
        for (i, &panel) in list.iter().enumerate() {
            let ph = if panel == Panel::Quick { quick_h } else { h };
            out.push(Slot {
                side,
                idx: i,
                panel,
                x: x0 + m,
                y,
                w: bw - 2 * m,
                h: ph,
            });
            y += ph + m;
        }
    }
    out
}

/// The quick-use panel's height: its frame and title (skin.rs: 27 game pixels above the body, 8 below) and
/// [`crate::panels::quick::ROWS`] rows of cells at the picture's scale.
pub fn quick_height(l: &Layout) -> i32 {
    let s = f64::from(l.dh.max(1)) / 768.0;
    let game = 27 + 8 + crate::panels::quick::ROWS * crate::quick::model::CELL_H;
    (f64::from(game) * s).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(cw: i32, ch: i32) -> Layout {
        let dh = ch.min(cw * 3 / 4);
        let dw = dh * 4 / 3;
        Layout {
            cw,
            ch,
            dx: (cw - dw) / 2,
            dy: (ch - dh) / 2,
            dw,
            dh,
        }
    }

    #[test]
    fn bar_widths() {
        let w = |cw, ch| bars(&fit(cw, ch)).iter().map(|b| b.2).collect::<Vec<_>>();
        assert_eq!(w(3440, 1440), vec![760, 760]);
        assert_eq!(w(3840, 2160), vec![480, 480]);
        assert_eq!(w(1920, 1080), vec![240, 240]);
        // 1680×1050: 140 px each, too narrow.
        assert!(w(1680, 1050).is_empty());
        // 4:3 and stretch: no bars.
        assert!(w(1600, 1200).is_empty());
        // Integer scale at 4K: 896 px each side, bars above and below too (not used).
        let l = Layout {
            cw: 3840,
            ch: 2160,
            dx: 896,
            dy: 312,
            dw: 2048,
            dh: 1536,
        };
        assert_eq!(
            bars(&l),
            vec![(Side::Left, 0, 896), (Side::Right, 2944, 896)]
        );
    }

    #[test]
    fn stacking() {
        let l = fit(3440, 1440);
        let s = slots(&l, &[Panel::Party, Panel::Map], &[Panel::Log]);
        assert_eq!(s.len(), 3);
        let m = metrics(&l).0;
        assert_eq!(m, 15);
        assert_eq!((s[0].x, s[0].y, s[0].w), (15, 15, 730));
        assert_eq!(s[1].y, s[0].y + s[0].h + m);
        assert!(s[1].y + s[1].h <= 1440 - m);
        assert_eq!(
            (s[2].side, s[2].x, s[2].h),
            (Side::Right, 2680 + 15, 1440 - 2 * m)
        );
        // Every slot stays in its bar, clear of the picture.
        for t in &s {
            assert!(t.x + t.w <= l.dx || t.x >= l.dx + l.dw);
        }
        assert!(s[0].contains(15, 15) && !s[0].contains(14, 15));
        // Empty lists: that bar stays black.
        assert!(slots(&l, &[], &[]).is_empty());
        // Narrow bars: nothing.
        assert!(slots(&fit(1680, 1050), &Panel::ALL, &Panel::ALL).is_empty());
    }

    #[test]
    fn sizes_follow_the_picture() {
        assert_eq!(metrics(&fit(1920, 1080)), (11, 24, 18));
        assert_eq!(metrics(&fit(3840, 2160)), (22, 48, 36));
    }

    #[test]
    fn settings() {
        let t: toml::Table = r#"
a = "party, map"
b = ["Log", "info"]
c = ""
d = "party,,  log"
e = "party, mapp"
f = 3
"#
        .parse()
        .unwrap();
        let p = |k: &str| parse(k, t.get(k));
        assert_eq!(p("a"), Ok(vec![Panel::Party, Panel::Map]));
        assert_eq!(p("b"), Ok(vec![Panel::Log, Panel::Info]));
        assert_eq!(p("c"), Ok(vec![]));
        assert_eq!(p("missing"), Ok(vec![]));
        assert_eq!(p("d"), Ok(vec![Panel::Party, Panel::Log]));
        assert!(p("e").unwrap_err().contains("unknown panel \"mapp\""));
        assert!(p("f").is_err());
    }
}

//! The panels' contents. Each panel is a [`View`]: it polls the game's data on the window thread's timer, says
//! when it needs a repaint, draws its body and takes the mouse. lib.rs draws the frame and title around it,
//! sends only the panels that changed, and keeps each view for the session (a new layout keeps them).
//!
//! Budget (backlog 2.46, s61): a repaint runs on the window thread, between the game's frames; keep `poll` to a
//! few reads and a compare (no allocation when nothing changed) and `paint` to a few ms at 760 px wide.

pub mod guide;
pub mod info;
pub mod log;
pub mod map;
pub mod party;
pub mod quick;

use crate::draw::Canvas;
use crate::slots::Panel;
use grim_runtime::ModCtx;

/// Sizes for a panel, following the picture's height (slots::metrics): margin, title font, body font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub m: i32,
    pub title: i32,
    pub body: i32,
}

/// The body's rectangle inside the panel's canvas (below the title, inside the margin).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Mouse messages a view gets (panel-relative pixels).
pub const WM_MOUSEMOVE: u32 = 0x200;
pub const WM_LBUTTONDOWN: u32 = 0x201;
pub const WM_RBUTTONDOWN: u32 = 0x204;
pub const WM_MOUSEWHEEL: u32 = 0x20A;
/// The pointer left the panel.
pub const LEAVE: u32 = 0x2A3;

pub trait View: Send {
    /// The title line (default: the panel's name in capitals).
    fn title(&self) -> String;
    /// Reads the game's data (window thread, about 8 times a second, only while a party is loaded). True: the
    /// panel needs a repaint.
    fn poll(&mut self) -> bool {
        false
    }
    /// The body's surface (drawn with the frame).
    fn surface(&self) -> crate::skin::Surface {
        crate::skin::Surface::Earth
    }
    /// Draws the body into `area` of `c` (background, frame and title are drawn already).
    fn paint(&mut self, c: &mut Canvas, area: Area, m: Metrics);
    /// A mouse message over the panel: message, wParam, x, y relative to the panel, the body's area. True: repaint.
    fn mouse(&mut self, _msg: u32, _wp: usize, _x: i32, _y: i32, _area: Area) -> bool {
        false
    }
    /// The party block was emptied (back to the main menu) or another game loaded: drop cached game data.
    fn reset(&mut self) {}
}

/// A new view for `p`.
pub fn make(p: Panel) -> Box<dyn View> {
    match p {
        Panel::Map => Box::new(map::MapView::new()),
        Panel::Party => Box::new(party::Party::new()),
        Panel::Info => Box::new(info::Info::new()),
        Panel::Log => Box::new(log::LogView::new()),
        Panel::Guide => Box::new(guide::GuidePane::new()),
        Panel::Quick => Box::new(quick::QuickView::new()),
    }
}

/// Hooks the game for the panels in use (game-thread data sources), at init.
pub fn install(ctx: &mut ModCtx, used: &[Panel]) -> Result<(), String> {
    if used.contains(&Panel::Log) {
        log::install(ctx)?;
    }
    Ok(())
}

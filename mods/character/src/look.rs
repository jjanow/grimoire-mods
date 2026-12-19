//! The character screen in the game's own look (PLAN 2.96; docs/re/character-screen.md "Game look"): a
//! [`Canvas`] that draws `ui.rs`'s boxes, gauges and text with the game's art, read at run time from the player's
//! copy (grim-art: the cracked earth, the Inventory Workshop's stone cells and craft buttons, the game's window
//! chain and the view trim's dragons (PLAN 2.105, docs/re/panel-art.md; the review screen's gold frames without
//! them), the character boxes' bevel greys, the HPS/SPI/VIT/MAG gradients, the FGF fonts).
//!
//! `ui.rs` keeps painting in its own terms (a box of a fill and an edge colour, text in a [`Font`], a gauge);
//! [`role`] reads what each box is from its colours, so a button or cell added later with the same colours gets
//! the same look without touching this file. Without the art the screen keeps its flat look (lib.rs's GDI canvas).

use crate::ui::{self, Canvas, Font, Rgb};
use grim_art::art::{self, Face, Kit, Sprite};
use grim_art::chain::{self, Chain};
use grim_art::draw::{self, Text};
use grim_art::window;
use std::collections::HashMap;

/// The chain border at half the game's size (8 game pixels, 10 with the page's inset): the screen keeps 12-pixel
/// margins and puts text 8 pixels inside its panels, where the game's own 16-pixel chain would cover it.
const CHAIN: f64 = 0.5;

/// A picture of the game's: palette indices, top row first; 0 is transparent.
pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

/// What a box of `ui.rs` is, read from its fill and edge colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A panel (`ui::panel`): the chain (or a gold frame) on the earth.
    Panel,
    /// A member's card (roster, strip): a character box's bevel.
    Card,
    /// A grid cell or a place on the figure: a stone cell.
    Cell,
    /// A sunk box for values or text (armour, conditions; a card that can't take the item carried): black,
    /// rimmed.
    Inset,
    /// A button that can be used: the workshop's dark red craft button.
    Button,
    /// A button that is on (the tab shown, a filter, an armed act or craft): the craft picked, red.
    ButtonOn,
    /// A button that can't be used now: the workshop's black craft button.
    ButtonDead,
    /// Anything else: drawn flat as given.
    Flat,
}

/// The buttons' fills in `ui.rs` (plain, raised, an idle tab).
const BUTTON_FILLS: [Rgb; 3] = [[0x2e, 0x27, 0x1e], [0x3a, 0x30, 0x24], [0x33, 0x29, 0x1e]];

/// The role of a box `w`×`h` filled `fill` and edged `edge`.
pub fn role(fill: Rgb, edge: Rgb, w: i32, h: i32) -> Role {
    let square = w == h;
    match fill {
        ui::PANEL => Role::Panel,
        ui::BAR => Role::Card,
        // CELL is also the plain buttons' fill: only a square is a cell.
        ui::CELL | ui::WELL if square => Role::Cell,
        ui::BLUE_BG if square => Role::Cell,
        ui::WELL | ui::ORANGE_BG => Role::Inset,
        ui::BLUE_BG => Role::ButtonOn,
        ui::GROUND if edge == ui::SPI => Role::ButtonOn,
        ui::DEAD => Role::ButtonDead,
        f if BUTTON_FILLS.contains(&f) => Role::Button,
        _ => Role::Flat,
    }
}

/// The game's text colours for `ui.rs`'s: its labels are pure yellow and its values white (review screen,
/// workshop), its messages light blue, its prompts orange; dimmed text greyed.
pub fn ink(c: Rgb) -> u32 {
    match c {
        ui::GOLD => 0xFF_FF00,
        ui::LABEL => 0xE8_D84C,
        ui::TEXT => 0xE6_E6E6,
        ui::BRIGHT => 0xFF_FFFF,
        ui::DIM => 0xB4_AC98,
        ui::FAINT => 0x78_7060,
        ui::BLUE => 0x48_A8FF,
        ui::ORANGE => 0xF8_A830,
        ui::SPI => 0xF0_C040,
        c => rgb(c),
    }
}

fn rgb(c: Rgb) -> u32 {
    u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])
}

/// The font and cell height (game pixels) for `ui.rs`'s fonts: INFOFONT (the heavy one: titles, headings, names,
/// button labels), DATA (the name plates' light one: plain text), BANNER (the screen's title).
fn face(f: Font) -> (Face, i32) {
    match f {
        Font::Banner => (Face::Banner, 32),
        Font::Title | Font::Head | Font::Bold => (Face::Text, 17),
        Font::Body | Font::Small => (Face::Data, 15),
    }
}

/// The character boxes' bevel greys (side-panels' skin, s64), lit top and left, shaded bottom and right.
const LIT: [u32; 3] = [0xA2_969A, 0x8E_8E8E, 0x69_6969];
const SHADE: [u32; 3] = [0x28_201E, 0x34_2C28, 0x40_3A38];
/// Lit in gold (a card that can take the item carried).
const LIT_GOLD: [u32; 3] = [0xF0_D070, 0xD8_B050, 0xB0_8C38];
/// The workshop's blue (the selected character's plate) and the game's highlight yellow.
const SEL_BLUE: u32 = 0x28_48F0;
const HOT: u32 = 0xFF_E040;

/// Draws `ui.rs` in the game's look into client pixels, `s` pixels a game pixel.
pub struct Look {
    pub c: draw::Canvas,
    s: f64,
    /// Text at `tk` of the drawing scale (narrow bars, as side-panels' body text), never below a font's own size.
    tk: f64,
    kit: &'static Kit,
    art: &'static art::Art,
    /// The game's chain border and dragons (docs/re/panel-art.md); None: the gold frames GUI064 / GUI068.
    chain: Option<&'static Chain>,
    /// Item pictures by key, loaded once; the frame's palette to draw them in.
    pics: HashMap<u32, Option<Pic>>,
    load: fn(u32) -> Option<Pic>,
    pal: Vec<[u8; 3]>,
    /// Nearest palette entry per colour at 6 bits a channel ([`NONE`]: not looked up yet), for `near_pal`.
    near: Vec<u16>,
    near_pal: Vec<[u8; 3]>,
    /// The panels drawn since the ground (game pixels): text is cut at the inner edge of the one it starts in.
    panels: Vec<(i32, i32, i32, i32)>,
}

impl Look {
    /// A canvas `w`×`h` client pixels at `s` pixels a game pixel; None without the game's art and window kit.
    pub fn new(w: i32, h: i32, s: f64, load: fn(u32) -> Option<Pic>) -> Option<Look> {
        if w <= 0 || h <= 0 || s <= 0.0 {
            return None;
        }
        Some(Look {
            c: draw::Canvas::new(w, h, 0),
            s,
            tk: 1.0,
            kit: art::kit()?,
            art: art::get()?,
            chain: chain::chain(),
            pics: HashMap::new(),
            load,
            pal: Vec::new(),
            near: Vec::new(),
            near_pal: Vec::new(),
            panels: Vec::new(),
        })
    }

    /// Text at `k` of the drawing scale (at most 1), as side-panels shrinks its body text in narrow bars; never
    /// below a font's own size.
    pub fn text_scale(&mut self, k: f64) {
        self.tk = k.clamp(0.5, 1.0);
    }

    /// The pixel size of a font's cell.
    fn size(&self, cell: i32) -> i32 {
        ((f64::from(cell) * self.s * self.tk).round() as i32).max(cell)
    }

    pub fn set_palette(&mut self, pal: &[[u8; 3]]) {
        if self.pal != pal {
            self.pal = pal.to_vec();
        }
    }

    pub fn pixels(&self) -> &[u32] {
        &self.c.px
    }

    fn px(&self, v: i32) -> i32 {
        (f64::from(v) * self.s).round() as i32
    }

    /// A game-pixel rectangle in client pixels (x, y, w, h), edges rounded alike so neighbours meet.
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
        let (x0, y0) = (self.px(x), self.px(y));
        (x0, y0, self.px(x + w) - x0, self.px(y + h) - y0)
    }

    /// The earth over a rectangle (its tile anchored to the screen's corner), darkened by `dark`/256.
    fn earth(&mut self, x: i32, y: i32, w: i32, h: i32, dark: u32) {
        let t = window::tile_at(&self.art.earth, self.s);
        let (x, y, w, h) = self.r(x, y, w, h);
        self.c.tile(&t, x, y, w, h, 0, 0);
        if dark > 0 {
            self.c.tint(x, y, w, h, 0, dark);
        }
    }

    /// A piece of the kit scaled for the drawing scale times `k`.
    fn piece(&self, sp: &'static Sprite, k: f64) -> std::rc::Rc<Sprite> {
        window::scaled(sp, self.s * k)
    }

    fn panel(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.earth(x, y, w, h, 70);
        if let Some(ch) = self.chain {
            // The game's window border (the workshop's), its gem at the top centre.
            let (x, y, w, h) = self.r(x, y, w, h);
            window::chain_frame(&mut self.c, ch, self.s * CHAIN, x, y, w, h, true);
            return;
        }
        let fr = self.piece(&self.kit.frame_small, 0.8);
        let b = (11.0 * self.s * 0.8).round() as i32;
        let (x, y, w, h) = self.r(x, y, w, h);
        window::nine(&mut self.c, &fr, b, 0, x, y, w, h, false);
    }

    fn card(&mut self, x: i32, y: i32, w: i32, h: i32, edge: Rgb) {
        self.earth(x, y, w, h, 30);
        let lit = if edge == ui::SPI { LIT_GOLD } else { LIT };
        let (x, y, w, h) = self.r(x, y, w, h);
        let t = (self.s.round() as i32).max(1);
        for (i, (l, d)) in lit.iter().zip(SHADE.iter()).enumerate() {
            let o = i as i32 * t;
            let (x0, y0, x1, y1) = (x + o, y + o, x + w - o - t, y + h - o - t);
            self.c.fill(x0, y0, x1 - x0 + t, t, *l);
            self.c.fill(x0, y0, t, y1 - y0 + t, *l);
            self.c.fill(x0 + t, y1, x1 - x0, t, *d);
            self.c.fill(x1, y0 + t, t, y1 - y0, *d);
        }
    }

    /// A stone cell like the Inventory Workshop's: the stone, a raised bevel, the state's rim inside it.
    fn cell(&mut self, x: i32, y: i32, w: i32, h: i32, fill: Rgb, edge: Rgb) {
        let t = window::tile_at(&self.kit.stone, self.s);
        let (x, y, w, h) = self.r(x, y, w, h);
        self.c.tile(&t, x, y, w, h, x, y);
        let b = (self.s * 2.0).round() as i32;
        let b = b.max(1);
        window::bevel(&mut self.c, x, y, w, h, b, false, 90, 150);
        let rim = match edge {
            ui::BLUE => Some(SEL_BLUE),
            ui::GOLD => Some(HOT),
            ui::SPI => Some(0xF0_A020),
            _ => None,
        };
        if fill == ui::BLUE_BG {
            self.c
                .tint(x + b, y + b, w - 2 * b, h - 2 * b, SEL_BLUE, 70);
        }
        if let Some(col) = rim {
            let t2 = (self.s * 2.0).round().max(2.0) as i32;
            self.c.rect(x, y, w, h, t2, col);
        }
    }

    /// A sunk black box with a grey rim, like the workshop's MERGE WITH boxes (coloured rim for a state).
    fn inset(&mut self, x: i32, y: i32, w: i32, h: i32, fill: Rgb, edge: Rgb) {
        let (x, y, w, h) = self.r(x, y, w, h);
        let t = (self.s.round() as i32).max(1);
        self.c.fill(x, y, w, h, 0);
        window::bevel(&mut self.c, x, y, w, h, t, true, 110, 0);
        self.c.rect(x, y, w, h, t, 0x58_5050);
        let rim = match (fill, edge) {
            (ui::ORANGE_BG, _) | (_, ui::ORANGE) => Some(ink(ui::ORANGE)),
            (_, ui::SPI) => Some(ink(ui::SPI)),
            (_, ui::BLUE) => Some(SEL_BLUE),
            _ => None,
        };
        if let Some(col) = rim {
            self.c.rect(x, y, w, h, t, col);
        }
    }

    /// The workshop's craft button `sp` (dark red; red when on; black when dead), scaled down for small buttons
    /// so its corners fit.
    fn button(&mut self, x: i32, y: i32, w: i32, h: i32, sp: &'static Sprite) {
        // Corners 16 game pixels at full size (past the inner rim, so the middle repeats only the black); at most
        // a third of the button's height.
        let k = (f64::from(h) / 3.0 / 16.0).clamp(0.3, 1.0);
        let pc = self.piece(sp, k);
        let b = (16.0 * self.s * k).round() as i32;
        let (x, y, w, h) = self.r(x, y, w, h);
        window::nine(&mut self.c, &pc, b, 0, x, y, w, h, true);
    }

    /// The gold frame round the whole screen (the review screen's), its demon head at the top.
    pub fn finish_page(&mut self) {
        if let Some(ch) = self.chain {
            // As the game borders a window: in from the edge by its inset, the chain, gems at the corners and the
            // top centre.
            let i = (4.0 * self.s * CHAIN).round() as i32;
            let (w, h) = (self.c.w, self.c.h);
            window::chain_frame(
                &mut self.c,
                ch,
                self.s * CHAIN,
                i,
                i,
                w - 2 * i,
                h - 2 * i,
                true,
            );
            return;
        }
        let fr = self.piece(&self.kit.frame, 1.0);
        let b = (12.0 * self.s).round() as i32;
        let (w, h) = (self.c.w, self.c.h);
        window::nine(
            &mut self.c,
            &fr,
            b,
            (24.0 * self.s).round() as i32,
            0,
            0,
            w,
            h,
            false,
        );
        // The head: columns 50..88, rows 0..18 of the frame.
        let (hx, hw, hh) = (self.px(50), self.px(38), self.px(18));
        let all = (i32::MIN, i32::MIN, i32::MAX, i32::MAX);
        window::blit_part(&mut self.c, &fr, hx, 0, hw, hh, (w - hw) / 2, 0, all);
    }

    /// The page in the frame's colours: the nearest palette entry of each colour at 6 bits a channel (the
    /// game's palettes have no more), from a table kept while the palette stays.
    pub fn to_palette(&mut self, pal: &[[u8; 3]]) -> Vec<u8> {
        if self.near_pal != pal || self.near.len() != 1 << 18 {
            self.near = vec![NONE; 1 << 18];
            self.near_pal = pal.to_vec();
        }
        let mut out = vec![0u8; self.c.px.len()];
        for (o, &p) in out.iter_mut().zip(self.c.px.iter()) {
            let k = ((p >> 6 & 0x3_F000) | (p >> 4 & 0xFC0) | (p >> 2 & 0x3F)) as usize;
            let v = self.near[k];
            *o = if v != NONE {
                v as u8
            } else {
                let c6 =
                    |sh: usize| ((k >> sh & 0x3F) as u32) << 2 | ((k >> sh & 0x3F) as u32) >> 4;
                let e = nearest(pal, c6(12) << 16 | c6(6) << 8 | c6(0));
                self.near[k] = u16::from(e);
                e
            };
        }
        out
    }
}

/// Not looked up yet.
const NONE: u16 = 0xFFFF;

/// The palette entry nearest `p` (weighted towards green, as the eye is).
pub fn nearest(pal: &[[u8; 3]], p: u32) -> u8 {
    let (r, g, b) = (
        (p >> 16) as i32 & 0xFF,
        (p >> 8) as i32 & 0xFF,
        p as i32 & 0xFF,
    );
    pal.iter()
        .enumerate()
        .min_by_key(|(_, c)| {
            let (dr, dg, db) = (
                i32::from(c[0]) - r,
                i32::from(c[1]) - g,
                i32::from(c[2]) - b,
            );
            3 * dr * dr + 4 * dg * dg + 2 * db * db
        })
        .map_or(0, |(i, _)| i as u8)
}

/// Which of the game's four bar gradients a gauge colour is (hit points, spirit, vitality, magic).
fn gradient(c: Rgb) -> usize {
    match c {
        ui::HP | ui::ORANGE => 0,
        ui::SPI => 1,
        ui::VIT => 2,
        _ => 3,
    }
}

impl Canvas for Look {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        match c {
            // Grounds: the cracked earth (darker under the top bar, the strip and the bottom line).
            ui::GROUND => {
                if x <= 0 && y <= 0 {
                    // A paint starts with the ground: the panels of the last one are gone.
                    self.panels.clear();
                }
                self.earth(x, y, w, h, 0)
            }
            ui::BAR | ui::STRIP if w * h >= 4000 => self.earth(x, y, w, h, 60),
            // Rules: a gold line with its shade.
            ui::LINE | ui::EDGE | [0x3a, 0x30, 0x24] if h <= 2 || w <= 2 => {
                let (x, y, w, h) = self.r(x, y, w, h);
                let t = (self.s.round() as i32).max(1);
                if h <= w {
                    self.c.fill(x, y, w, t, 0xC8_9838);
                    self.c.fill(x, y + t, w, t, 0x30_2008);
                } else {
                    self.c.fill(x, y, t, h, 0xC8_9838);
                    self.c.fill(x + t, y, t, h, 0x30_2008);
                }
            }
            // A selected row: the workshop's blue, see-through.
            ui::BLUE_BG => {
                let (x, y, w, h) = self.r(x, y, w, h);
                self.c.tint(x, y, w, h, SEL_BLUE, 110);
            }
            // The veil over a dimmed picture and the count's backing: darkened, not painted over.
            ui::WELL => {
                let (x, y, w, h) = self.r(x, y, w, h);
                self.c.tint(x, y, w, h, 0, 150);
            }
            c => {
                let (x, y, w, h) = self.r(x, y, w, h);
                self.c.fill(x, y, w, h, rgb(c));
            }
        }
    }

    fn ornament(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let Some(ch) = self.chain else {
            return;
        };
        // Inside the panel's chain, against its sides.
        let t = ch.v.img.w as f64 * CHAIN;
        let (x, y, w, h) = self.r(x, y, w, h);
        let t = (t * self.s).round() as i32;
        window::dragons(&mut self.c, ch, x + t, y, w - 2 * t, h);
    }

    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        let (x, y, w, h) = self.r(x, y, w, h);
        let t = (self.s.round() as i32).max(1);
        // The selection frame (a selected card, a place carried from or to): the workshop's blue, doubled.
        let (col, t) = if c == ui::BLUE {
            (SEL_BLUE, 2 * t)
        } else {
            (ink(c), t)
        };
        self.c.rect(x, y, w, h, t, col);
    }

    fn boxed(&mut self, x: i32, y: i32, w: i32, h: i32, fill: Rgb, edge: Rgb) {
        match role(fill, edge, w, h) {
            Role::Panel => {
                self.panels.push((x, y, w, h));
                self.panel(x, y, w, h)
            }
            Role::Card => self.card(x, y, w, h, edge),
            Role::Cell => self.cell(x, y, w, h, fill, edge),
            Role::Inset => self.inset(x, y, w, h, fill, edge),
            Role::Button => {
                self.button(x, y, w, h, &self.kit.button);
                if edge == ui::GOLD {
                    // Pointed at (the category tabs): the game's highlight yellow round it.
                    let (x, y, w, h) = self.r(x, y, w, h);
                    let t = (self.s.round() as i32).max(1);
                    self.c.rect(x, y, w, h, t, HOT);
                }
            }
            Role::ButtonOn => self.button(x, y, w, h, &self.kit.button_on),
            Role::ButtonDead => self.button(x, y, w, h, &self.kit.button_dead),
            Role::Flat => {
                self.rect(x, y, w, h, fill);
                self.frame(x, y, w, h, edge);
            }
        }
    }

    fn gauge(&mut self, x: i32, y: i32, w: i32, h: i32, pct: i32, c: Rgb) {
        let j = gradient(c) as i32;
        let (x, y, w, h) = self.r(x, y, w, h);
        let h = h.max(3);
        self.c.fill(x, y, w, h, 0);
        let fw = (w - 2) * pct.clamp(0, 100) / 100;
        let inner = h - 2;
        for r in 0..inner {
            // The band's six gradient rows (1..6) over the bar's height, as side-panels' bars.
            let col = self.art.bars.at(20, j * 8 + 1 + r * 6 / inner);
            self.c.fill(x + 1, y + 1 + r, fw, 1, col);
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, f: Font, c: Rgb) {
        if s.is_empty() {
            return;
        }
        let (fa, cell) = face(f);
        let size = self.size(cell);
        let col = ink(c);
        let mut t = Text::new(self.px(x), self.px(y), size, col, s);
        t.face = Some(fa);
        // The game's text has a dark shadow under light ink.
        t.shadow = draw::shadow_of(col) == 0;
        // ui.rs measures and places its own text; a line running past the inner edge of the panel it starts in
        // (the game's fonts are wider than the flat look's) is cut there with "...".
        let full = draw::text_width_in(Some(fa), size, false, s);
        let right = self
            .panels
            .iter()
            .rev()
            .find(|p| x >= p.0 && x < p.0 + p.2 && y >= p.1 && y < p.1 + p.3)
            .map(|p| self.px(p.0 + p.2 - 6));
        t.w = match right {
            Some(r) if t.x + full > r => (r - t.x).max(1),
            _ => full + size,
        };
        self.c.text(&[t]);
    }

    fn text_w(&self, s: &str, f: Font) -> i32 {
        if s.is_empty() {
            return 0;
        }
        let (fa, cell) = face(f);
        let size = self.size(cell);
        (f64::from(draw::text_width_in(Some(fa), size, false, s)) / self.s).ceil() as i32
    }

    fn line_h(&self, f: Font) -> i32 {
        (f64::from(self.size(face(f).1) + 1) / self.s).ceil() as i32
    }

    fn picture(&mut self, x: i32, y: i32, w: i32, h: i32, key: u32) -> bool {
        if self.pal.len() < 256 {
            return false;
        }
        let load = self.load;
        let pic = self.pics.entry(key).or_insert_with(|| load(key));
        let Some(p) = pic.as_ref() else {
            return false;
        };
        // Centred in the box, at most its size; one picture pixel a game pixel (scaled with the canvas).
        let (pw, ph) = (p.w.min(w), p.h.min(h));
        let (ox, oy) = (x + (w - pw) / 2, y + (h - ph) / 2);
        let s = self.s;
        let at = |v: i32| (f64::from(v) * s).round() as i32;
        for py in 0..ph {
            let (y0, y1) = (at(oy + py), at(oy + py + 1));
            for px in 0..pw {
                let i = p.px[(py * p.w + px + (p.w - pw) / 2) as usize];
                if i == 0 {
                    continue;
                }
                let c = self.pal[usize::from(i)];
                let v = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
                let (x0, x1) = (at(ox + px), at(ox + px + 1));
                self.c.fill(x0, y0, x1 - x0, y1 - y0, v);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_by_colour() {
        // Cells: the grid's 40×40 and the figure's 60×60, empty or not, carried or not.
        assert_eq!(role(ui::WELL, ui::LINE, 40, 40), Role::Cell);
        assert_eq!(role(ui::CELL, ui::GOLD, 40, 40), Role::Cell);
        assert_eq!(role(ui::BLUE_BG, ui::BLUE, 40, 40), Role::Cell);
        assert_eq!(role(ui::WELL, ui::BLUE, 60, 60), Role::Cell);
        // Insets: the armour boxes, a condition, a dead craft.
        assert_eq!(role(ui::WELL, ui::LINE, 64, 40), Role::Inset);
        assert_eq!(role(ui::ORANGE_BG, ui::ORANGE, 120, 30), Role::Inset);
        // Buttons: SORT (and anything drawn like it), filters, item acts, the close box, tabs.
        assert_eq!(role([0x3a, 0x30, 0x24], ui::SPI, 90, 24), Role::Button);
        assert_eq!(role([0x2e, 0x27, 0x1e], ui::LINE, 50, 24), Role::Button);
        assert_eq!(role(ui::CELL, ui::LINE, 380, 28), Role::Button);
        assert_eq!(role([0x33, 0x29, 0x1e], ui::LINE, 90, 36), Role::Button);
        assert_eq!(role(ui::BLUE_BG, ui::BLUE, 50, 24), Role::ButtonOn);
        assert_eq!(role(ui::GROUND, ui::SPI, 90, 36), Role::ButtonOn);
        assert_eq!(role(ui::PANEL, ui::LINE, 400, 600), Role::Panel);
        assert_eq!(role(ui::BAR, ui::BLUE, 300, 90), Role::Card);
        assert_eq!(role(ui::DEAD, ui::LINE, 96, 30), Role::ButtonDead);
    }

    #[test]
    fn every_font_has_a_face() {
        for f in [
            Font::Banner,
            Font::Title,
            Font::Head,
            Font::Body,
            Font::Bold,
            Font::Small,
        ] {
            assert!(face(f).1 >= 15);
        }
    }

    #[test]
    fn nearest_entry() {
        let pal = [[0, 0, 0], [255, 255, 0], [250, 250, 250]];
        assert_eq!(nearest(&pal, 0xF0_F000), 1);
        assert_eq!(nearest(&pal, 0x10_1010), 0);
    }
}

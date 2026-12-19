//! SPLIT (PLAN 2.114): a stack on the character screen split in two, the picked part carried. split-stack's
//! rules ([`grim_mod_split_stack::api::split_def`]): half picked (rounded down), quantity stacks, the kinds
//! game-fixes' `more_stacks` stacks, charges only with `split_charges`, a fresh top for a stack of charged items.
//!
//! The screen carries a store slot, not the game's pointer, so the part goes to a cell of its own: the first
//! empty cell of page 1, else the end of the pages (when pages are on and the item may leave page 1). While it
//! is carried, right-click or Esc puts it back exactly as it was, the wheel and + / - move one item (or charge)
//! between the two, and dropping it on its stack puts it back, on a like page-1 stack joins them through the game's
//! merge (as AUTO-STACK does, page 1 only). Every write first checks both records are still what the split left (a
//! JUNK or LOCK mark on the carried part lets go of it first, as for any carried item).

use grim_mod_quick_equip::api::Thing;
use grim_mod_split_stack::api::Why;

/// A split while its part is carried: the stack's slot and the part's, the stack as it was, and what each
/// holds now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parted {
    pub from: usize,
    pub to: usize,
    pub orig: Thing,
    pub rest: Thing,
    pub pick: Thing,
}

impl Parted {
    /// The split is by charges (a wand with `split_charges`), not by count.
    pub fn by_charges(&self) -> bool {
        !(self.orig.quantity >= 2
            && u16::from(self.rest.quantity) + u16::from(self.pick.quantity)
                == u16::from(self.orig.quantity))
    }

    /// One more (or one fewer) in the part, the other keeping at least one. None: no change possible.
    pub fn more(&self, more: bool) -> Option<(Thing, Thing)> {
        let (mut rest, mut pick) = (self.rest, self.pick);
        let (r, p) = if self.by_charges() {
            (&mut rest.charges, &mut pick.charges)
        } else {
            (&mut rest.quantity, &mut pick.quantity)
        };
        let (give, take) = if more { (r, p) } else { (p, r) };
        if *give <= 1 {
            return None;
        }
        *give -= 1;
        *take += 1;
        Some((rest, pick))
    }

    /// The line while carrying it.
    pub fn line(&self, name: &str) -> String {
        if self.by_charges() {
            format!(
                "Carrying {} of the {name}'s {} charges.",
                self.pick.charges, self.orig.charges
            )
        } else {
            format!(
                "Carrying {} of the {} {name}.",
                self.pick.quantity, self.orig.quantity
            )
        }
    }
}

/// Why `name` doesn't split, in the screen's words.
pub fn why_line(why: Why, name: &str) -> String {
    match why {
        Why::Single => format!("Only one {name}: nothing to split."),
        Why::ChargesOff => format!(
            "The {name} counts its uses as charges: they split only with split-stack's split_charges."
        ),
        Why::NoStack => format!("The {name} doesn't stack: nothing to split."),
    }
}

#[cfg(target_arch = "x86")]
pub use live::*;

#[cfg(target_arch = "x86")]
mod live {
    use super::*;
    use crate::pages;
    use grim_mod_quick_equip::api;
    use grim_mod_split_stack::{Item, api as ss};

    fn rec(t: Thing) -> pages::Rec {
        pages::Rec {
            id: t.id,
            charges: t.charges,
            quantity: t.quantity,
            flags: t.flags,
        }
    }

    /// The item in a store slot of the screen (page 1, or page item `slot - 100`).
    pub fn get(slot: usize) -> Thing {
        match slot.checked_sub(pages::PAGE) {
            None => api::store(slot),
            Some(k) => pages::items()
                .get(k)
                .map(|r| Thing {
                    id: r.id,
                    charges: r.charges,
                    quantity: r.quantity,
                    flags: r.flags,
                })
                .unwrap_or_default(),
        }
    }

    /// Writes store slot `slot` of the screen (a page item stays a page item).
    fn set(slot: usize, t: Thing) -> bool {
        match slot.checked_sub(pages::PAGE) {
            None => {
                api::set_store(slot, t);
                true
            }
            Some(k) => {
                let mut v = pages::items();
                match v.get_mut(k) {
                    Some(r) => *r = rec(t),
                    None => return false,
                }
                pages::set_items(&v)
            }
        }
    }

    /// Splits store slot `slot`'s stack: the rest stays, the part goes to a cell of its own. Returns the split and
    /// its line, or the refusal.
    pub fn split(game: usize, slot: usize) -> Result<(Parted, String), String> {
        let orig = get(slot);
        if orig.id == 0 {
            return Err(String::new());
        }
        let name = api::label(game, orig.id);
        let def = api::definition_bytes(orig.id).ok_or_else(String::new)?;
        let it = Item {
            id: orig.id,
            charges: orig.charges,
            quantity: orig.quantity,
            flags: orig.flags,
        };
        let (rest, pick) = ss::split_def(
            it,
            &def,
            grim_mod_game_fixes::plain::is_plain(orig.id),
            ss::split_charges(),
            ss::fresh_charges,
        )
        .map_err(|w| why_line(w, &name))?;
        let thing = |i: Item| Thing {
            id: i.id,
            charges: i.charges,
            quantity: i.quantity,
            flags: i.flags,
        };
        let (rest, pick) = (thing(rest), thing(pick));
        let to = match api::empty_slot() {
            Some(e) => {
                if !set(slot, rest) {
                    return Err(String::new());
                }
                api::set_store(e, pick);
                e
            }
            None => {
                let full = format!("No empty cell for part of the {name}: make room first.");
                if !pages::ON.load(std::sync::atomic::Ordering::Relaxed)
                    || !pages::may_leave(&rec(pick))
                {
                    return Err(full);
                }
                let mut v = pages::items();
                match slot.checked_sub(pages::PAGE) {
                    Some(k) if k < v.len() => v[k] = rec(rest),
                    Some(_) => return Err(String::new()),
                    None => {}
                }
                v.push(rec(pick));
                if !pages::set_items(&v) {
                    return Err(full);
                }
                if slot < pages::PAGE {
                    api::set_store(slot, rest);
                }
                pages::PAGE + v.len() - 1
            }
        };
        api::refresh_bar(game);
        let p = Parted {
            from: slot,
            to,
            orig,
            rest,
            pick,
        };
        let line = p.line(&name);
        grim_runtime::log(&format!(
            "{}: SPLIT slot {slot} {}/{} into {}/{} and slot {to} {}/{}",
            crate::ID,
            orig.charges,
            orig.quantity,
            rest.charges,
            rest.quantity,
            pick.charges,
            pick.quantity
        ));
        Ok((p, line))
    }

    /// Both records are still what the split (or the last + / -) left.
    fn intact(p: &Parted) -> bool {
        get(p.from) == p.rest && get(p.to) == p.pick
    }

    /// The part back on its stack, exactly as the stack was. False if either changed meanwhile.
    pub fn unsplit(game: usize, p: &Parted) -> bool {
        if !intact(p) {
            return false;
        }
        // A page part is the last page item, after any page stack: one write of the pages for both.
        let ok = match (
            p.from.checked_sub(pages::PAGE),
            p.to.checked_sub(pages::PAGE),
        ) {
            // The stack first: only a page write can fail, and then nothing has changed.
            (_, None) => {
                let ok = set(p.from, p.orig);
                if ok {
                    api::set_store(p.to, Thing::default());
                }
                ok
            }
            (from, Some(k)) => {
                let mut v = pages::items();
                if k >= v.len() || from.is_some_and(|f| f >= k) {
                    return false;
                }
                v.remove(k);
                if let Some(f) = from {
                    v[f] = rec(p.orig);
                }
                pages::set_items(&v) && (from.is_some() || set(p.from, p.orig))
            }
        };
        api::refresh_bar(game);
        ok
    }

    /// One more or one fewer in the carried part.
    pub fn adjust(game: usize, p: &mut Parted, more: bool) -> Result<String, String> {
        let name = api::label(game, p.orig.id);
        if !intact(p) {
            return Err(String::new());
        }
        let Some((rest, pick)) = p.more(more) else {
            return Ok(p.line(&name));
        };
        if !(set(p.from, rest) && set(p.to, pick)) {
            return Err(String::new());
        }
        (p.rest, p.pick) = (rest, pick);
        api::refresh_bar(game);
        Ok(p.line(&name))
    }

    /// The part dropped on store slot `target`: back onto its own stack exactly, or merged into a like stack by
    /// the game's merge where AUTO-STACK would merge them. None: not a merge (the drop is a move).
    pub fn join(game: usize, p: &Parted, target: usize) -> Option<Result<String, String>> {
        let name = api::label(game, p.orig.id);
        if target == p.from && unsplit(game, p) {
            return Some(Ok(format!("The {name} went back on the stack.")));
        }
        if target >= pages::PAGE || p.to >= pages::PAGE {
            return None;
        }
        let (into, part) = (api::store(target), api::store(p.to));
        let kind = api::definition_bytes(part.id)
            .and_then(|d| crate::stack::Kind::parse(&d))
            .map(|k| crate::stack::Kind {
                plain: grim_mod_game_fixes::plain::is_plain(part.id),
                ..k
            })?;
        if !crate::stack::mergeable(&into, &part, kind, api::charged_stacks_kept()) {
            return None;
        }
        api::stack_merge(target, p.to)?;
        api::refresh_bar(game);
        Some(Ok(if api::store(p.to).id == 0 {
            format!("The {name} joined the stack.")
        } else {
            format!("The stack is full: the rest of the {name} stays in its cell.")
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(c: u8, q: u8) -> Thing {
        Thing {
            id: 7,
            charges: c,
            quantity: q,
            flags: 1 << 25,
        }
    }

    fn parted(orig: Thing, rest: Thing, pick: Thing) -> Parted {
        Parted {
            from: 3,
            to: 9,
            orig,
            rest,
            pick,
        }
    }

    #[test]
    fn more_and_fewer_by_count() {
        let p = parted(t(1, 25), t(1, 13), t(1, 12));
        assert!(!p.by_charges());
        let (r, k) = p.more(true).unwrap();
        assert_eq!((r.quantity, k.quantity), (12, 13));
        let (r, k) = p.more(false).unwrap();
        assert_eq!((r.quantity, k.quantity), (14, 11));
        // Each side keeps at least one.
        let p = parted(t(1, 2), t(1, 1), t(1, 1));
        assert_eq!(p.more(true), None);
        assert_eq!(p.more(false), None);
        assert_eq!(p.line("Arrows"), "Carrying 1 of the 2 Arrows.");
        // A charged stack: the part's fresh top count stays, only the count moves.
        let p = parted(t(27, 3), t(27, 2), t(9, 1));
        assert!(!p.by_charges());
        let (r, k) = p.more(true).unwrap();
        assert_eq!(
            (r.charges, r.quantity, k.charges, k.quantity),
            (27, 1, 9, 2)
        );
    }

    #[test]
    fn more_and_fewer_by_charges() {
        let p = parted(t(9, 1), t(5, 1), t(4, 1));
        assert!(p.by_charges());
        let (r, k) = p.more(true).unwrap();
        assert_eq!((r.charges, k.charges), (4, 5));
        assert_eq!(p.line("Wand"), "Carrying 4 of the Wand's 9 charges.");
        let p = parted(t(2, 1), t(1, 1), t(1, 1));
        assert_eq!(p.more(true), None);
    }

    #[test]
    fn refusals_name_the_item() {
        assert_eq!(
            why_line(Why::Single, "Torch"),
            "Only one Torch: nothing to split."
        );
        assert!(why_line(Why::ChargesOff, "Wand").contains("split_charges"));
        assert!(why_line(Why::NoStack, "Long Sword").contains("doesn't stack"));
    }
}

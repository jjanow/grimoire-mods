//! Item stats (docs/re/item-stats.md): from the 0x72-byte definition and the 8-byte copy. Shown only for an
//! identified copy (copy flags bit 25, what ASSAY needs); the bonus lines that ASSAY keeps for its Super ID page
//! (attribute, resistance and skill bonuses, to-hit, banes, durability, curse) only when the game would show that
//! page too.

use crate::skills::SKILL_NAMES;

#[derive(Clone, Debug)]
pub struct Item {
    pub copy: [u8; 8],
    pub def: Vec<u8>,
    pub name: String,
    /// The game would open the Super ID page (Improved Identify or a journal entry).
    pub super_id: bool,
    /// Names of the spells in use kinds 1..5 (empty when none).
    pub spells: [String; 5],
}

const TYPES: [&str; 8] = [
    "",
    "Armor",
    "Weapon",
    "Shield",
    "Missile",
    "Magic item",
    "Scroll",
    "Musical",
];
pub const LOCATIONS: [&str; 11] = [
    "",
    "Head",
    "Arms",
    "Upper",
    "Lower",
    "Feet",
    "Prime (right hand)",
    "Alter (left hand)",
    "Ring",
    "Adorn",
    "Quill",
];
const KINDS: [&str; 7] = ["BASH", "JAB", "SWING", "LASH", "THROW", "SHOOT", "MELEE"];
const USES: [&str; 6] = ["", "scribe", "cast", "on use", "on hit", "while worn"];
const ATTR3: [&str; 12] = [
    "", "INT", "WIS", "WIL", "STR", "CON", "SPE", "AGI", "FEL", "DEV", "MET", "DES",
];

impl Item {
    pub(crate) fn b(&self, o: usize) -> u8 {
        self.def.get(o).copied().unwrap_or(0)
    }
    pub(crate) fn w(&self, o: usize) -> u16 {
        u16::from(self.b(o)) | u16::from(self.b(o + 1)) << 8
    }
    pub(crate) fn sw(&self, o: usize) -> i16 {
        self.w(o) as i16
    }
    pub fn flags(&self) -> u32 {
        u32::from_le_bytes([self.copy[4], self.copy[5], self.copy[6], self.copy[7]])
    }
    pub fn identified(&self) -> bool {
        self.flags() >> 25 & 1 == 1
    }
    pub fn id(&self) -> u16 {
        u16::from_le_bytes([self.copy[0], self.copy[1]])
    }
    pub(crate) fn level(&self, bit: u32) -> u32 {
        self.flags() >> bit & 7
    }
}

pub(crate) fn avg_dice(n: i32, s: i32) -> f64 {
    f64::from(n) * f64::from(s + 1) / 2.0
}

/// The item's panel body (the title is the item's name).
pub fn describe(it: &Item) -> String {
    let mut b = format!("!{}\n", it.name);
    if !it.identified() {
        b += "Not identified: ASSAY it (Assaying + lore skill + Identify spells against its difficulty) to see its stats.";
        return b;
    }
    let ty = usize::from(it.b(6));
    let w0 = it.w(0);
    let mut parts: Vec<String> = Vec::new();
    if let Some(t) = TYPES.get(ty).filter(|t| !t.is_empty()) {
        parts.push((*t).to_string());
    }
    let wt = it.sw(0x22);
    if wt > 0 {
        parts.push(format!("{}.{} lbs", wt / 10, wt % 10));
    }
    parts.push(format!("value {}", it.w(0x1E)));
    b += &parts.join(", ");
    b += "\n";
    let skill = usize::from(it.b(8));
    let loc = usize::from(it.b(0xA));
    if skill > 0 || loc > 0 {
        let mut l = String::new();
        if skill > 0 && skill < 50 {
            let n = SKILL_NAMES[skill];
            l += &if matches!(ty, 2..=4) {
                format!("Weapon skill: {n}. ")
            } else if w0 & 1 << 13 != 0 {
                format!("Lore skill: {n} (adds to Assaying). ")
            } else {
                format!("Use skill: {n}. ")
            };
        }
        if loc > 0 && loc < LOCATIONS.len() {
            l += &format!("Worn: {}", LOCATIONS[loc]);
            if w0 & 4 != 0 {
                l += ", two-handed";
            }
            l += ".";
        }
        b += &l;
        b += "\n";
    }
    let (n, sides) = (i32::from(it.b(0x2B)), i32::from(it.b(0x2C)));
    let sharp = it.level(11);
    if n > 0 && sides > 0 {
        let nn = n + i32::from(sharp > 0);
        b += &format!(
            "!Damage {nn}d{sides} (average {:.1}){}",
            avg_dice(nn, sides),
            if sharp > 0 {
                format!(", sharpened +1 die ({sharp} uses left)")
            } else {
                String::new()
            }
        );
        if it.b(0xB) > 0 {
            b += &format!(", range {}", it.b(0xB));
        }
        b += ".\n";
        let kinds: Vec<&str> = (0..7)
            .filter(|k| it.b(0x2D) >> k & 1 == 1)
            .map(|k| KINDS[k])
            .collect();
        if !kinds.is_empty() {
            b += &format!("Attacks: {}.\n", kinds.join(", "));
        }
    }
    let ac = it.sw(0x25);
    let forge = it.level(14);
    if ac != 0 || forge > 0 {
        b += &format!("!Armour {ac}");
        if forge > 0 {
            b += &format!(" + forged {forge}");
        }
        b += " (adds to IAC).\n";
    }
    let mods: Vec<String> = (0..6)
        .filter_map(|k| {
            let v = it.sw(0x36 + 2 * k);
            (v != 0).then(|| format!("{} {:+}", KINDS[k], v))
        })
        .collect();
    if !mods.is_empty() {
        b += &format!("Defence when struck: {}.\n", mods.join(", "));
    }
    for k in 1..=5usize {
        let sp = &it.spells[k - 1];
        if !sp.is_empty() {
            b += &format!("Spell: {sp} power {} ({}).\n", it.b(0x5F + k), USES[k]);
        }
    }
    let mut tags = Vec::new();
    if w0 & 1 << 15 != 0 {
        tags.push("LETHAL");
    }
    if w0 & 2 != 0 {
        tags.push("magical");
    }
    if w0 & 1 << 12 != 0 {
        tags.push("fragile");
    }
    if w0 & 1 << 10 != 0 {
        tags.push("indestructible");
    }
    if it.flags() >> 24 & 1 == 1 {
        tags.push("critical");
    }
    if !tags.is_empty() {
        b += &format!("{}.\n", tags.join(", "));
    }
    if it.flags() >> 24 & 1 == 1 {
        b += "Critical (a quest item): can't be sold; drops on the floor only with SETTINGS > CRITICAL ITEM LOCK at NONE (ALWAYS and ADAPTIVE both keep it); with game-fixes leave_follows_lock, NONE also lets LEAVE (TAKE/LEAVE window) leave it: it goes to the floor, to be picked up again. A quest may lift the mark once the item is used.\n";
    }
    let poison = it.level(17);
    if poison > 0 {
        b += &format!(
            "Poisoned {poison}: a hit that doesn't kill makes a Toxin save or gives {} Poison.\n",
            3 * poison
        );
    }
    if it.flags() >> 23 & 1 == 1 {
        b += "Enchanted: +32 to hit.\n";
    }
    if it.super_id {
        let th = it.sw(0x27);
        if th != 0 {
            if crate::texts::fixes_on(&grim_mod_game_fixes::attack::TO_HIT_ONCE_ON) {
                b += &format!(
                    "To-hit {th:+} (with your other to-hit bonuses, at most 40 in all).\n"
                );
            } else {
                b += &format!("To-hit {th:+} (a wielded weapon's counts twice).\n");
            }
        }
        let a = usize::from(it.b(0x10));
        if a > 0 && a < 12 && it.sw(0x11) != 0 {
            b += &format!("While worn: {} {:+}.\n", ATTR3[a], it.sw(0x11));
        }
        let r = usize::from(it.b(0x13));
        if r > 0 && r < 17 && it.sw(0x14) != 0 {
            b += &format!(
                "While worn: {} resistance {:+}.\n",
                crate::explore::RESIST_NAMES[r],
                it.sw(0x14)
            );
        }
        let sk = usize::from(it.b(0x16));
        if sk > 0 && sk < 50 && it.b(0x17) != 0 {
            b += &format!("While worn: {} +{}.\n", SKILL_NAMES[sk], it.b(0x17));
        }
        if it.sw(0x29) != 0 {
            b += &format!(
                "Against its bane: to-hit {:+} and +1 damage die.\n",
                it.sw(0x29)
            );
        }
        let curse = it.b(0x24);
        if curse > 0 {
            b += &format!("Cursed {curse}: can't be taken off once worn.\n");
        }
        b += &format!("Toughness (SAVE) {}.\n", it.b(0x1A));
    } else {
        b += "- Bonuses, banes and curses show with Super ID (Improved Identify), as in ASSAY.\n";
    }
    b
}

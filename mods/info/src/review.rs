//! Where things are on the character review screen (gpcreview.cpp; built by 0x4F4800), in game pixels of the
//! 1024×768 picture. Measured on the rig (s34) from the drawn labels; the screen is the same for every character.

/// Something on the review screen with a description.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Attribute row 0..11 (INT WIS WIL STR CON SPE AGI FEL DEV MET DES; the `@ATTRIBUTES` order).
    Attr(u8),
    /// The review field (index into `FIELDS`).
    Field(u8),
    /// A visible row 0..9 of the skill list (the list scrolls: the skill is looked up from it).
    SkillRow(u8),
    /// Resistance 0..16 (`@RESISTANCES` order).
    Resist(u8),
    /// Condition row 0..17 (UNCONS ... PROTEC).
    Cond(u8),
    /// Armour value: TAC, IAC, NAC, BAC, CAC, MAC.
    Armour(u8),
    /// Equipment slot label: HEAD, UPPER, ARMS, LOWER, FEET, ADORN, PRIME, ALTER, RING.
    Slot(u8),
    /// A skill by its `@SKILLS` id (1..49), resolved from a `SkillRow`.
    Skill(u8),
    /// The four icons above the skill list.
    Icon(u8),
    /// The BONUS line under the attributes.
    Bonus,
}

/// The review fields in screen order, with the label's centre line.
pub const FIELDS: [(&str, i32); 22] = [
    ("Name", 77),
    ("Race", 97),
    ("Class", 117),
    ("Sex", 137),
    ("Level", 157),
    ("Life/Age", 197),
    ("Days Dead", 217),
    ("Experience", 237),
    ("Next Level", 257),
    ("Title", 277),
    ("Patron", 297),
    ("Hitpoints", 337),
    ("Spirit", 357),
    ("Vitality", 377),
    ("Magic", 397),
    ("Special", 437),
    ("Max Load", 457),
    ("Killed #", 497),
    ("Killed %", 517),
    ("Retainer", 537),
    ("Prev Voc", 557),
    ("Crafts", 597),
];

pub const ATTR_NAMES: [&str; 11] = [
    "INT", "WIS", "WIL", "STR", "CON", "SPE", "AGI", "FEL", "DEV", "MET", "DES",
];

pub const CONDITION_ROWS: [&str; 17] = [
    "UNCONS", "SLEEP", "SILENC", "FEAR", "CONFUS", "IRRITA", "BERSER", "NAUSEA", "BLINDN", "CURSE",
    "POISON", "CHARM", "DISEAS", "INSANE", "PETRIF", "PARALY", "PROTEC",
];

pub const ARMOUR: [&str; 6] = ["TAC", "IAC", "NAC", "BAC", "CAC", "MAC"];
pub const SLOTS: [&str; 9] = [
    "HEAD", "UPPER", "ARMS", "LOWER", "FEET", "ADORN", "PRIME", "ALTER", "RING",
];

fn within(v: i32, lo: i32, hi: i32) -> bool {
    lo <= v && v <= hi
}

/// What the pointer at game pixel (x, y) is over, if anything with a description.
pub fn hit(x: i32, y: i32) -> Option<Topic> {
    // Attribute table: rows 20 px from y 337, label to the value (the +/- arrows are left to the game).
    if within(x, 84, 175) && within(y, 337, 556) {
        return Some(Topic::Attr(((y - 337) / 20) as u8));
    }
    if within(x, 84, 222) && within(y, 568, 592) {
        return Some(Topic::Bonus);
    }
    // Review fields: label and value, rows 20 px high around the label's centre line.
    if within(x, 250, 505) {
        for (i, (_, cy)) in FIELDS.iter().enumerate() {
            if within(y, cy - 9, cy + 10) {
                return Some(Topic::Field(i as u8));
            }
        }
    }
    // Skill list: ten visible rows from y 160, 20 px each (header at 145).
    if within(x, 515, 670) && within(y, 160, 359) {
        return Some(Topic::SkillRow(((y - 160) / 20) as u8));
    }
    // Resistances: 16 rows 7 px apart from 497.
    if within(x, 518, 690) && within(y, 497, 608) {
        return Some(Topic::Resist(((y - 497) / 7) as u8));
    }
    // Conditions: 17 rows 7 px apart from 495.
    if within(x, 754, 925) && within(y, 495, 613) {
        return Some(Topic::Cond(((y - 495) / 7) as u8));
    }
    // Armour values on the body figure: label and its value under it, 14 px a pair.
    if within(x, 784, 816) {
        if within(y, 92, 119) {
            return Some(Topic::Armour(((y - 92) / 14) as u8));
        }
        if within(y, 313, 368) {
            return Some(Topic::Armour(2 + ((y - 313) / 14) as u8));
        }
    }
    // Slot labels.
    let left = [(5u8, 146), (6, 248), (8, 282)];
    let right = [(0u8, 95), (1, 149), (2, 214), (7, 248), (3, 335), (4, 383)];
    if within(x, 784, 830) {
        for (s, cy) in left {
            if within(y, cy - 6, cy + 9) {
                return Some(Topic::Slot(s));
            }
        }
    }
    if within(x, 888, 935) {
        for (s, cy) in right {
            if within(y, cy - 6, cy + 9) {
                return Some(Topic::Slot(s));
            }
        }
    }
    // The four icons over the skill list (and their counts).
    if within(y, 68, 122) {
        for i in 0..4 {
            let x0 = 516 + 50 * i;
            if within(x, x0, x0 + 31) {
                return Some(Topic::Icon(i as u8));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        assert_eq!(hit(110, 445), Some(Topic::Attr(5)));
        assert_eq!(hit(100, 341), Some(Topic::Attr(0)));
        assert_eq!(hit(100, 548), Some(Topic::Attr(10)));
        assert_eq!(hit(275, 337), Some(Topic::Field(11)));
        assert_eq!(hit(560, 170), Some(Topic::SkillRow(0)));
        assert_eq!(hit(540, 500), Some(Topic::Resist(0)));
        assert_eq!(hit(540, 605), Some(Topic::Resist(15)));
        assert_eq!(hit(780, 498), Some(Topic::Cond(0)));
        assert_eq!(hit(780, 610), Some(Topic::Cond(16)));
        assert_eq!(hit(795, 95), Some(Topic::Armour(0)));
        assert_eq!(hit(795, 358), Some(Topic::Armour(5)));
        assert_eq!(hit(900, 95), Some(Topic::Slot(0)));
        assert_eq!(hit(530, 88), Some(Topic::Icon(0)));
        assert_eq!(hit(5, 5), None);
    }
}

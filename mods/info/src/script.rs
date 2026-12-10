//! A spell's script (data pack type SPL) turned into a few plain lines for the spell panel. The language and every
//! keyword are in docs/re/spell-scripts.md; this renders what the lines say, it does not run them. Messages
//! (SETTEXT, TEXT, EFX) and bookkeeping (RESULT, an EFFECTED inside a block) are left out; a top-level EFFECTED
//! becomes how many targets the spell reaches (Magic Missile: 1 + POWER/3, where the game's text says one).

/// Constants shown as their number (fractions, save attacks, SLICE); every other constant is shown as a word.
const NUMBERS: [(&str, i32); 13] = [
    ("QUARTER", 25),
    ("ONETHIRD", 33),
    ("HALF", 50),
    ("TWOTHIRDS", 66),
    ("THREEQUARTERS", 75),
    ("FULLSAVE", 100),
    ("HALFSAVE", 50),
    ("THIRDSAVE", 33),
    ("QUARTERSAVE", 25),
    ("DOUBLESAVE", -56),
    ("SLICE", 14),
    ("TRUE", 1),
    ("FALSE", 0),
];

/// Every constant of the keyword table 0x689AC8 with its value; a name that is in the table twice (MENTAL) has the
/// value the lookup finds, the first (docs/re/spell-scripts.md).
const CONSTS: [(&str, i32); 177] = [
    ("CASTER", 0),
    ("CASTEE", 1),
    ("TRUE", 1),
    ("FALSE", 0),
    ("MALE", 1),
    ("FEMALE", 2),
    ("HITPOINTS", 1),
    ("SPIRIT", 2),
    ("VITALITY", 3),
    ("MAGIC", 4),
    ("ENCUMBRANCE", 5),
    ("BEHOLDEN", 6),
    ("COMA", 7),
    ("SLEEP", 8),
    ("SILENCE", 9),
    ("FEAR", 10),
    ("CONFUSION", 11),
    ("IRRITATION", 12),
    ("BERSERK", 13),
    ("NAUSEA", 14),
    ("BLINDNESS", 15),
    ("CURSED", 16),
    ("POISON", 17),
    ("CHARM", 18),
    ("DISEASE", 19),
    ("INSANITY", 20),
    ("PETRIFIED", 21),
    ("PARALYZED", 22),
    ("BLINK", 23),
    ("LYCANTHROPY", 24),
    ("INVISIBILITY", 25),
    ("PROTECTION", 26),
    ("MORPHED", 27),
    ("MAGICSHIELD", 28),
    ("MISSILESHIELD", 29),
    ("FIZZLEFIELD", 30),
    ("IQ", 1),
    ("WISDOM", 2),
    ("WILL", 3),
    ("STRENGTH", 4),
    ("CONSTITUTION", 5),
    ("SPEED", 6),
    ("AGILITY", 7),
    ("FELLOWSHIP", 8),
    ("DEVOTION", 9),
    ("METABOLISM", 10),
    ("DESTINY", 11),
    ("GEM", 18),
    ("WARRIOR", 1),
    ("WIZARD", 2),
    ("CLERIC", 3),
    ("THAUMATURGE", 4),
    ("NECROMANCER", 5),
    ("RANGER", 6),
    ("ROGUE", 7),
    ("TEMPLAR", 8),
    ("BERSERKER", 9),
    ("JESTER", 10),
    ("BARD", 11),
    ("METALSMITH", 12),
    ("PIRATE", 13),
    ("ASSASSIN", 14),
    ("SAGE", 15),
    ("UNDEAD", 16),
    ("ANIMAL", 17),
    ("PLANT", 18),
    ("INSECT", 19),
    ("REPTILE", 20),
    ("PARASITE", 21),
    ("NONCORPOREAL", 22),
    ("MYTHICAL", 23),
    ("ELEMENTAL", 24),
    ("DRAGON", 25),
    ("GOLEM", 26),
    ("ASTRAL", 27),
    ("INFERNAL", 28),
    ("NOSUBTYPE", 0),
    ("FIRECLASS", 1),
    ("WATERCLASS", 2),
    ("EARTHCLASS", 3),
    ("AIRCLASS", 4),
    ("METAL", 5),
    ("WOOD", 6),
    ("ARACHNID", 7),
    ("SERPENT", 8),
    ("GHOST", 9),
    ("WERE", 10),
    ("VAMPIRE", 11),
    ("GAZER", 12),
    ("MARINE", 13),
    ("ELECTRICAL", 14),
    ("DEMIGORGON", 15),
    ("AVIAN", 16),
    ("CRYSTAL", 17),
    ("ENCHANTED", 18),
    ("RADARSIGHT", 19),
    ("CARROLL", 20),
    ("ALIEN", 21),
    ("PSIONIC", 22),
    ("MAGIK", 23),
    ("ROBOT", 24),
    ("ICECLASS", 25),
    ("NORES", 0),
    ("SYSTEM", 1),
    ("SOUL", 2),
    ("SORCERY", 3),
    ("SONIC", 4),
    ("MENTAL", 5),
    ("MESMERIC", 6),
    ("LUMA", 7),
    ("TOXIN", 8),
    ("FIRE", 9),
    ("COLD", 10),
    ("AIR", 11),
    ("AQUA", 12),
    ("EARTH", 13),
    ("CAUSTIC", 14),
    ("GALVANIC", 15),
    ("PARALYSIS", 16),
    ("HUMAN", 1),
    ("DROW", 2),
    ("BARROWER", 3),
    ("WOLFIN", 4),
    ("FEYFOLK", 5),
    ("SAURIAN", 6),
    ("NAGA", 7),
    ("DRAKE", 8),
    ("RHATTU", 9),
    ("LEONAR", 10),
    ("AEORB", 11),
    ("DURENDRIL", 12),
    ("VAMPHYR", 13),
    ("GIANT", 14),
    ("NEGATIVE", -1),
    ("POSITIVE", 1),
    ("ZERO", 0),
    ("TXT1", 0),
    ("TXT2", 1),
    ("TXT3", 2),
    ("TXTDEAD", 3),
    ("DETECTSECRET", 1),
    ("TRUESEEING", 2),
    ("FEATHERFALL", 4),
    ("DEFLECTION", 12),
    ("DIRECTION", 0),
    ("MIRRORMIRAGE", 13),
    ("ENCHANTWEAPON", 14),
    ("MYSTICSHIELD", 15),
    ("ARMORPLATE", 16),
    ("SONICBARRIER", 8),
    ("IDENTIFY", 10),
    ("IMPIDENTIFY", 11),
    ("MAGICBELLS", 18),
    ("WATERWALKING", 6),
    ("FIREWALKING", 5),
    ("LUCKANGEL", 19),
    ("LIGHTING", 3),
    ("TRAPGLUE", 9),
    ("TIMESTOP", 17),
    ("SPIDERSCALE", 7),
    ("SCARAB", 20),
    ("MAGICMOTH", 21),
    ("QUARTER", 25),
    ("ONETHIRD", 33),
    ("HALF", 50),
    ("TWOTHIRDS", 66),
    ("THREEQUARTERS", 75),
    ("FULLSAVE", 100),
    ("HALFSAVE", 50),
    ("THIRDSAVE", 33),
    ("QUARTERSAVE", 25),
    ("DOUBLESAVE", -56),
    ("SLICE", 14),
    ("MARTIAL", 1),
    ("PHYSICAL", 2),
    ("SCRIBE", 39),
    ("BERSERKING", 25),
];

/// A constant's or a number's value.
fn cval(e: Option<&E>) -> Option<i64> {
    match e? {
        E::Num(n) => Some(*n),
        E::Name(n) => CONSTS
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| i64::from(*v)),
        E::Neg(a) => cval(Some(a)).map(|v| -v),
        _ => None,
    }
}

/// An argument that is a condition, a resistance or an attribute number, named by its value (the game reads the
/// number, whatever the name in the script says: PARALYSIS as a condition is Curse).
fn cond_arg(a: &[E], i: usize) -> String {
    match cval(a.get(i)) {
        Some(v @ 1..=30) => crate::explore::CONDITION_NAMES[v as usize].to_lowercase(),
        _ => arg(a, i),
    }
}
fn res_arg(a: &[E], i: usize) -> String {
    match cval(a.get(i)) {
        Some(0) => "no".into(),
        Some(v @ 1..=16) => crate::explore::RESIST_NAMES[v as usize].to_string(),
        _ => arg(a, i),
    }
}
fn attr_arg(a: &[E], i: usize) -> String {
    match cval(a.get(i)) {
        Some(v @ 1..=11) => crate::texts::ATTR_FULL[v as usize - 1].to_string(),
        _ => arg(a, i),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum E {
    Num(i64),
    Name(String),
    Call(String, Vec<E>),
    Neg(Box<E>),
    Bin(Box<E>, char, Box<E>),
}

struct P<'a> {
    t: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.t.len() && (self.t[self.i] == b' ' || self.t[self.i] == b'\t') {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.t.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Option<E> {
        let mut a = self.term()?;
        while let Some(c @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let b = self.term()?;
            a = E::Bin(Box::new(a), c as char, Box::new(b));
        }
        Some(a)
    }
    fn term(&mut self) -> Option<E> {
        let mut a = self.unary()?;
        while let Some(c @ (b'*' | b'/' | b'%' | b'?' | b'!' | b'&' | b'|' | b'<' | b'>')) =
            self.peek()
        {
            self.i += 1;
            let b = self.unary()?;
            a = E::Bin(Box::new(a), c as char, Box::new(b));
        }
        Some(a)
    }
    fn unary(&mut self) -> Option<E> {
        let a = self.sign()?;
        if self.eat(b'^') {
            let b = self.sign()?;
            return Some(E::Bin(Box::new(a), '^', Box::new(b)));
        }
        Some(a)
    }
    fn sign(&mut self) -> Option<E> {
        if self.eat(b'-') {
            return Some(E::Neg(Box::new(self.atom()?)));
        }
        self.eat(b'+');
        self.atom()
    }
    fn atom(&mut self) -> Option<E> {
        let c = self.peek()?;
        if c == b'(' {
            self.i += 1;
            let e = self.expr()?;
            self.eat(b')');
            return Some(e);
        }
        if c.is_ascii_digit() {
            let s = self.i;
            while self.i < self.t.len() && self.t[self.i].is_ascii_digit() {
                self.i += 1;
            }
            return std::str::from_utf8(&self.t[s..self.i])
                .ok()?
                .parse()
                .ok()
                .map(E::Num);
        }
        if c.is_ascii_alphabetic() {
            let s = self.i;
            while self.i < self.t.len()
                && (self.t[self.i].is_ascii_alphanumeric() || self.t[self.i] == b'.')
            {
                self.i += 1;
            }
            let name = String::from_utf8_lossy(&self.t[s..self.i]).to_uppercase();
            if self.eat(b'(') {
                let mut args = Vec::new();
                if !self.eat(b')') {
                    loop {
                        args.push(self.expr()?);
                        if self.eat(b',') {
                            continue;
                        }
                        self.eat(b')');
                        break;
                    }
                }
                return Some(E::Call(name, args));
            }
            return Some(E::Name(name));
        }
        None
    }
}

fn parse(s: &str) -> Option<E> {
    let mut p = P {
        t: s.as_bytes(),
        i: 0,
    };
    p.expr()
}

fn word(n: &str) -> String {
    match n {
        "CASTEE" => "target".into(),
        "CASTER" => "caster".into(),
        "SPELLSKILL" => "skill".into(),
        "HITPOINTS" => "hitpoints".into(),
        "PETRIFIED" => "petrification".into(),
        "PARALYZED" => "paralysis".into(),
        "CURSED" => "curse".into(),
        "COMA" => "unconsciousness".into(),
        "INSANITY" => "insanity".into(),
        "IQ" => "INT".into(),
        _ => {
            if let Some((_, v)) = NUMBERS.iter().find(|(k, _)| *k == n) {
                return v.to_string();
            }
            n.to_lowercase()
        }
    }
}

/// A child of a binary operation, bracketed unless ordinary arithmetic reading gives the game's order (the game
/// binds comparisons and `& |` as tightly as `*`, all left to right).
fn child(e: &E, parent: char, right: bool) -> String {
    let E::Bin(_, op, _) = e else {
        return show(e);
    };
    let mul = |c: char| matches!(c, '*' | '/' | '%');
    let add = |c: char| matches!(c, '+' | '-');
    let plain = (mul(*op) && add(parent))
        || (!right && mul(*op) && mul(parent))
        || (!right && add(*op) && add(parent));
    if plain {
        show(e)
    } else {
        format!("({})", show(e))
    }
}

/// The expression in words and symbols, bracketed where the game's order differs from the usual one.
fn show(e: &E) -> String {
    match e {
        E::Num(n) => n.to_string(),
        E::Name(n) => word(n),
        E::Neg(a) => format!("-{}", show_atom(a)),
        E::Bin(a, op, b) => {
            let (a, b) = (child(a, *op, false), child(b, *op, true));
            let o = match op {
                '?' => "=",
                '!' => "≠",
                '&' => "and",
                '|' => "or",
                '*' => "×",
                '^' => "xor",
                c => return format!("{a} {c} {b}"),
            };
            format!("{a} {o} {b}")
        }
        E::Call(f, a) => call(f, a),
    }
}

fn show_atom(e: &E) -> String {
    match e {
        E::Bin(..) => format!("({})", show(e)),
        _ => show(e),
    }
}

fn arg(a: &[E], i: usize) -> String {
    a.get(i).map(show).unwrap_or_default()
}

fn num(e: Option<&E>) -> Option<i64> {
    match e? {
        E::Num(n) => Some(*n),
        E::Name(n) => NUMBERS
            .iter()
            .find(|(k, _)| k == n)
            .map(|(_, v)| i64::from(*v)),
        E::Neg(a) => num(Some(a)).map(|v| -v),
        _ => None,
    }
}

fn call(f: &str, a: &[E]) -> String {
    let x = |i| arg(a, i);
    let at = |i: usize| a.get(i).map(show_atom).unwrap_or_default();
    match f {
        "DICE" => match a.first() {
            Some(E::Num(_)) => format!("{}d{}", at(0), at(1)),
            _ => format!("{} d{}", at(0), at(1)),
        },
        "MULTIDICE" => format!("({} × {})d{}", at(0), at(1), at(2)),
        "PERCENT" => format!("{} × {}%", at(0), at(1)),
        "REDUCE" => format!("{} less {}%", at(0), at(1)),
        "TRIM" => format!("{} (kept {}..{})", x(0), x(1), x(2)),
        "RAND" => match (num(a.first()), num(a.get(1))) {
            (Some(lo), Some(n)) => format!("{lo}..{}", lo + n - 1),
            (Some(1), None) => format!("1..{}", at(1)),
            (Some(lo), None) => format!("{lo}..{} + {}", at(1), lo - 1),
            _ => format!("{} + 0..{}-1", at(0), at(1)),
        },
        "CHOOSE" => format!("({} if {} is 2, {} if 3, else {})", x(2), x(0), x(3), x(1)),
        "MAX" | "MIN" => format!("{}({}, {})", f.to_lowercase(), x(0), x(1)),
        "IF" => format!("({} if {}, else {})", x(1), x(0), x(2)),
        "NOT" => format!("not {}", at(0)),
        "RESIST" => format!("{}'s {} resistance", x(0), res_arg(a, 1)),
        "ATTRIBUTE" => format!("{}'s {}", x(0), attr_arg(a, 1)),
        "CONDITION" => format!("{}'s {}", x(0), cond_arg(a, 1)),
        "LEVEL" | "RACE" | "SEX" | "TYPE" | "SUBTYPE" | "LIFE" => {
            format!("{}'s {}", x(0), f.to_lowercase())
        }
        "ISTYPE" | "ISSUBTYPE" | "ISRACE" => format!("{} is {}", x(0), x(1)),
        "SAVEVS" => format!("{} saves vs {} (attack {})", x(0), res_arg(a, 1), x(2)),
        "SAVREDUCT" => format!(
            "{}, cut by up to {}% × the target's {} resistance% if it saves vs {} (attack {})",
            x(0),
            x(3),
            res_arg(a, 1),
            res_arg(a, 1),
            x(2)
        ),
        "ALLIED" => format!("{}'s side", x(0)),
        "FOE" => format!("{}'s enemies", x(0)),
        _ => format!(
            "{}({})",
            f.to_lowercase(),
            a.iter().map(show).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// A statement as a line, or None to leave it out.
fn statement(e: &E) -> Option<String> {
    let E::Call(f, a) = e else {
        return Some(show(e));
    };
    let x = |i| arg(a, i);
    Some(match f.as_str() {
        "SETTEXT" | "EFX" | "ENDIF" | "ENDCASE" | "FREESLOT" | "METARATE" => return None,
        "IFTHEN" => format!("If {}:", x(0)),
        "ELSEIF" => "Otherwise:".into(),
        "SELECT" => format!("By {}:", x(0)),
        "CASE" => format!("{}:", x(0)),
        "MULTICASE" => format!("{}, {} or {}:", x(0), x(1), x(2)),
        "CASEELSE" => "Any other:".into(),
        "ADDCND" => {
            let c = cond_arg(a, 1);
            match a.get(2) {
                Some(E::Neg(v)) => format!("{} {c} - {}", x(0), show_atom(v)),
                _ => format!(
                    "{} {c} + {}",
                    x(0),
                    a.get(2).map(show_atom).unwrap_or_default()
                ),
            }
        }
        "ADDMAXCND" => format!("{} maximum {} + {} (permanent)", x(0), cond_arg(a, 1), x(2)),
        "CLEARCND" if a.len() != 2 => "(a broken line: the script stops here)".into(),
        "CLEARCND" if cval(a.get(1)) == Some(1) => format!("{} dies", x(0)),
        "CLEARCND" => format!("{} {} ends", x(0), cond_arg(a, 1)),
        "ATTMAGIC" => format!("{} {} counts {}% (wears off)", x(0), attr_arg(a, 1), x(2)),
        "ATTADD" => format!("{} base {} + {} (permanent)", x(0), attr_arg(a, 1), x(2)),
        "RESMAGIC" => format!(
            "{} {} resistance + {} (wears off)",
            x(0),
            res_arg(a, 1),
            x(2)
        ),
        "ENHANCE" => format!("{} skill {} + {} (wears off)", x(0), x(1), x(2)),
        "BOOST" => format!(
            "{} {} skills + {} (wears off)",
            x(0),
            match cval(a.get(1)) {
                Some(1) => "martial".to_string(),
                Some(2) => "physical".to_string(),
                Some(3) => "mental".to_string(),
                Some(v) => format!("no (category {v} matches no skill)"),
                None => x(1),
            },
            x(2)
        ),
        "MAC" => format!("{} magic armour {} (wears off)", x(0), x(1)),
        "MTHAC" => format!("{} magic to-hit {} (wears off)", x(0), x(1)),
        "MATKS" => format!("{} attack sets {} (wears off)", x(0), x(1)),
        "UNCURSE" => format!(
            "{}: curse - 14 × {}, worn items cursed up to {} lose it",
            x(0),
            x(1),
            x(1)
        ),
        "ROTARMOR" => format!(
            "{}'s worn armour and shields may be destroyed (d(14 × {}) > their SAVE)",
            x(0),
            x(1)
        ),
        "ROTWEAPONS" => format!(
            "{}'s weapons and shields may be destroyed (d(14 × {}) > their SAVE)",
            x(0),
            x(1)
        ),
        "PERSIST" => format!(
            "Party effect {} + {} (ticks: each action, round or step)",
            x(0),
            x(1)
        ),
        "CLOUD" => format!(
            "Lingers as a cloud for {} rounds (at most 10), {}% as strong each round",
            x(0),
            x(1)
        ),
        "SUMMON" if num(a.get(1)) == Some(0) => return None,
        "SUMMON" => format!(
            "Summons {} of kind {} up to level {} for {}",
            x(1),
            x(0),
            x(2),
            x(3)
        ),
        "LINKBEHOLDER" => format!("{} is held by {}", x(0), x(1)),
        "TEENAGE" => format!("{} becomes 18 years old", x(0)),
        _ => show(e),
    })
}

/// The scripts' usual split: `res = target's R resistance`, `resX = X × a%`, `X = X × b%`,
/// `resX = resX less res%`, `X = X + resX [+ extra]` (any order of the middle three) becomes one line.
fn fold_resist(v: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if let Some(folded) = fold_at(&v, i) {
            out.push(folded.0);
            i += folded.1;
        } else {
            out.push(v[i].clone());
            i += 1;
        }
    }
    out
}

fn fold_at(v: &[String], i: usize) -> Option<(String, usize)> {
    // The five lines share one indentation; compare them without it.
    let pad: String = v[i].chars().take_while(|c| *c == ' ').collect();
    let at = |k: usize| {
        v.get(k)
            .and_then(|l| l.strip_prefix(pad.as_str()))
            .filter(|l| !l.starts_with(' '))
    };
    let (rvar, rest) = at(i)?.split_once(" = target's ")?;
    let res = rest.strip_suffix(" resistance")?;
    let mid: Vec<&str> = (i + 1..i + 4).map(at).collect::<Option<_>>()?;
    // Find resX = X × a%.
    let (rx, x, a) = mid.iter().find_map(|l| {
        let (lhs, rhs) = l.split_once(" = ")?;
        let (x, a) = rhs.split_once(" × ")?;
        let a = a.strip_suffix('%')?;
        (lhs.starts_with("res") && lhs != rvar)
            .then(|| (lhs.to_string(), x.to_string(), a.to_string()))
    })?;
    let keep = format!("{x} = {x} × ");
    let b = mid
        .iter()
        .find_map(|l| l.strip_prefix(&keep)?.strip_suffix('%'))?;
    if !mid
        .iter()
        .any(|l| *l == format!("{rx} = {rx} less {rvar}%"))
    {
        return None;
    }
    let sum = format!("{x} = {x} + {rx}");
    let (extra, used) = match at(i + 4).and_then(|l| l.strip_prefix(&sum)) {
        Some(e) => (e.strip_prefix(" + ").map(str::to_string), 5),
        None => (None, 4),
    };
    let mut line = format!(
        "{pad}{x}: {b}% of it always lands, the other {a}% is cut by the target's {res} resistance%"
    );
    if used == 5 {
        if let Some(e) = extra {
            line += &format!(", then + {e}");
        }
    } else {
        line = format!(
            "{pad}{x} split: {b}% stays, {a}% ({rx}) cut by the target's {res} resistance%"
        );
    }
    Some((line, used))
}

/// The value of an expression of numbers and POWER only, at this power (the game's integer arithmetic).
fn at_power(e: &E, power: i64) -> Option<i64> {
    match e {
        E::Num(n) => Some(*n),
        E::Name(n) if n == "POWER" => Some(power),
        E::Neg(a) => at_power(a, power).map(|v| -v),
        E::Bin(a, op, b) => {
            let (a, b) = (at_power(a, power)?, at_power(b, power)?);
            match op {
                '+' => Some(a + b),
                '-' => Some(a - b),
                '*' => Some(a * b),
                '/' => a.checked_div(b),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A top-level `EFFECTED = …`: how many targets the spell reaches (docs/re/spell-scripts.md, EFFECTED: targets in
/// order, those that resist don't count; 100 = all), per power where the line depends on POWER only. None for 1
/// at every power (the default, nothing to say).
fn reach(e: &E) -> Option<String> {
    let n: Option<Vec<i64>> = (1..=7).map(|p| at_power(e, p)).collect();
    let Some(n) = n else {
        return Some(format!(
            "Reaches up to {} targets (those that resist don't count).",
            show(e)
        ));
    };
    if n.iter().all(|&v| v >= 100) {
        return Some("Reaches every target.".into());
    }
    if n.iter().all(|&v| v == 1) {
        return None;
    }
    // Runs of equal counts: "1 at power 1..2, 2 at 3..5, 3 at 6..7".
    let mut runs: Vec<(i64, usize, usize)> = Vec::new();
    for (i, &v) in n.iter().enumerate() {
        match runs.last_mut() {
            Some(r) if r.0 == v => r.2 = i + 1,
            _ => runs.push((v, i + 1, i + 1)),
        }
    }
    let target = |v: i64| if v == 1 { "target" } else { "targets" };
    let part = |(v, a, b): (i64, usize, usize), first: bool| {
        let p = if a == b {
            format!("{a}")
        } else {
            format!("{a}..{b}")
        };
        if first {
            format!("{v} {} at power {p}", target(v))
        } else {
            format!("{v} at {p}")
        }
    };
    let s: Vec<String> = runs
        .iter()
        .enumerate()
        .map(|(i, &r)| part(r, i == 0))
        .collect();
    if runs.len() > 3 {
        let v: Vec<String> = n.iter().map(i64::to_string).collect();
        return Some(format!(
            "Reaches {} targets: {} at power 1..7 (those that resist don't count).",
            show(e),
            v.join(" ")
        ));
    }
    if runs.len() == 1 {
        let v = runs[0].0;
        return Some(format!(
            "Reaches {v} {} (those that resist don't count).",
            target(v)
        ));
    }
    Some(format!(
        "Reaches {} (those that resist don't count).",
        s.join(", ")
    ))
}

/// The script's lines as plain text (at most `MAX` lines; the title line and messages left out).
pub fn lines(text: &[u8]) -> Vec<String> {
    const MAX: usize = 20;
    let text = String::from_utf8_lossy(text);
    let mut out: Vec<String> = Vec::new();
    let mut depth = 0i32;
    for raw in text.split(['\n', '\r', ':', ';']) {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('"') || l.to_uppercase().starts_with("REM") {
            continue;
        }
        let (lhs, rhs) = match l.split_once('=') {
            Some((a, b))
                if a.trim()
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.') =>
            {
                (Some(a.trim().to_uppercase()), b.trim())
            }
            _ => (None, l),
        };
        let Some(e) = parse(rhs) else { continue };
        // Blocks: IFTHEN / ELSEIF / ENDIF and SELECT / CASE … / ENDCASE; a block's lines are indented.
        let head = match (&lhs, &e) {
            (None, E::Call(f, _)) => f.as_str(),
            _ => "",
        };
        let (before, after): (i32, i32) = match head {
            "IFTHEN" | "SELECT" | "CASE" | "MULTICASE" | "CASEELSE" => (0, 1),
            "ELSEIF" => (-1, 1),
            "ENDIF" | "ENDCASE" => (-1, 0),
            _ => (0, 0),
        };
        depth = (depth + before).max(0);
        let pad = "  ".repeat(depth as usize);
        depth = (depth + after).max(0);
        let line = match lhs.as_deref() {
            Some("EFFECTED") if depth == 0 => match reach(&e) {
                Some(l) => l,
                None => continue,
            },
            Some("TEXT" | "EFFECTED") => continue,
            Some("EXIT") => format!("Stops here if {}.", show(&e)),
            Some("RESULT") => match statement(&e) {
                Some(s) => s,
                None => continue,
            },
            Some(_)
                if matches!(&e, E::Call(f, _) if matches!(f.as_str(),
                    "ADDCND" | "ADDMAXCND" | "CLEARCND" | "UNCURSE" | "ROTARMOR" | "ROTWEAPONS")) =>
            {
                match statement(&e) {
                    Some(s) => s,
                    None => continue,
                }
            }
            Some(v) => format!("{} = {}", word(v), show(&e)),
            None => match statement(&e) {
                Some(s) => s,
                None => continue,
            },
        };
        let line = format!("{pad}{line}");
        // Consecutive "Stops here if" lines read better as one.
        let stop = format!("{pad}Stops here if ");
        if let (Some(last), Some(cond)) = (out.last_mut(), line.strip_prefix(&stop))
            && let Some(prev) = last.strip_prefix(&stop)
        {
            *last = format!("{stop}{}, or {}", prev.trim_end_matches('.'), cond);
            continue;
        }
        out.push(line);
    }
    let mut out = fold_resist(out);
    if out.len() > MAX {
        out.truncate(MAX);
        out.push("…".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn blocks_and_positions() {
        // A made-up script in the game's language (not one of the game's).
        let s = b"\"TEST\"\r\nEFFECTED = POWER\r\nIFTHEN(ISTYPE(CASTEE,UNDEAD))\r\nHURT = DICE(POWER,6)\r\n\
HURT = SAVREDUCT(HURT,FIRE,HALFSAVE,50)\r\nRESULT=ADDCND(CASTEE,HITPOINTS,-HURT)\r\n\
TEXT=CHOOSE(RESULT+1,(026),(001),(030))\r\nSETTEXT(FREESLOT(0),TEXT,CASTEE,HURT)\r\nELSEIF(0)\r\n\
ADDCND(CASTEE,PARALYSIS,POWER*10)\r\nENDIF(0)\r\nRESMAGIC(CASTER,FEAR,20)\r\nX = (POWER+3)*10\r\nY = 2 < POWER + 1\r\n";
        let l = lines(s);
        assert_eq!(
            l[0],
            "Reaches power targets: 1 2 3 4 5 6 7 at power 1..7 (those that resist don't count)."
        );
        assert_eq!(l[1], "If target is undead:");
        assert_eq!(l[2], "  hurt = power d6");
        assert!(
            l[3].starts_with("  hurt = hurt, cut by up to 50% × the target's Fire"),
            "{}",
            l[3]
        );
        assert_eq!(l[4], "  target hitpoints - hurt");
        assert_eq!(l[5], "Otherwise:");
        // PARALYSIS is 16, which as a condition is Curse.
        assert_eq!(l[6], "  target curse + (power × 10)");
        // FEAR is 10, which as a resistance is Cold.
        assert_eq!(l[7], "caster Cold resistance + 20 (wears off)");
        assert_eq!(l[8], "x = (power + 3) × 10");
        assert_eq!(l[9], "y = (2 < power) + 1");
    }

    #[test]
    fn reach_per_power() {
        // Magic Missile (script 067): one group, 1 + POWER/3 enemies.
        let l = lines(b"EFFECTED = 1+POWER/3\n");
        assert_eq!(
            l[0],
            "Reaches 1 target at power 1..2, 2 at 3..5, 3 at 6..7 (those that resist don't count)."
        );
        assert_eq!(lines(b"EFFECTED = 100\n")[0], "Reaches every target.");
        assert!(lines(b"EFFECTED = 1\n").is_empty());
        assert_eq!(
            lines(b"EFFECTED = 2\n")[0],
            "Reaches 2 targets (those that resist don't count)."
        );
        assert!(lines(b"EFFECTED = SPELLSKILL/10\n")[0].starts_with("Reaches up to"));
        // Inside a block it stays bookkeeping (Phantasm sets it in a branch).
        assert!(
            !lines(b"IFTHEN(1)\nEFFECTED = 0\nENDIF(0)\n")
                .iter()
                .any(|l| l.contains("Reaches"))
        );
    }

    #[test]
    fn exits_merge() {
        let l = lines(
            b"EXIT=ISTYPE(CASTEE,GOLEM)\nEXIT=ISTYPE(CASTEE,UNDEAD)\nCLEARCND(CASTEE,HITPOINTS)\n",
        );
        assert_eq!(l[0], "Stops here if target is golem, or target is undead.");
        assert_eq!(l[1], "target dies");
    }

    #[test]
    fn rand_and_negatives() {
        let l = lines(b"X = RAND(1,3)\nADDCND(CASTER,MAGIC,-(POWER*2))\n");
        assert_eq!(l[0], "x = 1..3");
        assert_eq!(l[1], "caster magic - (power × 2)");
    }
}

/// Prints every script of a folder of extracted `NNN.SPL` files (GRIM_SPL_DIR) as the panel would show it.
#[cfg(test)]
#[test]
#[ignore]
fn dump_all() {
    let Ok(d) = std::env::var("GRIM_SPL_DIR") else {
        return;
    };
    let mut names: Vec<_> = std::fs::read_dir(d)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    names.sort();
    for p in names {
        let t = std::fs::read(&p).unwrap();
        println!("== {}", p.file_name().unwrap().to_string_lossy());
        for l in lines(&t) {
            println!("   {l}");
        }
    }
}

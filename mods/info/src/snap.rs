//! A snapshot of one character's values, read from the game (its own getters where it has them) so the texts
//! can be built and tested without the game. Offsets and routines: docs/re/character.md, combat.md, skills.md.

/// Condition slot (0xB bytes from +0x40): current, minimum, maximum (shorts), tick period, countdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cond {
    pub cur: i32,
    pub max: i32,
    pub period: u8,
    pub level: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skill {
    /// Learned base 0..100, item bonus, other bonus, flags (bits 0..1 category, 2..6 training points, 7 improved).
    pub base: u8,
    pub item: u8,
    pub other: i8,
    pub flags: u8,
    /// The value the game uses (0x5F0020).
    pub value: i32,
    /// Training points needed for +1 for this character's class (GPC.DBS), 0 = never trains.
    pub threshold: u8,
    /// Points per +1 for casts, where the casting-skill mod trains a casting skill that isn't the class's own; else 0.
    pub cast_threshold: u8,
}

impl Skill {
    pub fn known(&self) -> bool {
        self.flags & 3 != 0
    }
    pub fn points(&self) -> u8 {
        (self.flags >> 2) & 0x1F
    }
}

#[derive(Clone, Debug)]
pub struct Snap {
    pub name: String,
    pub class: u8,
    /// `@RACES` id (+0x2A), `@SEX` id (+0x2B); class +0x2C.
    pub race: u8,
    pub sex: u8,
    pub level: u8,
    pub age: u8,
    /// Old age (+0x402): aging starts there.
    pub old_age: u16,
    pub life: u8,
    pub flags: u32,
    /// Attribute bases (+0x195 + 4n, n = 1..11) and current values (0x5F0280), index 0 = INT.
    pub attr_base: [u8; 11],
    pub attr_cur: [i32; 11],
    /// Conditions 1..30 (index 0 unused): 1 HP, 2 Spirit, 3 Vitality, 4 Magic, 5 Encumbrance, ...
    pub cond: [Cond; 31],
    /// Skills 0..49 (0 = the racial power).
    pub skills: [Skill; 50],
    pub exp: u32,
    pub next: u32,
    pub kills: u32,
    pub party_kills: u32,
    pub eff_str: i32,
    pub load: i32,
    pub max_load: i32,
    /// The worn items' weight in tenths of a pound (record +0x26, summed by 0x5F3B40).
    pub load_tenths: i32,
    /// Unspent pools: BONUS, Martial, Physical, Mental.
    pub pools: [i16; 4],
    /// Resistances 1..16 (index 0 unused): the value the game saves with (0x5F0DC0).
    pub resist: [i32; 17],
    /// Resistance n's parts (record +0x1C5 + 4n, 0x5F0DC0): base, item modifier (signed), magic part,
    /// condition percent (0 = none).
    pub resist_parts: [[i32; 4]; 17],
    /// Armour values TAC, IAC, NAC, BAC, CAC, MAC as the review screen shows them.
    pub armour: [i32; 6],
    /// The 22 party effects running on the character's side (`temp::EFFECTS`), none of them in the values above.
    pub effects: [i32; 22],
    /// Attribute parts, index 0 = INT (record +0x198, +0x196, +0x197 + 4n, 0x5F0280): worn items, a spell's percent,
    /// a condition's percent (0 = none).
    pub attr_parts: [[i32; 3]; 11],
    /// The to-hit bonus (0x5F07B0, 0..40) and its magic part (+0x3D).
    pub to_hit: i32,
    pub hit_magic: i32,
    /// The class's casting skill (0x552750).
    pub casting_skill: u8,
    /// Which skill casts a spell (the casting-skill mod; the class's without it).
    pub casting_rule: grim_mod_casting_skill::Rule,
    /// Per `@EQUIP` location 1..10: the slot's armour (+0x2DB + 12·loc) and the item worn there (+0x2DD).
    pub slot_armour: [i32; 11],
    pub worn: Vec<Option<crate::items::Item>>,
    /// The exploring action icon's index (record +0x3F0, mode 0).
    pub choice: u8,
    /// Spells still to scribe (record +0x3F8, "SPELLS REMAINING").
    pub scribe: i16,
}

impl Default for Snap {
    fn default() -> Self {
        Self {
            name: String::new(),
            class: 0,
            race: 0,
            sex: 0,
            level: 0,
            age: 0,
            old_age: 0,
            life: 0,
            flags: 0,
            attr_base: [0; 11],
            attr_cur: [0; 11],
            cond: [Cond::default(); 31],
            skills: [Skill::default(); 50],
            exp: 0,
            next: 0,
            kills: 0,
            party_kills: 0,
            eff_str: 0,
            load: 0,
            max_load: 0,
            load_tenths: 0,
            pools: [0; 4],
            resist: [0; 17],
            resist_parts: [[0; 4]; 17],
            armour: [0; 6],
            effects: [0; 22],
            attr_parts: [[0; 3]; 11],
            to_hit: 0,
            hit_magic: 0,
            casting_skill: 0,
            casting_rule: grim_mod_casting_skill::Rule::Class,
            slot_armour: [0; 11],
            worn: vec![None; 11],
            choice: 0,
            scribe: 0,
        }
    }
}

impl Snap {
    /// The skill a spell in these books is cast with (the casting-skill mod's rule; the class's without it).
    pub fn cast_skill(&self, books: [u8; 5]) -> usize {
        let value = |n: u8| {
            let k = self.skills[usize::from(n).min(49)];
            (k.flags & 3 != 0).then_some(k.value)
        };
        let n = grim_mod_casting_skill::pick(self.casting_rule, self.casting_skill, books, value);
        usize::from(n).min(49)
    }

    /// A level waits for the player to take it (game-fixes `levelup_on_demand` on, alive, in the party,
    /// experience at Next Level).
    pub fn level_due(&self) -> bool {
        grim_mod_game_fixes::levelup::LEVELUP_ON_DEMAND.load(std::sync::atomic::Ordering::Relaxed)
            && grim_mod_game_fixes::levelup::is_due(self.flags, self.exp, self.next)
    }

    /// The party's Armorplate: it counts on top of TAC in the penetration roll.
    pub fn armorplate(&self) -> i32 {
        self.effects[crate::temp::ARMORPLATE].max(0)
    }

    pub fn attr(&self, i: usize) -> i32 {
        self.attr_cur[i]
    }
    /// Sex byte +0x2B is the `@SEX` id (review row 0x4F6A30): 1 Male, 2 Female.
    pub fn female(&self) -> bool {
        self.sex == 2
    }
}

#[cfg(target_arch = "x86")]
#[allow(clippy::needless_range_loop)]
pub mod read {
    use super::*;

    type Get2 = unsafe extern "thiscall" fn(usize, i32, i32) -> i32;
    type Get1 = unsafe extern "thiscall" fn(usize, i32) -> i32;
    type Get0 = unsafe extern "thiscall" fn(usize) -> i32;
    type Ptr0 = unsafe extern "thiscall" fn(usize) -> usize;

    const ATTR_CUR: u32 = 0x005F_0280;
    const SKILL_VALUE: u32 = 0x005F_0020;
    const COND_CUR: u32 = 0x005E_FFF0;
    const COND_MAX: u32 = 0x005F_1480;
    const EFF_STR: u32 = 0x005F_0BC0;
    const MAX_LOAD: u32 = 0x005F_33F0;
    const LOAD: u32 = 0x005F_3430;
    const RESIST: u32 = 0x005F_0DC0;
    /// GPC.DBS (thiscall on anything, no arguments).
    const GPC: u32 = 0x0055_3F10;
    const GPC_SKILLS: usize = 0x13A0;
    const GPC_SKILL_SIZE: usize = 0x78;
    const GPC_SKILL_THRESHOLD: usize = 0x18;
    const PARTY_TOTAL_KILLS: usize = 0xA38D;
    const TAC: u32 = 0x005F_0870;
    /// The combat (and exploring) screen object; + 0x20A + 4 x side points at the side's 22 party effects, 8 bytes
    /// each, the value first (the game's reader is 0x5BD9E0).
    const COMBAT_PTR: u32 = 0x006C_36B8;
    const EFFECTS: usize = 0x20A;
    const TO_HIT: u32 = 0x005F_07B0;
    /// The class's casting skill (thiscall, ECX ignored; class; `ret 4`).
    const CASTING_SKILL: u32 = 0x0055_2750;
    /// GString construct / destroy (thiscall).
    const GS_NEW: u32 = 0x004F_A340;
    const GS_DROP: u32 = 0x0041_2A40;
    /// Text manager (global pointer) and its lookups (thiscall: manager, group, id, GString*; `ret 0xC`).
    const TEXT_MGR: u32 = 0x006C_34A8;
    const TEXT_GET: u32 = 0x0060_E980;
    const TEXT_NAME: u32 = 0x0060_EA00;
    const TEXT_ITEMS: u32 = 0xD;
    const TEXT_SPELL: u32 = 0xE;
    /// A data pack record (cdecl: type, 0, record size, index); item definitions are type 0x13, 0x72 bytes.
    /// (0x4280A0 is not a plain lookup: thiscall, it copies the definition into its object, `ret 4`.)
    const PACK_RECORD: u32 = 0x0056_6340;
    /// The party's known item types (bitset).
    const KNOWN_TYPES: usize = 0x8B62;
    /// Journal search (thiscall on the party object: 0, id, id, kind; `ret 0x10`): -1 when absent.
    const JOURNAL_FIND: u32 = 0x005F_6E20;

    fn u8_at(a: usize) -> u8 {
        // SAFETY: inside a live game object.
        unsafe { (a as *const u8).read_unaligned() }
    }
    fn u16_at(a: usize) -> u16 {
        // SAFETY: as above.
        unsafe { (a as *const u16).read_unaligned() }
    }
    fn i16_at(a: usize) -> i16 {
        // SAFETY: as above.
        unsafe { (a as *const i16).read_unaligned() }
    }
    fn u32_at(a: usize) -> u32 {
        // SAFETY: as above.
        unsafe { (a as *const u32).read_unaligned() }
    }
    fn f<T: Copy>(addr: u32) -> T {
        // SAFETY: callers name T as the routine's exact thiscall signature.
        unsafe { std::mem::transmute_copy(&grim_runtime::va(addr)) }
    }

    pub fn snap(rec: usize) -> Snap {
        let mut s = Snap {
            name: crate::texts::Record::new(rec).name(),
            ..Default::default()
        };
        s.race = u8_at(rec + 0x2A);
        s.class = u8_at(rec + 0x2C);
        s.level = u8_at(rec + 0x2E);
        s.life = u8_at(rec + 0x2F);
        s.age = u8_at(rec + 0x28);
        s.old_age = u16_at(rec + 0x402);
        s.sex = u8_at(rec + 0x2B);
        s.flags = u32_at(rec + 0x18);
        let ac: Get2 = f(ATTR_CUR);
        let sk: Get2 = f(SKILL_VALUE);
        let cc: Get1 = f(COND_CUR);
        let cm: Get1 = f(COND_MAX);
        let rs: Get1 = f(RESIST);
        // SAFETY: the game's own getters on a live record, with their signatures (docs/re/character.md).
        unsafe {
            for i in 0..11 {
                s.attr_base[i] = u8_at(rec + 0x195 + 4 * (i + 1));
                s.attr_cur[i] = ac(rec, i as i32 + 1, 0);
                let a = rec + 0x195 + 4 * (i + 1);
                s.attr_parts[i] = [
                    i32::from(u8_at(a + 3) as i8),
                    i32::from(u8_at(a + 1)),
                    i32::from(u8_at(a + 2)),
                ];
            }
            for n in 1..31 {
                let slot = rec + 0x40 + 0xB * n;
                s.cond[n] = Cond {
                    cur: if n <= 4 {
                        cc(rec, n as i32)
                    } else {
                        i32::from(i16_at(slot))
                    },
                    max: if n <= 4 {
                        cm(rec, n as i32)
                    } else {
                        i32::from(i16_at(slot + 4))
                    },
                    period: u8_at(slot + 6),
                    level: i16_at(slot + 9),
                };
            }
            let gpc: Ptr0 = f(GPC);
            let g = gpc(rec);
            for n in 0..50 {
                let a = rec + 0x209 + 4 * n;
                s.skills[n] = Skill {
                    base: u8_at(a),
                    item: u8_at(a + 1),
                    other: u8_at(a + 2) as i8,
                    flags: u8_at(a + 3),
                    value: sk(rec, n as i32, 0),
                    threshold: if g != 0 && n > 0 && s.class < 16 {
                        u8_at(
                            g + GPC_SKILLS
                                + n * GPC_SKILL_SIZE
                                + GPC_SKILL_THRESHOLD
                                + usize::from(s.class),
                        )
                    } else {
                        0
                    },
                    cast_threshold: 0,
                };
            }
            for n in 1..17 {
                s.resist[n] = rs(rec, n as i32);
                let a = rec + 0x1C5 + 4 * n;
                s.resist_parts[n] = [
                    i32::from(u8_at(a)),
                    i32::from(u8_at(a + 1) as i8),
                    i32::from(u8_at(a + 2)),
                    i32::from(u8_at(a + 3)),
                ];
            }
            s.eff_str = f::<Get0>(EFF_STR)(rec);
            s.max_load = f::<Get0>(MAX_LOAD)(rec);
            s.load = f::<Get0>(LOAD)(rec);
        }
        s.load_tenths = i32::from(u16_at(rec + 0x26));
        s.exp = u32_at(rec + 0x404);
        s.choice = u8_at(rec + 0x3F0);
        s.scribe = i16_at(rec + 0x3F8);
        s.next = u32_at(rec + 0x408);
        s.kills = u32_at(rec + 0x40C);
        let party: usize = u32_at(grim_runtime::va(grim_runtime::addr::PARTY_PTR)) as usize;
        if party != 0 {
            s.party_kills = u32_at(party + PARTY_TOTAL_KILLS);
        }
        s.pools = [
            i16_at(rec + 0x414),
            i16_at(rec + 0x418),
            i16_at(rec + 0x41A),
            i16_at(rec + 0x41C),
        ];
        // SAFETY: as above.
        unsafe {
            s.armour[0] = f::<Get0>(TAC)(rec);
            s.to_hit = f::<Get0>(TO_HIT)(rec);
        }
        let combat = u32_at(grim_runtime::va(COMBAT_PTR)) as usize;
        if combat != 0 {
            let side = (s.flags >> 3 & 1) as usize;
            let table = u32_at(combat + EFFECTS + 4 * side) as usize;
            if table != 0 {
                for n in 0..s.effects.len() {
                    s.effects[n] = u32_at(table + 8 * n) as i32;
                }
            }
        }
        s.hit_magic = i32::from(u8_at(rec + 0x3D) as i8);
        s.armour[1] = i32::from(u8_at(rec + 0x3A) as i8);
        s.armour[2] = i32::from(u8_at(rec + 0x37) as i8);
        s.armour[3] = i32::from(u8_at(rec + 0x38) as i8);
        s.armour[4] = i32::from(u8_at(rec + 0x39) as i8);
        s.armour[5] = i32::from(u8_at(rec + 0x3B));
        // SAFETY: as above; the class table lookup ignores ECX.
        s.casting_skill = unsafe { f::<Get1>(CASTING_SKILL)(rec, i32::from(s.class)) } as u8;
        s.casting_rule = grim_mod_casting_skill::rule();
        // SAFETY: as above.
        let g = unsafe { f::<Ptr0>(GPC)(rec) };
        if grim_mod_casting_skill::trains() && g != 0 && s.class < 16 {
            // Necromancy (34) lists no fizzle: only the training mod's cast that works trains it.
            let necro = grim_mod_training::on(crate::skills::cast_setting(34)).then_some(34u8);
            for n in [1u8, 43, 46].into_iter().chain(necro) {
                let k = &mut s.skills[usize::from(n)];
                let Some(home) = grim_mod_casting_skill::home_class(n) else {
                    continue;
                };
                if n == s.casting_skill || k.flags & 3 == 0 {
                    continue;
                }
                let at = g + GPC_SKILLS + usize::from(n) * GPC_SKILL_SIZE + GPC_SKILL_THRESHOLD;
                let home = i32::from(u8_at(at + usize::from(home)).min(30));
                k.cast_threshold =
                    grim_mod_casting_skill::cast_threshold(i32::from(k.threshold), home) as u8;
            }
        }
        for loc in 1..11 {
            s.slot_armour[loc] = i32::from(u8_at(rec + 0x2DB + 12 * loc) as i8);
            s.worn[loc] = item(rec + 0x2DD + 12 * loc);
        }
        let _ = u16_at;
        s
    }

    /// SPELLDAT.DBS record of a spell (data pack type 0xD, entry 4, 16 bytes; docs/re/spell-window.md).
    pub fn spelldat(id: u8) -> Option<[u8; 16]> {
        if id == 0 {
            return None;
        }
        type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> usize;
        let d: RecordFn = f(PACK_RECORD);
        // SAFETY: the pack's record lookup as 0x4F0740 calls it (cdecl: 0xD, 4, 0x10, id).
        let p = unsafe { d(0xD, 4, 0x10, u32::from(id)) };
        if p == 0 {
            return None;
        }
        let mut r = [0u8; 16];
        for (i, b) in r.iter_mut().enumerate() {
            *b = u8_at(p + i);
        }
        Some(r)
    }

    pub fn spell_name(id: u8) -> String {
        text(TEXT_SPELL, u32::from(id), true)
    }

    /// A text of any group (e.g. 0x25, the schools).
    pub fn group_text(group: u32, id: u32) -> String {
        text(group, id, false)
    }

    /// A spell's script as stored in the pack (type 0x1A, index = spell id): size 0x41DC70, pointer 0x4195C0,
    /// both cdecl; the cached text has no NUL and may be flushed later, so it is copied at once.
    pub fn script(id: u8) -> Option<Vec<u8>> {
        type SizeFn = unsafe extern "C" fn(u32, u32) -> i32;
        type PtrFn = unsafe extern "C" fn(u32, u32) -> usize;
        let sz: SizeFn = f(0x0041_DC70);
        let pt: PtrFn = f(0x0041_95C0);
        // SAFETY: the two calls 0x5BCA60 makes before it runs a spell, on the game thread.
        unsafe {
            let n = sz(0x1A, u32::from(id));
            if !(1..=8192).contains(&n) {
                return None;
            }
            let p = pt(0x1A, u32::from(id));
            if p == 0 {
                return None;
            }
            Some(std::slice::from_raw_parts(p as *const u8, n as usize).to_vec())
        }
    }

    /// A GString filled by `fill`, as a Rust string.
    fn gstring(fill: impl FnOnce(usize)) -> String {
        let mut g = [0u32; 8];
        let p = g.as_mut_ptr() as usize;
        let new: Ptr0 = f(GS_NEW);
        let drop: Ptr0 = f(GS_DROP);
        // SAFETY: the game's GString constructor and destructor on 16 bytes of our stack (32 given).
        unsafe {
            new(p);
            fill(p);
            let buf = g[1] as usize;
            let len = (g[3] as usize).min(200);
            let out = if buf != 0 {
                let b = std::slice::from_raw_parts(buf as *const u8, len);
                grim_runtime::text::decode(b)
            } else {
                String::new()
            };
            drop(p);
            out
        }
    }

    fn text(group: u32, id: u32, name_form: bool) -> String {
        let mgr = u32_at(grim_runtime::va(TEXT_MGR)) as usize;
        if mgr == 0 {
            return String::new();
        }
        type TextFn = unsafe extern "thiscall" fn(usize, u32, u32, usize);
        let t: TextFn = f(if name_form { TEXT_NAME } else { TEXT_GET });
        // SAFETY: the text manager's lookups (group, id, GString*), as party-orders uses them.
        gstring(|g| unsafe { t(mgr, group, id, g) })
    }

    /// The item copy at `at` (8 bytes), its definition and names; None for an empty slot.
    pub fn item(at: usize) -> Option<crate::items::Item> {
        let mut copy = [0u8; 8];
        for (i, c) in copy.iter_mut().enumerate() {
            *c = u8_at(at + i);
        }
        let id = u16::from_le_bytes([copy[0], copy[1]]);
        if id == 0 || id >= 1024 {
            return None;
        }
        type RecordFn = unsafe extern "C" fn(u32, u32, u32, u32) -> usize;
        let d: RecordFn = f(PACK_RECORD);
        // SAFETY: the data pack's record lookup (cdecl: type 0x13 item definitions, 0, 0x72 bytes, id), as
        // party-orders uses it.
        let def = unsafe { d(0x13, 0, 0x72, u32::from(id)) };
        if def == 0 {
            return None;
        }
        let def: Vec<u8> = (0..0x72).map(|i| u8_at(def + i)).collect();
        let party = u32_at(grim_runtime::va(grim_runtime::addr::PARTY_PTR)) as usize;
        let known =
            party != 0 && u8_at(party + KNOWN_TYPES + usize::from(id) / 8) >> (id % 8) & 1 == 1;
        // The raw entry is "Name,Short name" (e.g. "Hunting Knife,Knife"): keep the first part.
        let identified = u32::from_le_bytes([copy[4], copy[5], copy[6], copy[7]]) >> 25 & 1 == 1;
        // The game names an identified copy even when the party's type bit is clear (rig s34: the bar's caption
        // read CUTLASS for an identified copy whose type bit read 0).
        let name = if known || identified {
            let t = text(TEXT_ITEMS, u32::from(id), false);
            t.split(',').next().unwrap_or("").trim().to_string()
        } else {
            "Unknown item".to_string()
        };
        let mut spells: [String; 5] = Default::default();
        if identified {
            for (k, sp) in spells.iter_mut().enumerate() {
                let id = def[0x5B + k];
                if id != 0 {
                    *sp = text(TEXT_SPELL, u32::from(id), true);
                }
            }
        }
        let super_id = identified && party != 0 && {
            type JournalFn = unsafe extern "thiscall" fn(usize, i32, i32, i32, i32) -> i32;
            let j: JournalFn = f(JOURNAL_FIND);
            // SAFETY: the journal search ASSAY uses (party object, 0, id, id, 2 = Super ID entry).
            unsafe { j(party, 0, i32::from(id), i32::from(id), 2) != -1 }
        };
        Some(crate::items::Item {
            copy,
            def,
            name,
            super_id,
            spells,
        })
    }
}

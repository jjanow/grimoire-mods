//! training: skills the game never lets improve by use get a way to train (item 2.77, user s78). Each change is
//! its own setting (user s78: "each of these items ... individually able to be enabled or disabled"; "bundle these
//! training settings under a single training mod"). Rules and numbers: rules.rs; notes: docs/re/skills.md
//! "Training", guide/content/skills.md "Training by use".

use grim_runtime::{ModCtx, ModDef};

mod cast;
mod combat;
mod core;
pub mod rules;
pub mod scale;
mod trade;

pub const ID: &str = "training";

pub static MOD: ModDef = ModDef {
    id: "training",
    about: "Skill training: skills the game never lets improve by use (weapon hits, Backstabbing, Iajitsu, Deflection, Shield, Evasion, Accuracy, Ninjitsu, Iron Hands, Firearms, Mephistics, Metallurgy, Ancient History, Nature Lore, Inspection, Astral Vision, Meditation, Barter) get a way to train, a spell that works trains the casting skill, Barter works in shops, and classes that have a skill but could never train it train it slowly. Each change can be turned off on its own.",
    enabled: true,
    defaults: "# Many skills never improved by use: the game sends events no skill listens for, or the class's\n\
               # number per +1 is 0. Each line below is its own switch.\n\
               # A weapon hit taught the weapon skill nothing (only kills and rare misses did). true = 1 point a hit.\n\
               train_weapon_hits = true\n\
               # A backstab taught Backstabbing nothing. true = 3 points a backstab.\n\
               train_backstabbing = true\n\
               # Iajitsu could not train. true = 1 point each time a foe parries your blow, 3 for a shattered item.\n\
               train_iajitsu = true\n\
               # Deflection could not train. true = 1 point each time it helps parry a blow.\n\
               train_deflection = true\n\
               # Shield never trained. true = 1 point each time it helps parry or guard.\n\
               train_shield = true\n\
               # Evasion never trained. true = a point now and then for a dodged blow, 3 when it saves a\n\
               # retreating character from a blow.\n\
               train_evasion = true\n\
               # Accuracy never trained. true = 3 points for each kill with a thrown or shot attack.\n\
               train_accuracy = true\n\
               # Ninjitsu and Iron Hands trained only with a teacher. true = each fist hit gives 1 point one time\n\
               # in four, whatever the skill.\n\
               train_ninjitsu = true\n\
               train_iron_hands = true\n\
               # Firearms could not train (0 for every class). true = it trains as Archery does.\n\
               train_firearms = true\n\
               # Mephistics and Metallurgy trained only with a teacher. true = they train on each workshop craft or\n\
               # merge that uses them (Metallurgy also when it helps identify armour).\n\
               train_mephistics = true\n\
               train_metallurgy = true\n\
               # Ancient History, Nature Lore and Inspection never trained from identifying. true = 1 point each\n\
               # time the skill helps identify an item.\n\
               train_ancient_history = true\n\
               train_nature_lore = true\n\
               train_inspection = true\n\
               # Astral Vision could not train. true = 1 point for each hostile spell resisted, 3 for a Luma one.\n\
               train_astral_vision = true\n\
               # Meditation could not train (0 for every class), though the game reports each mental or\n\
               # mesmeric attack resisted. true = those saves train it.\n\
               train_meditation = true\n\
               # true = Meditation may also gain a point when the party rests (a Wisdom roll).\n\
               train_meditation_rest = true\n\
               # Barter did nothing in shops and never trained. barter_shops: buying is cheaper and selling pays\n\
               # more with the trader's Barter (up to 10 % each way at 100). No money loop: shop stock never\n\
               # restocks and sold items never go back on sale; items a shop offers again at every visit keep\n\
               # their usual prices. train_barter: each purchase or sale trains it.\n\
               barter_shops = true\n\
               train_barter = true\n\
               # Classes that have a skill but could never train it, now training slowly: Berserking (Jester,\n\
               # Pirate, Assassin), Lethal Blow (Thief), Nature Lore (Bard, Assassin), Alchemistry (Wizard: on each\n\
               # merge that uses it, as Wizards cast with Sorcery).\n\
               train_berserking_classes = true\n\
               train_lethal_blow_thief = true\n\
               train_nature_lore_classes = true\n\
               train_alchemistry_wizard = true\n\
               # A spell that works taught the casting skill nothing, only a fizzle did (Necromancy: not even\n\
               # that). true = a cast that works gives Sorcery, Litany or Alchemistry 2 points and Necromancy 1,\n\
               # when a roll of 1..Intelligence reaches a roll of 1..100: the game's own rule, which it never\n\
               # gets to. Casts in and out of combat count; fizzles teach as before.\n\
               train_sorcery = true\n\
               train_litany = true\n\
               train_alchemistry = true\n\
               train_necromancy = true\n\
               # How much training a +1 takes as a skill rises, for all training by use, the game's own included\n\
               # (lessons and level-up points are not changed). With the numbers below at their defaults it is the\n\
               # game's own pace; raise scale_top to slow down high skills. Cost of a +1 = scale_base_percent x\n\
               # (1 + (scale_top - 1) x (skill / 100) ^ scale_curve). false = the numbers below do nothing.\n\
               scale_training = true\n\
               # The pace at every skill level, in %: 200 = twice the training for each +1, 50 = half. (25 to 1000)\n\
               scale_base_percent = 100\n\
               # How many times more training a +1 takes near 100 than at 0. 1 = the same all the way, as the game;\n\
               # 5 = with scale_curve 1, 3 times as much at 50 and 5 times near 100. (1 to 20)\n\
               scale_top = 1\n\
               # How the cost climbs: 1 = steadily, 2 or more = cheap early and steep late. (1 to 4)\n\
               scale_curve = 1\n\
               # Which skills it covers: \"all\", \"combat\" (weapon and other fighting skills) or \"unarmed\"\n\
               # (Hand-to-Hand, Ninjitsu, Iron Hands).\n\
               scale_skills = \"all\"",
    init,
};

/// The settings in force this run (empty when the mod is off or did not load).
static IN_FORCE: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

/// Whether `setting` is in force this run (the info mod's skill texts ask).
pub fn on(setting: &str) -> bool {
    IN_FORCE.get().is_some_and(|v| v.contains(&setting))
}

/// The training cost formula, when it is on and changes anything.
static SCALE: std::sync::OnceLock<scale::Scale> = std::sync::OnceLock::new();

pub fn scale_in_force() -> Option<&'static scale::Scale> {
    SCALE.get()
}

/// The formula for the info mod's texts: only once the whole mod has loaded.
pub fn scale_shown() -> Option<&'static scale::Scale> {
    IN_FORCE.get().and_then(|_| SCALE.get())
}

fn init(ctx: &mut ModCtx) -> Result<(), String> {
    if ctx.bool("scale_training") {
        let s = scale::Scale::read(ctx.settings())?;
        if s.neutral() {
            ctx.log("training cost: 1 at every skill (the game's pace)");
        } else {
            ctx.log(&format!(
                "training cost: {}% x (1 + {} x (skill / 100) ^ {}), {:?} skills",
                s.base_percent,
                s.top - 1,
                s.curve,
                s.scope
            ));
            let _ = SCALE.set(s);
        }
    }
    rules::LEARN_VA.store(ctx.va(rules::LEARN), std::sync::atomic::Ordering::Relaxed);
    core::install(ctx)?;
    combat::install(ctx)?;
    trade::install(ctx)?;
    cast::install(ctx)?;
    let _ = IN_FORCE.set(
        rules::SETTINGS
            .iter()
            .copied()
            .filter(|k| ctx.bool(k))
            .collect(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_hold_every_setting_on() {
        let t: toml::Table = MOD.defaults.parse().unwrap();
        for k in rules::SETTINGS {
            assert_eq!(t[*k].as_bool(), Some(true), "{k}");
        }
        assert_eq!(t["scale_training"].as_bool(), Some(true));
        assert_eq!(t.len(), rules::SETTINGS.len() + 5);
        // As shipped the formula changes nothing (user s116: the defaults mirror the game).
        assert!(scale::Scale::read(&t).unwrap().neutral());
    }
}

# Lethal Blow balance (s72, item 2.69)

The claim to check: difficulty makes no difference, because a party with three or four Lethal Blow users of
high Speed ends most fights before the casters get to cast, and the skill also grows very quickly by
itself. Checked against build 4388404 (a Ghidra project of Grimoire.exe, program `Grimoire.exe`) and GPC.DBS.

## The check (0x5CF0F0, 0x5D1E40..0x5D1F74)

Attack routine 0x5CF0F0: attacker A = [ebp+8], target T = [ebp−0x3C]. After a hit that did damage:

- 0x5D1E47 `L` = 0x5F0020(27) on A → [ebp−0x12C]; 0x5D1E57 `h` = 0x5F13F0(1) on T → [ebp−0x138]: the hit point %
  after the hit, clamp(0, max, cur) × 100 / max (0x419830 clamp, 0x4AF4A0 × 100 /), cur = word T+0x4B, max =
  word T+0x4F (0 when either is 0).
- Gates: T +0x18 bit 0 (alive), byte [ebp−0x21E] == 1 (lethal weapon, or Assassin/Jester bare-handed at 75+),
  L > 0.
- 0x5D1E98 random 1..L (0x4016F9 → 0x496450, thiscall on the scratch [ebp−0x31], `ret 4`) must be > h.
- 0x5D1EBC save 0x5F0F10(1 System, attack L, bonus h) on T: saved unless random 1..(System + h) < L; System ≥ 240
  always saves.
- Failed: T loses [ebp−0x134] (its hit points before the hit, read by 0x5EFFF0(1) before the damage is dealt)
  through 0x5F17E0 with LUCKANGEL (Destiny may save), "CRITICAL BLOW!!", and 0x5D1F69 trains Lethal Blow with
  reason 0x1B "Critical Hit".

## The claims

- **Difficulty makes no difference: true.** DIFFICULTY LEVEL sets the monster cap, group sizes and two monster rolls
  (difficulty.md); the check works on the hit point %, so tougher monsters fall as easily.
- **High Speed: true.** Attacks per round 2 × Speed / 100 plus extra attacks (combat.md); each hit is another
  try, and every hit lowers h for the next.
- **The skill grows quickly by itself: not so.** GPC.DBS skill 27's reasons are Critical Hit (1 point) and
  Tutored By NPC; class thresholds per +1: Jester, Assassin 6; Berserker, Pirate 8; Ranger, Metalsmith 12 (the
  Thief learns it at level 6; no others). It trains only on a success. Fast growth is level-up Physical skill
  points spent on it (character.md, Level-up step 7).

Worked odds per hit (System 70): L 50, foe left at 30 %: (50−30)/50 × min(1, 49/100) ≈ 20 %. L 100, left at
60 %: 0.4 × 99/130 ≈ 30 %.

## The mod (`mods/lethal-blow`)

Each option points one `call` in the block at a stub (the debug build's `_RTC_CheckEsp` after calls stays happy:
each stub returns as the callee did, `ret 0xC` / `ret 4`):

- `difficulty_save` (on), `save_per_level` 25: 0x5D1EBC → stub: when T +0x18 bit 1 is clear (not a party member),
  the bonus gets `save_per_level` × DIFFICULTY LEVEL ([0x6C34CC], live), then the game's save.
- `pre_hit_percent` (off): 0x5D1E57 → stub: h from [ebp−0x134] against T+0x4F (the stub runs in 0x5CF0F0's frame).
- `once_per_round` (off): 0x5D1E98 → stub: 0 (no blow) when A [ebp+8] already rolled in this round (round = combat
  object [0x6C36B8] +0x262, counted up by 0x5C5FB0); the set is also cleared by a hook on 0x5C4DB0, the fight
  reset that sets the counter to 0 (a fight won in round 0 would otherwise carry its marks into the next fight's
  round 0).

## Tuning mode (s113, item 2.126)

`tuning` (off): one rule for both sides, chosen by the player; it replaces `difficulty_save`, `pre_hit_percent`
and `once_per_round` and can't be on with them (the manager writes `false` to them when tuning is turned on,
`crates/manager/src/config.rs` EXCLUSIVE; the loader logs "tuning not applied: it can't be on with ..." and
applies the old options if a hand-edited file has both). Only the call sites a setting needs are patched:

- 0x5D1E57 (h): `tuning_health = "before"` → [ebp−0x134] (hit points before the hit) as a %, same maths.
- 0x5D1E98 (roll): `tuning_skill_percent` (L' = L × p / 100, L' < 1 = no blow) and `tuning_tries_per_round`
  (per attacker per round, same round counter and reset hook as `once_per_round`; blows outside
  `tuning_targets` don't count).
- 0x5D1EBC (save): attack L', bonus h + `tuning_save_bonus` + `tuning_difficulty_bonus` × DIFFICULTY LEVEL (if
  `tuning_difficulty_side` covers the target's side). `tuning_max_chance` < 100: when the game's save fails, the
  kill stands with odds cap / P (P = P(roll > h) × P(save fails), exact integers; System from 0x401014 →
  0x5F0DC0(1)), so a hit kills with chance min(P, cap).
- `tuning_targets` is judged by T +0x18 bit 1 (party member): "foes" tunes blows on monsters, "party" blows on
  the party; the others run the game's calls unchanged.

Kill chance per hit (System 70): Lethal Blow 50 at 30% health 20% in the game, 10% with save bonus +100, 0% with
skill 50% (L' 25 can't beat 30); Lethal Blow 100 at 30% 69% in the game, 35% at +100, 20% at skill 50%.

## Rig (s72)

Fight spot, all three options on, Lethal Blow 100 poked into the party (bytes 100 0 0 2 at +0x209 + 4 × 27), the
lethal-weapon gate opened in scratch memory (0x5D1E7B `jnz` nopped), DIFFICULTY LEVEL 4 poked at 0x6C34CC.
Loader log: "hit point % before the hit 100 (after 66)", "save bonus 66 + difficulty 4 x 25 = 166"; then Speed 200
poked: "round 0: attacker … had its roll" on second and later hits of the same attacker. Fights ran to their end;
no crash, no coredump.

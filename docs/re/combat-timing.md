# Combat timing (s17, 2026-12-07)

Community R6 (faster combat: spell and attack animations, a way to skip spell animations). Mod:
`mods/fast-combat`. Static trace plus rig timings; the waits were not each timed in game.

## How a round spends its time

- Combat starts at 0x5C4FF0 (sets play mode 2: game object +0x4C10, restored by 0x56BB00), orders screen
  0x5C5CE0 (BATTLE is enabled only when every character has orders), round loop 0x5CCDF0, one attack each through
  0x5CEAA0 (by action: melee/missile 0x5CF0F0, cast 0x5B9AA0, use item 0x5CE0C0 → 0x56E7B0).
- **Message pauses:** every combat line is followed by 0x5A2340(1000) (thunk 0x405B6E): pump and redraw until
  the clock passes now + ms, Enter (0x0D) ends it early. 0x5CF0F0 alone has 26 such calls (attack, hit/miss,
  damage, kill); other lengths seen 0xFA, 0x7D, 500, 0x5DC, 2000.
- **Animation waits:** WaitActiveAnimation 0x58BCA0 (missile and item flights in 0x5CF0F0 at 0x5D0340 and
  0x5D06E5, spell visuals, deaths, slide-offs): pump and redraw until the sprite is idle, 10 s cap, no key ends it.
- **Frames:** the redraw tick 0x5A1D70 advances sprites at most once per 62 ms (`add edx,0x3E` at 0x5A1DA2); a
  frame lasts its data byte × 62 ms (125 ms for 0) × a per-sprite percent (100); missiles move one step per
  62 ms.
- **Screen shake** 0x578440: 6–10 steps of 62 ms, busy spin without pumping.
- All of these time themselves with the game clock 0x60D770 (`GetTickCount` through the import table). The other
  `GetTickCount` callers are the log timestamps and library code.
- Siblings 0x5A2280 (dice games) and 0x5A2430 (level-up 0x588920, shop menu 0x572710) are not used in combat.
- No Configuration option for combat or animation speed exists (option labels: config.cpp list).

## Spell visual

0x5BC530 (also outside combat: items, scrolls, non-combat casts): sound, then if the spell has a graphic
(`cmp [ebp-0x1C],0; je 0x5BC78F` at 0x5BC621/0x5BC625) a sprite, its flight and the wait; then the effect flags
(shake 0x578440, portrait flash). The caller applies the spell afterwards (0x5BA4D0), so skipping the sprite
changes nothing else `[?]` (not seen in game).

## The mod

- `speed_percent` (default 400, the most, since s18; 100..400): a hook on 0x60D770 returns a clock that runs at that rate while the
  play mode is 2 and at the real rate otherwise; it never jumps or goes back (each call adds the real time since
  the last one, scaled). Message pauses, animation waits, frame and missile steps and shakes all shrink together;
  Enter still ends a pause at once.
- `skip_spell_animations` (default off): 0x5BC625 `je` → `jmp`, as if the spell had no graphic. Applies outside
  combat too.
- **Rig (s17), 8 characters against 3 worms (Briarpatch Woods random encounter), every character on its first
  attack, BATTLE clicked, until the orders screen is back (`tools/test/fight.sh`):** 100 % 37.5 s and 38.5 s per
  round; 200 % 23.6, 21.9 and 20.6 s (about 0.57; drawing and the 60-a-second main-loop pace don't shrink);
  400 % (s18) 13.6, 11.6 and 18.1 s, then VICTORY and exploring as before (rounds differ in hits and misses).
  Walking after the fight looked normal (not timed). Not seen in game: `skip_spell_animations`, 300 %.
- Other clock readers that run faster in combat with it: the pump pass 0x4BA180 stores the clock each pass
  (0x6C3442) for UI timers (deadlines at object +0xD5, a held-time delta 0x6C3446 `[?]` what for), and monsters'
  idle sounds wait a random 2–5 s on it (0x41C3B0, sprite +0x6F), so on the orders screen those run at the same
  speed. Sound itself (DirectSound) is not affected. Feel and sound are for the desktop check.

## Instant rounds and the after-fight notices (s63)

User s63: combat "all the way up to instant", animations "frozen so they don't slow down fights", and the loot
sequence after a fight sped up. Built in fast-combat as `instant` (default on, user s63) and `fast_rewards` (on).

- **Why not a faster clock.** WaitActiveAnimation 0x58BCA0 gives up after 10 000 clock ms (logging
  "WaitActiveAnimation Timed out!"), and the animation engine (animeng.cpp) steps each object at most once per
  update: 0x41C3B0 frames (deadline +0x5F = now + frame byte × 62 ms, 125 for 0, through 0x41DD50 with the
  per-object percent +0x4F), 0x41B350 moves (+0x3F steps left, next at +0x67 = now + +0x6B). The updates run
  from the 3D view's redraw (0x41CE60 through 0x617D30), which the redraw tick 0x5A1D70 does at most once per
  62 clock ms (`+0x4C5 = now + 0x3E`). A clock fast enough to end waits at once would burn the 10 s cap in a few
  passes and leave sprites half way. The orders screen is play mode 2 too, so its timers would race as well.
- **Round scope.** 0x5CCDF0 (thiscall, no arguments, plain `ret`; prologue `55 8B EC 6A FF` + a relocated SEH
  handler) plays one round, BATTLE to the orders screen. The mod counts it (`IN_ROUND`); the instant waits apply
  only inside.
- **Message pause** 0x5A2340 (thiscall, ms, `ret 4`): called with 0 inside a round. Its loop then makes one pass
  (pump, redraw, key read) and leaves, so each line is drawn once. Also leaves on 0x4011D6() = 4 `[?]`.
- **Animation wait** 0x58BCA0 (thiscall, sprite id, `ret 4`): inside a round the mod's clock stands still and the
  redraw tick 0x5A1D70 (hooked) moves it 63 ms per pass (just past one 62 ms step, the engine compares with `<`).
  Every pass then redraws and every object takes its next step, so an animation ends where the game's own pace
  would have left it, in as many passes as it has steps; the 10 s cap counts the same game time as before.
- **Shake** 0x578440 (thiscall, steps or −1, `ret 4`; cpu-trim patches its inner wait 0x578514): not run inside a
  round.
- **Pace.** music-fix paces every pump pass to 60 a second; inside the round's pauses and animation waits the mod
  holds `grim_runtime::pace::unpace()`, so passes run as fast as the game draws.
- **Sounds.** The effects player 0x609710 (cdecl id, loop flag; plain `ret`, no result) returns at once when the
  same id is already playing and has a fixed number of channels (0x6B59E4), so a fast round can't pile sounds up;
  monsters' idle sounds are gated in real time by the audio mod. No mute option was built.
- **After a won fight** (0x5C4FF0, its branch for result bit 0 at 0x5C53xx..0x5C549B, only that branch): VICTORY
  (0x6118B0 text, sound 0x28), `push 1000` + pause at 0x5C5412; experience 0x576A30 (thiscall 3 args, `ret 0xC`,
  its own 1000 ms pause), pause at 0x5C5459; gold 0x576D40 (thiscall 1 arg, `ret 4`, its own 1000 ms pause),
  pause at 0x5C5478; then the new spell/skill notices 0x5789F0 (thiscall (−1, 0), `ret 8`; per flagged skill a
  250 + 1000 ms pause) and the resistance notices 0x578DC0 (thiscall (0), `ret 4`; the same per character with
  record +0x18 bit 30, set at 0x5F10C0, cleared there: `@GENERAL` 154 "[tgt] IMPROVES RESISTANCE(S)"; s104, it is not
  a level notice). Then the found items (0x5720C0, a window that waits) and the level-up screens (0x589C10 called
  at 0x5C5620; game-fixes `levelup_on_demand` skips them, character.md "Level-ups on demand"). Combat mode is already
  over (0x56BB00 at 0x5C52DE), so the combat clock doesn't reach these. `fast_rewards`: the three pushes patched
  (0 with `instant`, else 1000 × 100 / `speed_percent`), the four routines' calls at 0x5C543F, 0x5C5473,
  0x5C548C, 0x5C5496 go through wrappers that shorten their own pauses the same way.
- **Rig (s63, Quick Start party, Briarpatch Woods random encounters, every character its first attack):**
  instant: rounds 0.40–0.63 s (1 to 3 animation waits each; three worms, a flower, hummingbirds; e.g. 457, 570,
  496 ms), BATTLE click to the orders screen back ~1.05 s; a Comet of Doom cast round 0.82 s; no "Timed out" line
  in grimoire.log in any run; dead monsters gone, the orders screen as before, walking after the fight normal. The
  victory notices were done 0.40 s after the last round (2.4 s before the experience and gold routines' own pauses
  were covered; the stock game's pauses there add up to 5 s, computed). `instant = false` at 400 %: rounds
  10.0–14.8 s (s17: 11.6–18.1); that fight didn't end within six rounds, so its 250 ms notices were only seen in
  the start-up log line. 1920×1080 rig: the same timings. Not reached on the rig (dropped, s63: the same wrapper
  code as the gold line, and a shake is skipped by returning before the routine runs): a new-spell or level notice
  after a fight, a spell with a screen shake in an instant round.

## Readable instant rounds (s73, 2.70)

Fast combat was hard to follow for some players, who asked for 50 % / 25 % options. `speed_percent` already gave those with `instant = false`, but nothing sat between instant (~0.5 s a
round) and 400 % (10 to 18 s), and the cap can't simply go up (the 10 s animation cap and the orders screen's
timers, above). `message_pause_ms` (0..1000, default 0): in an instant round the message pause 0x5A2340 gets
min(game ms, setting) instead of 0; while it runs the clock runs at the real rate (`IN_MSG`) so the setting is
real time at any `speed_percent`, and the frame pace stays on (unpaced only for a 0 pause). Animation waits stay
instant. Rig :73 (Briarpatch Woods hummingbirds, every character its first attack): 300 ms at 400 %: rounds 11.2,
7.1, 8.1, 10.5, 6.6 s (1 to 2 animation waits); 300 ms at 100 %: 10.4 s (same scale, so the clock fix holds);
0 (default): 0.57, 0.61, 0.52 s as before. Victory notices 0.38 s after the last round in all three; no "Timed
out" line. So a round has about 25 to 35 message pauses. Enter ending a held pause: the game's own loop, not
re-checked on the rig.

## One speed, sorted pauses, the Configuration row (s76, 2.74)

User s76: rebuild combat speed as one setting instead of the three knobs above (`instant`, `speed_percent`,
`message_pause_ms`), with what makes a round readable: pauses by what happened, a hold key, a stop when a
character falls, and the speed picked in the game's own SETTINGS screen rather than by a key. Grouping an attack's
lines into one pause was dropped (the message pane shows one message's lines; user: "a headache").

- **Where a round's time goes:** at the game's pace ~25 to 35 message pauses of ~1 s each (rig :76: 31.8 and 35.9 s
  rounds at NORMAL with the mod, 1 animation wait each). Animations are a few seconds of it.
- **Lines** reach the pane's "add a line" 0x6114C0 (thiscall; text, a, b, subst, c; `ret 0x14`; side-panels hooks
  it too, chained) as the game's templates, `[..]` fields not yet filled: `[sub] STABS [itm]`, `[tgt] HIT!!`,
  `[des] [num] ([val]%)` (the damage line), `[tgt] MISSED`, `NO PENETRATION!`, `NO EFFECT!`, `[tgt] SAVES VS [des]`,
  `[sub] GETS EXTRA ATTACKS!`, `[sub] PLAYS [itm]`, and **`[tgt] KILLED`** for a death (seen on the rig; not in
  `@MELEE`/`@GENERAL`). Minor: misses, deflections, no penetration, no effect, saves, fizzles; major: KILLED,
  critical, double/triple damage, backfire, unconscious, petrified, paralysed, destroyed/shattered; the rest
  routine. A pause takes the worst kind since the last pause. Length below NORMAL: game ms × 100 / speed; minor ×
  2/5, major × 3/2 and at least 600 ms; never above the game's own.
- **Animation waits** in a fight (in or out of the round): the clock stands, the tick 0x5A1D70 sleeps until
  62 ms × 100 / speed of real time have passed since the last step, then moves the clock 63 ms. NORMAL = the
  game's own pace. Outside the round INSTANT counts as 400 %. The old faster combat clock is gone: the orders
  screen's timers and the monsters' idle sounds run at the real rate.
- **Configuration screen** 0x58E170 (from the main menu and the game menu's SETTINGS): the screen object (0x160
  bytes; constructor 0x498330 copies the live record 0x6C34C0 to its +0x14 as a backup and points +0x94 at the
  live record), build 0x4984E0 (rows from the option table 0x6C27B8, 12-byte rows field / value list / label until
  field −1; per row a button at x 0x28 and its label at x 0x118, 30 px apart from y 0x50; widget slots +0xA4 + 4·field
  and +0xF4 + 4·field, so fields 0..19 only), loop 0x499330 (rows edit the **live** record at once; DEFAULT fills
  it from the defaults and validates with 0x498460, which puts a value not in the list back to the list's first;
  CANCEL copies the backup back; ACCEPT returns 1 and 0x58E100 writes game.cfg). Free: field 0x10 (+0x40, no
  reference in the exe; +0x44 is read by 0x4E90A0). Value list rows 0x44 bytes (value, next value, name), label
  lookup 0x4999C0 (−1 ends).
- **The row:** the table ends at 0x6C286C (MENU SCREEN, field 0x13, is the last); the 12 bytes after the terminator
  are referenced by nothing, so the terminator moves down and COMBAT SPEED (field 0x10, the mod's value list:
  1 NORMAL → 2 FAST → 3 FASTER → 4 FASTEST → 0 INSTANT → NORMAL; 0 so DEFAULT gives INSTANT) takes its place, on
  each build (the start-up code 0x675F50 writes the table). On build the field is set to the current speed in the
  live record and in the backup; when the loop returns, a different value is the player's choice: applied, and
  `speed` is written to `mods\grimoire-mods.toml` (`grim_runtime::config::write_setting`, a line edit through a
  temporary file). One more row fits: the sliders and buttons move down 30 px and still sit inside the frame.
- **Hold key** (Shift by default, GetAsyncKeyState): a round's pause plans 0; a pause already running ends by
  writing Enter (0x0D, kind 1) as the translated key byte 0x6C3438 after the key translation 0x4B8730, which the
  pause's key read takes like a real Enter (written as the result rather than as the stored key 0x6C30F4, so
  Shift's own column of the key table can't change it); animation steps don't wait.
- **Stop on danger:** at each round pause the party records (flags +0x18 bit 0, hit points +0x4B / +0x4F,
  Unconscious +0x8D) are looked at **by name** (records change places by initiative) as a level: 0 fine, 1 below
  `danger_hp_percent`, 2 down (dead or unconscious). A level above the last look's and above what this round
  already stopped for that character makes that pause 10 minutes long, ended by a fresh Enter after 0.4 s (taken
  from the stored key before the translation, so Enter with Shift down counts; repeats and the translated Enter
  otherwise dropped); the line "NAME IS DOWN! (ENTER)" / "IS BADLY HURT! (ENTER)" goes to the round's pane
  through 0x6118B0 (args as the game's own: text, 3, 1, 0, 0xD). So badly hurt and then down in one round stop
  twice, a death after falling unconscious (or the hit points 0, then the death bit) once. Two characters at
  once: the second at the next pause.
- **Stop on lost gear (s106, 2.120, `stop_on_lost_gear`, on):** at each round pause the worn items of every
  present party record (+0x2DD + 12 x slot, 11 slots, the first u16 the item id) are compared by name with the
  last look; a slot that held an item and now holds another (0 or a different id) stops the pause like danger,
  with "NAME LOST EQUIPMENT! (ENTER)". Only ARMOR ROT (spell 4, item types 1 armour and 3 shield) and WEAPON ROT
  (183, types 2, 3, 4) destroy worn items: random(1..14n) above the item's save (definition +0x1A) destroys it.
  Their lines: "NAME EFFECTED BY RUST MAGIC!", then "ARMOR WAS DESTROYED!" / "WEAPONS WERE DESTROYED!" or "NO
  EFFECT!". **The items are already gone when the rust line shows**, so a pause after that line keeps the last
  look as it was (the first build took a fresh look there and never stopped); only after a DESTROYED line is a
  loss reported, so taking off or swapping gear outside such a line never stops. Rig :106 (fight spot, the
  monsters forced to cast WEAPON ROT by `SGFILE=sg160.bin tools/test/sround.sh PID LABEL 183 TAG`, where sg160.bin
  is the first 160 bytes of the spell-group file because the whole file no longer matches memory; item saves
  zeroed in memory): "?HUMMINGBIRD? CASTS WEAPON ROT / AGATHA
  EFFECTED BY RUST MAGIC! / WEAPONS WERE DESTROYED! / AGATHA LOST EQUIPMENT! (ENTER)" stopped the round; Enter
  went on, and Robin Hood's loss later stopped it again. In the Quick Start party only King Kull wears rottable
  armour (most body items are type 0). The line kind is kept as the strongest since the last pause (`fetch_max`),
  so a plain line after a rust or DESTROYED line in the same stretch can't hide it. Armor Rot (spell 4, same
  recipe, `stop_on_danger` also on): casts with "NO EFFECT!" didn't stop; "ARMOR WAS DESTROYED! / KING KULL LOST
  EQUIPMENT! (ENTER)" did, Kull lost items 65, 117 and 42, Enter went on and the round played out. Known limit:
  the name comes from any changed slot, so a character whose ammo slot emptied in the same stretch as another's
  DESTROYED line could be named too (not seen on the rig).
- **Field 0x10** goes back to 0 when the screen's loop returns (after the speed is read), before 0x58E100 writes
  game.cfg: only the mod sees the value. Its lack of readers rests on direct references `[?]` (the record is also
  reached through pointers).
- **Old settings:** read as the nearest speed, then `speed` is written and the three old keys removed from the
  file (at start-up, and at every save from the game; the manager removes them when `speed` is set there).
- **After a won fight:** the three `push 1000` become `push 1001`, a length nothing else uses, which the pause hook
  turns into the speed's length (the old patch fixed the length at start-up).
- **Rig :76 (s76, Briarpatch Woods encounters, Quick Start party, every character its first attack):** NORMAL
  31.8 / 35.9 s; Shift held at NORMAL 0.41 s; FAST 15.0 s (misses 0.2 s, routine 0.5, the kill 0.75), victory
  notices 2.9 s; FASTER 10.8 / 4.2 s, notices 1.6 s; FASTEST 5.1 / 7.5 s, notices 1.0 s; INSTANT 0.47 / 0.55 /
  0.52 s, notices 0.36 s; no "Timed out" line in any run. Configuration: the row in both screens; NORMAL → two clicks
  → FASTER, ACCEPT: game.cfg +0x40 = 3, `speed = "faster"` in the toml at once; DEFAULT shows INSTANT, then CANCEL
  saves nothing and the next opening shows the speed as before. Old settings `instant = false, speed_percent =
  200` read as FAST. Danger at 90 %: a stop after Flint was hit to 50 %, Enter went on, Shift held 3 s during a stop
  did nothing; his death a few lines later stopped a second time in the same round (hence one stop per character a
  round since). Rerun with the final code (FASTER): "FLINT IS BADLY HURT! (ENTER)" after a bite to 62 %, Enter went
  on, the fight ended normally (notices 1.5 s). Rerun after the review fixes (by name, levels, key byte): old
  `instant = false, speed_percent = 100` → "normal", written back with the old keys gone; Shift pressed 3 s into a
  NORMAL round: 4 normal pauses, the rest of the round instant (3.7 s in all); every character at 1 hit point
  (level 1 from the start): no stop until "FLINT IS DOWN! (ENTER)" after a hit, none for his KILLED line after. Not reached on the rig: a spell with a screen
  shake below INSTANT (the shake routine is reached only through a pointer; the hook only runs the clock at the
  speed while it shakes), dropped as not worth the search.

## Traps at the combat speed (s107, 2.121)

- **Routines** (all thiscall, one argument, `ret 4`, SEH prologue): 0x574810 the lock trap spell (a trapped chest
  or door sprung by PICK LOCK / OPEN; the caller 0x5BB090 sets its strength `[?]`), 0x586400 the fall (pit and drop
  specials), 0x586170 the area hurt (lava floors among others). Each plays its lines through the message pause
  0x5A2340 and its pictures through the animation wait and redraw tick, like a round.
- **The mod (`traps`, on):** a counter is raised around each of the three calls; while it is up (and no round is
  running) a message pause gets the speed's length (`trap_ms`, 0 at INSTANT or with the hold key down), animation
  waits step at the speed, the tick and the shake follow the speed. No danger stops inside a trap (user s107:
  nothing to decide). Every line still goes to the MESSAGES panel. Off: the hooks are not installed.
- **Nested fight or meeting:** whether 0x574810 (or the other two) can start a fight or meeting inside the call is
  `[?]`; the guard is by play mode: with the mode word game+0x4C10 at 2 (fight), 3 or 4 (meeting) the trap counter
  is ignored, so such a fight keeps its own pacing.
- **Rig :21 (s107):** the user's save before a trapped chest (bees, "SAVES VS Caustic / NO EFFECT" per character):
  NORMAL 20 192 ms, INSTANT 36 ms, all lines in the panel, the chest opened both ways; `traps = false` logged
  "traps game's pace" and no trap line. The fall (Quick Start, WARP 36 125, Hold of Knossos, a step into the pit):
  NORMAL 13 156 ms, INSTANT 17 ms, every DAMAGE / KILLED line in the panel, 6 of 8 died and the game went on.
  Lava (WARP 78 68, Sepulchre of Shades): INSTANT 25 and 8 ms, NORMAL 17 167 ms; the whole party dying at INSTANT
  brought up "A FIERY DEMISE IN MOLTEN LAVA", which waited for Enter as usual.

## Casts outside a fight at the combat speed (s108, 2.122)

- **Routines** (thiscall, SEH prologue): 0x5B97D0 the cast (screen, caster record; `ret 4`): writes the cast line,
  pauses 1000 ms, plays the visual 0x5BC530, then the effect 0x5BA4D0 (0x5BA790, a 1000 ms pause, 0x5BB090).
  0x56E7B0 using an item or scroll (screen, character, item; `ret 8`; game-fixes hooks it too, the hooks chain):
  several 1000 ms pauses and the same visual. The visual 0x5BC530 starts the sound with 0x609710(snd, 1), which does
  not wait, then the sprite through the animation wait 0x58BCA0, the shake 0x578440 (case 0) and 0x5BC210 (case 3).
- **Callers** have no pauses of their own: AUTOHEAL 0x58F500 and the exploring SPELL action 0x590DD0 call 0x5B97D0,
  USE 0x5925E0 calls 0x56E7B0; the fix mod's FIX casts through the same routine.
- **The mod (`casts`, on):** a second counter around both calls feeds the trap test, so outside a round and outside
  play modes 2/3/4 the message pause gets `trap_ms` (0 at INSTANT or with the hold key), the animation wait and tick
  step at the speed and the shake is skipped at INSTANT. Every line still goes to the MESSAGES panel. Off: the hooks
  are not installed.
- **Rig :31 (s108), explore save:** NORMAL, each FIX cast 3191 and 3217 ms (pauses 1000, 1000, 1000, 125 ms);
  INSTANT, FIX casts 3 and 2 ms, AUTOHEAL 7 ms, the SPELL action (Cure Light Wounds on TRYST) 4 ms, all lines in the
  panel. The item path (side-panels' quick-use bar, a Cure Light Wounds potion for TRYST, through quick-equip's USE
  and 0x56E7B0 with game-fixes' hook chained in front): 2 ms, "TRYST DRINKS ?POTION? / TRYST IS HEALED!" in the panel.
- **Special spells at INSTANT (rig :31, s108):** Wizard Eye (122) power 1 and 7: the orb map shows and waits for a
  click, then closes cleanly; Knock Knock (58): "? NOTHING TO UNLOCK ?" on a bare cell, "FAILED!" / "SUCCESS!" at
  the Briarpatch Woods chest (2, 0), 8..15 ms; Astral Travel (power 7): the game's "TELEPORTED INTO SOLID ROCK"
  screen shows and waits for Enter. No hang, black screen or lost line; spells that wait for the player keep
  waiting, so no special-spell exclusion is needed. Dimension Door from exploring shows only its cast
  line ("FLINT CASTS DIMENSION DOOR"), the same with `casts = false` and on at INSTANT (rig :31, s108; the notes
  have it mark the cell, nothing else). A Remove Curse scroll through USE: `ZOLTAN INCANTS "REMOVE CURSE"` /
  `NOTHING HAPPENS`, 1 ms; a spell tome (Rainbow Rays): `ZOLTAN SCRIBES "RAINBOW RAYS"` / `ZOLTAN FAILED TO SCRIBE
  SPELL`, 4 ms; both lines in the panel, nothing hung (the LEARNED outcome was not reached in the runs).
- **Items that show a page keep their pace:** 0x56E7B0 in play modes 0 and 1 also handles a class `$` item with a
  page word at +0x14 (the text page 0x5A1ED0) and a class `<` item with a map byte at +0x6E (0x58E8C0 / 0x58E360);
  the mod reads the definition (0x566340(0x13, 0, 0x72, id)) and does not raise the counter for those.
- **What is left of FIX's time:** the rests. The lane first put about 1.5 s per rest on the preamble 0x589D60
  (250 + 250 + 1000 ms), but those pauses are only on its refusal path (docs/re/explore-screen.md, rest loop
  notes); with 2.123 on main a FIX from all eight at 1 HP and no magic took 6.5 s (10 casts, 5 rests of about
  0.5 s each) and a full R 1.06 s (combined rig :31, s108).

## The monsters' approach at a fight's start (s77, 2.75)

The encounter set-up 0x5C57E0 (also used by NPC meetings, play mode 3) plays the encounter sound (0x609710(0x50)),
writes AN ENCOUNTER! and the names, pauses 0x5A2340(250), sets the screen up, then **0x58BBB0** (thiscall, no
arguments, plain `ret`, prologue `55 8B EC 83 EC 08`; only caller 0x5C59A5) calls the redraw tick 0x5A1D70 until the
3D view's flag ([this+0x4F9] +0x24, read by 0x618740) clears: the monster sprite growing as it comes closer. It
spins without a message pass, the CPU at 100 % (perf on the rig: 642 of 642 main-thread samples in that loop over
0.65 s, leaf in 0x5A1D70). Then 0x5A2340(1000) and the orders screen. Play mode is already 2 there.

fast-combat hooks 0x58BBB0: in a fight it runs as an animation wait outside the round (`IN_ANIM`, clock standing,
each tick sleeps 62 ms × 100 / speed of real time, then steps the clock 63 ms; INSTANT counts as 400 %; music-fix's
pace off). Meetings call the original. Rig :77: 874 ms at NORMAL (the user's own log had 853..884 ms gaps there),
2..131 ms at INSTANT over seven fights (the length differs per encounter `[?]`, perhaps the monsters' starting distance; not traced); burst screenshots at INSTANT show the worms growing as before.
The first three per run are logged (`encounter opening animation N ms`).

## The colour flash of Blinding Flash and Solar Flare (s127, 2.139)

- **What it is.** The spell visual 0x5BC530 looks its spell up in SPELANIM.DBS (5-byte rows: sound, flags, graphic, two colour or side
  letters; the row is the spell record's byte +0xB). Flag bit 3 (`case 3`) calls 0x5BC210 → **0x5BC250** (thiscall, the colour, `ret 4`,
  prologue `55 8B EC 51 C7 45 FC CC CC CC CC`): fills the view with the colour, dissolves to it, draws the scene and dissolves back. The
  dissolve 0x58B9C0 is at most 32 steps of 41 ms, each a spin on the clock 0x60D770, so two take up to 2.6 s. Neither the
  animation wait nor the redraw tick is involved, so the mod's stepping never reached it. Only row 28 has the flag: Blinding Flash (12)
  and Solar Flare (134). Glowmoths cast the first. The other caller of 0x5BC210 is the move routine 0x57C620 (0x583113); exploring,
  it keeps the game's pace, unless a trap or cast outside a fight is running, whose rule then applies to it too.
- **The mod** hooks 0x5BC250 with the shake's rule (`effect_pct`): left out in an instant round, trap or cast and with the hold key down;
  otherwise the clock runs at the speed inside it. `skip_spell_animations` doesn't cover it (it skips the sprite only).
- **Other clock waits a round can reach** (call graph from 0x5CCDF0 over direct calls): message pause, animation wait, tick and shake are
  covered; the rest belong to text pages, teleports and new encounters, not to an attack or an ordinary cast.
- **Rig (s127), monsters forced to cast spell 12 by `sround.sh`:** 3.17.2 at INSTANT, six worms: a round of 6696 ms (103 ms the round without
  a cast). New at INSTANT, one flower: 47, 39 and 41 ms, one flash left out in each, the view intact. New at FASTEST, six worms: 343 to
  367 ms a flash.
- **Rig, real glowmoths choosing their own spells** (recipe in 2.139), three at INSTANT with `skip_spell_animations` on: 3.17.2 rounds of 2334,
  1223 and 1162 ms; new 87, 117 and 77 ms, a flash left out in the first and third. New at NORMAL 1088 and 1107 ms a flash, at FAST 724 ms.
- **Windows 11 (u1, exe at 0xA0000):** the party casting Blinding Flash in a real fight, 39 casts in five rounds of 50 to 174 ms, flashes left out.

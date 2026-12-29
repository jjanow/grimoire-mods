# Test rig (s1 scratch versions)

Saved as used in s1 to trace the music stall. The shell scripts read the scratch folder from `GRIM_TEST_DIR`
(holding `game/`, a copy of the install; `compat/`, an empty compat-data folder; `tools/`, these scripts). Still
rough; tidy before wider use.

- `kwin.sh N` — headless `kwin_wayland --virtual` in its own `dbus-run-session` with a private `XDG_RUNTIME_DIR`,
  with a bus that has no activatable services (KDE's portal and ksecretd crash-loop there otherwise), then `Xwayland :N -geometry 3440x1440` on its socket (kwin's own Xwayland does not come up) and `metacity`. PIDs in
  `$GRIM_TEST_DIR/{kwin,xwl,metacity}-N.pid`; teardown order in the script.
- Keep `GRIM_TEST_DIR` short (e.g. a symlink in /tmp): the Wayland socket path under it must stay below 108 bytes,
  or kwin and Xwayland fail to start (s5, from a worktree path).
- `teardown.sh N` — stops what `kwin.sh N` started, by PID (metacity, Xwayland, kwin, the private bus and whatever
  still holds its runtime dir). Stop the game and its wineserver first.
- `run.sh N SECS LABEL [ENV=...]` — scratch game copy on its own Xvfb under Proton Hotfix (no 1024x768 mode there).
- `run_on.sh N SECS LABEL [ENV=...]` — same on an existing display (the Xwayland above).
  `GRIM_PLAINWINE=1` starts it with Proton's `wine` directly, without `steam.exe` (whose game gets `LC_ALL=C`);
  `GRIM_CMD` replaces the command line (s53).
- `nbkeys.sh N LAYOUT LABEL KEYS...` — the notebook's keyboard-layout check (s53, `docs/re/notebook.md`): layout,
  launch with `GRIM_NOTEBOOK_KEYLOG=1`, Quick Start, keys by X keycode, then the open key, key codes and typed
  characters from the loader log. `notepad.sh N proton|wine LAYOUT LABEL KEYS...` — the same keys in Wine's
  32-bit notepad, as the control. `xk.py` — XKB group lock/read and raw XTEST keys (xdotool resets the group).
- `glide.py DISPLAY ax ay bx by HZ SECS` — XTEST pointer glide at a set rate.
- `track2.py DISPLAY 0 0 0 0 0 mask`, then `track2.py DISPLAY HZ ax ay bx by` — glide and track the game's yellow cursor.
- `flood.py DISPLAY HZ SECS` — raw motion flood.
- `gclick.sh N X Y [BUTTON] [PAUSE]` — a held click at game pixels, calibrated s10 (image at 1.334x from
  (1037,206), cursor +446,+149). Screenshot of the game image: `import -window root -crop 1366x1025+1037+206
  -resize 1024x768!`. The older `click.sh` offsets no longer match the rig (s10).
- `click.sh N X Y [PAUSE]` — a held (0.12 s) left click at game-image coordinates (screenshot crop
  `1300x980+1070+229`), corrected for the rig's cursor offset. Instant `xdotool click`s are often missed.
- `route.sh N LABEL FPS` — scripted run with music-fix's pace at FPS and per-site pump stats: menu, Quick Start,
  messages, walking; used for the pace on/off comparison (s6). Combat comes from random encounters; at the orders
  screen, click a character's round action icon, then an option that lights up under the pointer.
- `prof.sh N LABEL [SECS] [TOML]` — launch, Quick Start, the opening messages (fit-screen calibration, s47),
  then the game's CPU % standing still (`IDLE` s, default 10), `perf record` (sudo) for SECS while walking two
  steps forward and two back from the start square (real steps), and the CPU % with the move keys held (`HOLD`
  rounds). Prints the party's square and play mode at the end: mode 2 means a random encounter spoilt the run
  (discard it). TOML is appended to the settings (music-fix at 60 plus other mods' tables); `PERF_ARGS` adds
  perf flags. Output in `runs/LABEL/`: `perf.txt` (flat "ip dso" lines), `loader.log` (the run's whole log),
  `end.png`. Exe addresses show as `[JIT]` (s8, `docs/findings/frame-cost.md`, "CPU trim" there for s47). Stops
  only its own game (`WINEPREFIX`; `GRIM_PID` overrides) and that prefix's wine helpers.
- `key.sh KEY [PAUSE]` — a held key press on the game window (display `GRIM_DISPLAY`, default 41).
- `shot.sh OUT.png` — the game image as 1024x768 (same calibration as `gclick.sh`). Click targets for the
  exploring screen (icons, portraits, action icon) are listed in `docs/re/escape-back.md` (s11).
- **fit-screen (s16) changes the calibration.** With it on (the default), the game opens a 3440×1440 window and
  the picture is 1920×1440 at screen x 760 (1.875×) with no cursor offset: game pixel (gx, gy) is screen
  (760 + 1.875·gx, 1.875·gy), e.g. QUICK START at (940, 668). `gclick.sh`, `click.sh`, `shot.sh` and `route.sh`
  assume the old emulated-mode picture (1.25× at 1070,229). In s47 (Proton Hotfix 11) the emulated mode with
  fit-screen off showed the same 1.875× picture at x 760 as fit-screen does, so those old offsets no longer
  match either way. With fit-screen off the launch on this rig took ~84 s to the menu in s16 (v1.0.0's DLL the
  same), with it on ~9 s (~5 s in s47).
- Windowed mode: byte 4 of the scratch `game/game.cfg` is FULLSCREEN (`printf '\x00' | dd of=game/game.cfg bs=1
  seek=4 conv=notrunc`; `\x01` back).
- `menutime.sh N LABEL` — launch and wall seconds to "Main Menu Display" (`KEEP=1` leaves the game running).
- `minrestore.sh N OUT.png` — minimise and restore the game window, then a 25 % screenshot (the Alt-Tab check).
- `walkcpu.sh N SECS` — Enter a few times, hold Up, the game's CPU % meanwhile (held Up keeps the game in its
  step-frame wait loops: ~100 % of a core without cpu-trim's `sleep_waits`, s47). Measures this copy's game only.
- `loadprof.sh N LABEL [SECS]` — launch, then `perf record` (sudo) on the game for SECS (default 3) from
  "Creating lookup array" on; `loadprof.py ALL.S runs/LABEL/perf.txt` buckets the samples by exe function (ALL.S:
  `objdump -d -M intel` of the exe). `lookup_sum.py PID` (sudo) hashes the startup text lookup tables at the
  menu (s22, `docs/findings/startup.md`). `menutime.sh` and `loadprof.sh` stop only their own copy's game (matched
  by `WINEPREFIX`: Proton rewrites `STEAM_COMPAT_DATA_PATH`) and then its wine helpers with `wineserver -k`;
  killing the wineserver itself orphans them, and they keep their X connections until the display refuses
  clients ("Maximum number of clients reached").
- `qsmsg.sh N LABEL` — launch, Quick Start (fit-screen calibration), screenshots of the first message pages.

## fit-screen calibration scripts (s17)

For the default settings (fit-screen on, 3440×1440 rig, picture at x 760, 1.875×; display :41). Notes and the
item test recipe: `docs/re/items.md`; combat: `docs/re/combat-timing.md`.

- `qstart.sh N SECS LABEL` — launch (the game is killed after SECS), wait for the main menu, Quick Start. Then
  `keys.sh Return` ×8 clears the opening messages.
- `look.sh OUT.png [--region NAME|X,Y,W,H] [--ref FULL.png] [--save-full FULL.png] [--scale S]` — fewer image
  tokens: only a region (names in its header), or only what changed against a reference (`same` writes nothing).
  Uses `look` from agent-efficiency (on PATH) with the fit-screen calibration.
- (display `GRIM_DISPLAY`, default 41) `fsclick.sh GX GY [BUTTON]` — held click at game pixel (GX, GY); `fsshot.sh OUT.png` — the picture at 1024×768;
  `keys.sh KEY...` — held key presses. F keys sent this way do not reach the game (s53): use raw keycodes,
  `DISPLAY=:N python3 tools/xk.py k 75` (F9; F1..F8 = 67..74, Escape 9).
- `console.sh "TEXT"` — the developer console (backquote), TEXT typed key by key (fast typing drops keys).
  Cheats need `SUPACHEETA` first in each run.
- `mem.py PID CMD` (sudo) — read and write the running game's party items (`slots`, `set SLOT HEX16`), known item
  types (`typebit ID`) and play mode (`mode`, 2 = combat).
- `fight.sh LABEL` (`GRIM_PID` picks the game when several run; `orders.sh` doesn't answer the target list an encounter with two groups opens, e.g. two groups of hummingbirds: BATTLE then stays disabled and the round never starts, s22) — walk (Up, Left) until a random encounter, give every character its first attack
  (`orders.sh`), then click BATTLE and time each round (`round.py`) until the fight ends. Needs sudo for `mem.py`.
- `casttrain.py PID DISPLAY LOADER_LOG [key=value...]` (sudo) — casts one spell over and over, exploring or in a fight, and
  counts how often the casting skill trains. Keys: secs, int, base, spell, power, classes, skills, base2, points, rounds
  (rounds = fight mode, needs `GRIM_TEST_DIR`).
- `kt.sh KEY...` (sudo for `world.py`) — for each key: the party's position and facing, a held press, the
  position after; the key-map check (s20, `docs/re/key-map.md`).
- `world.py PID CMD` (sudo, read-only) — NPC records, a shop NPC's live stock, the cells of an area and the
  party's position, for finding a shop to warp to (`WARP x y` in the console; `docs/re/items.md`, s18).
- `shop.py PID CMD` (sudo, writes) — party gold (`gold [N]`), known item types (`known`, `learn ID...`) and NPC
  flag bits (`npcflag N BIT 0|1`). Shop check (s19): set `[selftest] enabled = true` and `shop_npc = 4` in the
  scratch settings, `qstart.sh`, `keys.sh Return` ×8, `shop.py PID gold 50000`, then hold Ctrl and click Agatha's
  action icon (`xdotool keydown ctrl`, click at game 170,231, `keyup ctrl`): the shop list is at game 370,540
  (first item, 45 px a row), BUY ITEM 652,645, IDENTIFY 652,685, EXIT BUY 652,723.
- TAKE/LEAVE check (s53, `docs/re/critical-items.md`): `[selftest] enabled = true`, `leave_test = true`; the
  CRITICAL ITEM LOCK from `game.cfg` byte 0x24 (0 ALWAYS, 1 NONE, 2 ADAPTIVE). `qstart.sh`, `keys.sh Return` ×8,
  hold Ctrl+Shift and click Flint's action icon (game 165,45): party slot 0 (the Quick Start owl) is handed over
  into the window with LEAVE live. The owl at game 360,530, TAKE ITEM 652,645, LEAVE ITEM 652,685; the refusal
  text in the box at 553..753,600..624; the floor button 760,512, bar cell 0 342,515.
- Level-up check (s54, `docs/re/skills.md` "Skill points kept"): `[selftest] enabled = true`, `levelup_test =
  true`; `qstart.sh`, `keys.sh Return` ×8, hold Shift (`xdotool keydown shift`) and click a character's action icon
  (Zoltan, a wizard: game 850,45): its experience goes to Next Level and the level-up runs. CONTINUE at game
  870,678 ends each phase (Escape and right-click don't, in level-up mode); in SCRIBE a spell row (570,250), SCRIBE
  575,563, CANCEL 698,563 (ends the level-up). Skill + arrows at x 700 (rows 20 px from y 168); the portrait's
  up/down arrows 232,78 / 232,200 switch character. Pools: read the record ([0x6C34B0] + i × 0x43C, +0x414..+0x41C,
  +0x3F8) with a /proc/PID/mem reader (sudo) on this copy's game PID (match `WINEPREFIX`, other lanes run games).

## s23 additions (audio, mouse)

- `GRIM_PROTON` (run_on.sh, stopgame.sh): the Proton folder to run under (default Proton Hotfix). Give each Proton
  its own scratch compat folder (another `GRIM_TEST_DIR` whose `game` and `tools` link to the first).
- `menu.sh N SECS LABEL` — launch (fit-screen calibration), wait for the main menu, activate the window.
- `stopgame.sh` — stop this copy's game and its Wine helpers (`wineserver -k` of `GRIM_PROTON`).
- `mlag.py DISPLAY HZ SECS` — XTEST motion at HZ for SECS, then how many pixels change between screenshots after
  the pointer stops (a cursor still moving = queued moves). HZ 0: watch only. XTEST never builds a queue here:
  Wine merges pointer motion before the window procedure (docs/re/mouse.md).
- `postflood.c` (`i686-w64-mingw32-gcc -O2 -o postflood.exe postflood.c -lm`; run with the prefix's own
  `files/bin/wine`): posts N `WM_MOUSEMOVE` straight to the game's threads, as the window procedure does with a
  fast mouse on Windows. With game-fixes `mouse_moves` the loader log counts the merged moves.
- `musiccheck.sh N LABEL` — main menu, 15 s recorded from the null sink, RMS and peak (silence = no music).

## s31 additions (party orders)

- `records.py dump PID OUT` (sudo), `records.py diff A B`, `records.py show A` — dump the eight character records,
  diff two dumps byte by byte (what an order wrote), show the order fields. The s31 recipe: dump, give one order
  (click, list, pick), dump again, diff (docs/re/orders.md "Built").
- party-orders gives every character an order from a script, with no attack list to answer: `keys.sh p`, click
  EVERYONE FIGHTS (game 513,493 with eight characters), `keys.sh Escape`, BATTLE (395,597). A meeting with an NPC
  (play mode 3, e.g. Little Rosy) stops a walking script; the combat object's group count is at [0x6C36B8] +0x27A.

## s36 additions (bug checks)

- `m.py PID CMD` (sudo) — raw reads and writes in the running game: `rd ADDR LEN`, `w32/w16/w8 ADDR VAL`,
  `i32/i16 ADDR`, `P` (party base `[0x6C34B0]`); ADDR may use `P`, e.g. `P+2*0x43C+0x18` (character 2's flags).
- `cast.sh PID CHAR SPELL POWER LABEL` — in a fight's orders screen, writes a SPELL order (spell id, power) for
  party slot CHAR (others DEFEND), clicks BATTLE and screenshots the round (`runs/LABEL-n.png`). Party records
  change order during combat (initiative): find a character by name. How the Hold, Ventriloquism and Aquagenesis
  fixes were checked (s36; spell ids in docs/re/spell-scripts.md).
- `orders2.sh` — like `orders.sh`, but also answers the target list of a two-group encounter (clicks its first
  entry). Combatant records: `[[0x6C36B8] + 0x4DD] + 13·i` points at each (44 slots, party and monsters, the
  0x43C record layout; HP at +0x4B/+0x4F).
- Item bar position: `P+0x4C12` (first cell shown, 0..99); the double-right arrow is at game (712, 515).

## s38 additions (locks, spell script variables)

- `locks.py PID [trapped]` (sudo, read-only) — the loaded map's lock records (level, trap tag, key, vault flag) and
  the kind-9 event records each trap fires; `trapped` lists only trapped locks (the trap_disarm check: WARP to a
  vault, turn to face it, PICK LOCK from a character's action icon).
- `mon.py PID list|set SLOT OFF VAL|vars` (sudo) — combatants' IQ, Mental and Cold resistance, Fear and Confusion;
  write a byte into one; `vars` = the last spell script run's variables (RES, RESFIX, ...), read right after a cast.

## s40 additions (summon checks)

- `cast.sh` pitfalls: give every character an order first (`orders.sh`, or `orders2.sh` once the fight has more
  than one group), or BATTLE stays disabled; the caster needs the spell known (character +0x35D bitset) and enough
  Magic (condition 4: current +0x6C, max +0x70; Quick Start Zoltan has 7, a power-3 Summon Undead costs 36), else
  the order is dropped without a message; look the caster's slot up by name each round (records reorder).
- Monsters disable a lone caster quickly (sleep, stun, death): for repeated casts in one fight, hold the monsters
  each round (Sleep, condition 8, and Paralyzation, 22: word at record +0x40 + 0xB·n, record pointers in the
  combatant table, see `mon.py`) and refill the party. The combat object's monster groups +0x27A, monsters +0x26A,
  cap +0x266, summoned allies +0x276 (docs/re/spell-scripts.md, SUMMON).

## s42 additions (METABOL)

- `delays.py PID OUT.json` (sudo, read-only) — the party's 30 step delays and counters (+0x46/+0x47 + 0xB·n),
  race, class, CON; finds METABOL.DBS in the game's memory (by two known cells) and recomputes 0x496F60's
  delays with 45- and 44-byte rows; prints per member whether the live delays match either. The `metabol_rows`
  check (s42): Quick Start on the old and new DLL, then a save made on the old one loaded on the new one.
- Saving and loading on the rig (fit-screen): Escape, SAVE & RESUME (game 512,318; s123, the menu has a LOAD GAME row at 512,402 since s108), a slot (230,170), type a
  comment, OK (305,407): `game/001.SVG`. QUIT W/O SAVE (512,443), then "YES, ABANDON GAME & RETURN TO MENU"
  (512,341; s66: the dialog has four rows, YES at 512,362 hits nothing), LOAD GAME (97,476), click the slot twice
  (the first click lands while the screen opens).

## s42 additions (monster spells)

- `mist.py PID list|invis VAL|force SPELLGRP_FILE [SPELL [TAG]]|unforce` (sudo; SPELL and its cast verb TAG, s45) — combatants' side, group, Invisibility and
  Magic; set the party's Invisibility; make every monster in the fight cast Revealer Mist (90): its SPELLGRP row (found in
  memory by the decoded SPELLGRP.DBS, `tools/re/rsf.py` `Pack.entry`) gets that spell in category 7, and the action
  choice 0x5C7EC0 is patched to return 11 (bytes checked; `unforce` restores). Edit the row's spell byte in
  memory to switch spells (`force` finds the table only while it is unchanged).
- `mistround.sh PID LABEL` (`NOFORCE=1` after the first round) — all DEFEND, Invisibility 50, monsters' Magic and
  its maximum 999, BATTLE, frames, combatants before and after, the script variables and the new loader lines.
  Monsters pick their order for the next round during a round: the first forced round still runs the old order.
- `counter.py PID setup|show` (sudo) — counter-spell check: the combat object's ring of the party's casts (+0x206)
  gets Invisibility and Silence, monsters Magic 999/999, the action choice 0x5C7EC0 returns 15 (bytes checked);
  `show` prints the ring, the 0x5BAD81 bytes and each monster's chosen spell. `counterrounds.sh PID N LABEL`: N
  rounds of all-DEFEND and `show` after each. `mist.py force15` does the same with a forced SPELLGRP row.

## s45 additions (terrain spells, monster cast verbs)

- `terrain_survey.py GAME_DIR` — environment 0..3 (no floor, ground, water, hazard floor) per cell with an area,
  per area (docs/re/spell-window.md, "Environment"). Prints only.
- `tofight.sh PID` (`GRIM_DISPLAY`) — clear the Quick Start messages, walk until an encounter, print the combat
  object's SPELLGRP table address (`runs/sgbase`) and the monsters.
- `sround.sh PID LABEL SPELL TAG` (`NOFORCE=1` after the first) — first attacks then all HIDE, monsters forced to
  cast SPELL with cast verb TAG (`mist.py force`), Magic 999, BATTLE, frames, combatants and the new log lines.
  The first forced round still runs the old order.
- `setrow.py PID BASE SPELL TAG ID...` — once `mist.py force` has changed the table (it then no longer finds it),
  write rows directly at BASE (`runs/sgbase`). The environment byte is `P+0xA39F` (`m.py w8`).

## s52 additions (NPC stats)

- `npcstat.py PID [N...]` (sudo, read-only) — DIFFICULTY LEVEL and NPC N's flags (bit 30 in the party, bit 31
  away), live stats and join marker +0xA3; without N every NPC with a type. `npcexp.py GAME N:TYPE...` — the stats
  game-fixes `npc_difficulty` gives NPC N at levels 0..4 (MONSTERS.DBS ranges, the mod's roll). A real recruit
  from Quick Start: Kroondergraf (NPC 51), recipe in docs/re/difficulty.md "Rig (s52)"; party records are at
  `[0x6C34B0]` + i × 0x43C (`m.py rd`; byte +0x3F7 the joined NPC's number). With other lanes' games running, `pgrep -x Grimoire.exe` lists
  theirs too: pass your own PID (the one `qstart.sh` prints).

## s55 additions (armour overflow, B17)

- `monarmour.py PID find|patch GAME_DIR` / `monarmour.py PID nac` (sudo) — the decoded `MONSTERS.DBS` in the
  running game; `patch` gives every monster body-part armour summing to 170, so the next encounter's monsters
  show the NAC byte overflow (fix off −86, `armour_overflow` on 127); `nac` prints every combatant's five armour
  bytes, TAC and MTHAC. Recipe: `qstart.sh`, `patch`, `tofight.sh PID`, `nac`. Bless on a party member: order
  type 3 with +0x39D = party index + 1 (target kind 1), then `cast.sh PID CHAR 11 7 LABEL`.

## s56 additions: jump-to-screen starts (2.39)

**Rig memory habits (s71, with the cap of three rigs):** a rig costs about 2 GB fresh and grew to 5–6 GB in a
long run (the game process to 3.7 GB, ~2 GB of full-size screenshots in the RAM-backed /tmp). So: save crops
of the part that matters (or small `-resize` copies) rather than full frames, delete each screenshot once it has
been read, and restart the rig from its spot (`rigstop.sh N`, then `rigstart.sh N SPOT`, 20–40 s) after about
30 minutes of play or when the game's RSS passes ~2 GB (`ps -o rss= -p PID`). Lane briefs repeat these habits.

Name a spot in a lane brief instead of describing the route. Built from Quick Start, the selftest mod and the
console, so there are no saves to keep.

- `rigstart.sh N SPOT [mod.key=value ...]` (`GRIM_TEST_DIR`, a short `/tmp` symlink to the lane's folder
  `/tmp/grimoire-<session>-<lane>/`; `eval "$(tools/test/rigdir.sh s61 frame)"` makes both, and
  `rigstop.sh N --clean` removes them when the lane is done): on first use it copies the install's game files
  (never its `mods` folder) into `game/` with its own `compat/` prefix. It then copies in the DLL (`GRIM_DLL`,
  default: the repo's i686 release build), writes the settings (the manager's `default-config`, selftest on,
  the spot's settings, then the arguments, e.g. `game-fixes.unlimited_bonus_rolls=true`; `rigset.py` edits the
  tables), starts `kwin.sh N` unless this folder's display :N is already up (it refuses a display someone else
  holds), launches, and goes to SPOT. It finds its game by this copy's `WINEPREFIX`, never a bare `pgrep`.
  Output: one line `RIG display=:N game=PID kwin=… xwl=… metacity=… sink=grim_rigN spot=… shot=…`, also in
  `rig-N.env`, plus a screenshot `runs/rig-N-SPOT.png`. About 20 to 40 s for each spot. Checked s56:
  - `menu`: the main menu (QUICK START game 96,356, LIBRARY 97,436, LOAD GAME 97,476).
  - `explore`: Quick Start with the opening messages cleared (Briarpatch Woods).
  - `creation`: LIBRARY, then CREATE (game 768,104): the CHOOSE RACE box, creation's first step (0x4EB450).
  - `fight`: selftest `encounter_every_step` (the random-encounter roll 0x587F30 with its step counter and chance
    tests nopped), Up/Left until play mode 2: the orders screen. When the fight ends, the next step starts the
    next one (s56: two hummingbirds, won in 5 rounds with `rigwin.sh`, then a ?FLOWER? one step on).
  - `tabernacle`: `SUPACHEETA`, `WARP 18 132`, turn east, one step: the doorway (19,132) takes the party into the
    Tabernacle of Music at (2,90) facing east, title cleared. A warp straight onto (19,132) stays in Raven Wildes
    (WARP fires no cell events). Its exit, the B20 spot, is (1,90).
  - `shop`: selftest `shop_npc = 4`, Ctrl + click on Agatha's action icon: the Crusade Temple Library's BUY list.
  - `levelup`: selftest `levelup_test`, Shift + click on Zoltan's action icon: the review screen in level-up mode
    ("ZOLTAN GAINS A LEVEL!").
- `rigwin.sh N [ROUNDS]` — at an orders screen: party-orders EVERYONE FIGHTS and BATTLE, round by round until
  the fight ends (sudo, for `mem.py`).
- `rigstop.sh N` — stops this copy's game and its Wine helpers, the display (`teardown.sh`), and the sink.
  The scratch folder stays; remove it by its literal path once the lane is merged.

## s63 additions (instant combat)

- `fcrounds.sh LABEL [MAXROUNDS]` (`GRIM_TEST_DIR`, `GRIM_DISPLAY`; after `rigstart.sh N fight`) — plays the fight
  out: every character its first attack and first target (`orders2.sh`), BATTLE, then waits for fast-combat's
  "round played out in N ms" loader line (it needs fast-combat on); a screenshot per round, the "victory notices
  done" line, and the count of "WaitActiveAnimation Timed out!" lines in grimoire.log. Encounters the first
  attacks can't win (bugs out of reach) run to MAXROUNDS; start again for another encounter.
- `GRIM_RIG_SIZE=1920x1080` (kwin.sh, fsclick.sh, fsshot.sh) runs the rig at that size (side panels at 240 px).

## s66 additions (NPCs keep what they learned, 2.53)

- `npcroster.py PID` (sudo, read-only) — party records (name, flags, NPC number, class, spell set, experience,
  skill 20), the roster of dismissed characters (world +0x21E; the +0x41E string tells a created character's
  "GRIMOIRE 1.0" from game-fixes' "grimoire-mods NPC" stash) and the tomb cells (0xA1 free, 0xA2 holding a slot).
- `npckeep.sh PID first|dismiss|again` (after `rigstart.sh N explore`) — Kroondergraf recruited (Lucia removed),
  a spell, a skill, an attribute and experience poked into his record, DISMISS FOREVER, then met and recruited
  again (a full party: answer REMOVE WHO yourself, Lucia at 958,640, DISMISS 512,362, TAKE ALL ITEMS 652,723).
- The tombs: 8 bull tombs in the Shrine of the Raptor at cells (19..21, 0..2). `WARP 19 1`, face north, step onto
  (19, 0) and click the remains in the alcove (game 512,240): the character sheet with "ADD TO PARTY", ACCEPT
  (388,595).

## s70 additions (rig checks, lane r2)

- **Click slots need a real step:** a console `WARP` does not refill the wall and floor click slots (0x58A0A0), so
  a fountain, button or niche ignores clicks until the party steps onto the cell (or off and back on). Face the
  object while stepping in.
- **Dismiss messages with a click on the message area** (game 512,700), not Return: after a portrait or icon
  click, Return activates the focused element (a portrait opens the review, then the portrait picker). A pending
  message also swallows console keys, and typed letters then move the party (`a`, `w`, `d` are moves).
- **Equipment:** an item on the pointer goes onto a worn slot through the hand slot in the side panel (Flint
  127,127 → his equipment screen; feet slot at 302,398); dropping it on the review screen's body lost it.
- **Hit points live** at character +0x4B (word); combatants: `[[0x6C36B8] + 0x4DD] + 13·i`, HP dword +0x4B and
  max +0x4F, group count `[0x6C36B8] + 0x27A`. Writing a word at +0x4D (inside the dword) was followed by a
  silent exit of the game a few rounds later: write both dwords.
- **Spells for any caster:** console MERLIN (after SUPACHEETA) teaches every spell; cast from the action icon's
  right-click list, SPELL, school icon, scroll the list, power die, CAST.
- **Skills:** slot n at +0x209 + 4n (`@SKILLS` order, Robbery 36); poking only the base byte to 100 did not lift
  STEAL's odds (W12): the +3 flag byte was 0 (see r5 below).

## s70 additions (rig checks, lane r3)

- **Meetings and shops:** step onto the shopkeeper's cell (Chiang (6, 77), Diabla (16, 75) in the Carnivale
  Bazaar), click the message area until the meeting shows, then right-click the action icon: BUY (game 143,53),
  SELL (143,71); in SELL pick the item on the bar, then click the action icon: "X OFFERS N GOLD?", ACCEPT at
  512,362. Leave with the meeting's exit (632,597). `shop.py PID gold N` sets the purse.
- **Benches:** SETCRAFT records are click tags: after a real step, click the bench picture in the view (forge
  and shrine font mid-view, hearth and alchemy table on the faced wall); the workshop (backpack icon 750,655) then
  lights the bench's crafts (FORGE 708,95, SHARPEN 708,210, POISON 708,320, ENCHANT 708,440). Craft bits: poke
  character +0x1B (the CRAFTS cheat did not set them).
- **Ladders and hatches** (floor objects with MOVEXY): stand on the cell and click the ladder top at the bottom
  edge of the view (game ~510,425).
- **Start places:** main menu SETTINGS, GAME START (347,196) cycles THE SHRINE, WILDERNESS, EERIE WASTES,
  IMPRISONED, SANCTUARY; ACCEPT 322,695. A Library party (LIBRARY, ASSEMBLE PARTY 768,321, ADD TO PARTY 768,108,
  a slot, EXIT, EXIT) then starts there.
- **Teleport can end the run** ("TELEPORTED INTO SOLID ROCK"); after a game over the game returns to the main menu.
- **Key presses sent from a Python walker** (subprocess xdotool) were often ignored or applied late on this rig,
  while `keys.sh` from bash worked; drive walks from bash (one `keys.sh` per move, `world.py pos` after each).
- A fight's level-ups open the review screen per character: CONTINUE 870,678, CANCEL in SCRIBE 698,563.

## s70 additions (rig checks, lane r4)

- **Items into a slot:** `mem.py PID set SLOT HEX16` writes the 8 bytes raw: id (LE word), charges, quantity, then
  the flags bytes as stored (an identified item: `00000003`, e.g. `9b02000100000003` for item 667). The bar shows
  it after a click on its cell, which also puts it on the pointer; click the object (pedestal) or the NPC's
  picture in a meeting with it held.
- **Meeting a roaming NPC:** clear its away bit (`shop.py PID npcflag N 31 0`), then step onto one of its area's
  spot cells (map +0xFD2, one bit per cell y·180 + x, LSB first). NPC feelings live in its 0x94 record (world
  +0x222 table): Amity +0x2C + party, Enmity +0x3C + party (party 1 = the player); Enmity 10 opens the meeting
  angry with a BATTLE button. Countdown word +0x5C (period +0x5E): poke it to 1 and turn once to run its tick.
- **Fights the Quick Start party can't win:** ZEUS (999 HP) and the monsters' HP dword (+0x4B in the combatant
  record, `mist.py list` gives the addresses) set to 1 before `rigwin.sh`; some monsters (Bandersnatch,
  Salamander in Zandrithar) take no damage from that party at all and the fight never ends: restart from a save.
- **Fewer random fights:** `m.py PID w8 0x5880dd 0xeb` (the chance test's `jg` → `jmp`, scratch memory only) did
  not stop the fight on Zandrithar's (69, 149): something else starts that one `[?]`.

## s70 additions (rig checks, lane r5)

- **Skills by poke need the flag byte:** skill n's +3 byte (category bits 0..1) must be non-zero, or 0x5F0020
  returns 0 whatever the base; Robbery was set with bytes `100 100 0 2` (base, item bonus, temporary, flags) at
  character +0x209 + 4·36 (W12: STEAL then passed at once).
- **Item on the pointer onto a wall object:** a wall object with no action of its own (e.g. the Raptor alcove,
  tag 87) runs `{9, tag}` when clicked with the item held; slide into the cell already facing it (Z / X) for the
  real step.
- **Talking:** TALK opens a text box under the mood bar; type with `keys.sh` (letters, `space`), Return sends it,
  Escape closes it. An NPC whose `OnTalk` returns true (Morraha before she is fed) never opens it.
- **Reading items:** LOOK with a book or note on the pointer opens its ID.TXT page (Blacky's Diary); USE says
  "NOTHING HAPPENS".
- **Combat hit points** of combatants are words at record +0x4B (current) and +0x4F (max); the fight's group count
  is `[0x6C36B8] + 0x27A`, monsters +0x26A, monster cap +0x266.
- **Casting from explore:** right-click the action icon, SPELL (143,89), school icon (row y 280: FIRE 286 ... PSYCH
  530, ASTRA 572, NECRO 654, ARCAN 696), list scroll-down arrow (742,242), list rows from y 91 in steps of 20, power
  die n at x 452 + 47·(n−1), y 340, CAST (573,404); a "WHO?" pointer then wants a portrait click.
- **Encounter every step** (fight spot) also fires on a click in the lower view that moves the party: keep clicks
  to the message area (512,700) between fights.

## s81 additions (parries and SHIELD guards)

- **A foe that parries:** Deflection bytes `100 100 0 2` at its record +0x209 + 4·14 and an item in its right hand
  (+0x325, 8 bytes; item 811 is fragile with SAVE 10, so Iajitsu shatters it). A foe whose weapon was shattered or
  wiped takes order 16 and never strikes again: start a new fight (`rigstart.sh`) for the next check.
- **A guard taking blows:** give orders first (EVERYONE FIGHTS), then write the guard's SHIELD order and the target's
  +0x3BD as in `shield.sh`. Put the target in the front rank (+0x31 = 1) and the guard in the back (4), and write the
  foes' +0x39D = the target's id. Leave the target on FIGHT: a HIDE order makes it an invalid target and the round
  ends with no blow. Speed and Agility 1 on the guard lets blows past the dodge to the parry.
- `training.combat_log=true training.debug_log=true` on `rigstart.sh` logs each event and the points it gave.
- At COMBAT SPEED instant a round takes 10 to 30 ms: 1.5 s after BATTLE is enough, no need for `rigwin.sh`'s 10 s.

## s114 additions (moved exe, native Windows)

- `GRIM_REBASE=HEX rigstart.sh ...` rebases the copy's exe to that address (`rebase_exe.py EXE BASE`), so Wine
  loads it away from 0x400000 as Windows may (issue 4: a patch wrote an unmoved address into the moved code). The
  build check takes the copy back to 0x400000 before hashing; unset, the copy goes back to 0x400000.
  `GRIM_REBASE=1000000` with every mod on is the check for any patch that touches an address field.
- `win/`: drive the game on a Windows PC over SSH plus RDP. The PC needs OpenSSH (PowerShell shell), the game
  copy in `C:\grim-test\game` (exe, BUNDLE-Z.RSF, game.cfg, fast.qst, `version.dll`, `mods\`) and an account that
  may sign in by RDP. Here `xfreerdp3` (Debian/Ubuntu package `freerdp3-x11`) and `Xvfb`.
  - `winrdp.sh N HOST USER` (password on stdin): Xvfb :N plus an RDP session at 1280x1024, sound off; prints the
    PIDs. The game needs a signed-in desktop, which this gives without the PC's own screen.
  - `winrun.sh SSH_HOST USER`: starts the game in that session (an interactive scheduled task) and prints its PID.
  - `winclick.sh N GX GY`: a click at game coordinates (1024x768 game in the 1280x1024 session: x*1.25,
    y*1.25+32), with small moves first (RDP drops a lone jump-and-click).
  - `winshot.sh SSH_HOST USER OUT.png`: a screenshot taken inside the session (`winshot.ps1`); the RDP view on Xvfb
    stops redrawing, so `import` of display N is not to be trusted.
  - `wincast.py PID BASE OUT [secs] [fight] [spell=N]`: Quick Start, then the party casts, exploring or in a fight, and OUT gets the casts
    paid for and the skills. Copy it over and run it in the RDP session with `pythonw.exe` from an interactive scheduled
    task (`New-ScheduledTaskPrincipal -LogonType Interactive`); over plain SSH its keys reach nothing.
  - `winbuff.py PID BASE OUT`: the buffs mod (V, T, both buttons, the pointer on an icon); OUT gets the party effects after
    each step. Run it like `wincast.py`. It works by window messages, so it needs no focus.
    With `fix` as a fourth argument it checks FIX instead (a hurt, tired party with one healer, wandering monsters at their rarest).
  - `winhidden.py PID BASE OUT [fight]`: the astral-vision and lost-monsters mods (an illusory wall, Megalon, strikes at an invisible foe).
  - `winrdp-stop.sh N XVFB_PID XFREERDP_PID`. Stop the game first (`ssh HOST taskkill /PID P`), then sign the
    session off (`logoff ID`, `query user` for the ID). If the user was signed in before you connected, RDP took over
    their session: use `tsdiscon ID` instead, so their programs stay open.
  - The loader log is `C:\grim-test\game\mods\loader.log` (`scp`).
  - The manager's update and restart (s115, issue 6): start the manager by a double-click in explorer, not from a shell
    or a scheduled task (its own console, closed at start, is what broke the restart). `GRIM_MODS_RELEASE_API` points it at
    a local release JSON and `GRIM_MODS_FAKE_VERSION` makes it think it is older; set both as user environment variables
    and sign in again. Afterwards remove them with `Remove-ItemProperty HKCU:\Environment NAME` and check they are gone.
    Remove the test's manager folders and its `%APPDATA%\grimoire-mods` too, if the test made it.
- Casting fights: the first BATTLE click after writing orders only refreshes the button, click again. Spells 1, 60, 148 and
  182 (Pagan only) never fizzle; spell 121 (Unholy + Pagan) at power 5 fizzles often. Allow 14 rounds or more.

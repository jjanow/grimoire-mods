# The character screen (PLAN 2.84, s91..s93, 2026-12-18; `mods/character`)

The user's design (s88, s91): one tabbed screen of our own around the paperdoll, working without widescreen; the
mock-ups were picked in s91 (all seven tabs, all 100 grid cells at 4:3, roster and item details in the side bars
when there are bars). Copies of the mock-ups are kept locally, not in the repo.

## How it is built

- **Opening.** The setting `key` (default `I`, key-map's Inventory Workshop key; the game itself has no key for it) is taken in the exploring
  pass's key translation (0x4B8730) while `EXPLORE_READY` is 1 and out of combat, as the guide's `G`. The screen
  runs its own `PeekMessageW` loop on the game's thread after the pass. Escape or the key again closes it.
- **Drawing.** Since s100 in the game's own look (section "Game look" below; `look.rs`); without the game's art as before: GDI into a 32-bit 1024×768 section (Georgia for headings, Tahoma for the rest), mapped to the
  frame's own 256-colour palette (nearest entry, cached), then laid over the whole picture on a copy of the frame
  in the `SetDIBitsToDevice` hook, so fit-screen scales it with the picture. The game's pointer sprite is drawn on
  top (guide's `pointer` module). Everything about layout, painting and input is in `ui.rs` and tested on the
  host; `lib.rs` reads the model and carries out the actions.
- **Data.** info's snapshot (`snap::read::snap`: attributes base and current, conditions 1..30, resistances
  0x5F0DC0, skills 0x5F0020, armour, load) and quick-equip's `api` (worn items +0x2DD + 12·place, the party's 100
  items at party +0x48F0, item definitions, the game's item names, its text groups: 4 attributes, 7 races,
  9 places, 0x10 classes, 0x12 conditions, 0x15 resistances, 0x16 skills, 0x21 sex).
- **Moves.** Only through quick-equip's `api::put_on` and `api::take_off_to`, which run the game's equip check
  (0x5F48B0, with game-fixes' two-handed rule), equip (0x5F4A30: curses, the spell an item casts when put on,
  the hands) and take-off (0x5F4C10 / 0x5F4C50), with the game's sounds and its refusal texts (`@GENERAL` 21,
  23, 64; `@GUI` 100). A move inside the party's items is a swap of two store slots. An item being carried
  stays in its slot until it lands, so closing the screen never loses one.
- **Input.** Drag (press on an item, release on a place or cell) or click and click; a right-click puts a
  cell's item on the selected character or takes a worn item off into the first empty cell; Esc lets go of a
  carried item, then closes. Tab / Shift+Tab or Left / Right change tabs; 1..8 select a member.
- **An item already on the game's pointer (2.109, s103).** The game holds an item on the exploring screen's
  pointer (screen +0x28, 8 bytes; put there by 0x56D5E0, taken off by 0x56D630, which restores the normal
  pointer): the bar's and the floor button's pick-up, TAKE, the game's own workshop grid. The screen only knew its
  own carried item, so an item held when it opened could not be put down until it closed. Now `adopt` (lib.rs)
  takes it off the pointer (quick-equip `api::from_pointer`, as a click on an empty bar cell) into the first
  empty page-1 cell, else into the cell the pages make room in (`pages::room` / `send`, as a pickup with page 1
  full), and the screen carries it from there ("Carrying the ...", on the Equipment tab when it opened on one
  without the party's items, which `remember` then keeps; with page 1 full the line names the item that went
  to the pages). Closing the screen with it still carried and untouched (its key, X, the game's
  workshop or review) puts it back on the pointer (`api::to_pointer`) and brings the item that made room back from
  the pages into its cell; let go (Esc, right-click, a tab change) it stays in its cell, as any carried item.
  TAKE carries it out as usual. No room (page 1 holds only quest items, keys and bags, or pages off and full):
  it stays on the pointer and every move (cells, figure, cards, item buttons, crafts, MERGE, SORT, Ctrl+Z, all of
  which may use the game's pointer) answers "Put the ... on the pointer down first"; only closing, selecting a
  character and the marks work. Every way in
  reaches the screen with an item held (I, a portrait, a hand slot, the backpack icon, inventory-switch's Tab
  from the game's workshop); the TAKE/LEAVE window (loot, containers) and the shop's BUY ITEM put items straight
  into the party's slots, never on the pointer, and the open key does nothing while they are up. Rig s103 :132.
- **The game's ways in (s92).** Every keyboard command and click that opens a character screen in the game
  lands on the matching tab:

  | Way in | Game routine | Tab |
  |---|---|---|
  | `I` (the setting `key`) while exploring | (the mod's own key) | Equipment |
  | a hand slot (panel elements 7 / 8 → 0x597840 → 0x594930) | equipment screen 0x5915A0 | Equipment |
  | EQUIP on the action icon, key-map's `action_equip` key | 0x5912B0 → 0x5915A0 | Equipment |
  | Tab or a hand slot in the Inventory Workshop (inventory-switch) | its switch → stand-in | Equipment |
  | a portrait (0x597840 event 0), side-panels' party rows | review screen 0x5939E0 | Stats |
  | the backpack icon, key-map's `inventory` key when not `I`, the panel's small icon (no points owed) | workshop 0x597210 | Workshop (s93) |

  The game's own key layout has no key for any of these (key-map.md); `I`, `action_equip` and `inventory` are
  key-map's. `action_spell` stays the game's CHOOSE SPELL window: it casts, the Spells tab only shows.
  0x5915A0 and 0x5939E0 are both thiscall (the exploring screen object, character), `ret 4`, EDX:EAX return
  (unused by their callers: 0 is returned), prologue `55 8B EC 6A FF 68`, called only through their thunks
  (0x404791, 0x401B36). The review screen 0x5939E0 counts the points owed itself: BONUS +0x414, the pools
  (0x5F4D50: +0x418, +0x41A, +0x41C) and spells to scribe +0x3F8; when any is above 0 the portrait keeps opening
  the game's review screen (the only place to spend them), as the panel's small icon 0x594980 picks the review
  over the workshop through 0x5F4E10. The Stats tab's REVIEW SCREEN button opens the game's any time.
  With inventory-switch on, its chain runs both screens: `set_equip_screen` puts this screen in place of the
  game's equipment screen there, and its WORKSHOP tab hands the switch back (the workshop opens next), so
  Tab goes back and forth without nesting. A screen this mod opens itself (review, workshop) runs past its
  hooks (`BYPASS`). After the screen ran inside a game pass the key byte and mouse event are cleared.
- **Workshop tab (s93).** The workshop's entry 0x597210 (thiscall: the exploring screen, the character to
  select; `ret 4`) is hooked (setting `workshop_screen`): the tab opens instead. Its button THE GAME'S INVENTORY
  WORKSHOP opens the game's own through a one-shot bypass, so inventory-switch's Tab inside it still lands on
  the Equipment tab.
  - **Who and where, as the game decides.** The game's button list 0x61F4C0 offers FORGE at station 1, SHARPEN
    at 1 or 2, POISON at 4 or 2, ENCHANT at 3, each only to a character with its craft bit (record +0x18 bits
    24..27), and MERGE everywhere to a character passing capability 0x1C (0x5F3EC0). The station is
    0x5F7750 on the cell the exploring screen points at (`[screen + 0x4F1]`, flags bits 10..13: 1 forge,
    2 hearth, 3 shrine, 4 alchemy bench or cauldron); 0x597210 passes it to the workshop it builds (constructor
    0x61B9A0, 10th argument → +0x78). So the backpack at a bench gives that bench's crafts; elsewhere only MERGE.
    The tab shows each craft's skill and value against its need (0x61BBE0: Metallurgy 12, Bladesmanship 6,
    Mephistics 8, Litany 16 and Devotion 32), its cost, and why it is dead (the station, the craft bit).
  - **The crafts run through the game.** quick-equip's `craft` module (api `craft`, `merge`) keeps a workshop
    object of its own (0xE0 bytes: +0x70 character, +0x74 the party's items, +0x78 station, +0x80 the picked
    slot, +0x84/+0x88 −1, +0xB4 a stand-in text box, +0xDC the exploring screen) and calls FORGE 0x61C440,
    SHARPEN 0x61C740, POISON 0x61CA40, ENCHANT 0x61CD00 (thiscall, no arguments, `ret`, AL = done) on it; they
    read only those fields. Their refusals (0x61BC60 "[tag] REQUIRES [val] >= [num]", 0x61BED0, 0x61C0E0) go
    to the box through its setter 0x6145C0 (thiscall: box, GString; `ret 4`), then 0x4F9A60 (box +0xDF) and
    the box's vtable +0x10 (draw). The character mod hooks 0x6145C0 and hands calls on the stand-in box to
    quick-equip, which keeps the text (word 1 of the GString is its C string); the box's vtable is no-ops. A
    craft's success says nothing in the game (0x61EB80 only refreshes the grid), so the tab writes "Flint
    worked the Longsword: now sharpened 1." from the copy's levels (bits 11..13, 14..16, 17..19, 23).
  - **MERGE** 0x61D240 (thiscall: workshop, the slot merged into; `ret 4`) takes the other half from the
    exploring screen's pointer item (`[ws + 0xDC] + 0x28`, 0x56D6A0 / 0x56D630). The tab moves the first
    item from its slot onto that pointer, calls MERGE on the second's slot, and puts whatever is left on the
    pointer back into the first slot through 0x56D630 (which restores the normal pointer). Stacks, recipes,
    the roll on the bare skill, game-fixes' `workshop_recipes` and their lines are the game's.
  - **The item panel follows the game's MERGE WITH list** (0x61DB50): nothing for a copy not identified
    (bit 25 clear: text `@GUI` 0x9E), else the partners (definition +0x43..) with skill and value needed,
    never the products; partner names as the game's label gives them (the unidentified form for unknown
    types). The game names a partner by its own identify test (Assaying + the partner's skill + station bonus +
    Identify against the partner's +0x19, local `[ebp-0x105]`); the tab uses the party's known types `[?]`.
    Lit when the character's value reaches the need (the game adds the station bonus 0x61C330 for its colour).
  - Moves on the tab: a craft button arms it (a dead one says why); then a click on an item works it (a drag
    still moves); MERGE takes a click on the first item, then the second (a drag from one onto the other does
    the same; cells that combine with the first are edged gold). Esc or right-click stops the craft first.

## Differences from the mock-ups

- The game has no pack of a character's own: everything carried is in the party's 100 slots, and a character
  has only the ten worn places (Quill, place 10, included). So the PACK strip and the "who carries it" numbers
  of the mock-ups are gone; the figure has a Quill place.

- **Spells tab (s92).** The known-spell set at record +0x35D (ids 1..199), SPELLDAT for school, cost and where
  it casts (bits 0 exploring, 2 combat), the game's school names (text group 0x25), and info's spell-window
  text for this caster (`grim_mod_info::spells::spell`: fizzle per power, save attack, the script's lines).
  Opens on the first school the character knows a spell of. No casting from the tab.
- **Skills tab text:** info's skill panel (`grim_mod_info::skills::describe`).
- **Filters and SORT (s92).** Clothes have kind 0 in their definition, so the groups go by kind and by place:
  weapons (weapon, missile, or worn in Prime), armour (armour, shield, or Head / Arms / Upper / Lower / Feet /
  Alter), magic (magic item, scroll, musical, or Ring / Adorn / Quill), the rest. A filter greys the others in
  place (cells keep their slots). SORT swaps store slots into group, kind, place, name order (`sort_swaps`).
  Replaced in s100 by the category tabs (below); WEARABLE went with them (the default grey already marks what
  the selected character can't wear; 2.95's "usable" filter takes it over).
  The game's workshop has a SORT ORDER of its own (ITEM TYPE); not used here.

## Category tabs (s100, PLAN 2.93)

The user's choice (s99): tabs over the party's items, each a view of the same 100 slots (game +0x48F0); items
keep their slots, nothing new in the save. `mods/character/src/tabs.rs` holds the logic: `category_of(type,
class, place, critical)` (one category per item, from the definition alone, so 2.94's pages and 2.95's filters
use the same function), `counts`, `cells` (the view) and `sort_swaps(store, view)`; `Thing.cat` is set in
lib.rs's `thing()`.

- **Fields.** Item type +6 (`@ITEMTYPE`), item class +7 (`@ITEMCLASSES`, text group 0x11, 63 classes: Sword 1
  .. Device 63), equip location +0xA (10 = the ammunition place, character +0x355), critical = definition word
  +0 bit 0 (184 definitions; the copy's bit 24 is not used, as a container holding a quest item gets it too).
- **The rule (first match):** class Key 41 → KEYS/QUEST; classes Arrow 42, Power Cell 51, Projectile 57,
  Bullet 61 or place 10 → AMMO; Food 5, Drink 6 → FOOD; Potion 19 (the thrown ones too: Stink Bomb, Burning
  Oil) → POTIONS; Scroll 13, Spell Tome 34 or type Scroll 6 → SCROLLS; Carrier 44 (containers) → OTHER; type
  Armor or Shield → ARMOUR; type Weapon, or held in Prime / Alter (wands, staves, instruments, darts, thrown
  stones) → WEAPONS; worn on Head .. Feet, Ring or Adorn (rings, amulets, garlands, worn gems) → ARMOUR; what is
  left: critical → KEYS/QUEST, else OTHER. So a critical sword or amulet stays in its tab. This grouping is our
  own choice, not the game's (its workshop SORT ORDER is not used).
- **The game's list (905 named definitions, Steam build):** WEAPONS 230, ARMOUR 200, SCROLLS 87 (32 scrolls,
  54 spell tomes, one scroll-type reagent), POTIONS 39, FOOD 22, AMMO 25, KEYS/QUEST 147 (37 keys, 110
  critical others: tablets, fixtures, books, artifacts, letters), OTHER 155 (plants, reagents, organics,
  treasures, tools, books not critical, containers, instruments not held). Recount:
  `GRIM_ITEMS_TSV=<list> cargo test -p grim-mod-character -- --ignored --nocapture game_list` with a list of
  (id, type, class, place, critical, name) made from the game data outside the repo (`tools/re/tables_wiki.py`'s
  `Data.item`).
- **The view.** A column of nine tabs left of the grid, each with its count (ALL = slots used). A category
  gathers its items into the first cells in slot order, then the store's empty slots; the cells past those
  (the other tabs' items) are drawn blank, without a hit. Each cell's hit is its real slot, so dragging,
  click-and-click, right-click, LOOK..TAKE, the crafts, MERGE partners and the hover work unchanged; a drop on
  an empty cell lands in that real slot (an item of another category then leaves the view). A tab click keeps
  the carried item and the armed craft. **SORT** on ALL orders everything by tab, kind, place, name (empty
  cells last); on a category it orders only that tab's items among the slots they already hold.

- **Rig (s100, display :105, explore spot, 17 items planted with `mem.py set`).** 3440×1440: the column
  beside the grid with counts (ALL 18: weapons 1, armour 3, scrolls 2, potions 3, food 3, ammo 2, keys/quest 2,
  other 2); POTIONS → the three potions in the first cells; SORT there → slots 5 / 25 / 50 reordered among
  themselves, nothing else moved; a drag of the third potion onto the sixth cell → real empty slot 4; a drag
  onto another potion swapped them; the hover filled the right bar; Flint's shirt right-clicked off on POTIONS
  → slot 1, ARMOUR 3 → 4; KEYS/QUEST → owl and key, ASSAY on the key → the game's ASSAY ITEM. 1680×1050 (4:3):
  the same column fits; FOOD → three items, the grid ends after the empty slots; SORT on ALL → weapon, armour,
  scrolls, potions, food, ammo, keys, other; the Workshop tab shows the same column. No crash dumps.

## Rig (s92, display :92, Quick Start)

Agatha's portrait → Stats tab (Agatha); REVIEW SCREEN → the game's review for Agatha; Escape → exploring, no
game menu. Flint's hand slot → Equipment (Flint). Shirt and knife right-clicked off, the owl moved to a far
cell, SORT → knife, owl, shirt at the front (before the place grouping; host test since). Spells tab, Zoltan:
FIRE / FROST / PSYCHE, Energy Bolt "combat 4/power", info's text. Skills tab: Arcanum's text. WORKSHOP button →
the game's workshop; Tab there → Equipment (Zoltan); WORKSHOP again, Flint's hand slot there → Equipment
(Flint); Escape → exploring. `levelup` spot, the level-up left with BONUS 1 and spells unscribed: Zoltan's
portrait → the game's review; Flint's → Stats tab. `I` → Equipment; key-map `action_equip = "K"`, K with the
pointer on Agatha's panel → Equipment (Agatha). Not seen on the rig: side-panels' party rows (the same
0x597840 → 0x5939E0 path as the portrait, by code).

## The side bars (s93)

With fit-screen's bars at least 150 game pixels wide (3440×1440: 405; 1920×1080: 170; 1680×1050 and
narrower: no bars, the 4:3 layout), the screen takes them while it is open:

- **fit-screen overlay** (`fit_screen::claim(Some(&OVERLAY))`, `bars.rs`): every mouse message of the window
  (picture and bars, client pixels) goes to the overlay instead of the game or the bar painter, the painter's
  `tick` stops, and the system arrow shows over the bars only. Released (`claim(None)`), the generation moves on
  so side-panels draws everything again (with no bar painter the bars are cleared to black). The overlay posts
  each message to the game thread (`WM_APP + 0x51`: wParam message | key flags << 16, lParam client x, y); the
  screen's loop turns a point in the picture into a game pixel and hit-tests the left bar in its own units, so a
  drag from a grid cell onto a roster card works.
- **Drawing:** a GDI section per bar at the window's size, in game units × the picture's scale (dh/768), sent
  with `fit_screen::put` after each change. Left: a card per member (HPS, SPI, VIT, MAG; selected edged blue;
  carrying an item, the members who may wear it edged gold, the rest dimmed); a click selects, an item
  dropped on a card is put on that member (quick-equip `put_on`). Right: the item carried or pointed at (name,
  kind, who can wear it, the craft line on the Workshop tab, then info's description and the comparison block
  for the selected member, `items::describe` and `compare::block`), the latest messages, the keys.
- **In the picture** the member strip and the bottom line go (the tabs get ~120 px more height); 4:3 keeps
  them, and its bottom line now shows info's one-line comparison for the item pointed at.

## Item pictures (s93)

The game draws an item's picture through 0x4195C0 (cdecl: picture set, entry → 0x565320 → the data pack's
loader 0x565470; type table `*(0x6C5004)`, code types `*(0x6C500C)`): set 6, entry = definition byte +0x6D, a
picture of words width, height, three more words and a byte, then palette indices with rows bottom-up, index 0
transparent (the blitters 0x626444..0x626AFC skip it). A crafted copy gets set 0's picture laid over it: 99
forged, 100 sharpened, 101 poisoned, 102 enchanted, the first that applies in that order (0x53FBA0, used by
0x56CCE0 for the pointer). The screen loads each picture once through 0x4195C0, copies it out (the pack's cache
may drop it) and draws it in the frame's live palette, centred in the cell and on the figure's places; counts
sit in the corner; dimmed items get a veil. Names show only where a picture can't be loaded (and in the host
tests).

## Rig (s93, display :93)

3440×1440, explore spot. Backpack icon → Workshop tab ("No workbench here: only MERGE"). Items planted
(Nightshade, Arsenic, a Longsword, two Caduceus 7/1 and 5/1). MERGE by Zoltan: Caduceus onto Caduceus →
"CHARGES STACKED", 12/1 in one slot; Nightshade onto Arsenic → "MERGE REQUIRES ALCHEMISTRY >= 20", the
Nightshade back in its slot. The party's cell poked to a forge (flags bit 10) and Flint given SHARPEN (bit 25):
"At a forge.", SHARPEN live, a click on the Longsword → copy flags 02000000 → 02000800 (sharpened 1), Flint's
vitality 48 → 46, "Flint worked the Longsword: now sharpened 1." THE GAME'S INVENTORY WORKSHOP → the game's
(SHARPEN lit there too); Tab → the Equipment tab. Bars: roster left, item right; carrying the Leather Armor,
Zoltan and Galen dimmed, the right bar with info's text and "Better: more armour."; a click on Agatha's card
→ she wears it (her Cotton Cloak into the cell); a drag from the Longsword's cell onto King Kull's card → in his
hand; Escape → the game's side-panels drawn again. Pictures in the cells and on the figure; the sharpened
Longsword carries the red mark, a plain one not. 1920×1080: the same with narrow bars (cards without the class
line where a long name needs the room). No crash dumps, no leftovers.

1680×1050 (bars of 102 game pixels: the 4:3 layout): strip and bottom line kept, pictures in the cells, the
bottom line with info's one-line comparison for the Longsword ("FLINT (Hunting Knife): damage +4.0, +2.1 lbs
(load 6/60). Better."). With fit-screen off the rig's game took no input at the main menu (not pursued: the
1680×1050 run covers the 4:3 layout).

## Item buttons: LOOK, USE, ASSAY, DROP (s95, PLAN 2.88), TAKE (s97, PLAN 2.90)

JUNK and LOCK (s101, PLAN 2.97, 2.98) follow in the same row and arm the same way (keys J and L mark the item
pointed at or picked up at once): docs/re/item-marks.md.

The user's choice (s95): right-click stays the quick move; the four actions are buttons under the figure on the
EQUIPMENT tab. A click arms one (lit) and the next click on an item (cell or worn place) runs it; with an item
picked up, the button runs at once; Esc or right-click lets go; a drag still moves. All through quick-equip's
`api::item_act` (party item) and `api::worn_act` (worn), by the selected character, on the exploring screen
object the screen runs over.

- **LOOK**: capability 1, then the item on the pointer (`with_held`) and 0x5903D0's description window. A worn
  item goes on the pointer as a copy (the worn record's first 8 bytes, game-fixes cells.rs) and is written back.
- **USE**: capability 7, then the USE action 0x5925E0 with the item on the pointer, as the bar menu does. A worn
  item is refused ("Take the ... off to use it."): the game's USE takes items from the party's pack only.
- **ASSAY**: the exploring action 0x58FEA0 can't be called as it stands: its ASSAY ITEM window stays only while
  the game's pointer position (0x6C342C / 0x6C3430) is inside it (0x4AA6B0), and the screen has been eating the
  mouse messages, so the window closed at once on the rig. quick-equip's `assay_item` does what 0x58FEA0 does
  for a held item: an unidentified copy gets 0x58F710 (thiscall: screen; item, record, 0 — no helper skill on
  this path) with sound 0x41 or 0x2E and the game's `@GENERAL` 67 / 66 line; an identified one gets the window
  (0x423690: parent `[screen + 0x170]`, name, item, x, y, Super ID allowed), Super ID allowed when 0x5BD9E0
  (thiscall: screen; 0xB, 0) reaches the definition's +0x19 or 0x5F6E20 (thiscall: party; 0, id, id, 2) finds
  the journal entry. The window is held up until a click or a key by the loop the workshop's ASSAY already used
  (now shared: `assay_panel`). Opened at game pixel (512, 300). Works on worn items in place.
- **DROP**: the floor drop 0x599E90 with the item on the pointer (`CRITICAL!` for a locked critical item, as
  the game). A worn item is taken off first (the game's take-off, its curse refusal), then dropped.
- **TAKE** (s97, PLAN 2.90): click it, then an item (or pick the item up first). A worn item is taken off into
  the first empty cell first (the game's take-off, its curse refusal said on the screen; a full pack refuses);
  then the screen closes (`After::Take(slot)`) and quick-equip's `api::to_pointer` moves the party's item onto
  the exploring screen's pointer (0x56D5E0, as the bar's pick-up does), so it can go to a lock (quick-equip
  `click_lock`), an action icon or the floor. Rig s97: the Locksmith's Key taken, the screen closed with it on the
  pointer, a click on the chest at (108, 140) opened it.
- **Showing the game's output.** For the call the screen steps aside: `OPEN` off (the frame passes as the game
  drew it), BYPASS on, fit-screen's bars released, the overlay pointer off; then all back. The game's lines go
  to the exploring screen's box through 0x6118B0 (thiscall: box; text, four values; `ret 0x14`); the screen
  hooks it (chained, as game-fixes' developer log does) and, while an action runs, keeps the texts, fills
  `[sub]` and `[itm]` and shows them in its own messages.

Rig (s95, display :95, explore spot, 3440×1440 then 1680×1050): Longsword planted unidentified: ASSAY →
"IDENTIFIED Longsword" (flags 0 → bit 25), ASSAY again → the game's ASSAY ITEM window over the exploring
screen until a click, then the screen back. LOOK → the Longsword's description with EXIT. USE on Nightshade →
"FLINT TOSSES ?Flower?", "NOTHING HAPPENS" shown on the screen. DROP on the Owl Figurine → "CRITICAL!", kept;
DROP on another item → "?Plant? DROPPED", slot empty. Worn: ASSAY on Flint's Hunting Knife → window; LOOK on the
Hunting Shirt → description; USE on the knife → "Take the Hunting Knife off to use it."; DROP on the Flannel
Pants → taken off (TAC 14 → 12) and dropped. 1680×1050 (4:3 layout): buttons under LOAD, ASSAY armed and lit
with both hint lines, IDENTIFIED on the bottom line; the owl picked up, then LOOK → its description at once. No
crash dumps, rig stopped and cleaned.

## ASSAY ALL (s101, PLAN 2.99)

The last button of the EQUIPMENT tab's item row (each button there is its label's width plus an even share of
the row). The selected character tries the game's ASSAY on every party item whose copy is not identified (flags
bit 25 clear): the 100 store slots in order, then what every member wears (places 1..10). Items inside
containers are not reached (the game's ASSAY doesn't reach them either). Dead (black, `DEAD` fill) while
nothing is unidentified; a click on it then says "Nothing in the party is unidentified."

- **What the game does per item** (0x58FEA0, decompiled s101): capability 8 first (refused: 0x58ECB0, "[sub] IN
  NO SHAPE TO "ASSAY""), then, for a copy with bit 25 clear, 0x58F710 (thiscall: screen; item, record, bonus 0).
  On success the sound 0x41, `@GENERAL` 67 and, for an item held on the pointer, the ASSAY ITEM window
  (0x423690) with its hold loop (0x4AA6B0); on failure the sound 0x2E and `@GENERAL` 66. The window only shows
  the item: the identify itself is all in 0x58F710, so ASSAY ALL calls 0x58F710 per item and opens no window.
- **0x58F710 has no roll and no retry limit.** Free (no skill) when the type bit (party +0x8B62) is set, when
  the copy is the character's own (record +0x18 bits 4..5 = 3, copy flags bits 8..9 = 2, low byte = record
  +0x3F7), or with Magic Moth (party effect 0x15); otherwise identified iff Assaying (0x5F0020(6)) + (the
  character's value in the item's skill, definition +8, when definition word 0 bit 13) + bonus + (Improved
  Identify value, effect 11, else Identify, effect 10) ≥ definition +0x19. A success sets bit 25 and the type
  bit (so later copies of the type pass free), sends the Assaying event 0x5F35E0(6, 6), uses up a plain
  Identify (0x5BDA20(10)) and, with Improved Identify, adds the Super ID entry. A failure changes nothing, so
  the game allows any number of tries with the same result; ASSAY ALL tries each item once, in order, so an
  Assaying point gained on one item counts for the next ones, as one ASSAY after another would.
- **Stops as the game's ASSAY stops**: capability 8 (asleep, unconscious, blind, petrified, insane, paralysed)
  refuses the whole run with the game's line. No Assaying is no refusal in the game (the threshold test simply
  fails, the free paths still work): the summary then adds "(X has no Assaying)" when nothing passed. The
  screen does not open in a fight (`in_combat()` gates both of its entries), so ASSAY ALL can't run there; the
  action checks it again anyway.
- **Output**: one sound at the end (0x41 if anything was identified, else 0x2E), the item bar rebuilt, and one
  line: "Galen: 6 of 10 identified: Pill (2), Wand Of Fireballs, Psychopompic Orb ..." (the first three types,
  copies counted). The game's lines sent to the exploring box meanwhile are caught (`CATCH`) and only logged;
  the summary stands for them. Code: quick-equip `api::assay_all` / `api::unidentified`, character `assay.rs`.

Rig (s101, display :124, explore spot, 3440×1440, then 1920×1080 and 1680×1050 for the 4:3 layout): planted by
`/proc/PID/mem` with flags 0 and the type bits cleared (so nothing passed free): Pill twice (need 7), Wand Of
Fireballs (22), Psychopompic Orb (24), Ring Of Protection (30), Rod Of Nightmares (34), Moon Axe (50), Pandora's
Box (70), plus the Quick Start party's two unidentified worn items (Galen's Silk Robe, 5; Lucia's Lyre Of Slumber,
12, definition bit 13). Flint (Assaying 0): "Flint: 0 of 10 identified (Flint has no Assaying)", nothing changed.
Galen with Assaying set to 25: "Galen: 6 of 10 identified: Pill (2), Wand Of Fireballs, Psychopompic Orb ...";
bit 25 read back set on exactly those six (both Pills, Wand, Orb, Lucia's Lyre, his Robe), clear on the four
above 25; Assaying 25 → 26 (the game's event). Assaying 100: "4 of 4", then the button black and dead. Flint
asleep (condition 8 poked): the game's "FLINT IN NO SHAPE TO "ASSAY"", nothing tried. Fight spot (play mode 2):
the screen's key opens nothing, so ASSAY ALL is out of reach in a fight. No ASSAY ITEM window, no stray box
lines, no crash dumps; the row fits at every size.

## Game look (s100, PLAN 2.96)

The user (s99): the screen matched the game in colour and little else; it should feel like the game's own
windows. Compared on the rig with the game's Inventory Workshop, equipment screen and review screen (copies of the
comparison shots are kept locally, not in the repo).

What differed, and what the screen does now:

- **Surfaces.** Ours: flat dark browns. The game's screens lie on the cracked earth (GUIWAD2 piece 1, the side
  panels' fill) inside a gold frame with gems at the corners (the review screen). GUI064 (140×140, a gold frame
  with a gem in each corner and a demon head at the top) looks like that frame; which picture the review screen
  draws was not traced `[?]`. Now: the earth everywhere (darker under the top bar, the member strip and the
  bottom line), GUI064 nine-sliced round the whole picture with its head at the top centre.
- **Panels.** Ours: a box with a 1-pixel line. Now: GUI068 (the portrait's small gold frame with gems, 78×80)
  nine-sliced at 0.8 round each panel, the earth inside darkened a little so text reads.
- **Cells and places.** Ours: dark squares. The workshop's grid is bevelled stone (GUIWAD2 piece 3, 64×64, the
  colours match the workshop's cells, mean 0x38 0x33 0x32) and the equipment screen's places are the same kind
  of square. Now: every grid cell and place on the figure is that stone with a raised bevel (lit top and left);
  pointed at: a yellow rim; carried or a target: the workshop's blue; a MERGE partner: orange.
- **Buttons and tabs.** Ours: outlined boxes. The workshop's craft buttons are glossy plates (128×98); on the rig
  (s100, no bench, Flint) the crafts that can't be used are black (GUI085, icons greyed), the one that can (MERGE)
  dark red (GUI084), and after a click on it, the craft picked, red (GUI086); held down it darkens. Now: every
  button, filter and tab is GUI084 nine-sliced (corners 16 game pixels, scaled so they fit a third of the
  button's height); on (the tab shown, the filter, an armed act or craft) GUI086; a craft that can't be used
  GUI085 (`ui::DEAD`). The difference between on and usable is as small as the game's; the tab shown also has
  white text, the others yellow. The workshop's leather plates (ITEM TYPE, EXIT) and the scroll plates
  GUI061..063 are not used.
- **Boxes of values.** The workshop's MERGE WITH and the review's text boxes are black with a grey rim. Now: the
  armour values, conditions, skill numbers and a dead craft are such black insets (a condition in effect: orange
  rim).
- **Member cards** (roster, strip): the character boxes' bevel greys (side-panels' skin), gold when they may wear
  the item carried, black insets when they can't, the workshop's blue frame round the selected one.
- **Gauges.** Ours: flat colour bars. Now: the game's HPS / SPI / VIT / MAG gradients (GUI014) in a black track,
  as the character boxes and side-panels draw them.
- **Text.** Ours: Georgia and Tahoma. Now the game's FGF fonts: INFOFONT for titles, headings, names and button
  labels, DATA for the rest, BANNER (the workshop's gothic title) for CHARACTER; the game's inks: labels pure
  yellow, values white, messages light blue, prompts orange, a dark shadow under light text. DATA is wider than
  Tahoma: a line that would run past the inner edge of the panel it starts in is cut there with "..." (the
  canvas keeps the panels drawn in this paint); in narrow bars (1920×1080) text is 0.78 of the scale, as
  side-panels' body text.
- **Rules** between rows: a gold line with its shade.
- **Chain and dragons (s101, 2.105):** found after all: the chain is GUIWAD5's pieces 11..13 (the widget set
  the game loads from `game.cfg`), the dragons the sides of the view trim VPTRIM.BMP (panel-art.md). The page and
  every panel now wear the chain (half size), the equipment page's figure panel the dragons; GUI064 / GUI068
  remain the fallback.

How: `ui.rs` still paints boxes by fill and edge colour; `look.rs` reads each box's role from them (`role`: a
square cell, an inset, a button, a button that is on, a panel, a card), so a button or cell added later with the
same colours (AUTO-STACK beside SORT, for one) gets the look without changes there. The art comes from the
player's game at run time through grim-art (`crates/art`, side-panels' art, drawing kit and skin moved there
unchanged, plus `art::kit()`, the window pieces above, loaded apart so side-panels never depends on them);
nothing of the game's is in the repo. Without the art: the flat look through GDI, as before. Pictures in the
bars are drawn at the picture's scale from pieces scaled once and kept; the page is mapped to the frame's
palette through a table of 2^18 entries (6 bits a channel, as the game's palettes).

Rig (s100, display :103, explore spot, `character.stats = true`; a stats line per opening: repaints, cost of
the page and the bars):

| Layout | Before (flat) page / bars / slowest | Game look page / bars / slowest |
|---|---|---|
| 3440×1440 (bars) | 3.2 / 4.8 / 12.5 ms | 3.1 / 5.2 / 17.8 ms |
| 1600×1200 (4:3) | 3.5 / – / 5.6 ms | 3.2 / – / 7.9 ms |

(23 repaints: open, every tab, hovering over 21 grid cells, close.) The first version took 21.8 ms a page: the
nearest-colour lookup per pixel (now the table) and tiling the earth a pixel at a time (now runs, the same
pixels; side-panels gets it too). side-panels' bars with the screen closed: pixel for pixel the same before and
after the move (crop diff of both bars, 3440×1440 and 1920×1080). Looked at on the rig: all seven tabs at
3440×1440 and 1600×1200 (the Spells tab with Zoltan), a drag from one cell to another, pointing at and carrying a
worn item, carrying the owl (cards that can't take it black), LOOK, TAKE and MERGE armed with their hint lines,
the WEAPONS filter (the owl veiled), the 4:3 bottom line with an item pointed at, 1920×1080 with narrow bars.
After merging 2.91, 2.92, 2.93 and 2.95 (s100): the category tabs, the search box, the filter row and
AUTO-STACK take the look through the same roles with no change in their code (the category tab pointed at gets
a yellow rim); KEYS/QUEST picked, "owl" searched, CRITICAL on and the IAC help looked at, 3440×1440 and
1600×1200; side-panels' bars again identical to main's build (3440×1440, 1920×1080).

## Search and filters (s100, PLAN 2.95)

The user (s99): a growing list of items needs filtering options. `find.rs` holds the predicate and
the view; `ui.rs` only draws them (the box in the PARTY ITEMS heading row, the filter buttons left of AUTO-STACK
and SORT, or under them when the row is too narrow).

- **Search box:** a click gives it the keys (edged blue, a caret); part of a name, any case, against the names
  the screen shows (quick-equip `api::label`: an unknown type by its unidentified form, so a search never finds
  what an unknown item really is). While it has the keys nothing reaches the game or the screen's own keys
  (1..8, Tab, the arrows, the open key `I`): the loop takes `WM_KEYDOWN` itself and runs `TranslateMessage` on
  it (the notebook's path) so the character comes back as `WM_CHAR` in the player's layout. Esc clears the text,
  Esc on an empty box leaves it (a third Esc closes the screen as before); Enter and Tab leave it; Backspace;
  any click elsewhere leaves it. 24 characters at most. Characters an input method composes on the window
  thread (dead keys; notebook.md "Characters (s51)") are not forwarded: item names are plain ASCII.
- **Filters** (all that are on must hold, and the search, and 2.93's category tab):
  - UNKNOWN: the copy is not identified (flags bit 25).
  - USABLE by the selected character: a wearable item by the game's equip check (0x5F48B0, `may_wear`);
    otherwise by the USE path's own tests (0x5925E0 → 0x56E7B0, use kind definition +0x1B), only for a type the
    party knows (party +0x8B62) or an identified copy: kind 1 (scribe) a craft book (class byte +7 = `!`)
    always `[?]` (its Scribe need and the craft already held are not tested); a spellbook (spell +0x5B) when the
    spell is not known yet (record +0x35D), the character's level (+0x2E) reaches its class's casting level
    (class table: data pack set 0xD entry 1 through 0x4195C0, 0xDB bytes a class (+0x2C), byte +0x67A; test
    0x552630), and the class's book mask (+0x677) meets the spell's books (SPELLDAT +2..+6 non-zero → bit k,
    0x60D210) or the spell's school (+8) isn't 11 or record +0x18 bit 22 is set (0x550720 and the refusal
    "IS NOT IN ... SPELLBOOK"); kinds 2..4 (cast, on use) when the copy has a charge (+2) and the spell
    (definition +0x5A + kind) casts exploring or in combat (SPELLDAT flags bits 0, 2; 0x60D1B0 tests the
    current mode). The character's capability 7 (USE at all) is not tested `[?]`. Nothing is run: USE itself
    spends charges and pauses.
  - BETTER: info's 2.86 comparison (`compare::compare`) gives the verdict Better against what the selected
    character wears there (so only identified, wearable items with a damage or armour verdict).
  - CRITICAL: copy flags bit 24 (the hover's `* CRITICAL *`).
  - CURSED: definition +0x24 above 0, only where the game would show the curse line (Super ID: party effect 11
    or the journal entry, info's `super_id`); an unassayed curse stays hidden.
  - SELLABLE: the three refusals of the sell routine 0x5E1300: a type in the critical bitset (game +0x8BE2,
    0x5F5BD0), a container (definition +9), and a price of 0 (value word +0x1E, the shop's mark-up and sell
    rate, times the quantity +3: tested as value > 0 and quantity > 0; a price rounding to 0 at a mean shop
    `[?]`).
- **The gathered view (merged with 2.93's in s100):** one view for the tab, the search and the filters
  together (`find::view`, replacing `tabs::cells` in the grid): with anything filtering (text, a filter, or a
  tab other than ALL), the matches are
  drawn from the first cell on in slot order, then the party's empty slots; every cell is still its real slot
  (`Hit::Cell(slot)`), so drag and drop, click and click, right-click, SORT, hover, the bars, LOOK / USE / ASSAY /
  DROP / TAKE and the Workshop's crafts and MERGE act on real slots, and dropping on an empty cell of the view
  fills a real empty slot. A carried item is let go when the query changes. `find::view` takes any list of slots
  (2.94's pages can feed it) and the tab (`tabs::View`). SORT and AUTO-STACK work on the whole tab, not only
  the matches of the search. The heading shows "7 OF 63" (matches
  among the items) instead of "n of 100 slots used".
- **Remembered** (the tab, the text and the filters) from one opening to the next while the game runs,
  not across a restart; the box never has the keys when the screen opens (the open key's own `WM_CHAR` arrives
  from the game's pump).

Rig (s100, display :106, explore spot, before the 2.93 merge; items 1..48 planted in slots 1..48, every fifth not identified):
3440×1440: "swo2" typed into the box (the `2` and `I` typed, no member change, the screen stayed open; Tab left
the box without changing tab), "swo" → 3 OF 49, three swords gathered at the front; Esc cleared, Esc left, Esc
closed. Each filter alone: UNKNOWN 9 of 49, USABLE (Flint) 30, BETTER 4 (three blades and a shield against his
Hunting Knife), CRITICAL 1 (the owl: the planted tablets lacked the copy bit 24), CURSED 0 (no Super ID),
SELLABLE 34 (the eight tablets 1..8 and the owl refused: their types are in the critical bitset). "sw" +
BETTER → 2 OF 49; the first dragged onto Prime (load 4 → 6), then dragged back onto the view's first empty
cell → real slot 49. Closed and opened again: "sw" and BETTER still set, the box without the keys. "long" →
LOOK armed, a click on the gathered cell → the game's Longsword description, EXIT → the screen back, the right
bar describing it. 1680×1050 (4:3): box and the second filter row inside the panel, the bottom line shows the
box's keys while typing; "sw" + USABLE for Tryst → 2 OF 49, drag to Prime worked. Model read 0.8 ms with 49
items. No crash dumps, rig stopped.

After the merge with 2.91..2.93 (rig :106): 3440×1440: WEAPONS tab + "s" + BETTER → 2 OF 49, the first
dragged onto Prime; SORT and AUTO-STACK ("NOTHING TO STACK") right of the grid, the filter row under them (too
narrow beside them). 1680×1050: ARMOUR + "e" + USABLE → 2 OF 49, the shield dragged onto Alter (TAC 14 → 22),
then 1 OF 48; SORT and AUTO-STACK in place.

## Stat help (s100, PLAN 2.92)

The user's ask (s99, s100): tooltips for the stats (TAC ...) and the bars (HPS, SPI, VIT, MAG) on the character
screen only. `help.rs` holds the texts; `ui.rs` only adds help areas (`Hits::tip`, a second list beside the
click rectangles, so a click on a roster card still selects); `lib.rs` turns the pointer's area into the text.

- **Where:** Equipment tab: the six armour boxes, the HPS / SPI / VIT / MAG rows, LOAD. Stats tab: the record
  rows (not Name), the VITALS rows, the TO SPEND box (drawn only while points are owed), every attribute. The
  roster: each bar row of the left bar's cards (widescreen), the HP gauge of the strip's cards (4:3), each with
  that member's own record (their regeneration period differs). Shown in the right bar under STAT (title and
  the whole text) or, at 4:3, on the bottom line (title, a short first line, a second line; "..." when cut).
  An item carried or pointed at always wins over a stat; pointing at nothing clears it; after a key (Tab,
  1..8) or an action the item and help under a still pointer are found again at once.
- **Texts:** info's review-screen texts (`texts::describe` for attributes, record fields, BONUS, skill points;
  `combat::armour`), with this screen's numbers in front: TAC = NAC + BAC + CAC + IAC + MAC with the values;
  IAC as the worn places' armour (`slot_armour`, places 0..10); CAC from Curse +50, Petrification +175,
  Paralysis +125 (conditions with current above 0). When the parts don't add up to the total the line says the
  game's clamp (±125 TAC and IAC, ±127 CAC) when the total sits on it, else "other: n".
- **The screen's second armour label was DAC** (no such value in this build, combat.md): now IAC, the value the
  box always showed (`snap.armour[1]`).
- **Checked against the code (s100):** 0x5F17E0's Spirit (2) and Magic (4) cases only redraw; nothing happens
  in it at 0, and no other reader of 0 Spirit was looked for, so the text says "No effect of 0 Spirit is known"
  `[?]`. Magic at 0: a cast needs its cost (spell-window.md). RETREAT's limit is Encumbrance ≤ 90 % of its
  maximum (0x5F13F0 = current × 100 / maximum, 0x4AF4A0), so the screen words info's "over 90" line without
  the number. The Encumbrance shown is the condition's current value (it decays between equipment changes `[?]`).

Rig (s100, display :102, Quick Start). 3440×1440, explore: TAC "14 = NAC 10 + BAC 0 + CAC 0 + IAC 4 + MAC 0",
IAC "Worn: UPPER 2 + LOWER 2" (Flint's Hunting Shirt and Pants), HPS / SPI / LOAD rows, Zoltan's VIT from his
left-bar card (his 45-minute period, Flint's 155), Stats tab STRENGTH (40) appearing under a still pointer after
Tab, LEVEL, MAG; the Hunting Shirt's item text, then TAC when the pointer moved on; the Owl Figurine carried
(click) over TAC kept the item, Esc → TAC's help; the pointer off any value → the hint. 1680×1050 (4:3),
levelup spot then CONTINUE and CANCEL to exploring: Zoltan's TO SPEND "2 BONUS points, 17 skill points
(Martial 1, Physical 3, Mental 13), 3 spells to scribe" (as the box), Agatha's strip HP gauge, WILLPOWER, TAC
18 (IAC 8), Zoltan's VIT, WILLPOWER's first line cut with "..."; nothing under the pointer → the bottom line
clears. Not seen on the rig: a CAC from a real condition (host test only).

### Conditions tab help (s104, PLAN 2.113)

- **Where:** every condition cell (1..4 the vital tips, 5 Encumbrance info's load text, the rest `Tip::Cond`)
  and every resistance row (`Tip::Resist`, 1..16).
- **Conditions:** the review screen's 17 (7..22, 26) use info's `combat::condition_row`; Beholden, Blink,
  Lycanthropy, Invisibility, Morphed, MagicShield, MissileShield, FizzleField have no review row, so short texts
  from combat.md "Conditions" live in `help.rs` (`more_conds`).
- **Resistances:** 0x5F0DC0 (decompiled s104): v = base byte +0x1C5 + 4n + signed item byte +0x1C6 + 4n; if the
  unsigned percent byte +0x1C8 + 4n is non-zero, v = v × pct / 100 (0x41DD50, int, truncated); v += unsigned
  magic byte +0x1C7 + 4n; for 4..6 v += v × Meditation / 100, 7 Astral Vision, 8 Mephistics (skill values from
  0x5F0020); halved (shift) when record +0x18 bit 12 (Vamphyr weakness). info's snap reads the four bytes
  (`resist_parts`); the tip prints the parts that are set and "(other: d)" if the sum misses the game's value.
- Rig (s104, display :143, Quick Start): Mesmeric "10 = base 10", Fear, Beholden, Hitpoints, Encumbrance at
  3440×1440; Toxin, Blink at 1920×1080; Mental and Morphed on the 4:3 bottom line at 1024×768 (the breakdown
  on the full-width second line). Flint's Mental bytes poked (base 10, items 6, magic 4, percent 50) and
  Meditation 50: "18 = base 10 + items 6, x 50 % (conditions), + magic 4, + 50 % (Meditation)", the game's value.

## Not seen on the rig

By code only: the panel's small icon into the Workshop tab (the same 0x597210 entry as the backpack), a real
bench cell (the station was poked into the cell's flags), FORGE / POISON / ENCHANT successes (the same call
path as SHARPEN, refusals the same box).

## AUTO-STACK (s100, PLAN 2.91)

A button before SORT (since s104, 2.112: AUTO-STACK, SORT flush left on the row under the grid, the filters on
the next row from the same edge) merges every pair of the party's items the game would merge when one is dropped on the other.
Each item, in slot order, takes the later items it may join (`stack.rs`); the move is the game's merge 0x53F7D0
(thiscall: the item merged into, the other item, out word; `ret 8`) called on the two store records in place
(quick-equip `api::stack_merge`), the routine the item bar's drop 0x599860 calls for two items of the same id.
0x599860 itself is not called: after a failed stack (a full stack) it goes on to the recipe list (definition
+0x43..) and plays the sound, neither wanted here. game-fixes' `charged_stacks` hook sits on 0x53F7D0's entry,
so it runs first when on.

- **What the game's merge compares (read in 0x53F7D0):** the ids only. Definition word +0x20 bit 15 → charges
  (+2) added, capped at 254; else word +0 bit 9 → quantities (+3) added, capped at 254; the other item is cleared
  (0x53F540) at 0, what doesn't fit stays in it. The flags dword (+4) is never looked at: the item merged into
  keeps its own, the other's are lost.
- **Our checks, before each call:** the same id and the same flags dword (identified bit 25, critical bit 24,
  the enchantment and craft levels bits 11..19 and 23, every other bit), so a merge never identifies, unpoisons or drops a
  flag; a charge merge (bit 15) only of single items (quantity ≤ 1 each: the game would drop the other's
  quantity), unless the item is a charged stack that `charged_stacks` handles; charged stacks (definition bits 6
  and 9, not ammunition: Caduceus, berries, rations, Baldercake ...) only while `charged_stacks` is on
  (game-fixes `charged_stacks_on`: the hook is in place), and only where its merge takes the pair itself
  (game-fixes `keeps_uses`: not a quantity of 0, a refill above 254, more than 254 items for a random refill, or
  charges above a fixed refill past two full stacks), since the game's merge it falls back to loses uses. A merge counts
  when it changed either record; the line is "N STACKS MERGED" ("1 STACK MERGED", "NOTHING TO STACK"), and the
  exploring screen's item bar is rebuilt after.
- **s104 (2.110):** the flags test became game-fixes `plain::flags_compatible`: identified copies that differ
  only in their origin (bits 0..9: the area they were found in, original issue, a recipe product) merge, the
  item merged into keeps its origin; an NPC's own copy and one taken in the Necropolix (the thief check's area)
  join only identical copies; unidentified copies need the same flags. A real save had two Legs of Ham
  (02000105 / 02000102), two Cure Lt. Wounds, three True Seeing and two Hold Monsters scrolls left apart for
  that alone. Items game-fixes `more_stacks` stacks (scrolls, spellbooks, treasure: docs/re/items.md "More items
  stack") merge by quantity through the same call. Rig :141: hams 3 + 3 charges -> 6, potions 2 + 3 -> 5, Hold
  Monsters 1 + 1 -> 2 (02000502 kept), Fireball and Armor Shield books 1 + 1; an unidentified and an NPC-own
  sapphire, and two Nightshades (then a recipe ingredient; ingredients stack since the same session's
  `brew.rs`, docs/re/items.md "Recipes take one of a stack"), left apart.
- Only the party's 100 store slots are touched: worn items (ammunition in a hand) never. An item picked up on the
  screen is let go first (it stays in its slot, as SORT does); the game's own pointer item is not in the store
  and so is never touched (by code). Works the same on the Workshop tab (the same grid).

Rig (s100, display :101, explore spot, items planted with `mem.py`; flags 0x02000000 = identified): Humming
Arrows 12/10, 12/5 unidentified, 12/7, 12/3 unidentified, 12/2 critical, 12/4 forged 1 (bit 14); Lead Balls
1/254, 1/200, 1/100; Caduceus 7/1 and 5/1; Iron Rations 1/7 and 1/10; Wand of Fireballs 5/1 and 3/1; Cure Lt.
Wounds 4/2 and 3/1. 3440×1440 with slot 2 picked up first: "6 STACKS MERGED": arrows 17 (identified) and 8
(unidentified), the critical and poisoned ones untouched, balls 254 / 254 / 46, Caduceus 12/1, rations 1/17,
wand 8/1, the potions apart (4/2 has a quantity); Lucia's worn lead balls untouched. Workshop tab, two more
identified arrow stacks: "2 STACKS MERGED" (28); again: "NOTHING TO STACK". 1920×1080 with `charged_stacks`
off: "4 STACKS MERGED", the Caduceus and rations left as they were. 1680×1050 (the 4:3 layout): the button on
the filter row, "6 STACKS MERGED" on the bottom line, same results. Again at 3440×1440 with the real poison
and enchantment bits (levels: sharpened bits 11..13, forged 14..16, poisoned 17..19, enchanted 23): arrows
12/4 poisoned 1 (flags 0x02020000) and 12/3 enchanted (0x02800000) next to the plain ones, slot 2 picked up
(edged blue) before the click: "6 STACKS MERGED", the poisoned and enchanted stacks untouched, the pick-up let
go. No crash dumps.

## Remembered state (s102, PLAN 2.102)

`keep.rs`. The screen keeps its tab, category tab (2.93), search text and filters (2.95), page (2.94) and
the character shown from one opening to the next while the game runs; with the setting `remember` (off) also
across a restart, in `mods\character-screen.txt` (a comment and six `key = value` lines, rewritten through a temporary file
at each close that changed something; at most 1 KiB read, unknown lines and bad values ignored).

- Ways in: the game's routes that name a tab still pick it (hand slot, EQUIP, `action_equip` → Equipment;
  portrait → Stats; backpack → Workshop; s92); the screen's own key (I) opens the tab last shown (the first
  time: Equipment). What a route opened is what is kept at the close.
- Fallback at opening, against the party's items then: a category tab with none of them → ALL; a search or
  filter matching nothing in that category → cleared (text and filters together); a page past the last → the
  last (`ui::paged`). SORT has no state to keep: it reorders the game's own slots, which the save keeps.
- Design choice: one state for the party (the items are the party's), not per character; not tied to the save (a
  different save's items just fall back as above).

## Load before a move (s102, PLAN 2.104)

`weigh.rs`. On the Equipment tab, with no item button or mark armed, an item carried or pointed at gives the
selected character's LOAD line a preview: "4 > 39 / 60 lb", a mark on the gauge at the load after, and a line
under it ("After: 75.8 lb, encumbered 25%"). Numbers as the game's (combat.md "Encumbrance"): weight
(definition +0x22) × quantity in tenths, Encumbrance (load/10 − max) × 100 / max clamped 0..100. Steps: none,
encumbered (any), 60 % (loses turns), above 90 % (most actions refused). Orange when the move goes up a step,
green when it goes down, bright otherwise; nothing shown when the load would not change.

- Moves: a party item → on the selected character (only when it may wear it), the worn item of that place and,
  for a two-handed Prime weapon, the Alter item go to page 1 (game-fixes `twohand`); a worn item → page 1, or
  the page cell it is held over. Party items weigh nothing to the game, so only `page_weight` (with pages on)
  makes the rest count: a page-1 item over a page tab, a page item over PAGE 1, a swap between page 1 and a page
  cell, a page item over another character's card, and page 1 full (`pages::room`'s item goes to the pages) all
  move the share (total / members present). Another character's load is not on the screen (the cards show only
  vitals), so only the selected character's change is shown.
- A cursed worn item: the game's take-off check 0x5F4C10 (thiscall record, place) passes only while the worn
  copy's curse bits 20..22 (flags at record +0x2E1 + 12 x place) are clear, so such an item shows no change
  (Thing `stuck`); an item for that place, or a two-handed weapon while the Alter item is cursed, shows none
  either (the game's equip check, with game-fixes `twohand` for the Alter hand, refuses; weigh.rs checks it
  itself; by code and unit test, not seen on the rig). Equip 0x5F4A30 is a plain swap (it clears, swaps the 8 bytes, copies the curse level from
  definition +0x24 and runs 0x5F3B40; no call of the merge 0x53F7D0): a stack held over a worn stack of the same
  arrows is previewed as the swap it is. Weight × quantity counts a quantity of 0 as 1 (as info's comparison;
  party copies seen all carry 1). Rig (3440×1440, Flint): Barbed Arrows 20 worn, 30 pointed at "10 > 11",
  put on → the 20 back in the cell, LOAD 11; Death Mask (93) worn and pointed at: no change shown, a right-click
  leaves it on.
- A worn item let go on a page tab or a card moves nothing (the screen shows the page or selects the card), so
  no preview there; over an occupied page-1 cell it goes into the first empty slot (no swap).
- Design choice: a remembered search or category that falls back is replaced by what was shown (cleared, ALL) at the
  next close, not kept hidden for a later opening.
- Rig (display :134, explore spot, Quick Start; items planted with `mem.py`): 3440×1440: Flint (max 60, load
  4) pointing at Golden Armor "4 > 39 / 60 lb, After: 39.2 lb"; wearing it, the Siege Arbalest (two-handed)
  "39 > 75", orange, "After: 75.8 lb, encumbered 25%"; put on, the game's LOAD 75 / 60; then pointing at the
  worn armour "75 > 39", green. 1920×1080 with `page_weight`: Platinum Armor held over NEW PAGE "4 > 8" (320 /
  8 members), dropped there the game's LOAD 8 (after the pages fix above); the page item pointed at "8 > 35",
  put on LOAD 35. 1680×1050 (4:3 layout): the gauge shortens for the longer number, the After line fits above
  the item buttons. 2.102 on the same runs: SKILLS tab and WEAPONS category kept on I; a search kept; a
  portrait → Stats, then I → Stats; ARMOUR chosen and both armour items removed → ALL on reopening; a search
  whose item was then worn → cleared. `remember` on: after a restart the screen opened on SKILLS from the file;
  off: the file is ignored (Equipment). No crash dumps.

## SPLIT (s105, PLAN 2.114)

`split.rs`. SPLIT sits after AUTO-STACK and SORT under the grid (Equipment and Workshop tabs); click it, then a
stack. split-stack's key (Shift by default, its `modifier`) + click on a grid cell does the same while split-stack
is on and nothing is carried or armed (a craft, an item button or a mark wins). SPLIT while a stack is carried
splits that one. The rules are split-stack's own, through its `api::split_def` (half picked, rounded down;
quantity stacks, the `more_stacks` kinds, charges only with `split_charges`, a fresh top count from the game's
random 0x569C80 for a stack of charged items); with split-stack off the button still works, with `split_charges`
off. The screen carries a store slot, not the game's pointer, so the part goes to the first empty page-1 cell,
else to the end of the pages (pages on, and the part may leave page 1: not a critical copy or type, key or bag),
else "No empty cell ... make room first" and nothing changes. The carried part is remembered (`Parted`: both
slots, the stack as it was, what each holds): right-click or Esc writes the stack back exactly and clears the
part's cell; the wheel or + / - move one item (or charge) between the two, each keeping at least one; dropped on
its own stack it is put back exactly, on a like page-1 stack (both on page 1, as AUTO-STACK) it joins through the game's merge 0x53F7D0 where AUTO-STACK's
`mergeable` allows it (so a locked or junk part only swaps with an unmarked stack); anything else (an empty cell,
a character, a page tab, a tab change, closing the screen) leaves two stacks. Every write first checks both
records still hold what the split left. With fit-screen's side bars the picture's mouse messages reach the
screen as WM_BAR_MOUSE, whose high word carried only the key flags: for a wheel it now carries the wheel's turn.
Hover help (`help::GRID`, `Tip::Grid`) on AUTO-STACK, SORT and SPLIT; the right bar's heading reads BUTTON.

Rig :152 (s105, explore, items planted with mem.py; 3440×1440 and 1024×768): Humming Arrows 25 -> 13 + 12
carried ("Carrying 12 of the 25"), wheel up / down and + / - moved one each way, right-click put back 25; one
arrow "Only one ... nothing to split"; Stun Rod 9 charges "split only with split-stack's split_charges"; Fireball
scroll 4 -> 2 + 2 (more_stacks), dropped back on its stack 4, again and put in an empty cell 2 + 2; Caduceus of
Life 20/3 -> 20/2 + 27/1 (fresh count), dropped back 20/3; arrows part dropped on a single arrow joined (13);
locked 10 -> 5 + 5 both locked, dropped on unlocked arrows swapped; junk 6 -> 3 + 3 both marked J, Esc put back 6;
Shift + click 13 -> 7 + 6, put in a cell; page 1 full (owl figurines): critical arrows refused, unmarked arrows
20 -> 10 + 10 on page 2, right-click took page 2 away and put back 20, again and dropped on the PAGE 2 tab, then a
page item split 10 -> 5 + 5 with the part at the end of the pages; Workshop tab SPLIT 25 -> 13 + 12; part given
to Robin Hood's card ("Robin Hood put on the ?Arrows?"); screen closed with a part carried: two stacks (6 + 6);
item bar Shift + click 6 -> 3 + 3 on the pointer (split-stack's own path after its refactor). 4:3 bottom line:
the SPLIT help beside its title, "SPLIT: click a stack ..." while armed, "Carrying 13 of the 25" after the wheel.

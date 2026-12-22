# The world for the guide: regions, areas and links (s69, item 2.58)

What `tools/guide/maps.py` reads from `GLOBAL.MAP` to draw the guide's area maps, give the areas their region
among the 13 of `MASTER.TXT @MAPLIST`, and list the ways between areas. Static work only (data and code, no rig run).
Layout of the map object: side-panels-data.md section 4 (cells, pictures), scene-script.md (event records),
wiki-checks-world2.md (byte packs, cell specials). Run `maps.py --game DIR regions | links [AREA] | areas`.

## Data used

- **Cells** at map +0x3F9C, 12 bytes, 180 × 180: sides N E S W at +0..+3 (picture numbers), floor +5, area +8,
  special +0xB. (The often-quoted "+0x3FA4, byte 0 = area" is the same byte: 0x3F9C + 8.)
- **Pictures** at map +0x279C, 12 bytes each, flags byte +0. Side pictures seen with flags 2 (30 679 sides:
  wall), 4 (4 803: door), 6, 0xA, 0x12, 0x26 (wall plus something; drawn as wall or door by bits 2 and 4), and
  0x50 (117) and 0 (101), neither wall nor door: drawn as a thin line on the maps, `[?]` what they show
  (0x40 = rippled, 0x20 = raised in the 3D view: maze-view.md). Floors: flag 8
  water, flag 0x10 `[?]` (drawn rust), flags 0x20 and 0x80 on floors `[?]` (not drawn). Floor 0 = no floor (a
  pit or void cell of the area; drawn dark).
- **Specials** (cell +0xB = s, picture entry 0x100 + s): +0 flags, +3 x, +4 y of the destination. The 587
  specials with flags 0x80 and destination (0, 0) move nobody (light levels, maze-view.md); the 202 whose
  destination lies in another area are links.
- **Atlas spot per area** at map +0x1FA8, 8 bytes per area (index = area): +0 x, +1 y. The VIEW ATLAS button
  (0x51D150 case 0 → 0x51B9D0) draws its marker at (x × 2, y × 2) on the 384 × 320 atlas picture for the area
  at map dialog +0x420. Bytes +2..+7 `[?]`: +2/+3 are set only on outdoor areas (Crowl, the wildernesses, the
  lochs, Kublai Axis, the Astral Plane ...); +4..+7 hold small values (lighting or music `[?]`). Areas 190..209
  (Tattletale Circus to Evil Undercroft) have spot (0, 0); the Astral Plane, Outworld Realms, Daemongate and
  Vault of Terror share (15, 15).
- **Move events:** records whose action (byte +2) is MOVEXY 18, ASCENT 72, DESCENT 73, MOONGATE 106,
  MOVESCENE 112, ASCENDSCENE 113 or DESCENDSCENE 114, destination in D1 (x low byte, y high byte). They come in
  record kinds 9 (the ordinary events), 1..4 (the stairs: ASCENT and DESCENT) and 5 (197 of the 270 MOVEXY
  exits). Kinds 1..5 carry the same action byte as kind 9; what triggers each kind (facing, entering, a key)
  is not traced `[?]`. ID2IDXY (35, 11 records) is left out: its D1 points into the same area.

## Regions: CHKPOINT.DBS byte +0

**The region of an area is byte +0 of its `CHKPOINT.DBS` record** (0x111 bytes per area, index = area, the
same file whose +0x10D word is the area's cache, wiki-checks-world2.md): 1..13 = the `@MAPLIST` entry. Of all
0x111 offsets, +0 takes the values 0..13 and puts each region's obvious heart (Blackspike Mountains 99,
Dominion Exemplar 98, Kublai Axis 61, Skull Wilderness 70, Desolation of Gideon 88, Crescent Wilderness 27,
Nerukzan Woodlands 81, Briarpatch Woods 1 and Village of Crowl 6, City of Waterport 38, Loch Lalain 40, Wildes
of Bahomet 52, Raven Wildes 103, Astral Plane 111) in its own region, 14 of 14 (no other offset fits more than
4). Which code reads it is not traced `[?]`: of the 29 places that index the file by area (`imul 0x111` on
world +0x232, 0x56B110 .. 0x5E8FAC) none loads byte +0 directly; some pass the record on (0x5DCD31, 0x5E6607
...), not followed.

Areas left at 0 by the game: Grand Refuge of the Ancients and its levels II..IV (148..151), Hyperborean Archives
(152), Vault of Terror (158) and every area from 190 (Tattletale Circus) to 209 (Evil Undercroft), the later
additions. `maps.py regions` places each of these in the region of the nearest area that has one, over the link
graph (both directions; a step costs 1 plus the distance between the two areas' atlas spots). Those placements
are ours and are marked `*`.

Dead ends of the search, for the record: the exe's table of MASTER.TXT group names (strings near file offset
0x2825E0, `WATCH MENUBOOK MINIQUEST ... SUPERMIX`) has no `MAPLIST`, and the exe holds no other `MAPLIST`
string; text-manager calls on `[0x6C34A8]` with list number 0x28 (0x5A0A80, 0x5BBCD0 and nine more between
0x5BC000 and 0x5CC000) print combat lines (0x5A0A80's default index 0x27 fits `@MELEE` 39 "[tgt] PROTECTED
FROM [des]"), so the manager's list numbers are not MASTER.TXT's group order as counted in notebook.md
(`@CHKPOINTS` = 0xC) `[?]`; cell +9 (1..14) splits areas (Aquavia: 4 and 11) and is not the region.

| # | Region (`@MAPLIST`) | Areas | Areas (number); `*` = placed by us |
|---|---|---|---|
| 1 | Blackspike | 13 | Blackspike Mountains (99), Blackspike Summit (100), Blackspike Crag (101), Pendulum Hall (114), Alien Barracks (116), N-Space Grid (117), Singularity (118), River of Time (119), Cromlech of the Clock (120), Mountain Plateau (121), Hyperborean Archives (152) *, Vault of Terror (158) *, Mystic Forge of the Owl (175) |
| 2 | Great Dominion | 19 | Dominion Crevasse (96), Dominion Caverns (97), Dominion Exemplar (98), Lair of the White Owl (102), Pillars of the Owl (115), Temple of Hathor-Sogg (126), Caverns of Zandrithar (127), Kroondergraf's Hollow (136), Titan Mines (195) *, Titan Underground Lake (196) *, Mount Periwinkle (197) *, Periwinkle Village (198) *, Cataclysm (200) *, Endworld Cabin (201) *, Periwinkle Blacksmith (202) *, Periwinkle Kitchen (203) *, Periwinkle Hostel (204) *, Periwinkle Chapel (205) *, Periwinkle Library (206) * |
| 3 | Kublai Axis | 23 | Kublai Axis (61), Parlour of the Mandarin (62), Imperial Palace (63), Imperial Treasure Keep (64), Carnivale Bazaar (65), Kublai Cathedral (66), Cathedral Vault (67), Axis Gaol (68), Gaol Sewers (69), Acme Vending Company (135), Bell Tower (137), Royal Aviary Park (146), Grand Refuge of the Ancients (148) *, Ancients Level II (149) *, Ancients Level III (150) *, Ancients Level IV (151) *, Donjon of the Mandarin (155), Celestial Watchtower (156), Royal Throneroom (170), Axis Coliseum (171), Guard Barracks (174), Empress Wasp Mound (180), Mass Gainers Spa (199) * |
| 4 | Skulheim Plateau | 17 | Fortress of the Dead (32), Necropolix (33), Skull Wilderness (70), Skulheim (71), Pits of Skulheim (72), Skull Belfry (73), Sepulchre of Shades (74), Orloch's Vault (75), Antechamber of Orloch (76), Loom of Shelach (77), Womb of Shelach (78), Shelach's Website (79), Shrine of the Psychopomp (80), Belfry Tower L1 (132), Belfry Tower L2 (133), Belfry Tower L3 (134), Farulosonoth Fissure (194) * |
| 5 | Gideon | 13 | Desolation of Gideon (88), Green Quandary (89), Hecatombs of the Sphinx (90), Halls of Reflekshun (91), Well of Reflekshun (92), Tower of Knossos (93), Hold of Knossos (94), Observatory of Knossos (95), Hedgemaze of Gideon (123), Spiral Deathtrap (131), Ruins of Gideon (154), Gideon Reservoir (186), Theosophy Lodge (193) * |
| 6 | Fertile Crescent | 12 | Crescent Wilderness (27), Royal Bestiary (28), Barrow Caverns (29), Barrow Arbor (30), Barrow Pits (31), Crescent Valley (124), Harradan Groves (125), Bestiary Underground (129), Nether Passage (147), Hive Labyrinth (177), Conachur's Cabin (187), Tomb of Doom (192) * |
| 7 | Nerukruel | 11 | Nerukzan Woodlands (81), Nerukruel Pyramid (82), Upper Pyramid (83), Path of the Elders (84), Ziggurat Nexus (85), Pyramid Apex (86), Domain of Grendel (87), Seat of the Prophetess (161), Chrytosphere Mount (173), Tattletale Circus (190) *, Ratfink Hideaway (191) * |
| 8 | Avian Mountains | 42 | Briarpatch Woods (1), Aquavia (2), Aquavia Causeway (3), Spirit Caves (4), Shrine of the Raptor (5), Village of Crowl (6), Crusader Temple (7), Mantor Garrison (8), Bronze Cauldron (9), Museum of Magic (10), Crowl Supply Store (11), Catacombs (12), Tomb of Saint George (13), Cenotaph of the Black Lich (14), Cenotaph Vault (15), Pit of Hobknob (16), The Eyrie (17), The Wizard's Sky Barge (18), Gardens of MidKnight (19), Raptor Grotto (20), Samhain Gorge (21), Deepsink Project (22), Ukluk Mining Company (23), Chamber of the Waters (24), Inner Sanctum (25), Vault of the Exemplar (26), Abode of the Horror (128), Cistern Zero (130), Samhain Underworld (138), Great Hall of Samhain (139), Samhain Mausoleum (140), Lalain Falls (141), The Armory (142), Sacred Pools (143), Seal of the Horror (153), Crypt of Monks (157), Bowels of Samhain (159), Enigma Well (172), Crowl Prison (178), Crowl Archives (179), Sanctuary (181), Shrine Subterranea (188) |
| 9 | Waterport | 16 | Garden of the Oracle (34), Prophesy Pitfall (35), Judgement Seat (36), Chasm of the Oracle (37), City of Waterport (38), Hall of Commerce (39), Electrophoresis Works (41), Smuggler's Hideout (42), Saltwyrm Caves (43), Generator Room (144), Potentiator Lab (145), Tidal Pumps Station (160), Crow's Nest Level One (182), Crow's Nest Level Two (183), Crow's Nest Tower (184), Quiddick Harbor (185) |
| 10 | Inland Lochs | 8 | Loch Lalain (40), Loch Titan (44), Sargasso of the Kraken (45), Snark Mistress (46), Lower Berth of the Snark (47), H.M.S. Intrepid (48), Intrepid Upper Deck (49), Zephyr Isles (50) |
| 11 | Bahomet | 11 | White Cliffs (51), Wildes of Bahomet (52), 4th Coil (57), 5th Coil (58), 6th Coil (59), Megalith Spire (60), Bahomet Megalith (105), Pit of Bahomet (106), 2nd Coil (107), 3rd Coil (108), Swamp Shack (207) * |
| 12 | Ravenlands | 16 | Tabernacle of Music (53), Lower Tabernacle (54), Orchestral Collonade (55), Throne of the Skald Maestro (56), Raven Wildes (103), Dark Warren (104), Castle Moravia (162), Ramparts of Moravia (163), Moravia Level II (164), Moravia Level III (165), Moravia Level IV (166), Moravia Level V (167), Moravia Level VI (168), Moravia Level VII (169), Accursed Church (208) *, Evil Undercroft (209) * |
| 13 | Otherworld | 8 | Moon Abyss (109), Haunted Wastes (110), Astral Plane (111), Outworld Realms (112), Daemongate (113), Spring of EverLife (122), Eerie Wastes (176), Oblivion (189) |

All 209 areas with cells are placed. Crowl Archives (179) has no link in or out in the records read here `[?]`
(the game puts it in Avian Mountains).

## Link graph

532 cell-to-cell links between different areas (433 area pairs): 279 move events (MOVEXY, MOVESCENE), 202
specials, 12 ascents, 12 descents, 9 moongates, and 18 borders crossed on foot (16 through a door picture, 2
open). `maps.py links [AREA]` lists them per area pair with their kinds. Links between regions (the game's
regions, `*` areas as placed above):

| From | To | Way (regions) |
|---|---|---|
| Gardens of MidKnight (19) | Nerukzan Woodlands (81) | moongate, one way (Avian Mountains / Nerukruel) |
| Crescent Wilderness (27) | City of Waterport (38) | descent; back by ascent (Fertile Crescent / Waterport) |
| Crescent Wilderness (27) | Lalain Falls (141) | ascent; back by descent (Fertile Crescent / Avian Mountains) |
| Garden of the Oracle (34) | Nerukzan Woodlands (81) | special, both ways (Waterport / Nerukruel) |
| City of Waterport (38) | Nerukzan Woodlands (81) | descent; back by ascent (Waterport / Nerukruel) |
| Hall of Commerce (39) | Loch Lalain (40) | move, both ways (Waterport / Inland Lochs) |
| Sargasso of the Kraken (45) | Wildes of Bahomet (52) | ascent; back by descent (Inland Lochs / Bahomet) |
| Zephyr Isles (50) | Royal Aviary Park (146) | moongate, one way (Inland Lochs / Kublai Axis) |
| Megalith Spire (60) | Seat of the Prophetess (161) | special, both ways (Bahomet / Nerukruel) |
| Kublai Axis (61) | Dominion Exemplar (98) | special, both ways (Kublai Axis / Great Dominion) |
| Kublai Axis (61) | Harradan Groves (125) | special, both ways (Kublai Axis / Fertile Crescent) |
| Kublai Axis (61) | The Armory (142) | special, both ways (Kublai Axis / Avian Mountains) |
| Skull Wilderness (70) | Harradan Groves (125) | special, both ways (Skulheim Plateau / Fertile Crescent) |
| Nerukzan Woodlands (81) | Zephyr Isles (50) | moongate, one way (Nerukruel / Inland Lochs) |
| Nerukzan Woodlands (81) | Temple of Hathor-Sogg (126) | move, both ways (Nerukruel / Great Dominion) |
| Desolation of Gideon (88) | Nether Passage (147) | special, both ways (Gideon / Fertile Crescent) |
| Dominion Crevasse (96) | Blackspike Summit (100) | move, both ways (Great Dominion / Blackspike) |
| Dominion Exemplar (98) | Blackspike Mountains (99) | ascent; back by descent (Great Dominion / Blackspike) |
| Dominion Exemplar (98) | Raven Wildes (103) | moongate, both ways (Great Dominion / Ravenlands) |
| Blackspike Mountains (99) | Kroondergraf's Hollow (136) | descent; back by ascent (Blackspike / Great Dominion) |
| Moon Abyss (109) | Cromlech of the Clock (120) | special, both ways (Otherworld / Blackspike) |
| Haunted Wastes (110) | Vault of Terror (158) | special, both ways (Otherworld / Blackspike) |
| Astral Plane (111) | Dominion Exemplar (98) | moongate, one way (Otherworld / Great Dominion) |
| Outworld Realms (112) | Cromlech of the Clock (120) | special, both ways (Otherworld / Blackspike) |
| Daemongate (113) | N-Space Grid (117) | move, both ways (Otherworld / Blackspike) |
| Pendulum Hall (114) | Pillars of the Owl (115) | special, both ways (Blackspike / Great Dominion) |
| Pillars of the Owl (115) | River of Time (119) | special, both ways (Great Dominion / Blackspike) |
| Cromlech of the Clock (120) | Haunted Wastes (110) | special, one way (Blackspike / Otherworld) |
| Cromlech of the Clock (120) | Spring of EverLife (122) | special, both ways (Blackspike / Otherworld) |
| Harradan Groves (125) | Caverns of Zandrithar (127) | move, both ways (Fertile Crescent / Great Dominion) |
| Great Hall of Samhain (139) | Ramparts of Moravia (163) | moongate, both ways (Avian Mountains / Ravenlands) |
| Royal Aviary Park (146) | Gardens of MidKnight (19) | moongate, one way (Kublai Axis / Avian Mountains) |
| Eerie Wastes (176) | Village of Crowl (6) | special, one way (Otherworld / Avian Mountains) |
| Hive Labyrinth (177) | Empress Wasp Mound (180) | move, both ways (Fertile Crescent / Kublai Axis) |

Four one-way moongates make a ring: Royal Aviary Park → Gardens of MidKnight → Nerukzan Woodlands → Zephyr
Isles → Royal Aviary Park. Other one-way links: Ukluk Mining Company → Cistern Zero and Carnivale Bazaar → Axis
Gaol (moves); Eerie Wastes → Village of Crowl, Megalith Spire → Bahomet Megalith, Cromlech of the Clock →
Haunted Wastes, Axis Coliseum → Gaol Sewers, Vault of Terror → Cromlech of the Clock (specials). Ways made by
scripts outside these records (the Sky Barge's flights, transport by NPCs) are not in the graph `[?]`, nor are
the gates on a link (keys, passwords, flags): the route chapter needs those from the event chains
(scene-script.md).

## Maps

`maps.py render AREA` / `render-all` draw each area's bounding box at 16 px a cell: floor parchment, water
blue, no-floor cells dark, walls as dark lines on the cell edge, doors as an orange bar in the middle of the
edge, a green dot on cells with a link out of the area, a purple dot on cells with a special that stays in the
area, x and y every 5 cells in the game's coordinates, and a legend. Our own drawing; no game picture is used.
Output is `guide/build/maps/area-NNN.png` (gitignored), made at build time from the user's game folder.
Checked by eye against the rig notes: Tabernacle of Music (53) shows the corridor from its exit at (1, 90)
into the rooms, doors at the junctions (side-panels.md, s62).

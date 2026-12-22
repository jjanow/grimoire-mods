#!/usr/bin/env python3
"""What the guide needs from an NPC (guide pilot, s69). Stdout only.

usage: npc_guide.py GAME_DIR table N...     NPCDAT row: group and levels, join/dormant flags, areas, items carried,
                                            and the shop list (NPCDAT +0x88 = a TREASURE.DBS table) with chances
       npc_guide.py GAME_DIR script N...    NPCnn.CS outline: header comments, constants (items, rewards, prices),
                                            and per function the lines that give, take, test or fight
       npc_guide.py GAME_DIR say N ID...    lines of NPCnnn.TXT by @id (what the NPC says)

Fields: docs/re/npcs.md, docs/re/items.md (TREASURE.DBS). The scripts are plain source in the data pack. Run with
`python3 -I`; never commit its output in bulk (game data).
"""
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from rsf import Pack  # noqa: E402

KEY = re.compile(r"\b(GiveItem|GiveGold|Experience|TakeItem|HasItem|FindItem|SetGlobal|GetGlobal|MoveNPCTo|Trainer|"
                 r"LearnSkill|Fight|SecretPage|RevealMap|MarkMap|BarterPrice|Miniquest|MagicWord|Teleport|SetNPCHome|"
                 r"Discharge|SetActive|SetRecruitable|AskYesNoQuestion|MultiChoice|LevelUp|CastSpell|ChangeShopHoard|"
                 r"OpenHoard|PickRandomHoard|GiveTablets|EndTheGame|ModifyAmity|ModifyEnmity|Amicable|ConditionMax|"
                 r"GetTalkerSkill|Charmed|GetGold|PartyVisited|KilledByParty|IsAlive)\(")


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    p = Pack(Path(sys.argv[1]))
    s, g = p.texts()

    def grp(name):
        a, c = next((a, c) for a, c in g if s[a] == "@" + name)
        return s[a:a + c]

    cmd, args = sys.argv[2], sys.argv[3:]
    if cmd == "table":
        names, ch, items, mons = grp("NPCS"), grp("CHKPOINTS"), grp("ITEMS"), grp("MONSTERS")
        d, m, t = (p.entry(p.find(n)) for n in ("NPCDAT.DBS", "MONSTERS.DBS", "TREASURE.DBS"))
        for n in map(int, args):
            r = d[n * 0x94:(n + 1) * 0x94]
            fl = struct.unpack_from("<I", r, 1)[0]
            lv = struct.unpack_from("<hh", m, r[0] * 0xAA + 0x2A)
            carried = [items[w & 0xFFF] for w in (struct.unpack_from("<H", r, 0x60 + 2 * i)[0] for i in range(20)
                                                  if 0x60 + 2 * i + 2 <= 0x88) if w]
            print(f"NPC {n} {names[n]}: group {r[0]} {mons[r[0]].split(',')[0]} levels {lv[0]}-{lv[1]}, "
                  f"join {fl >> 1 & 1}, dormant {fl >> 7 & 1}, FEL needed {r[6]}, area {ch[r[0x58]]}, "
                  f"second area {ch[r[0x59]]}, home {ch[r[0x5A]]}, carries {carried}")
            k = r[0x88]
            if k:
                tr = t[k * 0x65:(k + 1) * 0x65]
                out = [f"{items[struct.unpack_from('<H', tr, 1 + 2 * i)[0] & 0xFFF].split(',')[0]} {tr[0x29 + i]}%"
                       for i in range(20) if struct.unpack_from("<H", tr, 1 + 2 * i)[0]]
                print(f"  shop (TREASURE.DBS table {k}): " + "; ".join(out))
    elif cmd == "script":
        for n in map(int, args):
            src = p.entry(p.find(f"NPC{n:02d}.CS")).decode("latin1").split("\n")
            print(f"===== NPC{n:02d}.CS")
            for line in src[:8]:
                if line.startswith("//"):
                    print(line.rstrip())
            for line in src:
                if line.startswith("const") and not re.search(r"Flag_|Test_", line):
                    print("  " + line.strip())
            fn = None
            for line in src:
                mm = re.match(r"\s*(bool|int|void)\s+(\w+)\(", line)
                if mm:
                    fn = mm.group(2)
                elif fn and KEY.search(line):
                    print(f"  [{fn}] {line.strip()[:150]}")
    elif cmd == "say":
        n, ids = int(args[0]), set(map(int, args[1:]))
        lines, _g = p.texts(f"NPC{n:03d}.TXT")
        cur, out = None, {}
        for line in lines:
            if line.startswith("@") and line[1:].isdigit():
                cur = int(line[1:])
                out[cur] = []
            elif cur is not None:
                out[cur].append(line.replace("\r", "").replace("\n", " "))
        for i in sorted(ids):
            print(i, " ".join(out.get(i, ["?"])))


if __name__ == "__main__":
    main()

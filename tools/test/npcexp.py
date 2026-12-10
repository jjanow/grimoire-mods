# npcexp.py GAME N:TYPE... : what game-fixes npc_difficulty sets NPC N (of MONSTERS.DBS type TYPE) to at each
# DIFFICULTY LEVEL 0..4: the type's (min, max) and min + roll × level × 20 / 100 with the mod's fixed roll
# (mods/game-fixes/src/npc_difficulty.rs). GAME: the folder holding Grimoire.exe and BUNDLE-Z.RSF.
import struct, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 're'))
from rsf import Pack
p = Pack(Path(sys.argv[1])); d = p.entry(p.find('MONSTERS.DBS'))
def roll(npc, slot, span):
    if span < 1: return 0
    M = 0xFFFFFFFF
    h = ((npc * 0x9E3779B9) ^ (slot * 0x85EBCA6B) ^ 0x4752494D) & M
    h ^= h >> 16; h = h * 0x7FEB352D & M; h ^= h >> 15; h = h * 0x846CA68B & M; h ^= h >> 16
    return 1 + h % span
V = [(0x22, 'HP'), (0x1E, 'MAG'), (0x2E, 'VIT'), (0x2A, 'lvl'), (0x06, 'INT')]
for a in sys.argv[2:]:
    npc, typ = map(int, a.split(':'))
    r = d[typ * 0xAA:(typ + 1) * 0xAA]
    for s, (o, nm) in enumerate(V):
        mn, mx = struct.unpack_from('<hh', r, o)
        print(npc, nm, 'min', mn, 'max', mx, [mn + roll(npc, s, mx - mn) * (lv * 20) // 100 for lv in range(5)])

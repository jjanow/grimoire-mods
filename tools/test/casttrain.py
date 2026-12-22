#!/usr/bin/env python3
"""casttrain.py PID DISPLAY LOADER_LOG [key=value ...] (sudo): how casts while exploring train the casting skills (2.128).

Quick Start party at the exploring screen (rigstart.sh N explore training.debug_log=true). Makes the eight members two
each of Wizard, Cleric, Thaumaturge and Necromancer who know SPELL, then casts it by key B (key-map cast_last_spell)
with the pointer on each panel in turn. Prints per skill the casts paid for, the learn events, the points and the raises.
Keys: secs=50, int=60 (Intelligence), base=50 (skill), spell=133 (Direction: 4 magic, never fizzles), power=1,
classes=2,3,4,5 (cycled), skills=own (or a skill number to give every member next to the class's, at base2=90),
points=0 (training points at the start), rounds=0 (N: from rigstart.sh's fight spot instead, N rounds in which everyone
casts the spell at group 1; needs GRIM_TEST_DIR).
"""
import os, re, struct, subprocess, sys, time

pid, disp, log = sys.argv[1:4]
o = dict(secs="50", int="60", base="50", spell="133", power="1", classes="2,3,4,5", skills="own", base2="90", points="0", rounds="0")
o.update(a.split("=", 1) for a in sys.argv[4:])
m = open(f"/proc/{pid}/mem", "r+b", buffering=0)
SIZE, OWN = 0x43C, {2: 43, 3: 46, 4: 1, 5: 34}


def rd(a, n):
    m.seek(a)
    return m.read(n)


def wr(a, b):
    m.seek(a)
    m.write(b)


P = struct.unpack("<I", rd(0x6C34B0, 4))[0]
rec = lambda i: P + i * SIZE
magic = lambda i: struct.unpack("<h", rd(rec(i) + 0x6C, 2))[0]
env = dict(os.environ, DISPLAY=f":{disp}")
uid = int(os.environ["SUDO_UID"])  # root may not open the rig's display
xdo = lambda *a: subprocess.run(["xdotool", *map(str, a)], env=env, check=True, user=uid)
classes, spell = [int(c) for c in o["classes"].split(",")], int(o["spell"])


def skill(i, n, base):
    wr(rec(i) + 0x209 + 4 * n, bytes([base, 0, 0, 3 | int(o["points"]) << 2]))  # base, item, other; known


for i in range(8):
    c = classes[i % len(classes)]
    wr(rec(i) + 0x2C, bytes([c]))
    for n in OWN.values():
        wr(rec(i) + 0x209 + 4 * n, bytes(4))
    skill(i, OWN.get(c, 43), int(o["base"]))
    if o["skills"] != "own":
        skill(i, int(o["skills"]), int(o["base2"]))
    wr(rec(i) + 0x199, struct.pack("<i", int(o["int"])))
    k = rec(i) + 0x35D + spell // 8
    wr(k, bytes([rd(k, 1)[0] | 1 << spell % 8]))
    wr(rec(i) + 0x3CD, struct.pack("<II", spell, int(o["power"])))

with open(log, errors="replace") as f:
    f.seek(0, 2)
    casts, t0, i, missed = {}, time.time(), 0, 0
    here = os.path.dirname(os.path.abspath(__file__))
    genv = dict(env, GRIM_DISPLAY=disp)
    for n in range(int(o["rounds"])):
        run = lambda *a: subprocess.run(a, env=genv, user=uid, cwd=os.path.realpath(genv["GRIM_TEST_DIR"]), stdout=subprocess.DEVNULL)
        # Any order for everyone (party-orders), so BATTLE is enabled; then the SPELL orders over it.
        run("bash", f"{here}/keys.sh", "p"); time.sleep(0.4)
        run("bash", f"{here}/fsclick.sh", "513", "493"); time.sleep(0.4)
        run("bash", f"{here}/keys.sh", "Escape"); time.sleep(0.3)
        for j in range(8):
            a = rec(j)
            wr(a + 0x6C, struct.pack("<h", 200)); wr(a + 0x4B, struct.pack("<h", 250)); wr(a + 0x4F, struct.pack("<h", 250))
            wr(a + 0x399, struct.pack("<i", 3)); wr(a + 0x3A1, struct.pack("<i", 1))
            wr(a + 0x3D9, struct.pack("<II", spell, int(o["power"])))
            wr(a + 0x18, bytes([rd(a + 0x18, 1)[0] | 0x40]))
        # fast-combat logs the end of each round ("round played out"); round.py misses rounds this short.
        done = lambda: sum("round played out" in l for l in open(log, errors="replace"))
        n0, t = done(), time.time()
        run("bash", f"{here}/fsclick.sh", "395", "597")
        while done() == n0 and time.time() - t < 15:
            time.sleep(0.2)
        time.sleep(1)
        for j in range(8):
            if magic(j) < 200:
                c = rd(rec(j) + 0x2C, 1)[0]
                casts[c] = casts.get(c, 0) + 1
    while not int(o["rounds"]) and time.time() - t0 < float(o["secs"]):
        wr(rec(i) + 0x6C, struct.pack("<h", 200))
        gx, gy = (914 if i % 2 else 110), 170 + 189 * (i // 2)
        xdo("mousemove", int(760 + 1.875 * gx), int(1.875 * gy))
        time.sleep(0.15)
        xdo("keydown", "b"); time.sleep(0.08); xdo("keyup", "b")
        t = time.time()
        while magic(i) == 200 and time.time() - t < 4:
            time.sleep(0.03)
        if magic(i) < 200:
            c = rd(rec(i) + 0x2C, 1)[0]
            casts[c] = casts.get(c, 0) + 1
        else:
            missed += 1
        i = (i + 1) % 8
    time.sleep(2)
    lines = [l for l in f.read().splitlines() if "learn P" in l]
print(f"{o} in {time.time() - t0:.0f} s; keys without a cast: {missed}")
print("casts by class:", dict(sorted(casts.items())))
ev = {}
for l in lines:
    g = re.search(r"class (\d+) skill (\d+) reason (\d+) -> (-?\d+)", l)
    ev.setdefault(tuple(map(int, g.groups()[:3])), []).append(int(g[4]))
for (c, s, r), v in sorted(ev.items()):
    print(f"class {c} skill {s} reason {r}: {len(v)} events, {sum(p > 0 for p in v)} gave points, {sum(p for p in v if p > 0)} points")
for i in range(8):
    b = {n: rd(rec(i) + 0x209 + 4 * n, 4) for n in OWN.values()}
    print(f"P{i} class {rd(rec(i) + 0x2C, 1)[0]}", {n: (v[0], v[3] >> 2 & 31) for n, v in b.items() if v[3] & 3})

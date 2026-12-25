"""wincast.py PID BASE_HEX OUT [secs] [fight] -- casttrain.py's exploring check on native Windows (2.128). Runs inside the RDP session
(an /IT scheduled task: keys and the pointer need it), from the main menu: Quick Start, then every member (two each of
Wizard, Cleric, Thaumaturge, Necromancer, Intelligence 60, skill 50) casts Direction by key B in turn. BASE is the
"exe loaded at" address of loader.log. Writes the casts paid for to OUT; the learn events are in loader.log
(training.debug_log=true). With `fight` (needs selftest.encounter_every_step=true) the party walks into an encounter
instead and everyone casts spell 121 (or N with `spell=N`, e.g. 12 Blinding Flash, 2.139) at group 1 round after round until SECS are over."""
import ctypes as C, struct, sys, time
from ctypes import wintypes as W

pid, base, out = int(sys.argv[1]), int(sys.argv[2], 16), sys.argv[3]
secs = float(sys.argv[4]) if len(sys.argv) > 4 else 45
k, u = C.WinDLL("kernel32", use_last_error=True), C.WinDLL("user32")
k.OpenProcess.restype = W.HANDLE
k.ReadProcessMemory.argtypes = [W.HANDLE, C.c_void_p, C.c_void_p, C.c_size_t, C.c_void_p]
k.WriteProcessMemory.argtypes = k.ReadProcessMemory.argtypes
h = k.OpenProcess(0x438, False, pid)
FIGHT = "fight" in sys.argv[5:]
CHOSEN = next((int(a[6:]) for a in sys.argv[5:] if a.startswith("spell=")), None)
SIZE, OWN, SPELL = 0x43C, {2: 43, 3: 46, 4: 1, 5: 34}, CHOSEN or (121 if FIGHT else 133)


def rd(a, n):
    b = C.create_string_buffer(n)
    if not k.ReadProcessMemory(h, a, b, n, None):
        raise OSError(f"read {a:#x}: {C.get_last_error()}")
    return b.raw


def wr(a, b):
    if not k.WriteProcessMemory(h, a, b, len(b), None):
        raise OSError(f"write {a:#x}: {C.get_last_error()}")


def key(vk, t=0.08):
    sc = u.MapVirtualKeyW(vk, 0)
    u.keybd_event(vk, sc, 0, 0); time.sleep(t); u.keybd_event(vk, sc, 2, 0)


def move(gx, gy):
    u.SetCursorPos(int(gx * 1.25) - 4, int(gy * 1.25) + 28); time.sleep(0.05)
    u.SetCursorPos(int(gx * 1.25), int(gy * 1.25) + 32); time.sleep(0.1)


def click(gx, gy):
    move(gx, gy)
    u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.12); u.mouse_event(4, 0, 0, 0, 0)


def main(say):
    click(96, 356)
    time.sleep(8)
    for _ in range(8):
        key(13); time.sleep(0.25)
    time.sleep(1)
    P = struct.unpack("<I", rd(0x6C34B0 - 0x400000 + base, 4))[0]
    rec = lambda i: P + i * SIZE
    magic = lambda i: struct.unpack("<h", rd(rec(i) + 0x6C, 2))[0]
    cls = [2, 3, 4, 5] * 2
    for i, c in enumerate(cls):
        wr(rec(i) + 0x2C, bytes([c]))
        for n in OWN.values():
            wr(rec(i) + 0x209 + 4 * n, bytes([50, 0, 0, 3]) if n == OWN[c] else bytes(4))
        wr(rec(i) + 0x199, struct.pack("<i", 60))
        a = rec(i) + 0x35D + SPELL // 8
        wr(a, bytes([rd(a, 1)[0] | 1 << SPELL % 8]))
        wr(rec(i) + 0x3CD, struct.pack("<II", SPELL, 1))
    casts, missed, i, t0 = {}, 0, 0, time.time()
    mode = lambda: struct.unpack("<h", rd(P + 0x4C10, 2))[0]
    if FIGHT:
        for _ in range(40):
            if mode() == 2:
                break
            key(0x26, 0.4); time.sleep(0.8)
            if mode() != 2:
                key(0x25); time.sleep(0.3)
        say(f"play mode {mode()} (2 = combat)")
        time.sleep(2)
        rounds = 0
        while mode() == 2 and time.time() - t0 < secs:
            key(0x50); time.sleep(0.4)  # party-orders: any order for all, so BATTLE is enabled
            click(513, 493); time.sleep(0.4)
            key(0x1B); time.sleep(0.3)
            for j in range(8):
                a = rec(j)
                wr(a + 0x6C, struct.pack("<h", 200)); wr(a + 0x4B, struct.pack("<h", 250)); wr(a + 0x4F, struct.pack("<h", 250))
                wr(a + 0x399, struct.pack("<i", 3)); wr(a + 0x3A1, struct.pack("<i", 1))
                wr(a + 0x3D9, struct.pack("<II", SPELL, 1))
                wr(a + 0x18, bytes([rd(a + 0x18, 1)[0] | 0x40]))
            click(395, 597)
            time.sleep(3)
            rounds += 1
            for j in range(8):
                if magic(j) < 200:
                    casts[cls[j]] = casts.get(cls[j], 0) + 1
        say(f"{rounds} rounds, play mode {mode()}")
    while not FIGHT and time.time() - t0 < secs:
        wr(rec(i) + 0x6C, struct.pack("<h", 200))
        move(914 if i % 2 else 110, 170 + 189 * (i // 2))
        key(0x42)
        t = time.time()
        while magic(i) == 200 and time.time() - t < 4:
            time.sleep(0.03)
        if magic(i) < 200:
            casts[cls[i]] = casts.get(cls[i], 0) + 1
        else:
            missed += 1
        i = (i + 1) % 8
    time.sleep(2)
    say(f"casts by class {casts}, keys without a cast {missed}")
    for i, c in enumerate(cls):
        b = rd(rec(i) + 0x209 + 4 * OWN[c], 4)
        say(f"P{i} class {c} skill {OWN[c]}: base {b[0]}, points {b[3] >> 2 & 31}")


with open(out, "w") as f:
    try:
        main(lambda s: print(s, file=f, flush=True))
    except Exception as e:
        print("FAILED", repr(e), file=f)
    print("done", file=f)

"""winhidden.py PID BASE_HEX OUT -- the astral-vision and lost-monsters mods on native Windows (2.141, 2.142). Runs inside
the RDP session like winbuff.py, from the main menu, with both mods on and lost-monsters `chance = 100`. OUT gets:
- the illusory wall at (3, 51) west (difficulty 20): how many bytes of the view's picture differ from skill 0 at 19 and 20;
- a step in the Singularity: the foes' monster numbers (142 = Megalon);
- rounds against it at Invisibility 900, Astral Vision 0 and 100: how often the visibility check 0x5C4B30 said "may strike"
  (counted by a jump into spare bytes of the running game's code; a bad gauge: hitpoints, few blows get through).
`winhidden.py PID BASE_HEX OUT fight` does only the rounds, in a fight that is already on."""
import struct
import sys
import time

import winbuff as b

A = lambda a: a - 0x400000 + b.base
w16 = lambda a, v: b.wr(a, struct.pack("<h", v))
r16 = lambda a: struct.unpack("<h", b.rd(a, 2))[0]
cond = lambda r, n: r + 0x40 + 0xB * n
CONSOLE, ENTER, ESCAPE = 0xC0, 13, 27


def console(text):
    b.key(CONSOLE); time.sleep(0.5)
    for ch in text:
        b.key(ord(ch.upper()), 0.06); time.sleep(0.06)
    b.key(ENTER); time.sleep(1.2)


def main(say):
    if "fight" not in sys.argv[4:]:
        walk(say)
    rounds(say)


def skill(party, v):
    for i in range(8):
        b.wr(party + i * 0x43C + 0x225, bytes([v, 0, 0, 1]))


def walk(say):
    b.click(96, 356); time.sleep(8)
    for _ in range(8):
        b.key(ENTER); time.sleep(0.3)
    time.sleep(1)
    party, screen = b.ptr(A(0x6C34B0)), b.ptr(A(0x6C36B8))
    pos = lambda: struct.unpack("<hhB", b.rd(party + 0xA379, 5))
    mode = lambda: r16(party + 0x4C10)
    roll = b.rd(A(0x587F30), 5)
    no_fights = lambda: b.wr(A(0x587F30), bytes.fromhex("33c0c20400"))

    def picture():
        time.sleep(0.8)
        return b.rd(b.ptr(b.ptr(screen + 0x501) + 0x19F3), 540 * 450)

    no_fights(); console("supacheeta"); console("warp 3 51"); b.key(ENTER)
    for _ in range(4):
        if pos()[2] == 3:
            break
        b.key(39); time.sleep(0.8)
    skill(party, 0); p0 = picture()
    differ = lambda p: sum(x != y for x, y in zip(p, p0))
    say("wall at", pos(), "skill 0 again", differ(picture()))
    for v in (19, 20, 0):
        skill(party, v); say("  skill", v, "bytes that differ", differ(picture()))

    console("warp 88 100"); b.key(ENTER)
    b.wr(A(0x5880A7), b"\x90\x90"); b.wr(A(0x5880DD), b"\x90\x90"); b.wr(A(0x587F30), roll)
    for i in range(12):
        if mode() == 2:
            break
        b.key(37 if i % 2 else 38, 0.4); time.sleep(0.6)
    time.sleep(1.5)
    say("at", pos(), "mode", mode())


def rounds(say):
    party, screen = b.ptr(A(0x6C34B0)), b.ptr(A(0x6C36B8))
    table = b.ptr(screen + 0x4DD)
    slots = [b.ptr(table + 13 * i) for i in range(44)]
    foes = [r for r in slots if 0 < r < 0x7FFF0000 and b.ptr(r + 0x18) & 8]
    say("foes", [b.rd(r + 0x20, 1)[0] for r in foes])
    end, tally = A(0x5C4C7F), A(0x6C7FE0)
    old = bytes.fromhex("83c4183bec")
    assert b.rd(end, 5) == old
    code = b.rd(A(0x401000), 0x277000)
    cave = A(0x401000) + code.find(b"\xcc" * 24, 0x9000) + 2
    stub = bytes.fromhex("0fb6c8ff048d") + struct.pack("<I", tally) + old
    b.wr(cave, stub + b"\xe9" + struct.pack("<i", end + 5 - (cave + len(stub) + 5)))
    b.wr(end, b"\xe9" + struct.pack("<i", cave - (end + 5)))
    for v in (0, 100, 0, 100):
        skill(party, v)
        for i in range(8):
            r = party + i * 0x43C
            w16(cond(r, 1), 20000); w16(cond(r, 1) + 4, 20000)
            for n in (7, 8, 10, 11, 16, 22):
                w16(cond(r, n), 0)
        for r in foes:
            w16(cond(r, 1), 30000); w16(cond(r, 1) + 4, 30000); w16(cond(r, 22), 900); w16(cond(r, 25), 900)
            b.wr(r + 0x31, b"\0")
        b.wr(tally, bytes(8))
        b.key(ord("P")); time.sleep(0.6); b.click(513, 493); time.sleep(0.4); b.key(ESCAPE); time.sleep(0.5)
        b.click(395, 597); time.sleep(2.5)
        no, yes = struct.unpack("<ii", b.rd(tally, 8))
        say("  Invisible, skill", v, "may strike", yes, "of", yes + no)
        b.key(ENTER); time.sleep(0.3)
    b.wr(end, old)


if __name__ == "__main__":
    with open(b.out, "w") as f:
        def say(*a):
            print(*a, file=f, flush=True)
        try:
            main(say); say("done")
        except Exception as e:
            say("error", repr(e))

"""winbuff.py PID BASE_HEX OUT -- the buffs mod on native Windows. Runs inside the RDP session like wincast.py, from
the main menu: Quick Start, members 1 and 3 learn the listed spells and get magic, then V and T, a click on each button
(nothing left to cast) and the pointer on an icon. OUT gets the party effects after each step."""
import ctypes as C, struct, sys, time
from ctypes import wintypes as W

pid, base, out = int(sys.argv[1]), int(sys.argv[2], 16), sys.argv[3]
k, u = C.WinDLL("kernel32", use_last_error=True), C.WinDLL("user32")
k.OpenProcess.restype = W.HANDLE
k.ReadProcessMemory.argtypes = [W.HANDLE, C.c_void_p, C.c_void_p, C.c_size_t, C.c_void_p]
k.WriteProcessMemory.argtypes = k.ReadProcessMemory.argtypes
h = k.OpenProcess(0x438, False, pid)


def rd(a, n):
    b = C.create_string_buffer(n)
    if not k.ReadProcessMemory(h, a, b, n, None):
        raise OSError(f"read {a:#x}: {C.get_last_error()}")
    return b.raw


def wr(a, b):
    if not k.WriteProcessMemory(h, a, b, len(b), None):
        raise OSError(f"write {a:#x}: {C.get_last_error()}")


ptr = lambda a: struct.unpack("<I", rd(a, 4))[0]


def window():
    """The game's window: its largest visible top-level one."""
    found = []

    @C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def each(w, _):
        p, r = W.DWORD(), W.RECT()
        u.GetWindowThreadProcessId(w, C.byref(p)); u.GetWindowRect(w, C.byref(r))
        if p.value == pid and u.IsWindowVisible(w):
            found.append(((r.right - r.left) * (r.bottom - r.top), w))
        return True
    u.EnumWindows(each, 0)
    return max(found)[1]


# Input goes to the window as messages: a dialog of another program over the game then stays untouched.
win = window()


def key(vk, t=0.12):
    sc = u.MapVirtualKeyW(vk, 0)
    u.PostMessageW(win, 0x100, vk, 1 | sc << 16); time.sleep(t); u.PostMessageW(win, 0x101, vk, 0xC0000001 - (1 << 32) | sc << 16)


def send(msg, wp, gx, gy):
    p = W.POINT(int(gx * 1.25), int(gy * 1.25) + 32)
    u.ScreenToClient(win, C.byref(p))
    u.PostMessageW(win, msg, wp, p.y << 16 | p.x & 0xFFFF)


def move(gx, gy):
    send(0x200, 0, gx - 3, gy - 3); time.sleep(0.05); send(0x200, 0, gx, gy); time.sleep(0.2)


def click(gx, gy):
    move(gx, gy)
    send(0x201, 1, gx, gy); time.sleep(0.12); send(0x202, 0, gx, gy)


def main(say):
    click(96, 356); time.sleep(8)
    for _ in range(8):
        key(13); time.sleep(0.3)
    time.sleep(1)
    P, S = ptr(0x6C34B0 - 0x400000 + base), ptr(0x6C36B8 - 0x400000 + base)
    table = ptr(S + 0x20A)
    eff = lambda: [struct.unpack("<i", rd(table + 8 * i, 4))[0] for i in range(22)]
    for i, spells in ((1, (125, 74, 120, 168, 7)), (3, (125, 158, 163, 140))):
        r = P + i * 0x43C
        for s in spells:
            a = r + 0x35D + (s >> 3); wr(a, bytes([rd(a, 1)[0] | 1 << (s & 7)]))
        for o in (0, 4):
            wr(r + 0x40 + 0xB * 4 + o, struct.pack("<h", 400))
    wr(P + 0x40 + 0xB * 17, struct.pack("<h", 30))
    say("start", eff())
    key(ord("V")); time.sleep(3); say("V", eff())
    key(ord("T")); time.sleep(3); say("T", eff())
    for x in (275, 742):
        click(x, 472); time.sleep(2); say("click", x, eff())
    move(312, 56)


with open(out, "w") as f:
    def say(*a):
        print(*a, file=f, flush=True)
    try:
        main(say); say("done")
    except Exception as e:
        say("error", repr(e))

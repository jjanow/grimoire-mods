# xk.py CMD...: on $DISPLAY. "g N" lock XKB group N; "s" print group; "k KEYCODE" raw XTEST press+release
import ctypes, sys, time
x = ctypes.CDLL("libX11.so.6"); t = ctypes.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(x.XOpenDisplay(None))
class St(ctypes.Structure):
    _fields_ = [(n, ctypes.c_ubyte) for n in ("group","locked_group")] + [("base_group",ctypes.c_ushort),("latched_group",ctypes.c_ushort)] + [(n, ctypes.c_ubyte) for n in ("mods","base_mods","latched_mods","locked_mods","compat_state","grab_mods","compat_grab_mods","lookup_mods","compat_lookup_mods")] + [("ptr_buttons",ctypes.c_ushort)]
a = sys.argv[1:]
while a:
    c = a.pop(0)
    if c == "g": x.XkbLockGroup(d, 0x100, int(a.pop(0))); x.XSync(d, 0)
    elif c == "s":
        st = St(); x.XkbGetState(d, 0x100, ctypes.byref(st)); print("group", st.group, "locked", st.locked_group)
    elif c == "k":
        k = int(a.pop(0)); t.XTestFakeKeyEvent(d, k, 1, 0); x.XSync(d, 0); time.sleep(0.08); t.XTestFakeKeyEvent(d, k, 0, 0); x.XSync(d, 0); time.sleep(0.2)
    elif c == "w": time.sleep(float(a.pop(0)))
x.XCloseDisplay(d)

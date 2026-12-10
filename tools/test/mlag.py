# mlag.py DISPLAY HZ SECS: mouse backlog check (s23, game-fixes `mouse_moves`). With the game at the main menu,
# send HZ XTEST motion events a second for SECS seconds (a circle over the menu picture), park the pointer, then
# take a screenshot of the picture every ~0.25 s for 8 s and print how many pixels changed from the previous one.
# HZ 0: send nothing, only watch (after postflood.exe).
# Changes after the pointer stopped mean the game's cursor is still working through queued moves.
import sys, time, ctypes, ctypes.util, subprocess, io, math
from PIL import Image, ImageChops

d = sys.argv[1]; hz = float(sys.argv[2]); secs = float(sys.argv[3])
x = ctypes.CDLL(ctypes.util.find_library('X11')); xt = ctypes.CDLL(ctypes.util.find_library('Xtst'))
x.XOpenDisplay.restype = ctypes.c_void_p
dp = ctypes.c_void_p(x.XOpenDisplay(d.encode()))
env = {'DISPLAY': d, 'PATH': '/usr/bin:/bin'}
# fit-screen calibration: picture 1920x1440 at x 760 (tools/test/README.md)
CX, CY, CW, CH = 760, 0, 1920, 1440

def shot():
    b = subprocess.run(['import', '-window', 'root', '-crop', f'{CW}x{CH}+{CX}+{CY}', 'png:-'], env=env,
                       capture_output=True).stdout
    return Image.open(io.BytesIO(b)).convert('L').resize((CW // 4, CH // 4), Image.NEAREST)

n = 0; t0 = time.time()
while hz > 0 and time.time() - t0 < secs:
    a = n / 400 * 2 * math.pi
    xt.XTestFakeMotionEvent(dp, 0, int(1720 + 500 * math.cos(a)), int(720 + 400 * math.sin(a)), 0)
    x.XFlush(dp); n += 1
    time.sleep(1 / hz)
if hz > 0:
    xt.XTestFakeMotionEvent(dp, 0, 1720, 1300, 0); x.XFlush(dp)
sent = round(time.time() - t0, 1)
prev = shot(); out = []; t1 = time.time()
while time.time() - t1 < 8:
    cur = shot()
    diff = sum(1 for p in ImageChops.difference(prev, cur).tobytes() if p > 24)
    out.append(f'{time.time() - t1:.1f}s:{diff}')
    prev = cur
print(f'sent {n} moves in {sent} s; changed pixels after stop:', ' '.join(out))

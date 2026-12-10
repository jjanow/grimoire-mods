# glide pointer from A to B in small steps at given Hz (like a real mouse), via XTEST relative motion
import sys,time,ctypes,ctypes.util
x=ctypes.CDLL(ctypes.util.find_library('X11')); xt=ctypes.CDLL(ctypes.util.find_library('Xtst'))
x.XOpenDisplay.restype=ctypes.c_void_p
d=ctypes.c_void_p(x.XOpenDisplay(sys.argv[1].encode()))
ax,ay,bx,by,hz,secs=map(float,sys.argv[2:8])
xt.XTestFakeMotionEvent(d,0,int(ax),int(ay),0); x.XFlush(d); time.sleep(0.5)
n=int(hz*secs)
for i in range(1,n+1):
    xt.XTestFakeMotionEvent(d,0,int(ax+(bx-ax)*i/n),int(ay+(by-ay)*i/n),0); x.XFlush(d); time.sleep(1/hz)

import sys,time,ctypes,ctypes.util
x=ctypes.CDLL(ctypes.util.find_library('X11')); xt=ctypes.CDLL(ctypes.util.find_library('Xtst'))
x.XOpenDisplay.restype=ctypes.c_void_p
d=x.XOpenDisplay(sys.argv[1].encode()); rate=int(sys.argv[2]); secs=float(sys.argv[3])
n=0; t0=time.time(); 
while time.time()-t0<secs:
    i=n%400
    xt.XTestFakeMotionEvent(ctypes.c_void_p(d),0,1400+(i if i<200 else 400-i),500+(i//4),0); x.XFlush(ctypes.c_void_p(d)); n+=1
    time.sleep(1/rate)
print("sent",n,"events in",round(time.time()-t0,1),"s")

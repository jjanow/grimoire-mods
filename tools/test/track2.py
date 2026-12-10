# glide test with cursor tracking. args: display hz ax ay bx by
# cursor = yellow pixels (in game picture) not present in the static-yellow mask (torches, logo)
import sys,time,subprocess,io
from PIL import Image
d=sys.argv[1]; hz=float(sys.argv[2]); ax,ay,bx,by=map(int,sys.argv[3:7])
env={'DISPLAY':d,'PATH':'/usr/bin:/bin'}
CX,CY,CW,CH=1080,240,1280,960
def shot():
    b=subprocess.run(['import','-window','root','-crop',f'{CW}x{CH}+{CX}+{CY}','png:-'],env=env,capture_output=True).stdout
    return Image.open(io.BytesIO(b)).convert('RGB').resize((CW//2,CH//2),Image.NEAREST)
def yellow(im):
    px=im.load(); return {(x,y) for y in range(im.height) for x in range(im.width) if px[x,y][0]>200 and px[x,y][1]>170 and px[x,y][2]<80}
import os
mf=os.path.join(os.path.dirname(sys.argv[0]),'static_mask.txt')
static=set(tuple(map(int,l.split())) for l in open(mf)) if os.path.exists(mf) else set()
def cur(im):
    p=[q for q in yellow(im) if not any((q[0]+i,q[1]+j) in static for i in (-1,0,1) for j in (-1,0,1))]
    if len(p)<4: return None
    return (CX+2*sum(a for a,b in p)//len(p), CY+2*sum(b for a,b in p)//len(p), len(p))
if sys.argv[7:8]==['mask']:
    s=yellow(shot()); time.sleep(1); s&=yellow(shot()); open(mf,'w').write('\n'.join(f'{a} {b}' for a,b in s)); print('mask',len(s)); sys.exit()
subprocess.run(['python3','-I',os.path.join(os.path.dirname(sys.argv[0]),'glide.py'),d,str(ax),str(ay),str(bx),str(by),str(hz),'1'])
t=time.time(); out=[]
while time.time()-t<15:
    out.append((round(time.time()-t,1),cur(shot())))
print(f'{hz:.0f}Hz glide ({ax},{ay})->({bx},{by}):', ' '.join(f'{a}s:{c[0]},{c[1]}' if c else f'{a}s:-' for a,c in out[::3]))

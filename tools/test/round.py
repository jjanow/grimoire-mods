# round.py LABEL: click BATTLE, sample the BATTLE button area; a round ends when it looks like a button again
# (mean difference from the enabled or the disabled look under 6) for 0.5 s after differing.
import os, subprocess,time,sys
D=':'+os.environ.get('GRIM_DISPLAY','41')
E={'DISPLAY':D}
def grab():
    out=subprocess.run(['import','-display',D,'-window','root','-crop','150x47+1416+1097','-colorspace','gray','gray:-'],capture_output=True).stdout
    return out
def diff(a,b): return sum(abs(x-y) for x,y in zip(a,b))/max(1,len(a))
ref=grab()
x,y=int(760+1.875*390),int(1.875*597)
subprocess.run(['xdotool','mousemove',str(x),str(y)],env=E); time.sleep(0.3)
subprocess.run(['xdotool','mousedown','1'],env=E); time.sleep(0.12); subprocess.run(['xdotool','mouseup','1'],env=E)
subprocess.run(['xdotool','mousemove',str(x+400),str(y-600)],env=E)
t0=time.time(); changed=False; back=None; log=[]
while time.time()-t0<240:
    d=diff(grab(),ref); log.append((round(time.time()-t0,1),round(d,1)))
    if d>15: changed=True; back=None
    elif changed:
        back=back or time.time()
        if time.time()-back>0.5: print(f'{sys.argv[1]}: round {back-t0:.1f} s'); break
    time.sleep(0.1)
else: print(f'{sys.argv[1]}: no end within 240 s')
open(f'runs/{sys.argv[1]}.log','w').write('\n'.join(f'{a} {b}' for a,b in log))

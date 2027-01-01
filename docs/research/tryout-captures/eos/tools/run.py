# run.py NAME DIR END "t|command" ...   (command "key:x" presses a key)
# Resets, waits until channel 1 is clicked on screen, starts the clock subs at t=0, then sends the commands.
import sys,time,os,csv
here=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,here)
from osc import Eos
name,d,end=sys.argv[1],os.path.join(here,'..',sys.argv[2]),float(sys.argv[3])
os.makedirs(d,exist_ok=True)
steps=[(float(a),b) for a,b in (x.split('|',1) for x in sys.argv[4:])]
log=open(f'{d}/{name}-osc.tsv','w')
e=Eos(log); time.sleep(0.3)
def key(k): e.send('/eos/key/'+k,1.0); time.sleep(0.1); e.send('/eos/key/'+k,0.0)
key('live'); time.sleep(0.4); key('clear_cmdline'); time.sleep(0.2)
for s in list(range(1,9))+[19,20]:
    e.cmd(f'Sub {s} At 0#'); time.sleep(0.12)
e.cmd('Chan 1 Thru 10 Sneak Time 0#'); time.sleep(0.4)
e.cmd('Chan 9#'); time.sleep(0.5); key('clear_cmdline'); time.sleep(0.5)
e.rx.clear(); deadline=time.time()+90
while not os.environ.get('AUTO') and not any(a=='/eos/out/active/chan' and str(v[0])[:1].isdigit() for _,a,v in e.rx):
    time.sleep(0.02)
    if time.time()>deadline: sys.exit('no click seen')
t0=time.time()
rows=[]
SEL=os.environ.get('SEL','1')
def send(c):
    now=time.time(); rows.append((f'{now-t0:.2f}',f'{now:.3f}',c)); e.cmd(c)
    if SEL!='0': time.sleep(0.06); e.cmd(f'Chan {SEL}#')
send('Sub 19 At Full Sneak 20#'); time.sleep(0.05); send('Sub 20 At Full Sneak 50#'); time.sleep(0.05)
key('clear_cmdline')
for t,c in sorted(steps,key=lambda s:s[0]):
    while time.time()-t0<t: time.sleep(0.005)
    if c.startswith('ramp:'):
        _,sub,dur=c.split(':'); n=int(float(dur)*20)
        rows.append((f'{time.time()-t0:.2f}',f'{time.time():.3f}',f'/eos/sub/{sub} 1.0 -> 0.0 in {dur} s ({n} steps)'))
        a=time.time()
        for i in range(1,n+1):
            while time.time()-a<i*float(dur)/n: time.sleep(0.003)
            e.send(f'/eos/sub/{sub}',1.0-i/n)
        rows.append((f'{time.time()-t0:.2f}',f'{time.time():.3f}','ramp end'))
    elif c.startswith('fire:'):
        _,sub,val=c.split(':'); now=time.time(); rows.append((f'{now-t0:.2f}',f'{now:.3f}',f'/eos/sub/{sub}/fire {val}')); e.send(f'/eos/sub/{sub}/fire',float(val))
        if SEL!='0': time.sleep(0.06); e.cmd(f'Chan {SEL}#')
    elif c.startswith('key:'): rows.append((f'{time.time()-t0:.2f}',f'{time.time():.3f}',c)); key(c[4:])
    else: send(c)
while time.time()-t0<end: time.sleep(0.05)
with open(f'{d}/{name}-commands.csv','w') as f:
    w=csv.writer(f); w.writerow(['t_rel_s','epoch_s','command']); w.writerows(rows)
print('done')

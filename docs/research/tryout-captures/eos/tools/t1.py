import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.3)
e.send('/eos/key/live',1.0); e.send('/eos/key/live',0.0); time.sleep(0.5); e.rx.clear()
e.cmd('Sub 19 At Full Sneak 20#'); time.sleep(0.5)
e.cmd('Sub 20 At Full Sneak 50#'); time.sleep(0.5)
e.cmd('Chan 6#'); t0=time.time(); time.sleep(3)
for t,a,v in e.rx:
    if a in ('/eos/out/cmd','/eos/out/active/chan') or 'wheel' in a: print('%.2f'%(t-t0),a,v)

# usage: k.py item...  "key:NAME" presses a key, anything else is a command line (end with # to execute)
import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.3); e.rx.clear()
for c in sys.argv[1:]:
    if c.startswith('key:'): e.send('/eos/key/'+c[4:],1.0); time.sleep(0.1); e.send('/eos/key/'+c[4:],0.0)
    elif c.startswith('wait:'): time.sleep(float(c[5:])); continue
    else: e.cmd(c)
    time.sleep(0.6)
    print('%-40s -> %s'%(c,[v[0] for t,a,v in e.rx if a=='/eos/out/cmd'][-1:]))
    e.rx.clear()

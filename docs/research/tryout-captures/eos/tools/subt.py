import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.5)
def key(k): e.send('/eos/key/'+k,1.0); time.sleep(0.1); e.send('/eos/key/'+k,0.0)
key('live'); time.sleep(0.4); key('clear_cmdline'); time.sleep(0.3)
for c in sys.argv[1:]:
    e.rx.clear()
    if c.startswith('get:'): e.send('/eos/get/sub/'+c[4:]); time.sleep(0.8)
    else: e.cmd(c); time.sleep(0.8)
    for t,a,v in e.rx:
        if a=='/eos/out/cmd': last=v[0]
        if a.startswith('/eos/out/get/sub') and '/fx/' not in a and '/channels' not in a: print(a,v[2:])
    if not c.startswith('get:'): print(c,'->',[v[0] for t,a,v in e.rx if a=='/eos/out/cmd'][-1:])

import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.5); e.rx.clear(); e.send('/eos/get/sub/'+sys.argv[1]); time.sleep(1)
for t,a,v in e.rx:
    if '/get/' in a: print(a,v[2:])

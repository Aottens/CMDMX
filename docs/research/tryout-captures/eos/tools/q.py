import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.5); e.rx.clear()
for a in sys.argv[1:]:
    e.send(a); time.sleep(1.0)
for t,a,v in e.rx:
    if '/get/' in a: print(a,v)

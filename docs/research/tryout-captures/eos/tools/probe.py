import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos()
e.send('/eos/get/version'); e.send('/eos/subscribe',1)
time.sleep(1.5)
for c in sys.argv[1:]:
    e.cmd(c); time.sleep(1.0)
for t,a,v in e.rx:
    if any(k in a for k in ('version','cmd','active','user','state','show','event')): print(a,v)

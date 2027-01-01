import sys,time,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(.3)
for s in (1,2,4,8): e.send(f'/eos/sub/{s}/fire',0.0); time.sleep(.1)

import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.3); e.rx.clear()
e.send('/eos/get/fx/count'); time.sleep(0.6)
n=[v[0] for t,a,v in e.rx if a=='/eos/out/get/fx/count'][-1]
for i in range(n): e.send(f'/eos/get/fx/index/{i}'); time.sleep(0.05)
time.sleep(1)
for t,a,v in e.rx:
    if a.startswith('/eos/out/get/fx/') and 'list' in a: print(a.split('/')[5], v[2:])

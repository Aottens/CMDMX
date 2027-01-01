import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.5)
for c in sys.argv[1:]:
    e.rx.clear(); e.cmd(c); time.sleep(1.2)
    w={}
    for t,a,v in e.rx:
        if a.startswith('/eos/out/active/wheel'): w[a]=v
    print(c,'->',[v[0] for t,a,v in e.rx if a=='/eos/out/cmd'][-1:],[v[0] for t,a,v in e.rx if a=='/eos/out/active/chan'][-1:])
    print('   ',[ (v[0],v[2]) for k,v in sorted(w.items(), key=lambda x:int(x[0].split('/')[-1]))])

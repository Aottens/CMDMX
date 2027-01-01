import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.3); e.rx.clear()
def show(t):
    print(t,[v[0] for _,a,v in e.rx if a=='/eos/out/cmd'][-1:])
e.cmd('Chan 3 Thru 4 Effect 915#'); time.sleep(0.6); show('apply')
e.cmd('Chan 3#'); time.sleep(0.2); e.rx.clear(); t0=time.time(); time.sleep(5)
print(' '.join('%.0f@%.1f'%(v[2],t-t0) for t,a,v in e.rx if a=='/eos/out/active/wheel/1'))
print([v for _,a,v in e.rx if 'wheel' in a][-6:])

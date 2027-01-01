import sys,time,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from osc import Eos
e=Eos(); time.sleep(0.3); e.rx.clear()
e.cmd('Chan %s#'%sys.argv[1]); t0=time.time(); time.sleep(float(sys.argv[2]))
print(' '.join('%.0f@%.1f'%(v[2],t-t0) for t,a,v in e.rx if a=='/eos/out/active/wheel/1'))

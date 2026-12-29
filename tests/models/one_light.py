"""Trial model of ENG-28..31 (specs/modules/engine-merge.md): the light of one lamp under looks of several priorities.
  python3 tests/models/one_light.py                       the cases by hand
  python3 tests/models/one_light.py all 2300 - 4          random shows: plain|chase|fader|flash|all, how many, fault, looks
Built-in faults, to see that the checks catch them: own, hold, apart, bare."""
import random, sys
T=.025
class Look:
    def __init__(s,p,lv,fin,rel,ch=None): s.p,s.lv,s.fin,s.rel,s.ch=p,lv,fin,rel,ch; s.on=None; s.f=1.; s.fl=False; s.w0=0.
    def level(s,t): return s.lv if s.ch is None or int(t/s.ch)%2==0 else 0.
    def open(s,t):
        if s.fl: return 1.
        if s.on is None: return 0.
        return s.f*(1. if s.fin<=0 else min(1,max(0,(t-s.on)/s.fin)))
    def cover(s,t):
        if s.fl: return 1.
        return 0. if s.on is None else s.open(t)+(s.f-s.open(t))*s.w0
class Lamp:
    """One rule per priority, from low to high:  light = highest(level*open) + (1 - widest open) * light below.
    What is let go stays as a look that closes: the light it gave, its fader going down over the release time."""
    def __init__(s,looks,bug=None): s.l=looks; s.g=[]; s.bug=bug; s.swop=None; s.P=sorted({l.p for l in looks})   # g: (priority, light, open, start, time)
    fade=property(lambda s:{g[0]:(g[1],g[3],g[4]) for g in s.g})
    def closing(s,p,t): return [(A*(1-(t-a)/D),H*(1-(t-a)/D)) for q,A,H,a,D in s.g if q==p and t<a+D] if s.swop is None else []
    def layers(s,t):
        u=0.; out={}
        for p in s.P:
            it=[(l.level(t)*l.open(t),l.cover(t)) for l in s.l if l.p==p and (l.on is not None or l.fl) and (s.swop is None or l is s.swop)]+s.closing(p,t)
            w=max([x[1] for x in it],default=0.); top=max([x[0] for x in it],default=0.)
            if s.bug=='hold' and it: w=1.
            out[p]=u=top+(1-w)*u
        return out
    def value(s,t): return s.layers(t)[s.P[-1]]
    def fire(s,l,t):
        """It covers from the start what its priority covered already, so nothing below shows during a change-over."""
        l.w0=0. if s.bug=='bare' else max([o.cover(t) for o in s.l if o.p==l.p]+[g[1] for g in s.closing(l.p,t)],default=0.)
        l.on=t
    def release(s,ls,t):
        s.g=[g for g in s.g if t<g[3]+g[4]]
        op=lambda p: max([l.cover(t) for l in s.l if l.p==p and l not in ls],default=0.)
        now=s.layers(t); at=max(l.p for l in ls)
        up=[g[0] for g in s.g if g[0]>at and not any(op(x)>=1 for x in s.P if at<x<=g[0])]
        if up and s.bug!='apart': at=max(up)
        below=any(l.p<at and (l.on is not None or l.fl) for l in s.l) or any(g[0]<at for g in s.g)
        if below and op(at)<1 and s.swop is None and s.bug!='apart':        # the light there is, as one look that closes
            D=max([l.rel for l in ls]+[g[3]+g[4]-t for g in s.g if g[0]<=at])
            s.g=[g for g in s.g if g[0]>at]+[(at,ls[0].lv if s.bug=='own' else now[at],1.,t,D)]
        else:
            for l in ls: s.g.append((l.p,l.level(t)*l.open(t),l.cover(t),t,l.rel))
        for l in ls: l.on=None
def show(title,looks,ev,at):
    lamp=Lamp(looks); ev=sorted(ev,key=lambda e:e[0]); i=k=0; out=[]
    for a in at:
        while k*T<=a+1e-9:
            t=k*T;k+=1
            while i<len(ev) and ev[i][0]<=t+1e-9:
                _,c,*x=ev[i];i+=1
                if c=='on': lamp.fire(looks[x[0]],t)
                elif c=='off': lamp.release([looks[j] for j in x],t)
                else: looks[x[0]].f=x[1]
            v=lamp.value(t)
        out.append(round(100*v))
    print(f"{title}: {out}")
def run(mode,N,bug,count,prios=(0,1,2,4)):
    steps=0;worst=0.;ex='';dark=0;lighter=0;notown=0;late=0
    for n in range(N):
        r=random.Random(n*7+count); q=lambda a,b: round(r.uniform(a,b)/T)*T; looks=[]
        for i in range(count):
            ch=r.choice([.25,.5]) if mode in('chase','all') and i==0 else None
            looks.append(Look(r.choice(prios),r.choice([0,.3,.5,.8,1.]),r.choice([1,2,4]),r.choice([1,2,4]),ch))
        ev=[]
        for i in range(count):
            t=q(.1,4)
            for _ in range(r.choice([1,1,2])):
                b=t+q(.025,6); ev+=[(t,'on',i),(b,'off',i)]; t=b+q(.025,3)
            if mode in('fader','all'): ev+=[(q(0,9),'f',i,r.random()) for _ in range(3)]
        if mode in('flash','all'):
            a=q(.5,6); j=r.randrange(count); sw=r.random()<.4; ev+=[(a,'fl',j,sw),(a+q(.1,1.5),'un',j)]
        ev.sort(key=lambda e:(e[0],e[1])); lamp=Lamp(looks,bug); goal=[1.]*count
        i=k=0; last=0.; end=ev[-1][0]+9; off=max(e[0] for e in ev if e[1]=='off')
        while k*T<=end:
            t=k*T;k+=1;cut=False
            while i<len(ev) and ev[i][0]<=t+1e-9:
                e=ev[i];i+=1;l=looks[e[2]]
                if e[1]=='on': lamp.fire(l,t)
                elif e[1]=='off': lamp.release([l],t)
                elif e[1]=='f': goal[e[2]]=e[3]
                elif e[1]=='fl': l.fl=True; lamp.swop=l if e[3] else None; cut=True
                else: l.fl=False; lamp.swop=None; cut=True
            for j,l in enumerate(looks): l.f+=max(-T,min(T,goal[j]-l.f))
            if looks[0].ch and int(t/looks[0].ch)!=int((t-T)/looks[0].ch): cut=True
            v=lamp.value(t); d=abs(v-last)
            if not cut:
                if d>worst: worst=d; ex=f"run {n} t {t:.3f} {last:.2f}>{v:.2f}"
                if d>24/255: steps+=1
                if t>off+T and v>last+1e-6 and not any(l.fl for l in looks):
                        lighter+=1
                        if lighter==1: ex2=(n,round(t,3),round(last,3),round(v,3))
            full=[l for l in looks if l.open(t)>=1 and (lamp.swop is None or l is lamp.swop)]
            if full:
                p=max(l.p for l in full)
                if not any(l.cover(t)>0 for l in looks if l.p>p) and not any(lamp.closing(x,t) for x in lamp.P if x>p) and v<max(l.level(t) for l in full if l.p==p)-1e-6: late+=1
            # the highest priority that is fully open, with no layer above or on it still letting go, is the light
            top=max([l.p for l in looks if l.open(t)>=1 and l.fl is False],default=None)
            if top is not None and lamp.swop is None and not any(l.cover(t)>0 for l in looks if l.p>top) and not any(lamp.closing(p,t) for p in lamp.P if p>=top):
                if abs(v-max(l.level(t)*l.open(t) for l in looks if l.p==top))>1e-6: notown+=1
            last=v
        if last>1e-6: dark+=1
    print(f"{mode:6} looks {count} fault {bug}: {N} runs, steps {steps}, largest {worst*255:.1f} DMX ({ex}), lighter after last release {lighter}, winner not shown {notown}, not dark at end {dark}, open but not there {late}",flush=True)
if len(sys.argv)>1: a=sys.argv; run(a[1],int(a[2]),None if a[3]=='-' else a[3],int(a[4]),eval(a[5]) if len(a)>5 else (0,1,2,4))
elif __name__=='__main__':
    L=Look
    show("1 High 0% in 4s over 100%      @1..5",[L(1,1,0,2),L(2,0,4,2)],[(0,'on',0),(1,'on',1)],[1,2,3,4,5])
    show("2 High 100% off over 100%, 2s  @1..4",[L(1,1,0,2),L(2,1,0,2)],[(0,'on',0),(.5,'on',1),(1,'off',1)],[1,2,3,4])
    show("3 both off together            @2,2.5,3,3.5,4",[L(1,1,0,2),L(2,1,0,2)],[(0,'on',0),(.5,'on',1),(2,'off',1),(2,'off',0)],[2,2.5,3,3.5,4])
    show("4 High off, Low 50% off 1s on  @2,2.975,3,4,5",[L(1,.5,0,2),L(2,1,0,2)],[(0,'on',0),(.5,'on',1),(2,'off',1),(3,'off',0)],[2,2.975,3,4,5])
    show("5 High 0% in 1s in a fall of 4s @1.975,2,2.5,3,3.5",[L(1,1,0,4),L(2,0,1,2)],[(0,'on',0),(1,'off',0),(2,'on',1)],[1.975,2,2.5,3,3.5])
    show("6 fader: 100% over 100%        @1,2,3",[L(1,1,0,2),L(2,1,0,2)],[(0,'on',0),(.5,'on',1),(1.5,'f',1,.5),(2.5,'f',1,0)],[1,2,3])
    show("7 fader: 0% over 100%          @1,2,3",[L(1,1,0,2),L(2,0,0,2)],[(0,'on',0),(.5,'on',1),(1.5,'f',1,.5),(2.5,'f',1,0)],[1,2,3])
    show("8 equal prio: 100% off over 50% @1,2,3",[L(1,.5,0,2),L(1,1,0,2)],[(0,'on',0),(.5,'on',1),(1,'off',1)],[1,2,3])
    for b in (None,'bare'):
        lk=[L(1,1,0,2),L(2,1,0,1),L(2,0,4,2)]; lamp=Lamp(lk,b); out=[]
        for k in range(280):
            t=k*T
            if k==0: lamp.fire(lk[0],t)
            if k==20: lamp.fire(lk[1],t)
            if k==80: lamp.fire(lk[2],t); lamp.release([lk[1]],t)
            v=lamp.value(t)
            if k in(79,100,120,160,200,240): out.append(round(100*v))
        print("9 two High looks change over, 100% to 0%, above a Low at 100%, fault",b,out)

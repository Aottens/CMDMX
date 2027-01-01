base='/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3'
import os
def S(n): return f'Go+ Sequence {n}'
def O(n): return f'Off Sequence {n}'
reset=[(0,f'FaderMaster Sequence {n} At 100') for n in range(1,9)]+[(0.5,'Off Sequence Thru'),(0.5,'ClearAll')]
def prio(n,p): return (0,f'Set Sequence {n} Property "Priority" "{p}"')
def mk(name,d,dur,steps):
    os.makedirs(f'{base}/{d}',exist_ok=True)
    body=','.join('{%s,%s}'%(t,"[==["+c+"]==]") for t,c in steps)
    open(f'{base}/tools/{name}.lua','w').write(f'dofile("{base}/tools/trial.lua")\nT("{name}","{d}",{dur},{{{body}}})\n')
on=lambda *s:[(11+0.3*i,S(n)) for i,n in enumerate(s)]
mk('1a','1a',27,reset+on(1,2)+[(14,O(2))])
mk('1a-htp','1a',27,reset+[(0.5,'Set Sequence 1 Property "Priority" "HTP"'),(0.5,'Set Sequence 2 Property "Priority" "HTP"')]+on(1,2)+[(14,O(2)),(26.5,'Set Sequence 1 Property "Priority" "LTP"'),(26.6,'Set Sequence 2 Property "Priority" "LTP"')])
mk('1b','1b',27,reset+on(1,4)+[(14,O(4))])
for n,v in (('1c-softoff','No'),('1c-softon','Yes')):
    mk(n,'1c',23,reset+[(0.5,f'Set Sequence 4 Property "SoftLTP" "{v}"')]+on(1,4)+[(14,'FaderMaster Sequence 4 At 0 Fade 5'),(22.5,'Set Sequence 4 Property "SoftLTP" "Yes"')])
for r in (1,2):
    mk(f'2a-{r}','2a',27,reset+on(1,2)+[(14,O(2)),(19,O(1))])
    mk(f'2b-{r}','2b',27,reset+on(1,4)+[(14,O(4)),(19,O(1))])
    for k,seq in (('a',3),('b',4),('c',5)):
        mk(f'3{k}-{r}',f'3{k}',27,reset+on(2)+[(14,O(2)),(17,S(seq))])
mk('4','4',28,reset+on(2)+[(14,O(2)),(17,'Fixture 1 At 10'),(21,'ClearAll')])

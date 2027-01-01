base='/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3'
def mk(name,d,dur,steps):
    s=','.join('{%s,[==[%s]==]}'%(t,c) for t,c in steps)
    open(f'{base}/tools/{name}.lua','w').write(f'dofile("{base}/tools/trial.lua")\nT("{name}","{d}",{dur},{{{s}}})\n')
reset=[(0,'Master 2.8 At 0')]+[(0,f'FaderMaster Sequence {n} At 100') for n in range(1,9)]+[(0.5,'Off Sequence Thru'),(0.5,'ClearAll'),(0.6,'Blind Off')]
hand=[(11,'Go+ Sequence 1'),(14,'Fixture 1 At 100'),(14.1,'Fixture 2 At 0')]
for n,c in (('5a-clearall','ClearAll'),('5a-offfixture','Off Fixture 1 Thru 2')):
    mk(n,'5a',31,reset+hand+[(16.5,'Master 2.8 At 100'),(18,c),(29.5,'Master 2.8 At 0')])
mk('5b','5b',31,reset+[(11,'Go+ Sequence 1'),(13,'Blind On'),(15,'Fixture 1 At 100'),(16.5,'Master 2.8 At 100'),(18,'ClearAll'),(29,'Master 2.8 At 0'),(29.5,'Blind Off')])
mk('5c','5c',34,reset+[(11,'Go+ Sequence 1'),(14,'Fixture 1 At 100'),(16.5,'Master 2.8 At 100'),(18,'ClearAll'),(21,'Blind On'),(30,'Blind Off'),(32.5,'Master 2.8 At 0')])

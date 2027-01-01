# Usage: python3 -I collect.py <tryout-dir> <name> ; takes frames newer than tools/marker, OCRs, copies as t<clock>.jpg, writes <name>-levels.csv
import sys, os, glob, subprocess, shutil, csv
base='/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3'
res='/Users/aernout/.claude/projects/-Users-aernout-dev-CMDMX--claude-worktrees-letting-go-seen-grandma3-963cf5/5425b6a1-4388-46e0-bff2-33c5d0b5d68f/tool-results'
d=os.path.join(base,sys.argv[1]); name=sys.argv[2]; os.makedirs(os.path.join(d,name),exist_ok=True)
mark=os.path.getmtime(base+'/tools/marker')
files=[f for f in glob.glob(res+'/*.jpg') if os.path.getmtime(f)>mark]
out=subprocess.run([base+'/tools/ocr']+files,capture_output=True,text=True,check=True).stdout
rows=[]
for line in out.splitlines():
    p=line.split('\t'); 
    if p[1]=='?': continue   # full screenshots or frames without clock
    rows.append((float(p[1]),p[2:6],p[0]))
rows.sort()
cmds=list(csv.reader(open(os.path.join(d,name+'-commands.csv'))))[1:]
with open(os.path.join(d,name+'-levels.csv'),'w') as o:
    o.write('clock_s,f1,f2,f3,f4,frame\n')
    for t,v,f in rows:
        fn=f't{t:06.2f}.jpg'; shutil.copy(f,os.path.join(d,name,fn)); o.write(f'{t:.2f},{",".join(v)},{name}/{fn}\n')
print('commands:',' | '.join(f'{c[0]} {c[2]}' for c in cmds))
print('frames',len(rows),'skipped',len(files)-len(rows))
for t,v,f in rows: print(f'{t:6.2f} '+' '.join(v))

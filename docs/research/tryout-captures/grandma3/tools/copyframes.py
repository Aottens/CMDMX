import os,glob,shutil,sys
base=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
res='/Users/aernout/.claude/projects/-Users-aernout-dev-CMDMX--claude-worktrees-letting-go-seen-grandma3-963cf5/5425b6a1-4388-46e0-bff2-33c5d0b5d68f/tool-results'
m=os.path.getmtime(base+'/tools/marker')
fs=sorted((f for f in glob.glob(res+'/*.jpg') if os.path.getmtime(f)>m),key=os.path.getmtime)
d=os.path.join(base,sys.argv[1]); os.makedirs(d,exist_ok=True)
for i,f in enumerate(fs,1): shutil.copy(f,f'{d}/frame-{i:02d}.jpg')
print(len(fs),'frames')

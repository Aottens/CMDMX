# copy.py DIR : copy all frames newer than tools/marker into DIR/raw, then touch marker
import os,glob,shutil,sys
here=os.path.dirname(os.path.abspath(__file__))
res='/Users/aernout/.claude/projects/-Users-aernout-dev-CMDMX--claude-worktrees-letting-go-seen-grandma3-963cf5/5425b6a1-4388-46e0-bff2-33c5d0b5d68f/tool-results'
m=os.path.getmtime(here+'/marker')
fs=sorted((f for f in glob.glob(res+'/*.jpg') if os.path.getmtime(f)>m),key=os.path.getmtime)
d=os.path.join(here,'..',sys.argv[1],'raw'); os.makedirs(d,exist_ok=True)
for i,f in enumerate(fs,1): shutil.copy2(f,f'{d}/frame-{i:03d}.jpg')
os.utime(here+'/marker'); print(len(fs),'frames')

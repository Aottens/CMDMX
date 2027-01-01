import sys,os,glob,shutil
# save.py RUN SINCE_MS : copy captured frames with a blob time >= SINCE_MS into magicq/RUN/
res='/Users/aernout/.claude/projects/-Users-aernout-dev-CMDMX--claude-worktrees-letting-go-seen-grandma3-963cf5/5425b6a1-4388-46e0-bff2-33c5d0b5d68f/tool-results'
base=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
d=os.path.join(base,sys.argv[1]); os.makedirs(d,exist_ok=True)
since=int(sys.argv[2]); n=0
for f in sorted(glob.glob(res+'/mcp-computer-use-blob-*.jpg'),key=os.path.getmtime):
    t=int(f.split('blob-')[1].split('-')[0])
    if t>=since and os.path.getsize(f)<45000:
        n+=1; shutil.copy(f,f'{d}/frame-{n:02d}-{t}.jpg')
print(n,'frames ->',d)

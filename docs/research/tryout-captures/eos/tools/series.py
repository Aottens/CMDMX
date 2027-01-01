# series.py DIR/NAME CH : level of the selected channel CH over time, from the OSC log, t relative to clock start
import sys,csv,ast,re
base=sys.argv[1]; ch=sys.argv[2] if len(sys.argv)>2 else '1'
rows=list(csv.reader(open(base+'-commands.csv')))[1:]
t0=float(rows[0][1])-float(rows[0][0])
cur=None; out=[]
for line in open(base+'-osc.tsv'):
    t,a,v=line.rstrip('\n').split('\t'); v=ast.literal_eval(v); t=float(t)-t0
    if a=='/eos/out/active/chan': cur=str(v[0]).split(' ')[0]
    if a=='/eos/out/active/wheel/1' and cur==ch and t>=0: out.append((t,v[2]))
for t,c,*r in [(float(r[0]),r[2]) for r in rows[2:]]: print('CMD %.2f %s'%(t,c))
prev=None
print(' '.join('%.0f@%.1f'%(l,t) for t,l in out if not (prev==(prev:=round(l)))) if out else 'no data')

# artlisten.py OUT [SECONDS] : log ArtDmx packets arriving on 127.0.0.1:6454 (channels 1-12, on change)
import socket,sys,time,struct
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEPORT,1)
s.bind(('127.0.0.1',6454)); s.settimeout(0.5)
out=open(sys.argv[1],'w',buffering=1); end=time.time()+float(sys.argv[2] if len(sys.argv)>2 else 36000)
last={}; beat={}
while time.time()<end:
    try: d,a=s.recvfrom(2000)
    except socket.timeout: continue
    t=time.time()
    if d[:8]!=b'Art-Net\0': continue
    op=struct.unpack('<H',d[8:10])[0]
    if op!=0x5000: out.write(f'{t:.3f}\top {op:#x}\t{a[0]}\n'); continue
    u=d[14]|d[15]<<8; v=tuple(d[18:30])
    if last.get(u)!=v or t-beat.get(u,0)>5:
        last[u]=v; beat[u]=t; out.write(f'{t:.3f}\tu{u}\t{" ".join(map(str,v))}\t{a[0]}\n')

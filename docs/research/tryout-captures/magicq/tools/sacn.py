# sacn.py OUT [SECONDS] : log sACN (E1.31) data packets on 127.0.0.1:5568: every packet's time and sequence, channels 1-12
import socket,time,sys
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
for o in (socket.SO_REUSEADDR,socket.SO_REUSEPORT): s.setsockopt(socket.SOL_SOCKET,o,1)
s.bind(('127.0.0.1',5568)); s.settimeout(0.5)
out=open(sys.argv[1],'w',buffering=1); end=time.time()+float(sys.argv[2] if len(sys.argv)>2 else 36000)
while time.time()<end:
    try: d,a=s.recvfrom(2000)
    except socket.timeout: continue
    if d[4:13]!=b'ASC-E1.17' or len(d)<126: continue
    u=d[113]<<8|d[114]
    out.write(f'{time.time():.3f}\t{u}\t{d[111]}\t{" ".join(map(str,d[126:138]))}\n')

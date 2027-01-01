# count.py SECONDS : count every datagram reaching 127.0.0.1:6454 and broadcasts reaching 0.0.0.0:6454
import socket,select,time,sys,collections
def mk(ip):
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
    for o in (socket.SO_REUSEADDR,socket.SO_REUSEPORT,socket.SO_BROADCAST): s.setsockopt(socket.SOL_SOCKET,o,1)
    s.bind((ip,6454)); return s
socks={mk('127.0.0.1'):'lo-bound',mk('0.0.0.0'):'any-bound'}
c=collections.Counter(); end=time.time()+float(sys.argv[1])
while time.time()<end:
    for s in select.select(list(socks),[],[],0.2)[0]:
        d,a=s.recvfrom(3000); k=(socks[s],a[0],len(d),int.from_bytes(d[8:10],'little'))
        c[k]+=1
for k,n in sorted(c.items()): print(k,'count',n,'payload bytes',n*k[2])

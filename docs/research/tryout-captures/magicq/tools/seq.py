# seq.py SECONDS : who receives what, with the ArtDmx sequence and universe
import socket,select,time,sys
def mk(ip):
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
    for o in (socket.SO_REUSEADDR,socket.SO_REUSEPORT,socket.SO_BROADCAST): s.setsockopt(socket.SOL_SOCKET,o,1)
    s.bind((ip,6454)); return s
socks={}
for ip in ('127.0.0.1','<address of interface 1>','<address of interface 2>','0.0.0.0'): socks[mk(ip)]=ip
end=time.time()+float(sys.argv[1]); t0=time.time()
while time.time()<end:
    for s in select.select(list(socks),[],[],0.2)[0]:
        d,a=s.recvfrom(3000)
        print('%.2f bound=%s from=%s:%d op=%#x seq=%d phys=%d uni=%d len=%d'%(time.time()-t0,socks[s],a[0],a[1],d[9]<<8|d[8],d[12],d[13],d[14]|d[15]<<8,len(d)))

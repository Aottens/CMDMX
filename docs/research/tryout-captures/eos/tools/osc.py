# OSC 1.1 (SLIP framing) to Eos on 127.0.0.1:3037.
import socket,struct,time,sys,csv,os,threading
def pad(b): return b+b'\0'*(4-len(b)%4)
def msg(addr,*args):
    tags=','; data=b''
    for a in args:
        if isinstance(a,str): tags+='s'; data+=pad(a.encode())
        elif isinstance(a,int): tags+='i'; data+=struct.pack('>i',a)
        else: tags+='f'; data+=struct.pack('>f',a)
    return pad(addr.encode())+pad(tags.encode())+data
def slip(p): return b'\xc0'+p.replace(b'\xdb',b'\xdb\xdd').replace(b'\xc0',b'\xdb\xdc')+b'\xc0'
def parse(p):
    def s(i):
        j=p.index(b'\0',i); return p[i:j].decode('utf8','replace'), (j+4)&~3
    addr,i=s(0); tags,i=s(i); out=[]
    for t in tags[1:]:
        if t=='s': v,i=s(i)
        elif t=='i': v=struct.unpack('>i',p[i:i+4])[0]; i+=4
        elif t=='f': v=round(struct.unpack('>f',p[i:i+4])[0],3); i+=4
        elif t=='T': v=True
        elif t=='F': v=False
        else: v='<%s>'%t
        out.append(v)
    return addr,out
class Eos:
    def __init__(self,log=None):
        self.s=socket.create_connection(('127.0.0.1',3037),timeout=5)
        self.rx=[]; self.log=log; self.run=True
        self.t=threading.Thread(target=self._read,daemon=True); self.t.start()
    def _read(self):
        buf=b''
        while self.run:
            try: d=self.s.recv(65536)
            except socket.timeout: continue
            except OSError: break
            if not d: break
            buf+=d
            while b'\xc0' in buf:
                p,buf=buf.split(b'\xc0',1)
                if not p: continue
                p=p.replace(b'\xdb\xdc',b'\xc0').replace(b'\xdb\xdd',b'\xdb')
                try: a,v=parse(p)
                except Exception: continue
                now=time.time(); self.rx.append((now,a,v))
                if self.log: self.log.write('%.3f\t%s\t%s\n'%(now,a,v)); self.log.flush()
    def send(self,addr,*args):
        self.s.sendall(slip(msg(addr,*args)))
    def cmd(self,text): self.send('/eos/newcmd',text)

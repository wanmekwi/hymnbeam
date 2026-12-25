"""sweep.py LIB MODEL: many settings, alignments kept between them (memory grows: a bench, not the app)"""
import sys,itertools,pickle; from score import *
class Memo(Messages):
    def __init__(s,p): super().__init__(p); s.A={}; s.K={}; s.V={}
    def align(s,W,V):
        k=(tuple(W),id(V)); r=s.A.get(k)
        if r is None: r=s.A[k]=super().align(W,V)
        return r
    def stems(s,i):                                             # never forgotten, so its id() stays its own
        if i not in s.V: s.V[i]=super().stems(i)
        return s.V[i]
    def candidates(s,W,n=6,inside=()):
        k=(tuple(W),tuple(inside)); r=s.K.get(k)
        if r is None: r=s.K[k]=super().candidates(W,n,inside)
        return r
if __name__=='__main__':
    lib=Memo(sys.argv[1]); m=sys.argv[2]; at=json.load(open(sys.argv[1]+'.json'))['at']; D={}
    for svc in('mar','aug'):
        R=rows(svc,m); D[svc]=(R,*readings(svc,at))
    for kw in eval(sys.argv[3]):
        for svc in D:
            R,G,o=D[svc]; G=[dict(q) for q in G]; ev,up,w=play(lib,R,**kw); r=score(G,o,R,ev,up); print(json.dumps(kw),svc,line(r),flush=True)
            if len(sys.argv)>4: print('   missed',r['missed'],*[(k,e[0],e[1],lib.where(e[2]),e[3]) for k in('false','near','quote') for e in r[k]],sep='\n      ',flush=True)

import sys; from score import *
lib=Messages(sys.argv[1]); svc,a,b=sys.argv[2],float(sys.argv[3]),float(sys.argv[4]); st=int(sys.argv[5]) if len(sys.argv)>5 else 3
f=Quotes(lib,open=30,words=9,margin=8)
for t,x,g in rows(svc):
    if t<a-25 or t>b: continue
    e=f.update(t,x,g)
    if e: print('   EVENT',e[0].kind,lib.name(e[0].id),e[0].score)
    if t>=a and int(t)%st==0:
        H=[w for y in f.ear.w for w in words(spoken(y[0]))]; W=[stem(w) for w in H]; C=lib.candidates(H)
        print(t,int(g),' '.join(H)); print('    ',f.current(t),[(lib.where(i),round(z.score,1),z.m,z.run,z.a1-z.a0+1,z.v0) for i,z in sorted(((i,lib.align(W,lib.stems(i))) for i in C),key=lambda q:-q[1].score)[:3]])

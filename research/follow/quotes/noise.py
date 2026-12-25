"""How much a paragraph can score by chance: best cold alignment every 2 s of speech outside every Bible label"""
import sys,collections; from score import *
lib=Messages(sys.argv[1]); at=json.load(open(sys.argv[1]+'.json'))['at']
for svc in('mar','aug'):
    R=rows(svc,sys.argv[2] if len(sys.argv)>2 else 'base'); G,o=readings(svc,at); L=labels(svc); ear=Ear(); top=[]; w=0
    for t,x,g in R:
        if g: ear=Ear(); continue
        ear.hear(t,x,20.)
        if int(t)%2 or any(a-5<=t<=b+25 for q in G for a,b in q['on']) or any(-5<t-l[0]<30 for l in L): continue
        H=[z for y in ear.w for z in words(spoken(y[0]))]; W=[stem(z) for z in H]; w+=1
        C=lib.candidates(H); F=sorted(((lib.align(W,lib.stems(i)),i) for i in C),reverse=True)[:2]
        if F: f=F[0][0]; top.append((round(f.score,1),f.m,f.run,round(f.m/(f.a1-f.a0+1),2),round(F[1][0].score,1) if len(F)>1 else 0,t,' '.join(H[f.a0:f.a1+1])))
    s=sorted(q[0] for q in top); print(svc,w,'windows; best score median, 90, 99, 99.9 %, max',s[len(s)//2],s[int(len(s)*.9)],s[int(len(s)*.99)],s[int(len(s)*.999)],s[-1])
    seen=set()
    for q in sorted(top,reverse=True):
        k=int(q[5]//20)
        if k in seen: continue
        seen.add(k); print('  ',q)
        if len(seen)>11: break

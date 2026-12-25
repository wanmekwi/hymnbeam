"""how many of a verse's words the engine got while it was read: the measured mishearing rate"""
from score import *
import bible; B=bible.Bible(REPO+'src-tauri/kjv.json'); lib=Messages('small.db'); R={}
nm={B.name(r):i for i,r in enumerate(B.ref)}
for m in('base','tiny'):
    a=b=0
    for svc in('mar','aug'):
        ear=Ear(); J={}
        L=[l for l in labels(svc) if l[1]=='read']; rr=rows(svc,m)
        for t,k,r in L:
            i=nm[r[0]]; n=nwords(r[0]); best=0; ear=Ear()
            for z,x,g in rr:
                if t-3<=z<=t+n/2+12: ear.hear(z,x,90); W=[stem(w) for y in ear.w for w in words(spoken(y[0]))]
            V=B.v[i]; import difflib; best=sum(q.size for q in difflib.SequenceMatcher(None,V,W,False).get_matching_blocks()); a+=best; b+=len(V)
    print(m,'verse words heard exactly (stems):',round(a/b,3))

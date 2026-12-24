# reference: align big-model words (with times) to each song's lyrics -> verse start times
import os,json,glob,sys,numpy as np
from follow import *
def words(svc):
    r=[]
    for f in sorted(glob.glob(os.environ['FOLLOW_DATA']+f'/out/{svc}.turbo.*.jsonl')):
        for l in open(f):
            for s,e,w,p in json.loads(l)['w']:
                for q in W(w): r.append((s,e,q,p))
    return sorted(r)
def align(ws,so):
    """global Viterbi: each heard word -> lyric word or junk"""
    n=so.n;m=len(ws);J=np.log(so.J);T=np.zeros((m,n),np.int32);D=np.full(n,-1.)
    M=np.array([[sim(w[2],y) for y in so.w] for w in ws])
    for i in range(m):
        nD=np.empty(n);bk=np.empty(n,np.int32); best_end=int(np.argmax(D)); 
        for p in range(n):
            k=so.sl[p];c=[(D[p]-.45,p)]                      # junk/hold
            for g in (1,2,3):
                if p-g>=0 and so.sl[p-g]==k: c.append((D[p-g]+M[i,p]-.25*(g-1),p-g))
            if p-so.start[k]<2:
                ev=D[so.end]+J[:,k]*.35-.3; a=int(ev.argmax()); c.append((ev[a]+M[i,p]-.2*(p-so.start[k]),so.end[a]))
                c.append((D[best_end]-3.2+M[i,p],best_end))
            v,b=max(c);nD[p]=v;bk[p]=b
        D=nD;T[i]=bk
    p=int(D.argmax());path=[]
    for i in range(m-1,-1,-1): path.append(p);p=T[i,p]
    return path[::-1],D.max()/m
def verses(ws,so):
    path,s=align(ws,so);o=[];pv=None
    for i,p in enumerate(path):
        k=int(so.sl[p]); 
        if pv is None or k!=so.sl[pv] or (p<pv-3): o.append(dict(t=ws[i][0],k=k,off=p-so.start[k]))
        pv=p
    return o,s

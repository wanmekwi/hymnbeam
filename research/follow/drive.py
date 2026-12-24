# live simulation: only uses text heard up to each moment. Emits slide decisions with the time they'd appear.
import os,json,glob,sys,collections,numpy as np
from follow import *
def load(svc,tag='base.en.w6h1'):
    r={}
    for f in glob.glob(os.environ['FOLLOW_DATA']+f'/out/{svc}.{tag}.*jsonl'):
        for l in open(f): d=json.loads(l); r[d['t']]=d
    return [r[k] for k in sorted(r)]
def run(rows,lat=1.0,verbose=0,P=dict(on=26,ratio=1.25,drop=14,need=.55,beat=1.5,first=3,next=5)):
    cur=None;shown=None;log=[];hist=collections.deque(maxlen=22);last=None;low=0;cache={};streak=collections.Counter();best=.5
    for d in rows:
        t=d['t']; 
        if last and t-last>3: cur=None;hist.clear()
        dt=min(3,t-last) if last else 1; last=t
        h=dedup(W(d['text'])); hist.append(h)
        # which song: score every phrase of the last ~22 s
        c=collections.Counter()
        for j,q in enumerate(list(hist)[::-1]):
            if len(q)>=3 and j%3==0:
                for s,i in score(q): c[i]+=s*(.94**j)
        top=c.most_common(6); 
        if top:
            i,s=top[0]; alt=next((v for k,v in top[1:] if songs[k]['title'][:9].lower()!=songs[i]['title'][:9].lower()),0)
            mine=c.get(cur.i,0) if cur else 0
            fam=lambda a,b:songs[a]['title'][:9].lower()==songs[b]['title'][:9].lower()
            ok=s>P['on'] and s>P['ratio']*alt and (cur is None or (i!=cur.i and not fam(i,cur.i) and s>P['beat']*mine+10))
            n=streak[i]+1 if ok else 0; streak.clear(); streak[i]=n
            if ok and n>=(P['first'] if cur is None else P['next']):
                cur=cache.get(i) or Song(i); cur.reset(); cache[i]=cur
                for q in list(hist)[-6:]: cur.hear(' '.join(q),1)
        if cur is None: continue
        cur.hear(d['text'],dt)
        low=.9*low+.1*cur.sup
        pr=cur.ahead(lat); k=int(pr.argmax()); 
        new=(cur.i,k)
        if new!=shown and pr[k]>P['need']:
            shown=new; log.append((t+lat,cur.i,k,float(pr[k])))
            if verbose: print(f"{int((t+lat)//60)}:{(t+lat)%60:04.1f} p={pr[k]:.2f} {cur.title[:26]:26s} [{cur.lab[k]}] {songs[cur.i]['verses'][k]['text'][:38]!r} << {d['text'][:60]}")
    return log
if __name__=='__main__': run(load(sys.argv[1]),verbose=1)

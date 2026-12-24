import json,sys
from ref import *; from drive import *
fam=lambda a,b:songs[a]['title'][:9].lower()==songs[b]['title'][:9].lower()
# which hymn is sung when: read by me from the big-model transcript
# mar: 15 Mar 2026. Tuned on. Times in seconds.
SEG={'mar':[(1030,1189,'I saw the light'),(1400,1662,'We are more than conquerors'),(1662,1862.5,'We are heirs'),(1862.5,2136,'One of them'),(2136,2262,'Jesus set me free')]}
def find(t): return next(i for i,s in enumerate(songs) if s['title'].lower()==t.lower())
def truth(svc):
    ws=words(svc);o=[]
    for a,b,t in SEG[svc]:
        so=Song(find(t)); w=[x for x in ws if a<=x[0]<b]
        if len(w)<5: continue
        v,s=verses(w,so)
        o+=[dict(t=x['t'],i=so.i,k=x['k'],off=int(x['off'])) for x in v]+[dict(t=w[-1][1]+1,i=None,k=None,off=0)]
    return o
def at(a,t):
    r=None
    for x in a:
        if x[0]<=t: r=x
        else: break
    return r
def evaluate(log,tr,lim=1.5):
    v=[x for x in tr if x['i'] is not None and x['off']<=2]; ok=0;rows=[]
    same=lambda d,x:d and d[1]==x['i'] and d[2]==x['k']
    for x in v:
        g=same(at(log,x['t']+lim),x); ok+=bool(g)
        nx=next((y['t'] for y in tr if y['t']>x['t']),1e9)
        d=next((l for l in log if x['t']-6<l[0]<nx and same(l,x)),None); rows.append((x,g,None if d is None else d[0]-x['t']))
    T=[(x['t'],x['i'],x['k']) for x in tr]; hit=tot=wrong=ws=0
    t=T[0][0]; end=T[-1][0]
    while t<end:
        r=at(T,t); 
        if r and r[1] is not None:
            tot+=1; d=at(log,t); hit+=bool(d and d[1:3]==r[1:3])
        t+=.25
    for l in log:
        near=[at(T,l[0]+e) for e in (-3,0,3)]
        if not any(n and n[1:3]==(l[1],l[2]) for n in near): wrong+=1; ws+=not any(n and n[1]==l[1] for n in near)
    return dict(verses=len(v),ontime=ok,time_right=round(hit/max(tot,1),3),wrong_slides=wrong,wrong_song=ws),rows
if __name__=='__main__':
    svc=sys.argv[1];tr=truth(svc);log=run(load(svc));r,rows=evaluate(log,tr)
    for x,g,d in rows: print(f"{int(x['t']//60)}:{x['t']%60:04.1f} {songs[x['i']]['title'][:24]:24s} {songs[x['i']]['verses'][x['k']]['label']:9s} off{x['off']} {'OK ' if g else '-- '} {'' if d is None else f'{d:+.1f}s'}")
    print(r)

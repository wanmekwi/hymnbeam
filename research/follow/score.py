import json,sys
from ref import *; from drive import *
fam=lambda a,b:songs[a]['title'][:9].lower()==songs[b]['title'][:9].lower()
# which hymn is sung when: read by me from the big-model transcript
# mar: 15 Mar 2026. Tuned on. Times in seconds.
SEG={'mar':[(562,763,822),(1030,1189,'I saw the light'),(1400,1662,'We are more than conquerors'),(1662,1862.5,'We are heirs'),(1862.5,2136,'One of them'),(2136,2262,'Jesus set me free'),(2490,2572.5,886),(7376,7672,615)],
 # aug: 24 Aug 2025. Two songs are in the library twice; the copy without Dutch verses is taken (number = place in library)
 'aug':[(85,398,'When we all get to heaven'),(404.5,692,1281),(768,947,1336),(985,1295,'Lift him up'),(1574,1681,'He paid the debt'),(6926,7056,315),(7070,7256,96)],
 # jan: 18 Jan 2026. CHECK ONLY. 1399-1505 is a verse the library does not have
 'jan':[(800,927,'Because he lives'),(1142,1267,'Mine, mine, mine'),(1279,1313,'Mine, mine, mine'),(1506,1610,'Sweet Jesus'),(1634,1894,1055),(1957,2144,1014),(2160,2320,"There's never been a day")]}
def find(t): return next(i for i,s in enumerate(songs) if s['title'].lower()==t.lower())
def truth(svc,fixed=True):
    ws=words(svc);o=[]
    for a,b,t in SEG[svc]:
        so=Song(t if isinstance(t,int) else find(t)); w=[x for x in ws if a<=x[0]<b]
        if len(w)<5: continue
        v,s=verses(w,so)
        o+=[dict(t=x['t'],i=so.i,k=x['k'],off=int(x['off'])) for x in v]+[dict(t=w[-1][1]+1,i=None,k=None,off=0)]
    return fix(svc,o) if fixed else o
def at(a,t):
    r=None
    for x in a:
        if x[0]<=t: r=x
        else: break
    return r
def alike(tr,log):
    """slides with the same words count as the same slide (songs held twice, a chorus typed in twice)"""
    import difflib
    tx=lambda i,k:W(songs[i]['verses'][k]['text']); T={(x['i'],x['k']) for x in tr if x['i'] is not None}; m={}
    for l in log:
        q=(l[1],l[2])
        if q not in m: m[q]=next((c for c in sorted(T) if c==q),None) or next((c for c in sorted(T) if difflib.SequenceMatcher(None,tx(*q),tx(*c)).ratio()>=.9),q)
    n={}
    for c in sorted(T): n[c]=next((d for d in sorted(T) if difflib.SequenceMatcher(None,tx(*c),tx(*d)).ratio()>=.9),c)
    return [dict(x,i=n[x['i'],x['k']][0],k=n[x['i'],x['k']][1]) if x['i'] is not None else x for x in tr],[(l[0],*n.get(m[l[1],l[2]],m[l[1],l[2]]),*l[3:]) for l in log]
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
    svc=sys.argv[1];tr=truth(svc);old=truth(svc,False);rows=gate(load(svc),svc)
    plan=[t if isinstance(t,int) else find(t) for _,_,t in SEG[svc]]          # the order of service, as if the operator had entered it
    r,v=evaluate(run(rows),tr)
    for x,g,d in v: print(f"{int(x['t']//60)}:{x['t']%60:04.1f} {songs[x['i']]['title'][:24]:24s} {songs[x['i']]['verses'][x['k']]['label']:9s} off{x['off']} {'OK ' if g else '-- '} {'' if d is None else f'{d:+.1f}s'}")
    for name,p in (('no list',()),('with list',plan)):
        for lat in (.5,1.,2.):
            l=run(rows,lat,plan=p); print(f'{name} lat {lat}',evaluate(l,tr)[0],'| uncorrected reference:',evaluate(l,old)[0])

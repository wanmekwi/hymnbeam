# live simulation: only uses text heard up to each moment. Emits slide decisions with the time they'd appear.
import os,json,glob,sys,collections,functools,numpy as np
from follow import *
from match import G,df,idf,inv,norm,grams
def load(svc,tag='base.en.w6h1'):
    r={}
    for f in glob.glob(os.environ['FOLLOW_DATA']+f'/out/{svc}.{tag}.*jsonl'):
        for l in open(f): d=json.loads(l); r[d['t']]=d
    return [r[k] for k in sorted(r)]
def bag(w):
    """song -> weight of the heard words and phrases it contains"""
    c=collections.Counter()
    for g in grams(w):
        if idf.get(g,0)>1.5:
            for i in inv[g]: c[i]+=idf[g]/norm[i]*10
    return c
@functools.lru_cache(100000)
def twin(a,b):
    """same or nearly the same song in the library"""
    if a==b or songs[a]['title'].lower()==songs[b]['title'].lower(): return True
    v=lambda x:sum(idf[g] for g in x); return v(G[a]&G[b])>.3*min(v(G[a]),v(G[b]))
@functools.lru_cache(None)
def plain(i):
    """share of a song's words that other library songs use too: breaks ties between a song and its bilingual copy"""
    w=[x for x in G[i] if isinstance(x,str)]; return sum(df[x]>=5 for x in w)/max(1,len(w))
P0=dict(fade=.9,ffade=.75,bagw=.08,on=5.,ratio=1.5,beat=1.3,plus=.5,first=2,next=2,need=.42,jump=.6,back=.7,settle=6,mute=4,lead=.6,hold=15,replay=14)
class Spotter:
    """Which song? Word overlap picks a few candidates; lining the heard words up with each one's lyrics decides.
    Two memories: a slow one to be sure of a song, a fast one to notice that a new song has begun"""
    def __init__(s,P): s.P=P; s.C=collections.Counter(); s.S=collections.Counter(); s.F=collections.Counter(); s.T={}; s.n=0; s.who=None
    def hear(s,h,dt,cur):
        P=s.P
        for X,f in ((s.C,P['fade']),(s.S,P['fade']),(s.F,P['ffade'])):
            for k in list(X):
                X[k]*=f**dt
                if X[k]<.01: del X[k]
        b=bag(h) if len(h)>=3 else {}
        for k,v in b.items(): s.C[k]+=.25*v
        top=[i for i,_ in s.C.most_common(6)]
        if cur is not None and cur not in top: top.append(cur)
        for i in top:
            q=s.T.get(i) or s.T.setdefault(i,Track(i)); x=[w for w in h if w not in FILL or w in q.vocab]
            if len(x)>1: e=.3*max(0,q.ends(x).max()-.8)+.25*P['bagw']*b.get(i,0); s.S[i]+=e; s.F[i]+=e
        if not top: return None
        X=s.S if cur is None else s.F; a=max(top,key=lambda i:X[i]*(.8+.2*plain(i)))
        alt=max([X[i] for i in top if i!=a and not twin(i,a)],default=0)
        if cur is None: ok=s.S[a]>P['on'] and s.S[a]>P['ratio']*alt
        else: ok=a!=cur and s.S[a]>.8*P['on'] and s.F[a]>P['beat']*max(alt,s.F[cur])+P['plus']
        s.n=s.n+1 if ok and a==s.who else int(ok); s.who=a
        return a if ok and s.n>=(P['first'] if cur is None else P['next']) else None
def run(rows,lat=1.0,verbose=0,P={},T={}):
    P={**P0,**P}; sp=Spotter(P); cur=None;shown=None;before=None;turned=0;log=[];last=None;hist=collections.deque(maxlen=P['replay']);loud=0;still=0;mute=0
    for d in rows:
        t=d['t']; gap=last is not None and t-last>20
        if gap: cur=None; sp=Spotter(P); hist.clear(); loud=0
        dt=min(10,t-last) if last else 1; last=t
        loud=max(d['rms'],loud*.995**dt); hush=d['rms']<.12*loud; still=still+dt if hush else 0
        mute=mute+dt if (d.get('ns') or 0)>.75 else 0          # the ear says: music but no voice
        h=dedup(W(d['text'])); i=sp.hear(h,dt,cur.i if cur else None)
        if i is not None:
            cur=Track(i,T)
            for q,e in hist: cur.hear(q,e)
        hist.append((d['text'],dt))
        if cur is None: continue
        if still>=3:                       # silence: nobody is singing, so nothing moves
            if still-dt<3: cur.restart()
            turn=None
        else: turn=cur.quiet<P['hold'] and mute<P['mute']; cur.hear(d['text'],dt,turn)
        pr=cur.slide()/cur.slide().sum() if turn is None else cur.ahead(lat+P['lead'],turn); k=int(pr.argmax())
        new=(cur.i,k)
        # the slide that usually comes next needs less proof than a jump
        need=P['jump'] if shown and shown[0]==cur.i and cur.order()[shown[1],k]<.3 else P['need']
        if new==before and t-turned<P['settle']: need=max(need,P['back'])      # no flapping
        if new!=shown and pr[k]>need:
            before,shown,turned=shown,new,t; log.append((t+lat,cur.i,k,float(pr[k])))
            if verbose: print(f"{int((t+lat)//60)}:{(t+lat)%60:04.1f} p={pr[k]:.2f} {cur.title[:26]:26s} [{cur.lab[k]}] {songs[cur.i]['verses'][k]['text'][:38]!r} << {d['text'][:60]}")
    return log
if __name__=='__main__': run(load(sys.argv[1]),verbose=1)

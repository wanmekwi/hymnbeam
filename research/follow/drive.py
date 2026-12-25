# live simulation: only uses text heard up to each moment. Emits slide decisions with the time they'd appear.
import os,json,glob,sys,collections,functools,numpy as np
from follow import *
from match import G,df,idf,inv,norm,grams
def load(svc,tag='base.en.w6h1'):
    r={}
    for f in glob.glob(os.environ['FOLLOW_DATA']+f'/out/{svc}.{tag}.*jsonl'):
        for l in open(f): d=json.loads(l); r[d['t']]=d
    return [r[k] for k in sorted(r)]
def gate(rows,svc):
    """adds d['sing']: is anyone singing at time t? (sing.py on the sound so far, plus how fast words come)"""
    import sing,wave
    w=wave.open(os.environ['FOLLOW_DATA']+f'/wav/{svc}.wav'); g=sing.Sing(); at=0; recent=collections.deque()
    for d in rows:
        t=d['t']
        while recent and recent[0][0]<t-5.5: recent.popleft()
        if t-at>60: g=sing.Sing(); at=t-30; w.setpos(int(at*16000)); recent.clear()      # jumped ahead: warm up again
        words=set(W(d['text'])); old=recent[0][1] if recent and t-recent[0][0]>=4.5 else set()
        x=np.frombuffer(w.readframes(max(0,int(t*16000)-w.tell())),np.int16).astype('f4')/32768; at=t
        recent.append((t,words)); g.push(x,None if g.state else len(words|old)/10); d['sing']=bool(g.state); d['psing']=float(g.p)
    return rows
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
P0=dict(fade=.9,ffade=.75,bagw=.08,on=5.,ratio=1.5,beat=1.3,plus=1.,first=2,next=2,need=.42,vague=.42,over=.7,words=2,jump=.9,back=.7,settle=6,mute=8,lead=.9,hold=30,replay=14,
        doubt=.85,cap=.6,                                      # the less was understood of late, the surer a turn must be
        linger=10,fast=14,rest=10,memo=30,soon=1.6,plan=1.3,done=1.3,
        guess=.5,sure=.9,heard=11.,look=.8,room=10,side=3)     # this line only with the sound (fit)
TFIT=dict(end=.3,nil=1.5)                                      # changes to follow.T0 with the sound
PFIT=dict(plus=.5,lead=.6)                                     # and to P0: with the sound these stay as they were measured
class Spotter:
    """Which song? Word overlap picks a few candidates; lining the heard words up with each one's lyrics decides.
    Two memories: a slow one to be sure of a song, a fast one to notice that a new song has begun"""
    def __init__(s,P,plan=()): s.P=P; s.plan=list(plan); s.pos=-1; s.sung=set(); s.done=s.talk=False; s.C=collections.Counter(); s.S=collections.Counter(); s.F=collections.Counter(); s.T={}; s.n=0; s.who=None; s.A={}
    def next(s):
        """first song of the order of service after the last one recognised"""
        return next((i for i in s.plan[s.pos+1:] if i not in s.sung),None)
    def odds(s,i):
        """the order of service makes a song likelier, never certain; songs not on it keep their usual odds"""
        return 1. if s.talk or i not in s.plan or i in s.sung else s.P['soon']*(s.P['done'] if s.done else 1) if i==s.next() else s.P['plan']
    def found(s,i):
        s.sung.add(i)
        if i in s.plan: s.pos=s.plan.index(i)
    def sound(s,h,cur,top,fit,dt):
        """the sound against a few candidate songs: best fit of late, fading"""
        P=s.P; s.A={i:a*.85**dt for i,a in s.A.items() if a>1}
        X=s.S if cur is None else s.F; c=sorted((i for i in top if i!=cur and X[i]*s.odds(i)>P['look']),key=lambda i:-X[i]*s.odds(i))[:3]
        if cur is None or s.done:
            n=[i for i in s.plan if i not in s.sung][:2] if s.pos<0 else [s.next()] ; c=[i for i in n if i is not None and i not in c][:2]+c
        room=P['room'] if cur is None else P['side']        # pieces a pass
        for i in c:
            left=room-fit.spent[-1]
            if left<1: break
            v=fit.whole(i,h,min(left,4))
            if v is not None: s.A[i]=max(s.A.get(i,0),v)
    def hear(s,h,dt,cur,fit=None):
        P=s.P
        for X,f in ((s.C,P['fade']),(s.S,P['fade']),(s.F,P['ffade'])):
            for k in list(X):
                X[k]*=f**dt
                if X[k]<.01: del X[k]
        b=bag(h) if len(h)>=3 else {}
        for k,v in b.items(): s.C[k]+=.25*v
        top=[i for i,_ in s.C.most_common(6)]
        if cur is not None and cur not in top: top.append(cur)
        top+=[i for i in s.plan if i not in top]
        for i in top:
            q=s.T.get(i) or s.T.setdefault(i,Track(i)); x=[w for w in h if w not in FILL or w in q.vocab]
            if len(x)>1: e=.3*max(0,q.ends(x).max()-.8)+.25*P['bagw']*b.get(i,0); s.S[i]+=e; s.F[i]+=e
        if fit: s.sound(h,cur,top,fit,dt)
        if not top: return None
        o={i:s.odds(i) for i in top}; X=s.S if cur is None else s.F; a=max(top,key=lambda i:X[i]*o[i]*(.8+.2*plain(i)))
        alt=max([X[i]*o[i] for i in top if i!=a and not twin(i,a)],default=0); v=X[a]*o[a]
        if cur is None: ok=s.S[a]*o[a]>P['on'] and v>P['ratio']*alt
        else: ok=a!=cur and s.S[a]*o[a]>.8*P['on'] and v>P['beat']*max(alt,s.F[cur])+P['plus']
        if fit:
            ok=ok and s.A.get(a,0)>=P['heard']                 # the sound must agree
            b=max(top,key=lambda i:s.A.get(i,0))               # nothing followed yet: a clear fit may start a song before the words do
            if cur is None and not ok and s.A.get(b,0)>=P['heard']+4 and s.A[b]>P['heard']/2+max([v for i,v in s.A.items() if i!=b and not twin(i,b)],default=0): a=b; ok=True
        s.n=s.n+1 if ok and a==s.who else int(ok); s.who=a
        return a if ok and s.n>=(P['first'] if cur is None else P['next']) else None
def run(rows,lat=1.0,verbose=0,P={},T={},plan=(),fit=None):
    """plan: songs of the order of service, if known (places in the library). d['sing'], if there, gates every change.
    fit: lyricfit.Fit, known lyrics scored against the sound of the last seconds"""
    P={**P0,**(PFIT if fit else {}),**P}; T={**(TFIT if fit else {}),**T}; sp=Spotter(P,plan); cur=None;told=None;shown=None;before=None;turned=0;log=[];last=None
    hist=collections.deque(maxlen=P['replay']);loud=0;still=0;mute=0;turn=None;seen=set();pace=collections.deque(maxlen=8);off=P['rest'];on=0
    for d in rows:
        t=d['t']
        if fit: fit.begin(t)
        gap=last is not None and t-last>20
        if gap: cur=None; hist.clear(); loud=0; off=P['rest']; q=sp; sp=Spotter(P,plan); sp.pos,sp.sung=q.pos,q.sung
        dt=min(10,t-last) if last else 1; last=t
        loud=max(d['rms'],loud*.995**dt); hush=d['rms']<.12*loud; still=still+dt if hush else 0
        mute=mute+dt if (d.get('ns') or 0)>.75 else 0          # the ear says: music but no voice
        if d.get('sing',True): on+=dt; off=0
        else: on=0; off+=dt
        # piano under talk passes for singing, but talk brings more words (14 or more in 6 s is rare in song): then the list has no say
        pace.append(len(dedup(W(d['text'])))); sp.talk=not on or max(pace)>=P['fast']
        # short drops of the singing gate inside a song we follow do not count
        singing=on>0 or (cur is not None and off<=P['linger'])
        sp.done=bool(cur and max(cur.verses) in seen)              # last verse has been up: the next planned song may follow
        h=dedup(W(d['text'])); i=sp.hear(h,dt,cur.i if cur else None,fit if on or cur else None)
        if i is not None and not on: told=(i,t); i=None         # named in talk: remember it, show nothing
        fresh=(i is None or told and i==told[0]) and on and told and t-told[1]<P['memo'] and not (cur and cur.i==told[0])
        if fresh: i=told[0]
        if on: told=None
        if i is not None and not (cur and cur.i==i):
            cur=Track(i,T); sp.found(i); seen=set()
            if fresh: cur.quiet=99                             # announced, not heard yet: wait at the top for its words
            else:
                for q,e in hist: cur.hear(q,e)
        hist.append((d['text'],dt))
        if cur is None: continue
        if still>=3 or not singing:                            # nobody is singing, so nothing moves
            if turn is not None: cur.restart()
            turn=None
        else: turn=cur.quiet<P['hold'] and mute<P['mute']; cur.hear(d['text'],dt,turn,fit and fit.follow(cur))
        if not singing: continue
        pr=cur.odds() if turn is None else cur.ahead(lat+P['lead'],turn)
        k=int(pr.argmax()); new=(cur.i,k); need=P['need']
        if shown and shown[0]==cur.i:                          # the usual next slide needs little proof, an unclear order more, a jump most
            o=cur.order()[shown[1],k]; need=P['need'] if o>.65 else P['vague'] if o>=.3 else P['jump']
            if max(cur.verses) in seen and k not in cur.ch: need=max(need,P['over'])   # all verses sung: it may just end
            if cur.on==shown[1]!=k and cur.left>=P['words']: need=2.    # words well before the end of this slide were just heard
            if need<2: need=max(need,min(P['cap'],P['doubt']-cur.grip))   # words that fit this song badly: a turn is mostly a guess, so hold still
        if new==before and t-turned<P['settle']: need=max(need,P['back'])      # no flapping
        if fit and shown and shown[0]==cur.i and need<2:       # with the sound one rule does: expected turns are easy, others hard
            need=P['need'] if o>=.3 else P['sure']
            if not cur.voice(k,shown[1]): need=max(need,P['guess'])      # a turn foreseen, not heard: only when this sure
        if new!=shown and pr[k]>need:
            before,shown,turned=shown,new,t; seen.add(k); log.append((t+lat,cur.i,k,float(pr[k])))
            if verbose: print(f"{int((t+lat)//60)}:{(t+lat)%60:04.1f} p={pr[k]:.2f} {cur.title[:26]:26s} [{cur.lab[k]}] {songs[cur.i]['verses'][k]['text'][:38]!r} << {d['text'][:60]}")
    return log
if __name__=='__main__': run(load(sys.argv[1]),verbose=1)

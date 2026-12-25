"""How well do the known lyrics fit the sound itself? (instead of: which words did Whisper write?)

The sound of the last 6 s goes through Whisper's encoder once. The decoder is then given short pieces of lyrics and
we read how likely it finds each token. The same pieces are scored against unrelated singing beforehand; the
difference is what this sound says, with the language model's own taste taken out:
    fit(piece up to word w) = sum over tokens of  log P(token | this sound) - mean log P(token | other singing)
Pieces: every two lines of every slide, and the last line of one slide followed by the first of another.

A pass may score only a few pieces (an old computer needs about 15-50 ms for each), so Fit picks them: first those
the follower thinks are being sung now, then the others in turn, so that a wrong belief is found out.

The scoring itself is research/engine/fit (FIT_BIN, FIT_MODEL). Results are kept in FOLLOW_DATA/out/fit/."""
import os,re,pickle,random,subprocess,functools,collections,numpy as np
from follow import *
OUT=os.environ['FOLLOW_DATA']+'/out/fit/'; WAV=os.environ['FOLLOW_DATA']+'/wav/'
@functools.lru_cache(None)
def lines(i): return [[re.sub(r'\s+',' ',l).strip() for l in v['text'].split('\n') if W(l)] or ['la'] for v in songs[i]['verses']]
@functools.lru_cache(None)
def pieces(i):
    """[(kind, slide, line or next slide, text)]"""
    L=lines(i)                                   # a one-line slide is sung over and over
    o=[('line',k,j,' '.join(ls[j:j+2]) if len(ls)>1 else ls[0]+' '+ls[0]) for k,ls in enumerate(L) for j in range(len(ls))]
    return o+[('cross',a,b,L[a][-1]+' '+L[b][0]) for a in range(len(L)) for b in range(len(L)) if a!=b]
PLACES=dict(mar=(1030,2262),aug=(85,1681))       # keep: stored scores depend on which songs the baseline comes from
def others(svc,seg,n=4):
    """unrelated singing, for the baseline: a few places in each song of another service. seg: score.SEG"""
    R=random.Random(5); o='aug' if svc!='aug' else 'mar'; a,b=PLACES[o]; seg={o:[x for x in seg[o] if x[1]>a and x[0]<b]}
    return [(f'{WAV}{o}.wav',round(R.uniform(a+20,b-10),1)) for a,b,_ in seg[o] for _ in range(n)]
class Ear:
    """token scores of texts against windows of one service, worked out once and kept on disk"""
    def __init__(s,svc,other,tag=None):
        s.svc=svc; s.other=other; s.tag=tag or os.path.basename(os.environ['FIT_MODEL']).split('.')[0]; s.file=f'{OUT}{svc}.{s.tag}.pkl'; s.p=None; s.new=0; s.later=False; s.want={}
        s.len,s.base,s.rows=pickle.load(open(s.file,'rb')) if os.path.exists(s.file) else ({},{},{})
    def ask(s,wav,t,texts):
        if s.p is None: s.p=subprocess.Popen([os.environ['FIT_BIN'],os.environ['FIT_MODEL'],os.environ.get('FIT_THREADS','2')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
        s.p.stdin.write('\t'.join([wav,str(t),*texts])+'\n'); s.p.stdin.flush(); o=[]
        for x in texts:
            a,b=s.p.stdout.readline().split(); s.len[x]=list(map(int,a.split(','))); o.append(np.array(b.split(','),'f4'))
        return o
    def __call__(s,t,texts):
        texts=list(dict.fromkeys(texts))
        if s.later:                                            # only note what is missing; fill() scores it in one go
            d=s.rows.get(t,{}); m=[x for x in texts if x not in d or x not in s.base]
            if m: s.want.setdefault(t,set()).update(m)
            return {x:d[x]-s.base[x] for x in texts if x in d and x in s.base}
        b=[x for x in texts if x not in s.base]
        if b:
            r=[s.ask(w,q,b) for w,q in s.other]
            for a,x in enumerate(b): s.base[x]=np.mean([y[a] for y in r],0)
        d=s.rows.setdefault(t,{}); n=[x for x in texts if x not in d]
        if n:
            for x,y in zip(n,s.ask(f'{WAV}{s.svc}.wav',t,n)): d[x]=y
        s.new+=len(b)+len(n)
        if s.new>4000: pickle.dump((s.len,s.base,s.rows),open(s.file+'~','wb')); os.replace(s.file+'~',s.file); s.new=0
        return {x:d[x]-s.base[x] for x in texts}
    def fill(s,part=48):
        """score everything noted while later was set; returns how many were missing"""
        b=sorted({x for v in s.want.values() for x in v if x not in s.base}); n=sum(map(len,s.want.values()))
        for a in range(0,len(b),part):
            q=b[a:a+part]; y=[s.ask(w,t,q) for w,t in s.other]
            for j,x in enumerate(q): s.base[x]=np.mean([v[j] for v in y],0)
        for t in sorted(s.want):
            d=s.rows.setdefault(t,{}); q=sorted(x for x in s.want[t] if x not in d)
            for a in range(0,len(q),part): d.update(zip(q[a:a+part],s.ask(f'{WAV}{s.svc}.wav',t,q[a:a+part])))
        s.want={}; s.new+=n; return n
    def save(s):
        if s.p: s.p.stdin.close(); s.p.wait(); s.p=None
        if s.new: os.makedirs(OUT,exist_ok=True); pickle.dump((s.len,s.base,s.rows),open(s.file+'~','wb')); os.replace(s.file+'~',s.file); s.new=0
class Fit:
    """what the follower asks of the ear, within a budget. likely: pieces that go to the best guesses each pass;
    turn: pieces that go round the rest; when nothing fitted last time, more go round (up to most)"""
    clip=3.; lost=10.
    def __init__(s,ear,likely=3,turn=1,most=6): s.ear=ear; s.likely,s.turn,s.most=likely,turn,most; s.spent=[]; s.used=set(); s.best=99; s.round=collections.Counter()
    def begin(s,t): s.t=t; s.spent.append(0)
    def score(s,texts):
        """cumulative fit after each token. A text never used before costs double: its baseline (one window live)"""
        texts=list(dict.fromkeys(texts)); s.spent[-1]+=len(texts)+len(set(texts)-s.used); s.used|=set(texts)
        return {x:np.cumsum(np.clip(y,-s.clip,s.clip)) for x,y in s.ear(s.t,texts).items()}
    def whole(s,i,h,room):
        """how well does any likely piece of song i fit now? Its opening, its chorus, and where the words heard point"""
        P=pieces(i); so=song(i); ch=[k for k in range(so.K) if 'chorus' in so.lab[k].lower()][:1]
        pick=[c for c,p in enumerate(P) if p[0]=='line' and p[2]==0 and p[1] in [0]+ch]
        if len(h)>1:
            e=track(i).ends(h); w=int(e.argmax())
            if e[w]>1: pick.insert(0,[c for c,p in enumerate(P) if p[0]=='line' and p[1]==so.sl[w] and so.start[p[1]]+sum(len(W(l)) for l in lines(i)[p[1]][:max(0,p[2])])<=w-1 or p[0]=='line' and p[1]==so.sl[w] and p[2]==0][-1])
        tx=[]; c=0
        for a in dict.fromkeys(P[a][3] for a in pick):
            c+=1 if a in s.used else 2
            if c<=room: tx.append(a)
        z=s.score(tx) if tx else {}; return max([float(v.max()) for v in z.values()],default=None)
    @functools.lru_cache(None)
    def where(s,i,c):
        """the word of the song that each token of piece c ends in"""
        kind,a,b,tx=pieces(i)[c]; so=song(i); L=[W(l) or ['la'] for l in lines(i)[a]]; raw=(' '+tx).encode()
        n=[max(1,len(W(raw[:e].decode(errors='ignore')))) for e in np.cumsum(s.ear.len[tx])]
        if kind=='line':
            p=so.start[a]+sum(map(len,L[:b])); return np.array([min(p+(x-1)%len(L[0]) if len(L)==1 else p+x-1,so.end[a]) for x in n])
        m=len(L[-1]); return np.array([max(so.start[a],so.end[a]-m+x) if x<=m else min(so.start[b]+x-m-1,so.end[b]) for x in n])
    def follow(s,q):
        """evidence for each word of the song that track q follows"""
        P=pieces(q.i); w=q.expect(); o=list(np.argsort(-w)); lost=s.best<s.lost; left=s.most-s.spent[-1]
        n=min(s.likely,left); pick=[c for c in o[:n] if w[c]>.01]; rest=[c for c in range(len(P)) if c not in pick]
        m=min(len(rest),left-len(pick) if lost else min(s.turn,left-len(pick)))
        if m>0: r=s.round[q.i]; pick+=[rest[(r+a)%len(rest)] for a in range(m)]; s.round[q.i]=(r+m)%len(rest)
        c=0; o=pick; pick=[]                                    # stay within the budget, new texts counted twice
        for a in o:
            c+=1 if P[a][3] in s.used else 2
            if c<=left: pick.append(a)
        E=np.zeros(q.n); z=s.score([P[c][3] for c in pick]) if pick else {}
        for c in [c for c in pick if P[c][3] in z]: np.maximum.at(E,s.where(q.i,c),z[P[c][3]])
        s.best=E.max(); return E
@functools.lru_cache(None)
def song(i): return Song(i)
@functools.lru_cache(None)
def track(i): return Track(i)

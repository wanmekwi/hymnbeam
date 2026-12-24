"""How well do the known lyrics fit the sound itself? (instead of: which words did Whisper write?)

The sound of the last 6 s goes through Whisper's encoder once. The decoder is then given short pieces of the song's
lyrics and we read how likely it finds each token. The same pieces are scored against unrelated singing beforehand;
the difference is what this sound says, with the language model's own taste taken out:
    fit(piece up to word w) = sum over tokens of  log P(token | this sound) - mean log P(token | other singing)
Pieces: every two lines of every slide, and the last line of one slide followed by the first of another.

The scoring itself is research/engine/fit (FIT_BIN, FIT_MODEL). Results are kept in FOLLOW_DATA/out/<service>.fit.pkl.
lyricfit.py <service>...  prints what the follower does with and without it."""
import os,sys,re,json,pickle,random,subprocess,tempfile,functools,numpy as np
from drive import *
OUT=os.environ['FOLLOW_DATA']+'/out/'; WAV=os.environ['FOLLOW_DATA']+'/wav/'; WIN=6
@functools.lru_cache(None)
def pieces(i):
    """[(kind, slide, line or next slide, text)]"""
    L=[[re.sub(r'\s+',' ',l).strip() for l in v['text'].split('\n') if W(l)] or ['la'] for v in songs[i]['verses']]
    # a one-line slide is sung over and over
    o=[('line',k,j,' '.join(ls[j:j+2]) if len(ls)>1 else ls[0]+' '+ls[0]) for k,ls in enumerate(L) for j in range(len(ls))]
    return o+[('cross',a,b,L[a][-1]+' '+L[b][0]) for a in range(len(L)) for b in range(len(L))]
class Fit:
    """use: run(rows,fit=Fit(service)); clip bounds what one token can say.
    near: score only slides the follower thinks at least this likely, now or next (0 = the whole song)"""
    def __init__(s,svc,clip=3.,near=.03,miss=None,lost=10.):
        s.lost=lost; s.svc=svc; s.clip=clip; s.near=near; s.miss=miss; s.asked=[]
        f=OUT+svc+'.fit.pkl'; s.D=pickle.load(open(f,'rb')) if os.path.exists(f) else dict(lens={},base={},rows={})
    def save(s): pickle.dump(s.D,open(OUT+s.svc+'.fit.pkl','wb'))
    def score(s,jobs):
        """jobs: [(wav file, end time, song)] -> token log-probabilities, all pieces of the song end to end"""
        with tempfile.TemporaryDirectory(dir=OUT) as d:
            ids=sorted({i for _,_,i in jobs}); open(d+'/p','w').writelines(f'{i}\t{p[3]}\n' for i in ids for p in pieces(i))
            open(d+'/w','w').writelines(f'{w}\t{t}\t{i}\n' for w,t,i in jobs)
            subprocess.run([os.environ['FIT_BIN'],os.environ['FIT_MODEL'],'384',os.environ.get('FIT_THREADS','3'),'448',d+'/p',d+'/w',d+'/o',d+'/k'],check=True)
            for i in ids: s.D['lens'][i]=[]
            for l in open(d+'/k'): i,x=l.rstrip('\n').split('\t'); s.D['lens'][int(i)].append(list(map(int,x.split())))
            o=np.fromfile(d+'/o','f4'); n={i:sum(map(len,s.D['lens'][i])) for i in ids}
        return np.split(o,np.cumsum([n[i] for _,_,i in jobs])[:-1])
    def fill(s,want,other):
        """score what is missing. other: [(wav, end time)] of unrelated singing, for the baseline"""
        ids=sorted({i for _,i in want}-set(s.D['base']))
        if ids:
            r=s.score([(w,t,i) for i in ids for w,t in other]); m=len(other)
            for a,i in enumerate(ids): s.D['base'][i]=np.mean(r[a*m:a*m+m],0)
        want=[x for x in want if x not in s.D['rows']]
        if want:
            for x,r in zip(want,s.score([(f'{WAV}{s.svc}.wav',t,i) for t,i in want])): s.D['rows'][x]=r
        s.save()
    @functools.lru_cache(None)
    def prep(s,i):
        """for each piece: the word of the song that each token ends in"""
        so=Song(i); o=[]; at=0
        for (kind,a,b,tx),lens in zip(pieces(i),s.D['lens'][i]):
            L=[l for l in (W(x) for x in songs[i]['verses'][a]['text'].split('\n')) if l] or [['la']]
            raw=(' '+tx).encode(); n=[max(1,len(W(raw[:e].decode(errors='ignore')))) for e in np.cumsum(lens)]
            if kind=='line':
                p=so.start[a]+sum(map(len,L[:b])); wd=[min(p+(x-1)%len(L[0]) if len(L)==1 else p+x-1,so.end[a]) for x in n]
            else: m=len(L[-1]); wd=[max(so.start[a],so.end[a]-m+x) if x<=m else min(so.start[b]+x-m-1,so.end[b]) for x in n]
            o.append((kind,a,b,np.array(wd),slice(at,at+len(lens)))); at+=len(lens)
        return o,so.n
    def __call__(s,t,q):
        x=s.D['rows'].get((t,q.i)); ok=None
        if s.near:
            p=q.slide(); p=p/p.sum(); nx=q.order().T@p; on={k for k in range(q.K) if p[k]>s.near or nx[k]>s.near}; top={int(k) for k in np.argsort(-p)[:2] if p[k]>.1}
            ok=lambda kind,a,b: a in on if kind=='line' else a in top and b in on and a!=b
        if x is None:
            if s.miss is not None: s.miss.add((t,q.i))
            return None
        o,n=s.prep(q.i); y=s.D['base'][q.i]; E=np.zeros(n); c=0
        for part in ((True,False) if ok else (False,)):        # likely pieces first; the rest only if none of them fits
            for kind,a,b,wd,sl in o:
                if ok and ok(kind,a,b)!=part: continue
                np.maximum.at(E,wd,np.cumsum(np.clip(x[sl]-y[sl],-s.clip,s.clip))); c+=1
            if E.max()>=s.lost: break
        s.asked.append(c); return E
def follow(svc,rows,other,**kw):
    """run the follower with this evidence, scoring whatever it asks for that is not there yet"""
    a={k:kw.pop(k) for k in ('clip','near','lost') if k in kw}
    while True:
        miss=set(); f=Fit(svc,miss=miss,**a); l=run(rows,fit=f,**kw)
        if not miss: return l,f
        # a song just taken up is followed second by second until it is dropped: ask for a stretch at once
        f.fill(sorted({(d['t'],i) for t,i in miss for d in rows if t<=d['t']<t+20}|miss),other)
def others(svc,SEG,n=4):
    """unrelated singing: a few places in each song of another service"""
    R=random.Random(5); o='aug' if svc!='aug' else 'mar'
    return [(f'{WAV}{o}.wav',round(R.uniform(a+20,b-10),1)) for a,b,_ in SEG[o] for _ in range(n)]
if __name__=='__main__':
    from score import *
    for svc in sys.argv[1:]:
        tr=truth(svc);rows=gate(load(svc),svc);plan=[t if isinstance(t,int) else find(t) for _,_,t in SEG[svc]]
        for name,p in (('no list',()),('list',plan)):
            print(svc,name,'text only',evaluate(run(rows,plan=p),tr)[0]); print(svc,name,'with fit ',evaluate(follow(svc,rows,others(svc,SEG),plan=p)[0],tr)[0])

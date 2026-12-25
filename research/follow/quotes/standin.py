"""Builds the stand-in message library (same SQLite format as src-tauri/src/messages.rs) from the public-domain King James text.
  python standin.py OUT.db [paragraphs wanted] [kjv=1]
KJV chapters come first, one 'message' each, verses joined into paragraphs of about 60-150 words. The rest is made up: sermons of ~240
paragraphs of new text that hops between places in the KJV that share two words (so it is full of the same 3-8 word phrases, like one man's
speech), 10 % of them loose retellings of a KJV paragraph (about half its words, in order), 3 % with a whole Bible verse quoted inside.
HOLD='["John 3:16"]' in the environment: quote these first, once each. OUT.db.json: {"at": {"Genesis 1:1": paragraph id}, "holds": {paragraph id: verse quoted inside}}"""
import sys,os,json,re,sqlite3,numpy as np
REPO=os.path.abspath(__file__+'/../../../..')+'/'
KJV=REPO+'src-tauri/kjv.json'; SCHEMA=REPO+'src-tauri/src/messages.rs'
def main(out,want=0,kjv=1):
    rng=np.random.default_rng(7); k=json.load(open(KJV)); at={}; holds={}
    if os.path.exists(out): os.remove(out)
    db=sqlite3.connect(out); db.executescript(re.search(r'SCHEMA: &str = r#"(.*?)"#',open(SCHEMA).read(),re.S)[1]); db.executescript('PRAGMA application_id=0x48424D4C; PRAGMA user_version=1;')
    for a in dict(format_version='1',tab_label='Stand-in',book_collection='Stand-in Book',numbering_id='standin',built_at='2026-12-25T00:00:00Z').items(): db.execute('INSERT INTO meta VALUES(?,?)',a)
    P=[]; M=[]; T=[]; V=[]                                   # paragraphs, messages, all words, all verses
    clean=lambda s:re.sub(r'\s+',' ',re.sub(r'[\[\]¶]','',s)).strip()
    stop=set('the and of to in that he shall unto for i his a they be is him not them it with all thou was thy which my me said but ye their have will from as are when this out were upon by you up there then had so or her she we if our no these man an at your what let us also before into do hath thee came one now'.split())
    def title(ws):
        w=[x for x in dict.fromkeys(re.findall(r'[a-z]{4,9}',' '.join(ws).lower())) if x not in stop] or ['days']; a,b=(w[int(i)].title() for i in rng.integers(0,len(w),2))
        return [f'The {a}',f'{a} And {b}',f'The {a} Of {b}',f'Why {a}?',f'The {a} And The {b}'][int(rng.integers(5))]
    def message(ps,src):
        n=len(M); code=f'{47+n%19}-{n:04d}'; M.append((code,'message',None,title(ps[0].split()),None,'Standinville',1947+n%19,n,src))
        for i,p in enumerate(ps): P.append((len(P)+1,code,i+1,p))
    for b,c in enumerate(k['books']):
        for ch,vs in k['bible'][c].items():
            ps=[[]]; n=0; where=[]
            for v in sorted(vs,key=int):
                x=clean(vs[v]); m=len(x.split()); T+=x.split(); V.append((f"{k['names'][c]} {ch}:{v}",x))
                if n>=60 and (n+m>110): ps.append([]); n=0
                ps[-1].append(x); n+=m; where.append((V[-1][0],len(ps)-1))
            if len(ps)>1 and n<40: q=len(ps)-1; last=ps.pop(); ps[-1]+=last; where=[(r,min(i,q-1)) for r,i in where]
            if kjv:
                for r,i in where: at[r]=len(P)+i+1
                message([' '.join(p) for p in ps],'kjv')
    K=[p[3] for p in P] or [' '.join(T[i:i+100]) for i in range(0,len(T),100)]
    if want>len(P):
        T=np.array(T); low=np.char.lower(T.astype(str)); low=np.char.strip(low,'.,;:?!()\'"'); _,w=np.unique(low,return_inverse=True)
        pair=w[:-1].astype(np.int64)*(w.max()+1)+w[1:]; order=np.argsort(pair,kind='stable'); sp=pair[order]; lo=np.searchsorted(sp,pair,'left'); cnt=np.searchsorted(sp,pair,'right')-lo
        first=[x for x in V if x[0] in set(json.loads(os.environ.get('HOLD','[]')))]     # verses to quote inside before any others
        need=(want-len(P))*108; C=2000; L=need//C+1; pos=rng.integers(0,len(pair)-2,C); R=np.empty((L,C),np.int32)
        for i in range(L):                                    # every fourth word: jump to another place with the same two words
            R[i]=pos+1; j=rng.random(C)<.25; r=order[lo[pos]+(rng.random(C)*cnt[pos]).astype(int)]; pos=np.where(j,r,pos)+1; pos=np.where(pos>=len(pair)-2,rng.integers(0,len(pair)-2,C),pos)
        R=R.T.ravel(); a=0; ps=[]; big=int(rng.integers(120,360))
        def take(n):
            nonlocal a
            x=T[R[a:a+n]]; a+=n; return x.tolist()
        while len(P)+len(ps)<want and a<len(R)-400:
            u=rng.random(); n=int(np.clip(rng.normal(100,28),50,170))
            if u<.10:                                         # retelling
                src=K[int(rng.integers(len(K)))].split(); x=[]; i=0
                while i<len(src): m=int(rng.integers(3,11)); x+=src[i:i+m] if rng.random()<.5 else take(m); i+=m
            elif u<.13: r,v=first.pop() if first else V[int(rng.integers(len(V)))]; q=int(rng.integers(20,60)); x=take(q)+v.split()+take(q); holds[len(P)+len(ps)+1]=r
            else: x=take(n)
            ps.append(' '.join(x))
            if len(ps)>=big: message(ps,'made'); ps=[]; big=int(rng.integers(120,360))
        if ps: message(ps,'made')
    db.executemany('INSERT INTO messages VALUES(?,?,?,?,?,?,?,?,?)',M); db.executemany('INSERT INTO paragraphs VALUES(?,?,?,?)',P)
    db.executescript("INSERT INTO paragraphs_fts(paragraphs_fts) VALUES('rebuild'); INSERT INTO titles_fts(titles_fts) VALUES('rebuild');"); db.commit()
    json.dump(dict(at=at,holds=holds),open(out+'.json','w')); print(out,len(M),'messages',len(P),'paragraphs',sum(len(p[3].split()) for p in P)//len(P),'words each',os.path.getsize(out)>>20,'MB')
if __name__=='__main__': main(sys.argv[1],*map(int,sys.argv[2:]))

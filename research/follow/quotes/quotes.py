"""Which paragraph of the message library is being read aloud? Works on rough speech-to-text, uses only what was heard so far.
  l=Messages('messages.db'); f=Quotes(l); f.update(t, recent_text) -> [Event]; f.current(t) -> paragraph id to show, or None
recent_text is what the recogniser heard in the last few seconds, once a second; overlapping windows are expected.
Nothing is built or kept beside the library file: its own full-text index finds the places, only a few paragraphs are ever in memory."""
import sys,os,re,math,sqlite3,collections
REPO=os.path.abspath(__file__+'/../../../..')+'/'
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__)))); sys.dont_write_bytecode=True
from bible import stem,words,spoken,like,tokens,Ear
Event=collections.namedtuple('Event','t kind id score')    # 'read' show this paragraph, 'back' the same one again after a pause, 'arm' announced only
Fit=collections.namedtuple('Fit','score a0 a1 m run v0 v1') # first and last heard word, words matched, longest exact run, first and last paragraph word

class Messages:
    def __init__(s,path,common=3000,rare=150):
        s.db=sqlite3.connect(f'file:{path}?mode=ro',uri=True); s.db.execute('PRAGMA cache_size=-8000'); q=s.db.execute; s.common=common; s.rare=rare
        s.n=q('SELECT count(*) FROM paragraphs').fetchone()[0]
        q("CREATE VIRTUAL TABLE temp.vocab USING fts5vocab(main,paragraphs_fts,'row')")
        s.df=dict(q('SELECT term,doc FROM temp.vocab')); c=collections.Counter()          # in how many paragraphs a word occurs; read once, about half a second
        for w,n in s.df.items(): c[stem(w)]+=n
        s.idf={w:min(9,max(.3,math.log(s.n/min(n,s.n)))) for w,n in c.items()}
        s.simc={}; s.seedc=collections.OrderedDict(); s.textc=collections.OrderedDict(); s.titles=q('SELECT count(*) FROM messages').fetchone()[0]
    def _keep(s,c,k,v,n):
        c[k]=v
        if len(c)>n: c.popitem(last=False)
        return v
    def stems(s,i):
        if i in s.textc: s.textc.move_to_end(i); return s.textc[i]
        r=s.db.execute('SELECT text FROM paragraphs WHERE id=?',(i,)).fetchone()
        return s._keep(s.textc,i,[stem(w) for w in words(spoken(r[0]))] if r else [],400)
    def where(s,i): return s.db.execute('SELECT code,number FROM paragraphs WHERE id=?',(i,)).fetchone()
    def name(s,i): c,n=s.where(i); return f"{s.db.execute('SELECT title FROM messages WHERE code=?',(c,)).fetchone()[0]} ({c}) {n}"
    def after(s,i,n=2):
        "the next paragraphs of the same message"
        c,k=s.where(i); return [r[0] for r in s.db.execute('SELECT id FROM paragraphs WHERE code=? AND number>? ORDER BY number LIMIT ?',(c,k,n))]
    def at(s,code,number): return [r[0] for r in s.db.execute('SELECT id FROM paragraphs WHERE code=? AND number=?',(code,number))]
    def span(s,code): return s.db.execute('SELECT min(id),max(id) FROM paragraphs WHERE code=?',(code,)).fetchone()
    # finding places
    def seed(s,g):
        "paragraphs holding this word pair (or rare word) exactly; None if too many do to tell anything"
        if g in s.seedc: s.seedc.move_to_end(g); return s.seedc[g]
        d=[s.df.get(w,0) for w in g]
        if not all(d) or len(g)==1 and d[0]>s.rare: r=None
        else:
            r=[x[0] for x in s.db.execute('SELECT rowid FROM paragraphs_fts WHERE paragraphs_fts MATCH ? LIMIT ?',('"'+' '.join(g)+'"',s.common+1))]
            if len(r)>s.common: r=None
        return s._keep(s.seedc,g,r,600)
    def candidates(s,W,n=6,inside=()):
        "W: heard words as spelled. The n paragraphs sharing most pairs and rare words with them, and the best 3 of the messages in `inside`"
        c=collections.Counter()
        for g in set(zip(W,W[1:]))|{(w,) for w in W}:
            r=s.seed(g)
            if r:
                x=math.log(s.n/len(r))
                for i in r: c[i]+=x
        best=[(i,x) for i,x in c.most_common(n) if x>1.5*math.log(s.n)]     # two chance pairs are not worth a closer look
        if inside: best+=sorted(((i,x) for i,x in c.items() if any(a<=i<=b for a,b in inside)),key=lambda q:-q[1])[:3]
        return dict(best)
    def sim(s,a,b):
        k=(a,b); r=s.simc.get(k)
        if r is None:
            if len(s.simc)>200000: s.simc.clear()
            r=s.simc[k]=.55 if like(a,b)>=.66 else 0
        return r
    def twin(s,i,j):
        "the same paragraph printed twice (another edition of a message): either will do"
        a,b=set(s.stems(i)),set(s.stems(j)); return len(a&b)>=.85*len(a|b)
    def align(s,W,V,gap=.7,mis=1.4):
        "Best local alignment of heard stems W with a paragraph's stems V (bible.py's, and where in the paragraph it lies)"
        O=(0,0,0,0,0,0,0); p=[O]*(len(V)+1); best=(0,0,0,0,0,0,0); get=s.simc.get; idf=[s.idf.get(v,9.) for v in V]; lng=[len(v)>3 for v in V]
        for a,w in enumerate(W):                               # cell: score, first heard, matches, run, longest run, last heard, first in V
            q=[O]; l=O; d=O; wl=len(w)>3; b=0
            for v in V:
                b+=1; u=p[b]
                if w==v: z=1
                elif wl and lng[b-1]:
                    z=get((w,v))
                    if z is None: z=s.sim(w,v)
                else: z=0
                if z:
                    r=d[3]+1 if z==1 else 0; o=d[0]>0
                    x=(d[0]+z*idf[b-1],d[1] if o else a,d[2]+1,r,d[4] if d[4]>r else r,a,d[6] if o else b-1)
                elif d[0]>mis: x=(d[0]-mis,d[1],d[2],0,d[4],d[5],d[6])
                else: x=O
                if u[0]-gap>x[0]: x=(u[0]-gap,u[1],u[2],0,u[4],u[5],u[6])
                if l[0]-gap>x[0]: x=(l[0]-gap,l[1],l[2],0,l[4],l[5],l[6])
                q.append(x); l=x; d=u
                if x[0]>best[0]: best=(x[0],x[1],x[5],x[2],x[4],x[6],b-1)
            p=q
        return Fit(*best)
    # announced
    def title(s,W,least=1):
        "Messages whose title is said in the heard words W (most of it, sound-alikes count) -> [codes], at most 8; [] if more fit, or fewer than `least` telling words"
        q=[w for w in W if len(w)>2]
        if not q: return []
        rows=s.db.execute('''SELECT m.code,m.title FROM titles_fts f JOIN messages m ON m.rowid=f.rowid WHERE titles_fts MATCH ? ORDER BY rank LIMIT 40''',(' OR '.join(f'"{w}"' for w in q),)).fetchall()
        H=[stem(w) for w in W]; R=[]
        for code,t in rows:
            V=[stem(w) for w in words(spoken(t))]; wt=[.3 if len(v)<4 else 1 for v in V]; k=0; got=0
            for v,x in zip(V,wt):                              # in order, close together
                for j in range(k,min(len(H),k+3)):
                    z=1 if H[j]==v else .7 if len(v)>3 and len(H[j])>3 and like(H[j],v)>=.66 else 0
                    if z: got+=x*z; k=j+1; break
            if V and sum(x==1 for x in wt)>=least and got>=.75*sum(wt): R.append((got-.4*max(0,sum(wt)-got),t.lower(),code))
        if not R: return []
        R.sort(reverse=True); top=R[0]
        R=[r[2] for r in R if r[0]>top[0]-.3]; return R if len(R)<=8 else []      # a few that fit equally well are all kept: it is only a hint

P=dict(open=36.,words=10,run=4,dense=.6,margin=8.,        # out of the blue: this much evidence, that many words, that well ahead of any other paragraph
       same=22.,swords=7,                                 # another place in the message now open, or in one that was announced
       next=11.,nwords=5,first=15,                        # the paragraph after the one shown, from near its beginning
       told=10.,                                          # the very paragraph announced by number
       part=12.,pwords=5,pause=90.,                       # a piece worth remembering: readers stop to explain and go on in the same paragraph
       span=20.,stay=20.,keep=300.,armed=180.,still=9.)
NAMED={'called','titled','entitled','title'}; SERMON={'message','sermon','tape','quote'}
class Quotes:
    """Feed it each window of recent text (6 s, once a second)."""
    def __init__(s,lib,**kw): s.l=lib; s.p={**P,**kw}; s.ear=Ear(); s.cur=None; s.tcur=s.since=-1e9; s.msg=None; s.last=None; s.done={}; s.arm=(-1e9,[]); s.num=(-1e9,0); s.up=False; s.fit=None; s.parts={}; s.told=[]
    def current(s,t): return s.cur if s.cur and t-s.tcur<s.p['stay'] else None
    def announced(s,t,text):
        """'in the message called X, paragraph 45', in either order, or 'paragraph 46' alone in the message now open -> [ids]. Only a hint: nothing is shown before it is read"""
        T=tokens(text); W=[str(x) for x in T]; ev=[]
        for i,w in enumerate(T):
            if w in NAMED or w in SERMON:                      # 'called X' only near the word message; 'the message X' only if two words or more follow at once
                if w in('called','title') and not SERMON&set(W[max(0,i-8):i]) or w in SERMON and i+1<len(W) and W[i+1] in NAMED: continue
                c=s.l.title([x for x in W[i+1:i+10] if re.match('[a-z0-9]',x)],2 if w in SERMON else 1)
                if c: s.arm=(t,c)
            if w in('paragraph','paragraphs') and i+1<len(T):
                n=next((x for x in T[i+1:i+3] if isinstance(x,int)),None)
                if n and i+2<len(T) and n!=s.num[1]: s.num=(t,n)     # the number is not the last thing heard: it may still grow
        codes=s.arm[1] if t-s.arm[0]<s.p['armed'] else [s.msg[1]] if s.msg and t-s.msg[0]<s.p['keep'] else []
        return codes,[i for c in codes[:8] for i in s.l.at(c,s.num[1])] if t-s.num[0]<60 and codes else []
    def _show(s,t,i,f,since,kind='read'): s.cur=i; s.tcur=t; s.since=since; s.msg=(t,s.l.where(i)[0]); s.parts={}; s.done[i]=t; s.up=True; s.fit=f; return [Event(t,kind,i,round(f.score,1))]
    def update(s,t,text,gate=False):
        """gate=True while singing: nothing is heard, nothing is reported."""
        if gate: s.ear=Ear(); return []
        p=s.p; l=s.l
        if s.up and not s.current(t): s.up=False
        s.ear.hear(t,text,p['span']); codes,told=s.announced(t,s.ear.text(t,12.)); s.told=told
        H=[(stem(w),w,x[2]) for x in s.ear.w for w in words(spoken(x[0]))]; W=[h[0] for h in H]
        if len(W)<5 or W==s.last: return []
        s.last=W; cur=s.cur if s.cur and t-s.tcur<p['keep'] else None
        # another paragraph is judged only by words said since the one now shown was begun
        k=next((k for k,h in enumerate(H) if h[2]>=s.since),len(H)) if cur else 0; N=W[k:]
        inside=[l.span(c) for c in codes[:8]]; nxt=l.after(cur) if cur else []
        C=l.candidates([x for h in H[k:] for x in re.findall('[a-z0-9]+',h[1])],inside=inside)
        R={i:l.align(N,l.stems(i)) for i in {*C,*nxt,*told}-{cur}}
        R={i:f._replace(a0=f.a0+k,a1=f.a1+k) for i,f in R.items() if f.score>5}
        if cur: R[cur]=l.align(W,l.stems(cur))
        got={}
        recent=next((k for k,h in enumerate(H) if h[2]>t-p['still']),len(H))          # still being read: its words are among the last seconds'
        if cur:
            f=l.align(W[recent:],l.stems(cur)); on=f.m>=4 and f.score>=9 and len(W)-recent-f.a1<=5
            if on and (s.up or f.score>=p['same'] and f.m>=p['swords']):
                s.tcur=t; s.msg=(t,s.msg[1])
                if not s.up: return s._show(t,cur,f,s.since,'back')
        share=lambda a,b:min(a.a1,b.a1)-max(a.a0,b.a0)>.5*(b.a1-b.a0)                 # both explain the same words
        # what the paragraph shown (or the next one) explains about as well is no evidence for a parallel passage somewhere else
        home=[R[i] for i in(cur,*nxt[:1],*told) if i in R]
        for i in list(R):
            if i!=cur and i not in nxt[:1] and i not in told and any(share(h,R[i]) and h.score>R[i].score-p['margin'] for h in home): del R[i]
        # an earlier piece of the same paragraph, before this one both in time and in the text, counts too
        for i,f in list(R.items()):
            if i==cur or f.score<p['part'] or f.m<p['pwords'] or f.run<3: continue
            a,b=H[f.a0][2],H[f.a1][2]; L=[q for q in s.parts.get(i,()) if t-q[1]<p['pause']]; e=max((q for q in L if q[1]<a and q[2].v1<f.v0),key=lambda q:q[2].score,default=None)
            s.parts[i]=[q for q in L if q[1]<a or q[2].score>f.score]+[(a,b,f)]
            if e: R[i]=f._replace(score=f.score+.8*e[2].score,m=f.m+e[2].m,run=max(f.run,e[2].run)); got[i]=e[2].m
        for i,f in sorted(R.items(),key=lambda q:-q[1].score):
            if i==cur or f.a1<recent: continue
            if i in told: need,m,run,mar=p['told'],p['nwords'],2,0
            elif i in nxt[:1] and f.v0<p['first']: need,m,run,mar=p['next'],p['nwords'],2,0
            elif any(a<=i<=b for a,b in inside): need,m,run,mar=p['same'],p['swords'],3,p['margin']/2
            else: need,m,run,mar=p['open'],p['words'],p['run'],p['margin']
            if f.score<need or f.m<m or f.run<run or f.m-got.get(i,0)<p['dense']*(f.a1-f.a0+1): continue
            # another paragraph explains the same words about as well: a phrase or story told more than once. Wait
            if any(j!=i and share(g,f) and g.score>f.score-(mar if j!=cur else 4) for j,g in R.items() if (mar or j==cur) and not l.twin(i,j)): continue
            return s._show(t,i,f,H[f.a0][2])
        return []

class Screen:
    """Bible follower and quotation follower together: what to show, ('verse',ref), ('par',id) or None.
    A quotation that quotes the Bible stays up; a Bible reading is not taken for the sermon that quotes the same verses."""
    def __init__(s,lib,bible,follower,own=14.,**kw): s.l=lib; s.b=bible; s.f=follower; s.q=Quotes(lib,**kw); s.own=own; s.ok=None; s.verse=None; s.par=False
    def beyond(s,W,i):
        "how well paragraph i explains the heard words that no Bible verse explains"
        X=list(W); c=s.f.cur; near=[s.b.at[c]+k for k in(-1,0,1,2) if 0<=s.b.at[c]+k<len(s.b.v)] if c else []
        for _ in range(6):
            fs=[(s.l.align(X,s.b.v[v]),v) for v in {*near,*s.b.candidates([x for x in X if x],3)}]; f=max((q for q in fs if q[0].run>=3 and q[0].score>=(6 if q[1] in near else 12)),default=None,key=lambda q:q[0].score)
            if not f: break
            X[f[0].a0:f[0].a1+1]=['']*(f[0].a1-f[0].a0+1)
        f=s.l.align(X,s.l.stems(i)); return f.score if f.m>=5 and f.run>=3 else 0
    def update(s,t,text,gate=False):
        V=[e for e in s.f.update(t,text,gate) if e.kind!='chapter']; q=s.q; q.update(t,text,gate); i=q.current(t)
        W=[stem(w) for x in q.ear.w for w in words(spoken(x[0]))]
        if i and i!=s.ok:                                      # a new paragraph: the next of the quotation already up, or it needs words of its own
            on=s.par and s.ok and i in s.l.after(s.ok)
            if on or i in q.told or s.beyond(W,i)>=s.own: s.ok=i; s.par=True
        elif i and not s.par and s.ok==i and q.up and s.beyond(W[-25:],i)>=s.own: s.par=True      # back to the quotation after a verse
        if V:
            e=V[-1]; s.verse=e.ref; mine=False
            if i and s.par:                                    # the quotation names this verse, or holds its words
                x=s.l.db.execute('SELECT text FROM paragraphs WHERE id=?',(i,)).fetchone()[0]; v=s.b.v[s.b.at[e.ref]]; N=W[-30:]
                mine=e.ref in [r[1] for r in s.b.refs(x)] or e.kind=='read' and s.l.align(N,s.l.stems(i)).score>=.8*s.l.align(N,v).score
            if not mine: s.par=False
        if s.par and i==s.ok and i: return 'par',i
        if s.par and not i: s.par=False; s.verse=None
        c=s.f.cur if s.f.cur and t-s.f.tcur<s.f.p['follow'] else None
        return ('verse',c) if c and c==s.verse else None

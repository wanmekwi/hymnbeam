"""Which Bible verse is being announced, or read aloud? Works on rough speech-to-text, uses only what was heard so far.
  b=Bible('src-tauri/kjv.json'); f=Follower(b); f.update(t, recent_text) -> [Event]
recent_text is whatever the recogniser heard in the last few seconds (6 to 25 s); overlapping windows are expected."""
import re,heapq,json,math,collections
Event=collections.namedtuple('Event','t kind ref score')   # kind: 'chapter' arm only, 'verse' announced, 'read' heard being read
# ref = (book 0..65, chapter, verse or 0)
OLD=dict(ye='you',thee='you',thou='you',thy='your',thine='your',hath='have',has='have',had='have',doth='do',does='do',did='do',saith='say',says='say',said='say',spake='speak',
 spoke='speak',unto='to',shalt='shall',wilt='will',art='are',upon='on',mine='my',came='come',knoweth='know',an='a',savior='saviour',wast='was',wert='were',toward='towards',whosoever='whoever',honor='honour',labor='labour')
def stem(w):
    w=w.replace("'",''); w=OLD.get(w,w)
    if len(w)>5:
        for e in('eth','ing','est','ed','es'):
            if w.endswith(e): w=w[:-len(e)]; break
        else:
            if w[-1]=='s' and w[-2]!='s': w=w[:-1]
    elif len(w)>3 and w[-1]=='s' and w[-2]!='s': w=w[:-1]
    return w[:-1] if len(w)>4 and w[-1]=='e' else w
def words(s): return re.findall(r"[a-z']+",re.sub(r'[\[\]]','',s.lower().replace('’',"'")))
def lev(a,b):
    p=list(range(len(b)+1))
    for i,x in enumerate(a,1):
        q=[i]
        for j,y in enumerate(b,1): q.append(min(p[j]+1,q[-1]+1,p[j-1]+(x!=y)))
        p=q
    return p[-1]
def sound(w):
    for a,b in(('ph','f'),('ck','k'),('c','k'),('z','s'),('gh','g'),('kh','k'),('ch','k'),('y','i'),('oo','u'),('ee','i')): w=w.replace(a,b)
    return re.sub(r'(.)\1',r'\1',w)
def like(a,b):
    "0..1; a wrong vowel counts half"
    a,b=sound(a),sound(b); f=lambda w:re.sub('[aeiou]+','a',w); n=max(len(a),len(b),1)
    return 1-(lev(a,b)+lev(f(a),f(b)))/2/n

# ---------- announced references ----------
ONE={w:i for i,w in enumerate('zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen'.split())}
TEN={w:10*i for i,w in enumerate('twenty thirty forty fifty sixty seventy eighty ninety'.split(),2)}
ORD=dict(first=1,second=2,third=3)
ORD.update({'1st':1,'2nd':2,'3rd':3})
ALIAS={'psalm':'psalms','psalms':'psalms','revelations':'revelation','song of songs':'song of solomon','songs of solomon':'song of solomon','hebrew':'hebrews','corinthian':'corinthians','galatian':'galatians','roman':'romans',
 'ephesian':'ephesians','colossian':'colossians','philippian':'philippians','proverb':'proverbs','act':'acts','ecclesiastics':'ecclesiastes','king':'kings','chronicle':'chronicles','thessalonian':'thessalonians','peters':'peter'}
SHY={'numbers','acts','act','job','mark','judges','king','kings','ruth','james','roman','hebrew','proverb','joel','amos','daniel','titus','esther','joshua','samuel','peter','timothy','john','luke','matthew','jude'} # everyday words and names: need 'chapter' or a verse
FILL={'the','book','of','in','from','and','at','to','down','starting','beginning','reading','with','his','st','saint','into','letter','gospel','according','epistle','us','read','let'}
def spell(n):
    "700 -> seven hundred: the recogniser writes digits, the KJV words"
    if n>=1000: return spell(n//1000)+' thousand'+(' '+spell(n%1000) if n%1000 else '')
    if n>=100: return spell(n//100)+' hundred'+(' and '+spell(n%100) if n%100 else '')
    return next((w for w,v in ONE.items() if v==n),None) or next(w for w,v in TEN.items() if v==n-n%10)+(' '+spell(n%10) if n%10 else '')
def spoken(s): return re.sub(r'\d{1,6}',lambda m:' '+spell(int(m[0]))+' ',re.sub(r'(\d),(\d{3})',r'\1\2',s))
def tokens(s):
    s=re.sub(r'(\d+)(st|nd|rd|th)\b',lambda m:m[0] if m[0] in ORD else m[1],s.lower().replace('’',"'"))
    s=re.sub(r'(\d)[:.](\d)',r'\1 : \2',s); s=re.sub(r'(\d),(\d)',r'\1\2',s)
    raw=re.findall(r"[a-z']+|\d+(?:st|nd|rd)?|:|[.?!;]",s); out=[]; i=0
    while i<len(raw):
        w=raw[i]
        if w.isdigit(): out.append(int(w)); i+=1; continue
        if w in ONE or w in TEN:
            v=ONE.get(w,TEN.get(w)); i+=1
            if w in TEN and i<len(raw) and 0<ONE.get(raw[i],0)<10: v+=ONE[raw[i]]; i+=1
            if i<len(raw) and raw[i]=='hundred':
                v*=100; i+=1
                if i<len(raw) and raw[i]=='and': i+=1
                if i<len(raw) and raw[i] in TEN:
                    v+=TEN[raw[i]]; i+=1
                    if i<len(raw) and 0<ONE.get(raw[i],0)<10: v+=ONE[raw[i]]; i+=1
                elif i<len(raw) and raw[i] in ONE: v+=ONE[raw[i]]; i+=1
            out.append(v); continue
        out.append(w); i+=1
    return out

class Bible:
    def __init__(s,path):
        k=json.load(open(path)); s.names=[k['names'][b] for b in k['books']]; s.v=[]; s.ref=[]; s.at={}; s.nv={}; s.nc=[]
        for b,c in enumerate(k['books']):
            s.nc.append(len(k['bible'][c]))
            for ch,vs in k['bible'][c].items():
                s.nv[b,int(ch)]=len(vs)
                for n in sorted(vs,key=int):
                    r=(b,int(ch),int(n)); s.at[r]=len(s.v); s.ref.append(r); s.v.append([stem(w) for w in words(vs[n])])
        N=len(s.v); df=collections.Counter(w for x in s.v for w in set(x)); s.idf={w:min(8,math.log(N/c)) for w,c in df.items()}
        s.post=collections.defaultdict(list)            # word -> verses, and word pair -> verses
        for i,x in enumerate(s.v):
            for g in set(x)|set(zip(x,x[1:])):
                if not isinstance(g,str) or df[g]<2500: s.post[g].append(i)
        s.base=collections.defaultdict(dict)             # bare name -> {number: book}
        for i,n in enumerate(s.names):
            m=re.match(r'(\d) (.*)',n.lower()); s.base[m[2] if m else n.lower()][int(m[1]) if m else 0]=i
        s.simc={}
    def name(s,ref): return f"{s.names[ref[0]]} {ref[1]}"+(f":{ref[2]}" if ref[2] else '')
    def sim(s,a,b):
        if a==b: return 1
        if len(a)<4 or len(b)<4: return 0
        k=(a,b); r=s.simc.get(k)
        if r is None: q=like(a,b); r=s.simc[k]=.55 if q>=.66 else 0
        return r
    def book(s,tok,i,fuzzy):
        """Book name starting at tok[i] -> (key, tokens used, likeness)"""
        w=tok[i]
        if not isinstance(w,str): return None
        for n in(3,2):
            j=' '.join(map(str,tok[i:i+n])); j=ALIAS.get(j,j)
            if j=='song of solomon': return j,n,1
        w=ALIAS.get(w,w)
        if w in s.base: return w,1,1
        if fuzzy and len(w)>=5:
            q=max((like(w,b),b) for b in s.base if ' ' not in b)
            if q[0]>=.6: return q[1],1,q[0]
    def valid(s,b,c,v=0): return (b,c) in s.nv and 0<=v<=s.nv[b,c]
    def refs(s,text,ctx=None):
        """All references announced in text, in order. ctx=(book,chapter) completes 'verse 34'. -> [(token index, ref, sure, number is the last word)]"""
        T=tokens(text); out=[]; i=0; n=len(T)
        def num(j,lim=3):                                 # next number after filler words
            k=j
            while k<n and k<j+lim and T[k] in FILL: k+=1
            return (T[k],k+1) if k<n and isinstance(T[k],int) else (None,j)
        def after(j,names,lim=4):                         # position after one of names, if it comes next
            k=j
            while k<n and k<j+lim and (T[k] in FILL or T[k]=='.'): k+=1
            return k+1 if k<n and T[k] in names else None
        def verse(j):
            q=after(j,('verse','verses','vers',':','first'),5)
            if q:
                if T[q-1]=='first' : return (T[q],q+1) if q<n and isinstance(T[q],int) else (None,j) # 'first two' = 'verse two'
                v,e=num(q); return (v,e) if v else (None,j)
            return (None,j)
        while i<n:
            w=T[i]; hit=None
            nextch=lambda j:after(j,('chapter','chapters'),3)
            # only trust a misheard name when 'chapter N' follows straight after it
            fz=isinstance(w,str) and i+2<n and T[i+1]=='chapter' and isinstance(T[i+2],int) and w not in FILL and w not in ('this','that','next','last','same','another','every','which','where','there')
            bk=s.book(T,i,fz)
            if bk:
                key,used,q=bk; d=s.base[key]; o=T[i-1] if i else None; o=ORD.get(o,o) if isinstance(o,(str,int)) else None
                if o in('to','too') and key in('corinthians','timothy','samuel','thessalonians','chronicles'): o=2
                b=d.get(0) if not(isinstance(o,int) and o in d) else d[o]
                j=i+used; c=None; strong=False; e=j
                p=nextch(j)
                if p:
                    c,e=num(p); strong=c is not None
                elif b is not None or any(d):
                    if j<n and isinstance(T[j],int): c,e=T[j],j+1
                if key=='psalms' and c==1 and e<n and isinstance(T[e],int) and 10<=T[e]<=50: c=100+T[e]; e+=1   # 'psalm one nineteen'
                if b is None and c: b=next((d[x] for x in d if ctx and d[x]==ctx[0]),None)
                if b is not None and s.nc[b]==1 and c and not strong: hit=(e,(b,1,c),True)      # Jude 3
                elif b is not None and c:
                    v,e2=verse(e)
                    if v is None and e<n and isinstance(T[e],int) and s.valid(b,c,T[e]) and T[e]: v,e2=T[e],e+1          # 'three sixteen'
                    if v is None and not strong and c>s.nc[b] and c>=11:                             # 'John 316'
                        for k in(1,2):
                            x,y=divmod(c,10**(2 if k==1 else 1))
                            if x and y and s.valid(b,x,y): c,v,e2=x,y,e; break
                    if v and s.valid(b,c,v): hit=(e2,(b,c,v),True)
                    elif s.valid(b,c) and (strong or (T[i] not in SHY)) : hit=(e,(b,c,0),strong or q==1)
                    if hit:                                                        # 'verse 25 of 1st Kings 21'
                        k=i-1-(i>0 and (T[i-1]==o or T[i-1] in ORD))
                        while k>=0 and T[k] in FILL and i-k<6: k-=1
                        if {'of','in'}&set(T[k+1:i]) and k>=1 and isinstance(T[k],int) and T[k-1] in('verse','verses') and s.valid(b,c,T[k]):
                            if hit[1][2] not in(0,T[k]): i=max(i+1,hit[0]); continue                  # two different verses at once: misheard
                            hit=(e,(b,c,T[k]),True)
                if hit: ctx=hit[1][:2]
            elif w in('chapter',) and i+1<n and isinstance(T[i+1],int):
                c=T[i+1]; p=after(i+2,('of',),1); q=None
                for k in range(i+2,min(n,i+7)):                                                       # 'chapter 4 of the book of Romans'
                    if T[k] in FILL or T[k] in ORD: continue
                    if 'of' in T[i+2:k]: q=s.book(T,k,False)
                    if q: 
                        o=ORD.get(T[k-1],T[k-1]); d=s.base[q[0]]; b=d.get(o if o in d else 0)
                        if b is not None and s.valid(b,c): v,e=verse(k+q[1]); hit=(e,(b,c,v if v and s.valid(b,c,v) else 0),True)
                    break
                if not hit and ctx and s.valid(ctx[0],c): v,e=verse(i+2); hit=(max(e,i+2),(ctx[0],c,v if v and s.valid(ctx[0],c,v) else 0),False)
                if hit: ctx=hit[1][:2]
            elif w in ORD and T[i+1:i+2]==['verse'] and out: hit=(i+2,(*out[-1][1][:2],ORD[w]),False)      # 'chapter 10, we start in the first verse'
            elif ctx and w in('verse','verses') and i+1<n and isinstance(T[i+1],int):
                k=i+2
                while k<n and k<i+6 and (T[k] in FILL or T[k] in ORD): k+=1
                other=k>i+2 and k<n and isinstance(T[k],str) and 'of' in T[i+2:k] and s.book(T,k,False)   # 'verse 25 of 1 Kings ...' is read from the book name
                back=T[max(0,i-14):i]                                      # 'from verse one ... all the way to verse three' is a range
                rng=back[-1:]==['to'] and (back[-2:-1]==['way'] or any(x in('verse','verses') for x in back) and 'from' in back)
                cut=i<3 and n>12                              # its left side has left the window: it was judged when whole
                if not other and not rng and not cut and s.valid(*ctx,T[i+1]) and T[i+1]: hit=(i+2,(*ctx,T[i+1]),False)
            if hit: out.append((i,hit[1],hit[2],all(x in('.',';','?','!') for x in T[hit[0]:]))); i=max(i+1,hit[0])
            else: i+=1
        return out
    # read aloud
    def candidates(s,W,n=10):
        c=collections.Counter()
        for g in set(W): 
            x=s.idf.get(g,0)
            for i in s.post.get(g,()): c[i]+=x
        for g in set(zip(W,W[1:])):
            p=s.post.get(g,())
            if p:
                x=.6*math.log(len(s.v)/len(p))
                for i in p: c[i]+=x
        return [i for _,i in heapq.nsmallest(n,((-v/math.sqrt(12+len(s.v[i])),i) for i,v in c.items()))]
    def align(s,W,i,gap=.7,mis=1.4):
        """Best local alignment of heard stems W with verse i -> (score, first, last heard word, matched words, longest exact run)"""
        V=s.v[i]; O=(0,0,0,0,0,0); p=[O]*(len(V)+1); best=(0,0,0,0,0); idf=s.idf; sc=s.simc
        # cell: score, start, matches, run, longest run, last matched heard index
        for a,w in enumerate(W):
            q=[O]; l=O; d=O; long=len(w)>3
            for b,v in enumerate(V,1):
                u=p[b]
                if w==v: z=1
                elif long and len(v)>3:
                    z=sc.get((w,v))
                    if z is None: z=s.sim(w,v)
                else: z=0
                if z:
                    r=d[3]+1 if z==1 else 0; g=idf[v]
                    x=(d[0]+z*(g if g>.35 else .35),d[1] if d[0]>0 else a,d[2]+1,r,d[4] if d[4]>r else r,a)
                elif d[0]>mis: x=(d[0]-mis,d[1],d[2],0,d[4],d[5])
                else: x=O
                if u[0]-gap>x[0]: x=(u[0]-gap,u[1],u[2],0,u[4],u[5])
                if l[0]-gap>x[0]: x=(l[0]-gap,l[1],l[2],0,l[4],l[5])
                q.append(x); l=x; d=u
                if x[0]>best[0]: best=(x[0],x[1],x[5],x[2],x[4])
            p=q
        return best

P=dict(open=24.,margin=5.,chap=13.,next=10.,run=3,words=6,cwords=4,keep=600.,ctxbonus=5.,follow=60.,span=18.,look=10.)
class Ear:
    """Joins overlapping windows into one running text: the newest hearing of the last seconds replaces the older ones"""
    def __init__(s): s.w=[]; s.at=0; s.t=-1e9                # w: [word, key, time first heard]; at: where the last window began
    def hear(s,t,text,span=18.):
        N=[[x,stem(re.sub(r"[^a-z0-9']",'',x.lower())),t] for x in text.split()]
        if t-s.t>5: s.w=[]; s.at=0
        if not N: return
        S=s.w; best=(1,)                                      # look for the first words of the new window in the old one
        for j in range(min(6,len(N))):
            for i in range(s.at,len(S)):
                n=sum(a[1]==b[1] and (len(a[1])>3)+1 for a,b in zip(S[i:i+4],N[j:j+4])) if S[i][1]==N[j][1] else 0
                if n: best=max(best,(n-.5*j-.1*abs(i-s.at-2-j),-j,i))
        i,j=(best[2],-best[1]) if len(best)>1 else (s.at if t-s.t<3 else len(S),0)
        for a,b in zip(S[i:],N[j:]): b[2]=a[2]
        s.w=S[:i]+N[j:]; s.at=max(0,i-j); s.t=t
        k=next((k for k,x in enumerate(s.w) if x[2]>t-span),len(s.w)); s.w=s.w[k:]; s.at=max(0,s.at-k)
    def text(s,t,span): return ' '.join(x[0] for x in s.w if x[2]>t-span)
class Follower:
    """Feed it each window of recent text (6 s, once a second). Tells which verse to show, once per change."""
    def __init__(s,bible,**kw): s.b=bible; s.p={**P,**kw}; s.ctx=None; s.tctx=-1e9; s.cur=None; s.said=collections.OrderedDict(); s.last=None; s.tcur=s.since=-1e9; s.ear=Ear(); s.held=set(); s.done={}
    def _set(s,t,ref): s.ctx=ref[:2]; s.tctx=t
    def update(s,t,text,gate=False):
        """gate=True while singing: nothing is reported."""
        if gate: s.ear=Ear(); return []
        p=s.p; b=s.b; ev=[]
        if t-s.tctx>p['keep']: s.ctx=None
        # announced
        s.ear.hear(t,text,p['span']); held=s.held; s.held=set()
        for _,r,sure,cut in b.refs(s.ear.text(t,p['look']),s.ctx):
            if cut and r not in held: s.held.add(r); continue    # the number is the last thing heard: 'chapter twenty' may become twenty-one
            if not sure:                                         # 'verse 34' belongs to the book open when it was said
                k=(r[2] and 'v',r[2] or r[1]); old=t-s.said.get(k,-1e9)<12; s.said[k]=t
                if old: continue
            if t-s.said.get(r,-1e9)>25:
                if not(r[2]==0 and s.ctx==r[:2]):
                    ev.append(Event(t,'verse' if r[2] else 'chapter',r,1. if sure else .5))
                    if r[2]: s.cur=r; s.tcur=s.since=s.done[b.at[r]]=t
                s._set(t,r)
            s.said[r]=t
        # read aloud
        H=[(stem(w),x[2]) for x in s.ear.w for w in words(spoken(x[0]))]; W=[h for h,_ in H]
        if len(W)<4 or W==s.last: return ev
        s.last=W
        # other verses are judged only by words said since the verse now shown was begun, that verse by all of them
        k=next((k for k,h in enumerate(H) if h[1]>=s.since),len(H)); N=W[k:]; ic=b.at[s.cur] if s.cur else -1; near=set(); nxt=set()
        if s.ctx: near={b.at[(*s.ctx,v)] for v in range(1,b.nv[s.ctx]+1)}
        if s.cur and t-s.tcur<p['follow']:
            nxt={x for x in(ic+1,ic+2) if x<len(b.v) and b.ref[x][0]==s.cur[0]}; near|=nxt
        R=[]
        for i in set(b.candidates(N))|near|({ic}-{-1}):
            X,o=(W,0) if i==ic else (N,k)
            if sum(b.idf[w] for w in set(X).intersection(b.v[i]))<(6 if i in near else p['open']*.6): continue
            sc,a0,a1,m,run=b.align(X,i)
            R.append((sc+(p['ctxbonus'] if i in near else 0),i,sc,a0+o,a1+o,m,run))
        R.sort(reverse=True); share=lambda q,r:min(q[4],r[4])-max(q[3],r[3])>.5*(r[4]-r[3])     # both explain the same words
        old=[]
        for r in [q for q in R if q[1]!=ic][:4]+[q for q in R[4:] if q[1] in nxt]:
            tot,i,sc,a0,a1,m,run=r; ref=b.ref[i]
            need=p['next'] if i==ic+1 and i in nxt else p['open'] if i not in near or s.cur and ref[:2]==s.cur[:2] and i<ic else p['chap']      # going back takes full proof
            if sc<need or m<(p['cwords'] if i in near else p['words']) or run<(2 if i in near else p['run']): continue
            # another verse explains the same words as well: wait. For the next verse only the one now shown counts (1 Kings 11:3 and 11:4 share a line)
            if any(q[1]!=i and share(q,r) and (q[1]==ic and q[2]>sc-p['margin'] if i in nxt else q[0]>tot-p['margin'] and q[1] not in nxt) for q in R): continue
            if t-s.done.get(i,-1e9)<25 or any(share(q,r) for q in old): old.append(r); continue     # shown a moment ago, and so explained
            s.done[i]=t; ev.append(Event(t,'read',ref,round(sc,1))); s.cur=ref; s.tcur=t; s.since=H[a0][1]; s._set(t,ref); return ev
        q=next((q for q in R if q[1]==ic),None)
        if q and q[2]>=p['chap']:                              # still being read
            s._set(t,s.cur)
            if len(W)-q[4]<=3: s.tcur=t
        return ev
if __name__=='__main__':
    import sys
    b=Bible(sys.argv[1]); f=Follower(b)
    for l in sys.stdin:
        for e in f.update(0,l): print(e.kind,b.name(e.ref),e.score)

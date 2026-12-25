import re,json,math,numpy as np,functools
from match import W,songs,score
def key(w):
    w=re.sub(r'(.)\1','\\1',w); w=w.replace('ph','f').replace('gh','').replace('ck','k').replace('th','0').replace('sh','x')
    return (w[:1]+re.sub('[aeiouyhw]','',w[1:])).translate(str.maketrans('czqdbvg','ssktpfk')) or w
def ed(a,b):
    r=list(range(len(b)+1))
    for i,x in enumerate(a):
        q=[i+1]
        for j,y in enumerate(b): q.append(min(r[j]+(x!=y),r[j+1]+1,q[-1]+1))
        r=q
    return r[-1]
@functools.lru_cache(200000)
def sim(a,b):
    if a==b: return 1. if len(a)>2 else .6
    e=1-ed(a,b)/max(len(a),len(b)); k=1-ed(key(a),key(b))/max(len(key(a)),len(key(b)),1)
    s=.5*e+.5*k; return s-.25 if s>.6 else -.35
class Song:
    """one library song as a list of words; J is the plain slide-order prior (also used by ref.py)"""
    def __init__(s,i):
        s.i=i; so=songs[i]; s.title=so['title']; s.w=[];s.sl=[];s.start=[];s.end=[]
        s.lab=[v['label'] for v in so['verses']]
        for k,v in enumerate(so['verses']):
            ws=W(v['text']) or ['']
            s.start.append(len(s.w)); s.w+=ws; s.sl+=[k]*len(ws); s.end.append(len(s.w)-1)
        s.n=len(s.w); s.K=len(s.start); s.sl=np.array(s.sl)
        ch=[k for k in range(s.K) if 'chorus' in s.lab[k].lower()]
        J=np.full((s.K,s.K),.02)                     # slide -> next slide prior
        for a in range(s.K):
            J[a,a]+=.25
            if a+1<s.K: J[a,a+1]+=.45
            if ch and a not in ch: J[a,ch[0]]+=.6
            if ch and a in ch: J[a,:]+=.12
        s.J=J/J.sum(1,keepdims=True)
def dedup(h):
    # whisper loops: collapse a unit repeated >3 times to 2
    for u in (1,2,3,4,5):
        i=0;o=[]
        while i<len(h):
            r=1
            while h[i:i+u]==h[i+r*u:i+(r+1)*u] and i+(r+1)*u<=len(h): r+=1
            if r>3: o+=h[i:i+u]*2; i+=r*u
            else: o.append(h[i]); i+=1
        h=o
    return h

FILL=set('oh ooh o ah yeah yes hey amen hallelujah you uh whoa'.split())
NB=48                                   # steps per verse
DUR=np.exp(np.linspace(np.log(8),np.log(50),37))   # verse lengths considered, s
T0=dict(dmean=27.,dsig=.25,alpha=.6,sig=.07,lag=1.2,wait=.08,leak=.004,jit=.6,learn=.5,junk=.4,skip=.3,start=.8,jw=.3,top=.4,supp=.45,mix=.07,fit=.3,fitlow=6.,fitcap=20.,fitown=8.,end=0.,back=.03,nil=.5)
@functools.lru_cache(64)
def steps(dt):
    """for each verse length: where each place moves to in dt seconds, inside the slide (A) or past its end (O)"""
    A=np.zeros((len(DUR),NB,NB)); O=np.zeros_like(A); p=np.arange(NB)
    for j,D in enumerate(DUR):
        r=dt*NB/D; a=int(r)
        for sh,w in ((a,1-r+a),(a+1,r-a)):
            q=p+sh; i=q<NB; A[j,p[i],q[i]]+=w; i=(q>=NB)&(q<2*NB); O[j,p[i],q[i]-NB]+=w
    return A,O
def shift(L,lag):
    """evidence by place heard -> evidence by place now, for each verse length (a delay is a larger share of a short verse)"""
    x=np.arange(NB)[:,None]+NB//2-lag*NB/DUR; i=np.clip(x.astype(int),0,L.shape[1]-2); w=x-i
    return L[:,i]*(1-w)+L[:,i+1]*w
MEM={}                                  # alignments already worked out
class Track(Song):
    """Where in the song are we? Belief over (slide, how far through it, how long a verse lasts), plus a
    pause state at each slide's end. Verses of a hymn share a tune, so the length learned from one verse
    predicts the next turn even when nothing is heard."""
    def __init__(s,i,T={}):
        super().__init__(i); s.T={**T0,**T}; T=s.T; s.V={}; s.mem=MEM.setdefault((i,s.T['junk'],s.T['skip']),{})
        s.vocab=set(s.w); s.ch=[k for k in range(s.K) if 'chorus' in s.lab[k].lower()]
        s.verses=[k for k in range(s.K) if k not in s.ch] or [s.K-1]; s.left=0; s.on=0; s.fit=None
        # rough place of every word: half by line, half by letters
        so=songs[i]; s.f=np.zeros(s.n)
        for k,v in enumerate(so['verses']):
            ls=[W(l) for l in v['text'].split('\n')]; ls=[l for l in ls if l] or [['']]
            tot=sum(len(w)+1 for l in ls for w in l); c=0;p=s.start[k]
            for a,l in enumerate(ls):
                lt=sum(len(w)+1 for w in l);q=0
                for w in l:
                    q+=len(w)+1; s.f[p]=.5*(a+q/lt)/len(ls)+.5*(c+q)/tot; p+=1
                c+=lt
        # a one-line slide is sung over and over, so its words say little about how far through it we are
        s.sg=np.array([T['sig'] if s.end[k]-s.start[k]>=10 else .35 for k in range(s.K)])
        s.phi=(np.arange(NB)+.5)/NB
        d=np.exp(-.5*(np.log(DUR/T['dmean'])/T['dsig'])**2); s.d0=d/d.sum()
        s.reset()
    def reset(s):
        s.b=np.zeros((s.K,NB,len(DUR))); s.b+=(1-s.T['start'])/s.K/NB*s.d0
        first=np.full(s.K,.4/s.K); first[0]+=.6
        s.b[:,0]+=s.T['start']*first[:,None]*s.d0
        s.b/=s.b.sum()+0.; s.w8=np.zeros((s.K,len(DUR))); s.nil=np.zeros(len(DUR)); s.sungv=set(); s.lastv=None; s.dur={}; s.at=None; s.quiet=0; s.sup=0; s.grip=0.; s.at=None; s.clock=0
    def restart(s,keep=.35):
        """music stopped: most likely starts again at the top, else goes on from about here"""
        z=s.d0*0+s.b.sum((0,1))+s.w8.sum(0); z/=z.sum()+0.; first=np.full(s.K,.3/s.K); first[0]+=.7
        s.b*=keep; s.w8*=keep; s.b[:,0]+=(1-keep)*first[:,None]*z; s.at=None
    def vec(s,x):
        v=s.V.get(x)
        if v is None: v=s.V[x]=np.array([sim(x,y) for y in s.w])
        return v
    def ends(s,h):
        h=tuple(h)
        if h not in s.mem: s.mem[h]=s._ends(h)
        return s.mem[h]
    def _ends(s,h):
        T=s.T; P=np.zeros(s.n); st=np.array(s.start); en=np.array(s.end); head=np.zeros(s.n,bool); head[st]=1
        LJ=np.log(s.J)*.25
        for x in h:
            pv=np.empty(s.n); pv[1:]=P[:-1]; pv[st]=np.maximum(0,(P[en][:,None]+LJ).max(0))
            q=np.maximum(np.maximum(pv+s.vec(x),P-T['junk']),0)
            for _ in range(2):
                r=np.zeros(s.n); r[1:]=q[:-1]-T['skip']; r[head]=0; q=np.maximum(q,r)
            P=q
        return P
    def order(s):
        """next-slide odds given the last verse sung"""
        T=s.T; J=np.full((s.K,s.K),.02/s.K); v=s.lastv; ch=s.ch
        for a in range(s.K):
            if ch and a not in ch:
                J[a,[c for c in ch if c>a][0] if any(c>a for c in ch) else ch[-1]]+=.75; J[a,a]+=.08
                if a+1<s.K: J[a,a+1]+=.1
            elif ch:
                J[a,a]+=.25; u=a if v is None else v
                nx=[k for k in range(u+1 if v is not None else 0,s.K) if k not in ch]
                if nx: J[a,nx[0]]+=.5
                if v is not None: J[a,v]+=.08
                for k in range(s.K):
                    if k not in ch: J[a,k]+=.12/s.K
            else:
                J[a,a]+=.15; J[a,0]+=.1
                if a+1<s.K: J[a,a+1]+=.7
                else: J[a,0]+=T['top']
        return J/J.sum(1,keepdims=True)
    def durs(s,D):
        """verse length carried into the next slide (rows = slides): mostly unchanged"""
        T=s.T; L=np.log(DUR); st=L[1]-L[0]
        kern=np.exp(-.5*((L[:,None]-L[None])/(T['jit']*st))**2); kern/=kern.sum(1,keepdims=True)
        o=D@kern; m=o.sum(-1,keepdims=True); o=(1-T['mix'])*o+T['mix']*m*s.d0
        for k,x in s.dur.items():
            g=np.exp(-.5*((L-np.log(np.median(x)))/(1.0*st))**2); g/=g.sum(); o[k]=(1-T['learn'])*o[k]+T['learn']*m[k]*g
        return o
    def move(s,dt,turn=True):
        while dt>4: s.move(4,turn); dt-=4
        T=s.T; A,O=steps(dt); b=s.b.transpose(2,0,1)         # (length, slide, place)
        nb=(b@A).transpose(1,2,0); over=(b@O).transpose(1,2,0)
        J=s.order(); go=over.sum(1); w=s.w8+go*T['wait']; ex=1-np.exp(-dt/2.) 
        if not turn: w=s.w8+go; ex=0; over=over*0
        else: over=over*(1-T['wait'])
        e=np.zeros(s.K)                                       # what follows a slide may be in no slide: the song ends, or an unknown verse
        if T['end']:
            e[:]=T['end']/6; 
            if set(s.verses)<=s.sungv: e[:]=T['end']
            if s.ch: e[[k for k in range(s.K) if k not in s.ch]]=T['end']/6
            x=1-np.exp(-T['back']*dt); out=s.nil*x; s.nil=s.nil-out+((w*ex)*e[:,None]).sum(0)
            if turn: q=over.sum(1); s.nil=s.nil+(q*e[:,None]).sum(0); over=over*(1-e[:,None,None])
            w_=w*ex*(1-e[:,None]); nb[:,0]+=out/s.K
        else: w_=w*ex
        inj=s.durs(J.T@w_); s.w8=w*(1-ex); nb[:,0]+=inj
        if turn:
            q=min(NB,int(dt*NB/DUR[0])+2); nb[:,:q]+=s.durs(np.tensordot(J.T,over[:,:q],1))
        l=T['leak']*dt; tot=(nb.sum((0,1))+s.w8.sum(0)); nb*=1-l; s.w8*=1-l
        nb[:,0]+=.5*l/s.K*tot; nb+=.5*l/s.K/NB*tot
        s.b=nb
    def hear(s,text,dt,turn=True,fit=None):
        """fit: per word of the song, how well the lyrics up to it fit the sound (lyricfit.py), if known"""
        T=s.T; s.fit=fit; s.move(dt,turn); h=dedup([x for x in W(text) if x not in FILL or x in s.vocab])[-16:]
        s.sup=0; E=s.ends(h) if len(h)>=2 else np.zeros(s.n); some=len(h)>=2 or fit is not None
        if some:
            s.sup=float(E.max())/max(3,len(h))
            if fit is not None: E=E+T['fit']*np.clip(fit-T['fitlow'],0,T['fitcap'])
            # places reach a little below 0 so that the delay of hearing can be taken off per verse length
            X=(np.arange(-NB//2,NB)+.5)/NB; L=np.empty((s.K,len(X)))
            for k in range(s.K):
                p=slice(s.start[k],s.end[k]+1)
                L[k]=(E[p][None]-.5*((X[:,None]-s.f[p][None])/s.sg[k])**2).max(1)
            # just after a turn the words heard are still the last slide's: that is no evidence against the turn
            tail=np.empty((s.K,len(X)))
            for k in range(s.K):
                p=slice(s.start[k],s.end[k]+1)
                tail[k]=(E[p][None]-.5*((1+X[:,None]-s.f[p][None])/s.sg[k])**2).max(1)
            J=s.order(); L=np.maximum(L,(tail[:,None]+T['jw']*np.log(J)[:,:,None]).max(0))
            wl=E[np.array(s.end)]-.3
            m=max(L.max(),0); L=np.maximum(L,0)              # nothing heard here = 0
            g=T['alpha']*min(1,dt)
            s.b*=np.exp(g*(shift(L,T['lag'])-m)); s.w8*=np.exp(g*(np.maximum(wl,0)-m))[:,None]; s.nil=s.nil*np.exp(g*(T['nil']-m))
            z=s.b.sum()+s.w8.sum()+s.nil.sum(); s.b/=z; s.w8/=z; s.nil=s.nil/z
        f=.8**dt; s.grip=f*s.grip+(1-f)*s.sup      # how well the words of the last 5 s or so fit this song at all
        q=s.b.sum((1,2))+s.w8.sum(1); k=int(q.argmax()); q=q/(q.sum()+s.nil.sum())
        own=s.ends(h)[s.start[k]:s.end[k]+1].max()/max(3,len(h)) if len(h)>=2 else 0
        if fit is not None: own=fit[s.start[k]:s.end[k]+1].max()/T['fitown']*T['supp']
        s.left=0; s.on=k                              # words of slide k still to come after the last one heard, if heard well
        if own>T['supp']: e=E[s.start[k]:s.end[k]+1]; s.left=len(e)-1-int(np.flatnonzero(e>=e.max()-.3)[-1])
        s.quiet=0 if own>T['supp'] else s.quiet+dt          # how long since we heard words of the slide we believe in
        s.clock+=dt
        if q[k]>.8 and k not in s.ch: s.lastv=k; s.sungv.add(k)
        if s.at is None or k!=s.at[0]:                 # belief moved to another slide: note how long the last one took
            if s.at and s.at[2] and q[k]>.5: 
                d=s.clock-s.at[1]
                if DUR[0]<d<DUR[-1]: s.dur.setdefault(s.at[0],[]).append(d)
            if q[k]>.5: s.at=(k,s.clock,s.at is not None)
        return s.sup
    def voice(s,k,than):
        """does the sound itself speak for slide k, more than for slide `than`?"""
        if s.fit is None: return False
        a,b=[s.fit[s.start[x]:s.end[x]+1].max() for x in (k,than)]; return a>=s.T['fitown'] and a-b>=3
    def odds(s): q=s.slide(); return q/(q.sum()+s.nil.sum())
    def slide(s): return s.b.sum((1,2))+s.w8.sum(1)
    def expect(s):
        """for each piece of lyricfit.pieces: how likely is it that the last seconds of sound are in it?"""
        import lyricfit
        lag=s.T['lag']*NB/DUR; at=np.arange(NB)[:,None]-lag; late=0; b=s.b/(s.b.sum()+s.w8.sum()); w=s.w8.sum(1)/(s.b.sum()+s.w8.sum()); J=s.order(); o=[]
        for kind,k,j,_ in lyricfit.pieces(s.i):
            n=len(lyricfit.lines(s.i)[k]); m=len(lyricfit.lines(s.i)[j]) if kind=='cross' else 0
            if kind=='line':                               # the words heard last should be in the second line, or late in the first
                lo=0 if j==0 else (j+.5)/n; hi=1.01 if j>=n-2 else (j+2)/n; p=(b[k]*((at/NB>=lo)&(at/NB<hi))).sum()+(w[k] if j==n-2 or n==1 else 0)
            else: p=J[k,j]*(b[k][at[:,0]/NB>=1-.5/n].sum()+w[k])+(b[j]*(at/NB<1/m)).sum()*J[k,j]/max(1e-9,J[:,j].sum())
            o.append(p)
        return np.array(o)
    def ahead(s,lat,turn=True):
        o=s.b,s.w8,s.nil; s.move(lat,turn); q=s.odds(); s.b,s.w8,s.nil=o; return q

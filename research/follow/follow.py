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
    """word-level position tracker inside one song"""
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
        s.J=J/J.sum(1,keepdims=True); s.rate=1.8; s.b=None
        s.reset()
    def reset(s):
        s.b=np.full(s.n,.1/s.n)
        for k in range(s.K): s.b[s.start[k]]+=.9/s.K
        s.b/=s.b.sum()
    def ends(s,h):
        """best local-alignment score of the heard words ending at each lyric word"""
        P=np.zeros(s.n)
        for x in h:
            q=np.empty(s.n); m=np.array([sim(x,y) for y in s.w])
            pv=np.empty(s.n); pv[1:]=P[:-1]; ev=P[s.end]
            for k in range(s.K): pv[s.start[k]]=max(0,(ev+np.log(s.J[:,k])*.25).max())
            q=np.maximum(np.maximum(pv+m,P-.4),0)
            for p in range(1,s.n):
                if s.sl[p]==s.sl[p-1]: q[p]=max(q[p],q[p-1]-.3)
            P=q
        return P
    def move(s,dt):
        r=s.rate*dt; ks=np.arange(0,int(r*2.5)+3); pk=np.exp(-.5*((ks-r)/(.55*r+.35))**2); pk/=pk.sum()
        b=s.b; out=np.zeros(s.n); cur=b.copy()
        for j,p in enumerate(pk):
            out+=p*cur
            if j<len(pk)-1:
                nx=np.zeros(s.n); nx[1:]=cur[:-1]
                for k in range(s.K): nx[s.start[k]]=0
                e=cur[s.end]; stay=.35 if j==0 else .1        # breath / turnaround at a verse end
                nx[s.end]+=e*stay; inj=(e*(1-stay))@s.J
                for k in range(s.K): nx[s.start[k]]+=inj[k]
                cur=nx
        s.b=out*.985+.015*np.bincount(s.start,minlength=s.n)[:s.n]/s.K
    def hear(s,text,dt,alpha=1.1):
        s.move(dt); h=W(text)[-14:]; h=dedup(h)
        s.sup=0
        if len(h)>=2:
            E=s.ends(h); s.sup=E.max()/max(3,len(h)); s.b*=np.exp(alpha*(E-E.max())); s.b/=s.b.sum()
        return s.sup
    def ahead(s,lat):
        o=s.b.copy(); s.move(lat); q=s.b; s.b=o; return np.bincount(s.sl,q,s.K)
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

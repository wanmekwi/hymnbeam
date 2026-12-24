"""Is the congregation singing? Cheap, causal, independent of loudness. numpy only, plain FFT and running means, so easy to port to Rust.
  d=Sing(); d.push(samples_16k_float) -> [(time, probability, singing?)] about 4 per second
  python sing.py fit svc [svc..]  prints weights;  python sing.py test svc [svc..]  scores against $FOLLOW_DATA/labels/sing.json"""
import numpy as np
SR,N,HOP=16000,1024,512                                    # 64 ms frames, 32 ms apart
WIN=np.hanning(N).astype('f4'); LO,HI=8,192                # 125 Hz to 3 kHz
FR=SR/HOP; LONG=125; STEP=8                                # judge the last 4 s, every 256 ms
EDGE=np.unique(np.round(np.geomspace(8,320,17)).astype(int))   # 16 bands for the 4 Hz test
NAMES=['sustained peaks','4 Hz strength','pauses']          # flux, peakiness, longer peaks were tried and did not carry over between services
# fitted on both tuning services; see __main__
MU=np.array([0.2082, -2.8109, 0.3225]); SD=np.array([0.2178, 1.3328, 0.2213]); W=np.array([-1.5211, 1.0846, -0.6812, -1.4809])   # W[0] is the constant
def spec(x):
    n=(len(x)-N)//HOP+1
    if n<=0: return np.zeros((0,N//2+1),'f4')
    i=np.arange(N)+HOP*np.arange(n)[:,None]
    return np.abs(np.fft.rfft(x[i]*WIN,axis=1)).astype('f4')
def frames(S,run):
    """Per frame numbers. run = how long each frequency has held a peak (carried from call to call)."""
    n=len(S); P=S[:,LO:HI]; L=np.log(P+1e-7); out=np.zeros((n,2),'f4')
    pk=np.zeros(P.shape,bool); pk[:,2:-2]=(P[:,2:-2]>=P[:,1:-3])&(P[:,2:-2]>P[:,3:-1])&(P[:,2:-2]>1.6*np.minimum(P[:,:-4],P[:,4:]))
    e=P**2; tot=e.sum(1)+1e-12; pk&=e>tot[:,None]*.004     # only peaks that carry sound
    for t in range(n):
        r=run.copy(); r[1:]=np.maximum(r[1:],run[:-1]); r[:-1]=np.maximum(r[:-1],run[1:])
        run=np.where(pk[t],r+1,0)
        w=e[t]*pk[t]; s=w.sum()+1e-12
        out[t,0]=(w*(run>=8)).sum()/s                      # share of peak energy held for a quarter second
    out[:,1]=np.log(tot)
    B=np.stack([np.sqrt((S[:,a:b]**2).sum(1)+1e-12) for a,b in zip(EDGE,EDGE[1:])],1)
    return out,B,run
F4=np.fft.rfftfreq(64,1/FR); M4=(F4>=2.5)&(F4<=7); W4=np.hanning(64)[:,None]
def judge(o,B):
    """Three numbers for the last LONG frames."""
    b=B[-64:]; b=b/(b.mean(0)+1e-9); m=(np.abs(np.fft.rfft((b-b.mean(0))*W4,axis=0))**2)
    a=np.sqrt(np.exp(o[:,1])); w=a/(a.sum()+1e-9)
    return np.array([(o[:,0]*w).sum(),np.log(m[M4].sum()/64/64/16+1e-6),(a<.4*a.mean()).mean()])
class Sing:
    """on/off: probability needed to start and to stop; hold: seconds it must last (starting, stopping)"""
    def __init__(s,on=.8,off=.45,hold=(2.,2.),smooth=.25,weights=None,floor=1e-4,kr=5.,r0=1.4):
        s.kr,s.r0=kr,r0
        s.buf=np.zeros(0,'f4'); s.run=np.zeros(HI-LO); s.o=np.zeros((0,2),'f4'); s.B=np.zeros((0,len(EDGE)-1),'f4'); s.n=0; s.p=0.; s.state=False; s.since=None
        s.on,s.off,s.hold,s.smooth,s.floor=on,off,hold,smooth,floor; s.w=weights or (MU,SD,W); s.pend=0
    def features(s,x):
        """Adds sound; yields (time, three numbers, loudness)."""
        s.buf=np.concatenate([s.buf,x]); S=spec(s.buf); k=len(S)
        if not k: return
        s.buf=s.buf[k*HOP:]; o,B,s.run=frames(S,s.run); base=len(s.o); s.o=np.concatenate([s.o,o]); s.B=np.concatenate([s.B,B])
        for i in range(k):
            s.n+=1; j=base+i+1
            if s.n%STEP==0 and j>=LONG: yield (s.n*HOP+N-HOP)/SR,judge(s.o[j-LONG:j],s.B[j-LONG:j]),float(np.sqrt(np.exp(s.o[j-31:j,1]).mean())/(N*.6)*1.4)
        s.o=s.o[-LONG:]; s.B=s.B[-LONG:]
    def decide(s,t,f,loud,rate=None):
        """rate: different words heard per second over the last 10 s, if known. Speech brings 1.5 to 3, singing mostly under 1.5.
        It can only argue against singing, so a silent or lost recogniser changes nothing."""
        mu,sd,w=s.w; z=w[0]+((f-mu)/sd*w[1:]).sum()-(s.kr*max(0,rate-s.r0) if rate else 0); p=1/(1+np.exp(-z)) if loud>s.floor else 0.
        s.p+=s.smooth*(p-s.p); want=s.p>s.on if not s.state else s.p>s.off
        if want==s.state: s.since=None
        elif s.since is None: s.since=t
        if s.since is not None and t-s.since>=s.hold[0 if want else 1]: s.state=want; s.since=None
        return t,s.p,s.state
    def push(s,x,rate=None): return [s.decide(*q,rate) for q in s.features(x)]
# ---------- fitting and scoring ----------
def table(svc,end):
    import os,wave
    c=f"{os.environ['FOLLOW_DATA']}/labels/{svc}.sing.npy"
    if os.path.exists(c): return np.load(c)
    w=wave.open(os.environ['FOLLOW_DATA']+f'/wav/{svc}.wav'); d=Sing(); R=[]
    for _ in range(int(end//30)):
        x=np.frombuffer(w.readframes(30*SR),np.int16).astype('f4')/32768
        R+=[(t,*f,l) for t,f,l in d.features(x)]
    R=np.array(R); np.save(c,R); return R
def labels(svc):
    import os,json
    return json.load(open(os.environ['FOLLOW_DATA']+'/labels/sing.json'))[svc]
def state(L,t): return next((k for a,z,k in L if a<=t<z),'X')
def fit(svcs,l2=1e-2,it=60):
    X=[];Y=[]
    for v in svcs:
        L=labels(v); R=table(v,L[-1][1])
        for r in R:
            k=state(L,r[0])
            if k in 'SPR' and k==state(L,r[0]-3.8) and r[-1]>1e-4: X.append(r[1:-1]); Y.append(k=='S')
    X=np.array(X); Y=np.array(Y,float); mu,sd=X.mean(0),X.std(0)+1e-9; Z=np.c_[np.ones(len(X)),(X-mu)/sd]; c=np.where(Y>0,.5/Y.mean(),.5/(1-Y.mean())); w=np.zeros(Z.shape[1])
    for _ in range(it):
        p=1/(1+np.exp(-Z@w)); g=Z.T@(c*(p-Y))/len(Y)+l2*w; H=(Z*(c*p*(1-p))[:,None]).T@Z/len(Y)+l2*np.eye(len(w)); w-=np.linalg.solve(H,g)
    return mu,sd,w
def rates(svc,span=10):
    """Different words per second, from the 30 s transcript with words spread evenly. A live recogniser gives this directly."""
    import os,json
    w=[]
    for l in open(f"{os.environ['FOLLOW_DATA']}/out/{svc}.base.en.w30h30.jsonl"):
        d=json.loads(l); q=(d['text'] or '').lower().split(); w+=[(d['t']-30+30*(i+1)/len(q),x) for i,x in enumerate(q)]
    return lambda t:len({x for a,x in w if t-span<a<=t})/span
def test(svc,weights=None,text=False,**kw):
    """Shares of time judged right, false singing in speech and prayer, delay at each start and stop."""
    L=labels(svc); R=table(svc,L[-1][1]); d=Sing(weights=weights,**kw); rt=rates(svc) if text else lambda t:None; O=[d.decide(r[0],r[1:-1],r[-1],rt(r[0])) for r in R]; dt=STEP*HOP/SR
    import collections
    tot=collections.Counter(); on=collections.Counter(); epi=[]; prev=False
    for t,p,s in O:
        k=state(L,t); tot[k]+=dt; on[k]+=dt*s
        if s and not prev and k in 'PRQ': epi.append(t)
        prev=s
    st=[]; en=[]
    for a,z,k in L:
        if k!='S': continue
        st.append(next((round(t-a,1) for t,p,s in O if t>=a and s),None)); en.append(next((round(t-z,1) for t,p,s in O if t>=z and not s),None))
    return dict(share={k:(round(on[k]/tot[k],3),round(tot[k])) for k in tot},false=epi,start=st,stop=en,out=O)
if __name__=='__main__':
    import sys
    if sys.argv[1]=='fit': print([np.round(a,4).tolist() for a in fit(sys.argv[2:])])
    else:
        for v in sys.argv[2:]:
            for tx in(False,True): r=test(v,text=tx); r.pop('out'); print(v,'with text' if tx else 'sound only',r)

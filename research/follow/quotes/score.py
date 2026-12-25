"""Scores quotes.py on the live rows of mar and aug against a stand-in library.
  python score.py LIB.db [mar,aug] [base|tiny] [name=value ...]    -v before LIB: every event
A 'reading' is one paragraph of the library being read: its verses labelled `read`, one after the other, at most 90 s apart. Bible labels
(data/labels) give each verse's first moment; it is taken to last as long as its words at 2.2 a second, or until the next one begins."""
import sys,json,time,os,re,collections,resource
from quotes import *
S=os.environ['QUOTE_DATA']+'/'; LB=S+'data/labels/'
def rows(svc,m='base'):
    assert svc in('mar','aug'); g=json.load(open(S+f'quote/gate.{svc}.{m}.json')); R=[json.loads(l) for l in open(S+f'full/d.{m}/out/{svc}.base.en.w6h1.all.jsonl')]
    return [(d['t'],d['text'],g[str(d['t'])]) for d in R]
def labels(svc):
    T=json.load(open(LB+'live.json')); L=[]
    for f,c in(('bible','a'),('bible2','b'),('bible3','c')):
        for i,l in enumerate(json.load(open(LB+f+'.json'))):
            if l['s']==svc: L.append((T.get(f'{c}{i}',l['t']),l['k'],l['ref']))
    return sorted(L,key=lambda l:l[0])
KJ=json.load(open(REPO+'src-tauri/kjv.json')); BK={KJ['names'][c]:c for c in KJ['books']}
def nwords(r): b,cv=r.rsplit(' ',1); c,v=cv.split(':'); return len(KJ['bible'][BK[b]][c][v].split())
def readings(svc,at):
    "[{ids, on:[(from,to)], n words}] and the other labels as (t, kind, ids)"
    L=labels(svc); G=[]; ids=lambda rs:{at[r] for r in rs if r in at}
    rd=[l for l in L if l[1]=='read']
    for j,(t,_,rs) in enumerate(rd):
        n=nwords(rs[0]); e=t+n/2.2
        if j+1<len(rd): e=max(t+3,min(e,rd[j+1][0]))
        i=ids(rs); q=next((q for q in reversed(G[-2:]) if q['ids']&i and t-q['on'][-1][1]<90),None)
        if q: q['ids']&=i; q['on'].append((t,e)); q['n']+=n
        else: G.append(dict(ids=i,on=[(t,e)],n=n,ref=rs[0]))
    return G,[(t,k,ids(rs)) for t,k,rs in L if k in('near','quote')]
def play(lib,R,cls=Quotes,**kw):
    "-> events, what is up after each row, seconds of work per row"
    f=cls(lib,**kw); ev=[]; up=[]; w=[]
    for t,x,g in R: a=time.perf_counter(); ev+=f.update(t,x,g); up.append((t,f.current(t))); w.append(time.perf_counter()-a)
    return ev,up,w
def score(G,other,R,ev,up):
    r=dict(readings=len(G),found=0,long=0,longs=sum(q['n']>=50 for q in G),delay=[],missed=[],sec=0,right=0,wrongsec=0,false=[],near=[],quote=[],hours=sum(not g for _,_,g in R)/3600)
    U=dict(up)
    for q in G:
        t0,t1=q['on'][0][0],q['on'][-1][1]; hit=next((t for t,i in up if t0-2<=t<=t1+6 and i in q['ids']),None)
        if hit is None: r['missed'].append((round(t0),q['ref'],q['n']))
        else: r['found']+=1; r['long']+=q['n']>=50; r['delay'].append(max(0,hit-t0)); q['hit']=hit
        for a,b in q['on']:
            for t in U:
                if a<=t<=b: r['sec']+=1; r['right']+=U[t] in q['ids']; r['wrongsec']+=U[t] is not None and U[t] not in q['ids']
    for e in ev:
        if any(e.id in q['ids'] and q['on'][0][0]-3<=e.t<=q['on'][-1][1]+15 for q in G): continue
        k=next((k for t,k,i in other if -4<=e.t-t<=25 and e.id in i),None); old=any(e.id in q['ids'] and 0<e.t-q['on'][0][0]<400 for q in G)
        r['quote' if k=='quote' else 'near' if k or old else 'false'].append((e.t,e.kind,e.id,e.score))
    r['still']=sum(i is not None and not any(a-3<=t<=b+15 for q in G for a,b in q['on']) for t,i in up); return r
def line(r):
    d=sorted(r['delay']); m=lambda x:d[min(len(d)-1,int(len(d)*x))] if d else 0
    return (f"found {r['found']}/{r['readings']} (of 50 words or more {r['long']}/{r['longs']})  delay median {m(.5):.1f} s, 9 of 10 {m(.9):.1f}, worst {m(1):.1f}  right while reading {r['right']}/{r['sec']} s, wrong {r['wrongsec']} s  "
     f"FALSE {len(r['false'])} in {r['hours']:.2f} h ({len(r['false'])/r['hours']:.1f}/h)  right paragraph but only alluded to or gone back to {len(r['near'])}, from memory {len(r['quote'])}; up outside readings {r['still']} s")
if __name__=='__main__':
    a=sys.argv[1:]; v='-v' in a; a=[x for x in a if x!='-v']; kw={k:float(x) for k,x in(q.split('=') for q in a if '=' in q)}; a=[x for x in a if '=' not in x]
    t=time.time(); lib=Messages(a[0]); print(f'open {time.time()-t:.1f} s'); at=json.load(open(a[0]+'.json'))['at']; m=a[2] if len(a)>2 else 'base'
    for svc in(a[1] if len(a)>1 else 'mar,aug').split(','):
        R=rows(svc,m); G,o=readings(svc,at); ev,up,w=play(lib,R,**kw); r=score(G,o,R,ev,up); print(svc,m,line(r))
        w.sort(); print(f"   work per second of sound: mean {1000*sum(w)/len(w):.0f} ms, 99 of 100 under {1000*w[int(len(w)*.99)]:.0f} ms, worst {1000*w[-1]:.0f} ms; memory {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss>>10} MB")
        if v:
            print('   missed',r['missed'])
            for k in('false','near','quote'): print('  ',k,*[(e[0],e[1],lib.name(e[2]),e[3]) for e in r[k]],sep='\n      ')
            print('   delays',*[(round(q['on'][0][0]),q['ref'],q['n'],round(q['hit']-q['on'][0][0],1) if 'hit' in q else None) for q in G])

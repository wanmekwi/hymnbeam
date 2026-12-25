"""Made-up readings: two or three paragraphs in a row of a stand-in library 'read' into real preaching, with made-up mishearings.
  python sim.py LIB.db N err [ann=0..3] [screen] [src=made|kjv|holds] [name=value]
ann: 0 nothing said before; 1 'in the message called TITLE'; 2 the same and 'paragraph N'; 3 title of another message (a misleading one)
Between readings: 45 s of real rows of mar/aug without any label. A word is misheard with chance err: 60 % another word that sounds alike or
is about as common, 25 % left out, 15 % one put in; it stays as misheard in every window, but the last word of a window is often cut."""
import random; from score import *
def main():
    a=sys.argv[1:]; kw={k:v for k,v in(q.split('=') for q in a if '=' in q)}; pos=[x for x in a if '=' not in x and x!='screen']; scr='screen' in a
    ann=int(kw.pop('ann',0)); src=kw.pop('src','made'); kw={k:float(v) for k,v in kw.items()}; N=int(pos[1]); err=float(pos[2]); rnd=random.Random(5)
    lib=Messages(pos[0]); J=json.load(open(pos[0]+'.json')); q=lib.db.execute
    voc=[w for w,n in lib.df.items() if len(w)>2]; by=collections.defaultdict(list)
    for w in voc: by[w[0],len(w)//2].append(w)
    def hear(ws):
        o=[]
        for w in ws:
            if rnd.random()<err:
                u=rnd.random()
                if u<.6: c=by.get((w[:1].lower(),len(w)//2)) or voc; o.append(max(rnd.sample(c,min(12,len(c))),key=lambda x:like(x,w.lower()))) 
                elif u>.85: o+=[w,rnd.choice(['the','and','a','so','you','know'])]
            else: o.append(w)
        return o
    talk=[]
    for svc in('mar','aug'):
        L=labels(svc); R=[r for r in rows(svc) if not r[2]]; run=[]
        for r in R:
            if any(-10<r[0]-l[0]<75 for l in L) or run and r[0]-run[-1][0]>1.5: run=[]
            if not any(-10<r[0]-l[0]<75 for l in L): run.append(r)
            if len(run)==45: talk.append([x[1] for x in run]); run=[]
    if src=='made': ids=[r[0] for r in q("SELECT p.id FROM paragraphs p JOIN messages m USING(code) WHERE m.source='made' AND p.number>1")]
    elif src=='kjv': ids=sorted(set(J['at'].values()))
    else: ids=[int(i) for i in J['holds']]
    f=Quotes(lib,**kw)
    if scr:
        from bible import Bible,Follower
        b=Bible(REPO+'src-tauri/kjv.json'); sc=Screen(lib,b,Follower(b),**kw); f=sc.q
    t=0; res=collections.Counter(); dl=[]; nd=[]; mv=[]; work=[]; n=0; try_=0
    while n<N:
        rnd.seed(n*1000+try_); try_+=1; i=rnd.choice(ids); ps=[i,*lib.after(i,1+rnd.randrange(2))]
        if len(ps)<2: continue
        n+=1; try_=0; t0=t+45; code,num=lib.where(i); title=q('SELECT title FROM messages WHERE code=?',(code,)).fetchone()[0]
        if ann==3: title=q('SELECT title FROM messages ORDER BY code LIMIT 1 OFFSET ?',(rnd.randrange(2000),)).fetchone()[0]
        say=[]
        if ann: say=hear(re.findall(r"[A-Za-z']+",f'he said in the message called {title}'))
        if ann==2: say+=['paragraph',str(num),'he','said']
        S=[(w,None) for w in say]
        rnd.seed(n)                                          # the same mishearings whatever was announced
        for p in ps: S+=[(w,p) for w in hear(q('SELECT text FROM paragraphs WHERE id=?',(p,)).fetchone()[0].split())]
        T=[(t0+k/2.2,w,p) for k,(w,p) in enumerate(S)]; end=T[-1][0]; st={p:next(x[0] for x in T if x[2]==p) for p in ps}; first={}
        tk=rnd.choice(talk); R=[(t+k,x) for k,x in enumerate(tk)]
        z=t0
        while z<end+6:
            z+=1; w=[x[1] for x in T if z-6<x[0]<=z]
            if w and rnd.random()<.3: w=w[:-1]
            R.append((z,' '.join(w)))
        good=0; got=0
        for z,x in R:
            c=time.perf_counter()
            if scr: u=sc.update(z,x); up=u[1] if u and u[0]=='par' else None; bib=u and u[0]=='verse'
            else: f.update(z,x); up=f.current(z); bib=False
            good|=code in f.arm[1] and z<end and z>t0 and z-f.arm[0]<99
            work.append(time.perf_counter()-c); now=next((p for p in reversed(ps) if st[p]<=z),None) if z<=end else None
            if up in st and up not in first: first[up]=z
            if up==ps[0] and not got: got=z
            if now: res['sec']+=1; res['right']+=up==now; res['before']+=up in ps and up!=now; res['wrong']+=up is not None and up not in ps; res['bible']+=bool(bib)
            elif z<t0 and z>t+22: res['talk']+=1; res['talkup']+=up is not None
        for k,p in enumerate(ps):
            ok=p in first and first[p]<=(end+6)
            res['pars']+=1; res['found']+=ok
            if ok: (mv if k else dl).append(max(0,first[p]-st[p]))
        if good and got: nd.append(max(0,got-st[ps[0]]))
        res['named']+=good; res['firsts']+=1; res['ffound']+=ps[0] in first; t=R[-1][0]+30; R=[]
    m=lambda d,x:sorted(d)[min(len(d)-1,int(len(d)*x))] if d else 0
    print(f"err {err} ann {ann} {src}{' screen' if scr else ''} {kw}: first paragraph found {res['ffound']}/{res['firsts']}, after median {m(dl,.5):.1f} s, 9 of 10 {m(dl,.9):.1f}; all {res['found']}/{res['pars']}, moved on after median {m(mv,.5):.1f}, 9 of 10 {m(mv,.9):.1f}; "
          f"while reading right {res['right']/res['sec']:.0%}, neighbour {res['before']/res['sec']:.0%}, wrong {res['wrong']/res['sec']:.1%}, Bible verse up {res['bible']/res['sec']:.0%}; title made out {res['named']}/{res['firsts']}, first paragraph then after median {m(nd,.5):.1f}, 9 of 10 {m(nd,.9):.1f}; up during talk {res['talkup']}/{res['talk']} s; {1000*sum(work)/len(work):.0f} ms a row, worst {1000*max(work):.0f}",flush=True)
main()

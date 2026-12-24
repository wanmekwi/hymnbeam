"""What the bench decides, for the Rust port to be compared with (the parity tests in src-tauri/src/follow/{engine,verses}_tests.rs).
  [FOLLOW_DATA=...] python3 tests/follow-parity.py research/follow <folder outside the repo>
Without FOLLOW_DATA only what can be made from the KJV: made-*.json. With it, also the services that are tuned on, never the check-only one:
what it then writes holds transcripts, so keep it out of the repository."""
import json,os,random,sys
from pathlib import Path
sys.path.insert(0,sys.argv[1]); OUT=Path(sys.argv[2])
KJV=Path(__file__).parents[1]/'src-tauri/kjv.json'
from bible import Bible,Follower
B=Bible(KJV); R=random.Random(7)

def save(name,what): (OUT/name).write_text(json.dumps(what))
def verses(name,rows):
    f=Follower(B); ev=[e for t,text,gate in rows for e in f.update(t,text,gate)]
    save(name+'.verses.json',dict(rows=rows,events=[(e.t,e.kind,e.ref,e.score) for e in ev])); print(name,len(rows),'rows',len(ev),'Bible events')

# references: true ones, mangled ones and word salad
BITS='chapter chapters verse verses vers first second third 1st 2nd 3rd 21st the of in to too from way all book gospel and hundred twenty ninety one two three nineteen : . ? , 3:16 316 1,189 0 5 12 25 119 150 psalm song songs solomon kings king'.split()
def ref():
    r=R.choice(B.ref); n=B.names[r[0]]; c,v=r[1:]
    return R.choice([f'{n} {c}:{v}',f'{n} {c} {v}',f'{n} chapter {c} verse {v}',f'{n} {c}{v}',f'verse {v} of {n} chapter {c}',f'chapter {c} of the book of {n}, verse {v}',f'{n} {c}',f'verse {v}',f'chapter {c}',f'to {n} {c} {v}',f'the letter to the {n} chapter {c} from verse {v} to verse {v+2}'])
def mangle(s):
    s=list(s)
    for _ in range(R.choice([0,0,1,2,4])):
        i=R.randrange(len(s)); s[i:i+R.randrange(2)]=R.choice(['','a','e','s','t',' ','1'])
    return ''.join(s)
texts=[]; stopped=0
while len(texts)<30000:
    parts=[mangle(ref()) if R.random()<.5 else ' '.join(R.choice(BITS+B.names) for _ in range(R.randint(1,5))) for _ in range(R.randint(1,3))]
    text=' '.join(parts); ctx=R.choice([None,(42,3),(10,21),(18,119)]); r=B.refs(text,ctx)
    if any(x[1] not in B.at and x[1][2] for x in r): stopped+=1; continue      # Jude 30, which the Python does not notice: see verses.rs
    texts.append(dict(text=text,ctx=ctx,refs=[(x[1],x[2],x[3]) for x in r]))
save('made-references.json',texts); print(len(texts),'made-up texts,',stopped,'left out for a verse that is not there')

# readings: a reference, or none, then some verses, not all words heard right; now and then somebody sings
KJV=json.load(open(KJV)); codes=KJV['books']; vocab=sorted(B.idf)
said=[]
for _ in range(60):
    b,c,v=R.choice(B.ref); vs=[KJV['bible'][codes[b]][str(c)].get(str(x),'') for x in range(v,v+R.randint(1,5))]
    w=(mangle(ref()) if R.random()<.2 else f'{B.names[b]} chapter {c} verse {v}' if R.random()<.5 else '').split()+' '.join(vs).replace('[','').replace(']','').split()
    said+=[(R.choice(vocab) if x<.08 else mangle(y) if x<.16 else y) for y in w for x in [R.random()] if x>.03]+[R.choice(vocab) for _ in range(R.choice([0,0,20,80]))]
rows=[]; n=len(said); sing=False
for t in range(6,int(n/2.5)):
    if R.random()<(.1 if sing else .004): sing=not sing
    if R.random()<.02: continue                         # a second that was skipped
    a,b=int((t-6)*2.5),int(t*2.5); w=said[a:b]
    if w and R.random()<.1: w[-1]=w[-1][:2]             # half a word at the end of the window
    rows.append((float(t),' '.join(w),sing))
verses('made-readings',rows)

if 'FOLLOW_DATA' in os.environ:
    from drive import gate,load,run
    from score import SEG,find
    for svc in ('mar','aug'):
        rows=gate(load(svc),svc); plan=[t if isinstance(t,int) else find(t) for _,_,t in SEG[svc]]
        keep=[dict(t=d['t'],text=d['text'],rms=d['rms'],ns=d.get('ns'),sing=d['sing'],psing=d['psing']) for d in rows]
        runs={n:dict(plan=p,log=run(rows,plan=p)) for n,p in (('no list',[]),('with list',plan))}
        save(svc+'.json',dict(rows=keep,runs=runs)); print(svc,len(rows),'rows')
        verses(svc,[(d['t'],d['text'],d['sing']) for d in rows])
        verses(svc+'-never-singing',[(d['t'],d['text'],False) for d in rows])
        verses(svc+'-whole',[(d['t'],d['text'],False) for d in load(svc,'base.en.w30h30')] if os.path.exists(f"{os.environ['FOLLOW_DATA']}/out/{svc}.base.en.w30h30.jsonl") else [])

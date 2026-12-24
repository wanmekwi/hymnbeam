"""What the bench decides, for the Rust port to be compared with (parity_with_the_bench in src-tauri/src/follow/engine_tests.rs).
  FOLLOW_DATA=... python3 tests/follow-parity.py research/follow <folder outside the repo>
What it writes holds a transcript: keep it out of the repository. Only the services that are tuned on, never the check-only one."""
import json,sys
sys.path.insert(0,sys.argv[1])
from drive import gate,load,run
from score import SEG,find
for svc in ('mar','aug'):
    rows=gate(load(svc),svc); plan=[t if isinstance(t,int) else find(t) for _,_,t in SEG[svc]]
    keep=[dict(t=d['t'],text=d['text'],rms=d['rms'],ns=d.get('ns'),sing=d['sing'],psing=d['psing']) for d in rows]
    runs={n:dict(plan=p,log=run(rows,plan=p)) for n,p in (('no list',[]),('with list',plan))}
    with open(f'{sys.argv[2]}/{svc}.json','w') as f: json.dump(dict(rows=keep,runs=runs),f)
    print(svc,len(rows),'rows')

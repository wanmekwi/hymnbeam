import sys,random; sys.path.insert(0,'.')
from score import *
FIT='--fit' in sys.argv                 # with the sound as well (lyricfit.py)
if FIT: import lyricfit
for svc in [a for a in sys.argv[1:] if a!='--fit']:
    tr=truth(svc); O=[]; ear=lyricfit.Ear(svc,lyricfit.others(svc,SEG)) if FIT else None
    for seed in range(8):
        r=random.Random(seed); e=evaluate(run(gate([dict(d) for d in load(svc) if r.random()>.1],svc),1.,fit=lyricfit.Fit(ear) if FIT else None),tr)[0]; O.append((e['ontime'],e['time_right'],e['wrong_slides']))
    print(svc,'10% passes lost, 8 runs: mean',[round(float(np.mean([o[i] for o in O])),2) for i in range(3)],'wrong range',min(o[2] for o in O),max(o[2] for o in O),flush=True)
    if FIT: ear.save()

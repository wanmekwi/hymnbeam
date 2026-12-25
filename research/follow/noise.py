import sys,random; sys.path.insert(0,'.')
from score import *
for svc in sys.argv[1:]:
    tr=truth(svc); O=[]
    for seed in range(8):
        r=random.Random(seed); e=evaluate(run(gate([dict(d) for d in load(svc) if r.random()>.1],svc),1.),tr)[0]; O.append((e['ontime'],e['time_right'],e['wrong_slides']))
    print(svc,'10% passes lost, 8 runs: mean',[round(float(np.mean([o[i] for o in O])),2) for i in range(3)],'wrong range',min(o[2] for o in O),max(o[2] for o in O),flush=True)

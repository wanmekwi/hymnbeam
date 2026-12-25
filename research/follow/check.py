import sys; sys.path.insert(0,'.')
from score import *
import time
FIT='--fit' in sys.argv                 # also score the known lyrics against the sound (lyricfit.py)
P={a.split('=')[0]:float(a.split('=')[1]) for a in sys.argv[1:] if '=' in a}      # settings of drive.P0, such as doubt=.5
if FIT: import lyricfit
for svc in [a for a in sys.argv[1:] if a!='--fit' and '=' not in a]:
    tr=truth(svc);raw=truth(svc,False);rows=gate(load(svc),svc);plan=[t if isinstance(t,int) else find(t) for _,_,t in SEG[svc]]
    ear=lyricfit.Ear(svc,lyricfit.others(svc,SEG)) if FIT else None
    for name,p in (('no list',()),('list',plan)):
        fit=lyricfit.Fit(ear) if FIT else None; l=run(rows,1.,plan=p,fit=fit,P=P); e=evaluate(l,tr)[0]; t2,l2=alike(tr,l); r2,v2=evaluate(l2,t2)
        ch=[]; pv=None
        for x,g,d in v2:
            if pv!=(x['i'],x['k']): ch.append(bool(g))
            pv=(x['i'],x['k'])
        found=[any((q[1],)==(so,) or fam(q[1],so) for q in l if a-5<=q[0]<b) for (a,b,_),so in zip(SEG[svc],plan)]
        print(svc,name,'strict',e,'| same-words',r2,f'| real changes {sum(ch)}/{len(ch)} | songs found {sum(found)}/{len(found)} | raw ref',evaluate(l,raw)[0])
        if FIT: u=[x for x in fit.spent if x]; ear.save(); print(f'  pieces a pass: mean {np.mean(u):.1f}, most {max(u)}')

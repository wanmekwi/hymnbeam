"""how often ordinary preaching seems to announce a message: wrong arming"""
from score import *
lib=Messages(sys.argv[1])
for svc in('mar','aug'):
    f=Quotes(lib); last=None
    for t,x,g in rows(svc):
        if g: continue
        f.ear.hear(t,x,20.); a=f.arm; f.announced(t,f.ear.text(t,12.))
        k=(tuple(f.arm[1]),f.num[1])
        if k!=last: print(svc,t,[lib.db.execute('select title from messages where code=?',(c,)).fetchone()[0] for c in f.arm[1][:2]],len(f.arm[1]),f.num,'|',f.ear.text(t,12.)[-110:])
        last=k

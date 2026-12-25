"""both.py LIB.db [own] : Bible follower and quotation follower on the same real rows, library WITHOUT the KJV chapters but with sermons quoting
the very verses read. Everything read aloud is the Bible, so any paragraph put up is wrong."""
from score import *; from bible import Bible,Follower
lib=Messages(sys.argv[1]); own=float(sys.argv[2]) if len(sys.argv)>2 else 14.; H=json.load(open(sys.argv[1]+'.json'))['holds']; b=Bible(REPO+'src-tauri/kjv.json')
for svc in('mar','aug'):
    sc=Screen(lib,b,Follower(b),own=own); alone=Follower(b); al=Quotes(lib); c=collections.Counter(); last=lq=None; w=[]
    for t,x,g in rows(svc):
        a=time.perf_counter(); u=sc.update(t,x,g); w.append(time.perf_counter()-a); alone.update(t,x,g); v=alone.cur if alone.cur and t-alone.tcur<60 else None; q=sc.q.current(t)
        c['verse alone']+=v is not None; c['verse kept']+=v is not None and u==('verse',v); c['quotes alone would show']+=q is not None; c['paragraph shown']+=bool(u) and u[0]=='par'
        if q!=lq and q: print('  quotes alone',t,lib.where(q),'holds',H.get(str(q)))
        if u and u[0]=='par' and u!=last: print('  SHOWN',t,lib.where(u[1]),'holds',H.get(str(u[1])),'|',x[-90:])
        last,lq=u,q
    print(svc,dict(c),f'{1000*sum(w)/len(w):.0f} ms',flush=True)

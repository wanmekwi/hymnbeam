# reference: align big-model words (with times) to each song's lyrics -> verse start times
import os,json,glob,sys,numpy as np
from follow import *
def words(svc):
    r=[]
    for f in sorted(glob.glob(os.environ['FOLLOW_DATA']+f'/out/{svc}.turbo.*.jsonl')):
        for l in open(f):
            for s,e,w,p in json.loads(l)['w']:
                for q in W(w): r.append((s,e,q,p))
    return sorted(r)
def align(ws,so):
    """global Viterbi: each heard word -> lyric word or junk"""
    n=so.n;m=len(ws);J=np.log(so.J);T=np.zeros((m,n),np.int32);D=np.full(n,-1.)
    M=np.array([[sim(w[2],y) for y in so.w] for w in ws])
    for i in range(m):
        nD=np.empty(n);bk=np.empty(n,np.int32); best_end=int(np.argmax(D)); 
        for p in range(n):
            k=so.sl[p];c=[(D[p]-.45,p)]                      # junk/hold
            for g in (1,2,3):
                if p-g>=0 and so.sl[p-g]==k: c.append((D[p-g]+M[i,p]-.25*(g-1),p-g))
            if p-so.start[k]<2:
                ev=D[so.end]+J[:,k]*.35-.3; a=int(ev.argmax()); c.append((ev[a]+M[i,p]-.2*(p-so.start[k]),so.end[a]))
                c.append((D[best_end]-3.2+M[i,p],best_end))
            v,b=max(c);nD[p]=v;bk[p]=b
        D=nD;T[i]=bk
    p=int(D.argmax());path=[]
    for i in range(m-1,-1,-1): path.append(p);p=T[i,p]
    return path[::-1],D.max()/m
def verses(ws,so):
    path,s=align(ws,so);o=[];pv=None
    for i,p in enumerate(path):
        k=int(so.sl[p]); 
        if pv is None or k!=so.sl[pv] or (p<pv-3): o.append(dict(t=ws[i][0],k=k,off=p-so.start[k]))
        pv=p
    return o,s

# Corrections to the automatic reference, each from reading the big-model transcript (times in s, no words here).
#  drop: a start that is not one   move/add: a start whose first words the big model missed, timed from the same
#  verse's other passes            gap: sung words that are in no slide of the library song   end: last sung word
FIX={'mar':dict(
    drop=[1150.58,  # second line of the chorus that started at 1147.0
          1176.8,   # last line sung again as a tag, not a new chorus
          2113.22,  # second half of the chorus that started at 2097.7 (its two halves share words)
          1030.0,   # middle of the chorus that started at 1017.5, before the big-model run
          2530.18,  # spoken between two times through
          1189.82], # not the end: the big-model run stopped there, one more verse and chorus follow
    move={1431.9:1426.5,       # chorus opening missed; its later lines sit 15.0 s after the start in all other passes
          1403.8:1395.7,1573.84:1576.1,1892.16:1889.4,2534.86:2532.0}, # first words missed or one voice early; checked by words and tune
    add=[(1656.2,1403,0),      # verse 1 opening fell between two big-model runs; 16.5 s before its third line
         (1189.8,520,3),(1213.5,520,1),(1253.0,None,None), # checked separately on the sound, by words and by tune
         (1017.5,520,1),(1374.1,1405,1,9),  # the second: the recording is silent until the middle of this chorus, so not a verse start
         (2249.6,738,3),(2278.6,738,2),(2308.3,None,None),
         # two songs outside the big-model runs, timed from separate short runs
         (567.8,822,0),(598.6,822,1),(630.0,822,2),(662.0,822,3),(694.6,822,4),(727.6,822,4),(759.4,None,None),
         (7383.6,615,0),(7419.6,615,1),(7445.4,615,2),(7478.5,615,1),(7503.3,615,3),(7538.5,615,1),(7564.0,615,4),(7600.3,615,1),(7624.5,None,None),
         (7644.2,615,1),(7669.6,None,None)],
    gap=[(1460.0,1486.46)],    # a verse the library does not have was labelled as verse 2
    end=[1619.0,2130.0,2227.5], # "last word" was silence noise or speech after singing stopped
    start={2136.02:2139.88}),  # speech before the song counted as singing
 'aug':dict(
    drop=[512.6,516.3,521.0,542.1,546.0,550.2,571.5,575.0,579.5,600.2,604.1,655.0,  # one-line slides sung three times, and their shared last line
          625.8,629.2,633.1,638.4,640.5,643.9,647.5,651.9, # inside the made-up verses, see gap
          886.5,                # spoken "try it again"
          988.7,                # spoken question before the song
          1040.2,1065.7,1094.5,1150.1,1235.5, # first line said twice at one start
          1176.5,1186.7,        # inside verse 4
          1578.5,               # words read out before singing
          405.72,               # spoken before the song
          684.62,1292.2,1680.98], # not the end: the big model missed what follows
    label={1174.0:4},           # verse 4 and the chorus open with the same words; the next line is verse 4's
    move={425.1:424.3,989.8:991.7},
    mid={338.3:(348.9,9)},      # last verse taken up again from its third line, so not a verse start
    add=[(1202.0,826,1),        # chorus lost by the big model; its third line is heard 14 s later, as in other passes
         (684.3,1281,1),(704.3,None,None), # chorus once more, then a verse with no slide until 723.5; checked by words and tune
         (1313.4,None,None),(1688.7,None,None),
         # two songs in the closing minutes, timed from separate short runs
         (6930.5,315,0),(6960.2,315,0),(6991.8,315,0),(7022.8,315,0),(7054.0,None,None),
         (7075.0,96,0),(7098.0,96,0),(7120.3,96,1),(7154.0,96,0),(7175.7,96,0),(7198.4,96,1),(7228.0,None,None),(7236.1,96,1),(7252.0,None,None)],
    end=[394.2],
    gap=[(608.5,653.4)],        # verses made up on the spot, no slide for them
    start={1574.1:1589.1}),     # reading of the words before singing
 # made from the big-model transcript alone, before the follower had been run on this service
 'jan':dict(
    drop=[859.2,901.24,1261.0,1587.88,1644.74,1689.22,1768.38,1877.18,2025.88,2088.96,2127.08,2160.4,2284.72,1290.58], # lines sung twice, tags, one spoken line
    add=[(1279.12,894,0),(1857.0,1055,1)],
    gap=[(1713.46,0),(1755.82,0),(1795.34,0),(1832.96,0)]), # verses of the psalm the library does not have
}
def fix(svc,tr):
    f=FIX.get(svc)
    if not f: return tr
    near=lambda a,b:abs(a-b)<.15
    tr=[dict(x) for x in tr]
    tr=[x for x in tr if not any(near(x['t'],d) for d in f.get('drop',[])) and not any(near(x['t'],d) for d in f.get('start',{}))]
    for x in tr:
        for a,k in f.get('label',{}).items():
            if near(x['t'],a): x['k']=k
        for a,(b,off) in f.get('mid',{}).items():
            if near(x['t'],a): x.update(t=b,off=off)
        for a,b in f.get('move',{}).items():
            if near(x['t'],a): x['t']=b;x['off']=0
        for a,b in f.get('gap',[]):
            if near(x['t'],a): x.update(i=None,k=None,off=0)
    for e in f.get('end',[]):
        y=next(x for x in tr if x['i'] is None and x['t']>e); y['t']=e
    tr+=[dict(t=a[0],i=a[1],k=a[2],off=a[3] if len(a)>3 else 0) for a in f.get('add',[])] # a fourth number: words into the verse, not a scored start
    return sorted(tr,key=lambda x:x['t'])

import os,json,glob,re,collections,math
W=lambda s:re.sub(r"[^a-z' ]",' ',s.lower().replace('’',"'")).replace("'",'').split()
songs=json.load(open(os.environ['FOLLOW_DATA']+'/songs.json'))
grams=lambda w:set(w)|set(zip(w,w[1:]))|set(zip(w,w[1:],w[2:]))
G=[grams([z for v in s['verses'] for z in W(v['text'])]) for s in songs]
df=collections.Counter(g for x in G for g in x); N=len(songs)
idf={g:math.log(N/c)*(1 if isinstance(g,str) else 1.5) for g,c in df.items()}
inv=collections.defaultdict(list)
for i,x in enumerate(G):
    for g in x: inv[g].append(i)
norm=[math.sqrt(100+sum(1 for g in x if isinstance(g,str))) for x in G]
def score(words):
    c=collections.Counter()
    for g in grams(words):
        if g in idf and idf[g]>1.5:
            for i in inv[g]: c[i]+=idf[g]
    return sorted(((v/norm[i]*10,i) for i,v in c.items()),reverse=True)[:5]
if __name__=='__main__':
    import sys
    for f in sys.argv[1:]:
        print('==',f)
        for l in open(f):
            d=json.loads(l); w=W(d['text'])
            if len(w)<5: continue
            r=score(w)
            if not r: continue
            a=r[0]; b=next((q for q in r[1:] if songs[q[1]]['title'].lower()[:12]!=songs[a[1]]['title'].lower()[:12]),(0,0))
            if a[0]>28 and a[0]>1.35*b[0]: print(f"{int(d['t']//60):3d}:{int(d['t']%60):02d} {a[0]:5.0f}/{b[0]:3.0f} {songs[a[1]]['title'][:38]:38s} | {d['text'][:110]}")

"""score.py <win> <out.tsv>... : heard text against the big model's words (mar only).
recall    = reference words wholly inside the window that were heard, in order
precision = heard words that match a reference word in the window (0.5 s slack at the edges)
Needs FOLLOW_DATA. Windows with fewer than 3 reference words are skipped for recall, and counted as
"quiet": words heard there are shown per window, since they are mostly invented."""
import glob, json, os, re, sys
W = lambda s: re.findall(r"[a-z']+", s.lower().replace('’', "'"))

def reference():
    files = sorted(glob.glob(os.environ['FOLLOW_DATA'] + '/out/mar.turbo.*.jsonl'), key=lambda f: int(f.split('.')[-2]))
    starts = [int(f.split('.')[-2]) for f in files]
    r = []
    for f, end in zip(files, starts[1:] + [1e9]):
        for l in open(f):
            r += [(s, e, q) for s, e, w, _ in json.loads(l)['w'] if s < end for q in W(w)]
    return sorted(r)

def lcs(a, b):
    p = [0] * (len(b) + 1)
    for x in a:
        c = [0]
        for j, y in enumerate(b): c.append(p[j] + 1 if x == y else max(p[j + 1], c[j]))
        p = c
    return p[-1]

def score(rows, ref, win):
    hit = n = ok = m = quiet = qw = 0; per = []
    for t, h in rows:
        inner = [w for s, e, w in ref if s >= t - win and e <= t]
        outer = [w for s, e, w in ref if e > t - win - .5 and s < t + .5]
        if len(inner) < 3: quiet += 1; qw += len(h); continue
        a = lcs(inner, h); hit += a; n += len(inner); ok += lcs(outer, h); m += len(h); per.append(a / len(inner))
    per.sort()
    return dict(windows=len(per), recall=hit / n, precision=ok / max(m, 1), good=sum(x >= .5 for x in per) / len(per),
                zero=sum(x == 0 for x in per) / len(per), quiet=quiet, quiet_words=qw / max(quiet, 1))

def load(f):
    return [(float(c[0]), W(c[5])) for c in (l.rstrip('\n').split('\t') for l in open(f))]

if __name__ == '__main__':
    ref = reference()
    for f in sys.argv[2:]:
        s = score(load(f), ref, float(sys.argv[1]))
        print(f"{os.path.basename(f):34} " + ' '.join(f"{k}={v:.2f}" if isinstance(v, float) else f"{k}={v}" for k, v in s.items()))

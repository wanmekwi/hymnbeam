"""Will a Mac build with Follow run on macOS 10.15 and on Intel Macs without AVX2? What can be told without such a Mac.
  python3 tests/follow-macos-check.py <target triple> [target folder]     after a release build for it, on a Mac
  python3 tests/follow-macos-check.py --cpu <libggml-cpu.a>               only which CPU instructions it uses, on any system"""
import glob,os,re,subprocess,sys,tempfile

def out(*cmd): return subprocess.run(cmd,check=True,capture_output=True,text=True,errors='replace').stdout
FAILED=[]
def say(ok,what,seen=()):
    print(('ok      ' if ok else 'FAILED  ')+what)
    for x in list(seen)[:20]: print('          '+x)
    if not ok: FAILED.append(what)

# ---- CPU instructions, by their names in a disassembly ----
FMA=re.compile(r'^vfn?m(add|sub)')
BMI2=re.compile(r'^(shlx|shrx|sarx|rorx|pdep|pext|mulx|bzhi)[lq]?$')
AVX512=re.compile(r'%zmm|%k[1-7]\b')
# With 256-bit registers AVX has only floating point; whole numbers came with AVX2.
AVX2=re.compile(r'^(vp(?!ermil|test|erm2f128)\w+|vextracti128|vinserti128|vbroadcasti128|vmovntdqa|vmpsadbw)$')
# The one part for AVX2 and FMA, entered only where the processor has both (src-tauri/src/follow/sgemm-avx2.cpp).
NEWER='sgemm-avx2.cpp.o'
def cpu(lib):
    """for the library without that part, and for that part: (how many of each kind, which)"""
    n=[dict(avx=0,f16c=0,avx2=0,fma=0,bmi2=0,avx512=0) for _ in range(2)]; seen=[set(),set()]; k=0
    for l in subprocess.Popen(['objdump','-d','--no-show-raw-insn',lib],stdout=subprocess.PIPE,text=True,errors='replace').stdout:
        if 'file format' in l: k=int(NEWER in l); continue
        m=re.match(r'\s*[0-9a-f]+:\s+(\w+)\s*(.*)',l)
        if not m: continue
        op,args=m.groups(); new=[]
        if '%ymm' in args: n[k]['avx']+=1
        if op in ('vcvtph2ps','vcvtps2ph'): n[k]['f16c']+=1
        if AVX2.match(op) and '%ymm' in args: new.append('avx2')
        if FMA.match(op): new.append('fma')
        if BMI2.match(op): new.append('bmi2')
        if AVX512.search(args): new.append('avx512')
        for x in new: n[k][x]+=1; seen[k].add(f'{x}: {op}')
    return n,[sorted(s) for s in seen]
def functions(lib):
    """what that part offers to the linker"""
    names=[]; here=False
    for l in out('nm','-g',lib).splitlines():
        if l.endswith(':'): here=NEWER in l
        elif here and l.split() and l.split()[-2] not in 'Uw': names.append(l.split()[-1].lstrip('_'))
    return names
def check_cpu(lib):
    (old,new),(seen,seen2)=cpu(lib); say_n=lambda n: print('        '+', '.join(f'{k} {v}' for k,v in n.items()),'instructions')
    say_n(old)
    say(old['avx']>100 and old['f16c']>0,'whisper.cpp uses AVX and F16C')
    say(not seen,'and nothing newer (AVX2, FMA, BMI2, AVX-512)',seen)
    say_n(new)
    say(new['avx2']>100 and new['fma']>100,f'but for {NEWER}, which uses AVX2 and FMA')
    say(not [s for s in seen2 if s.startswith(('bmi2','avx512'))],'and nothing newer than those',seen2)
    # Any other could be taken by the linker for its AVX twin.
    f=functions(lib); say(f==['hymnbeam_sgemm_avx2'],'and offers one function, which the app calls only where it may',f)

# ---- What the system must have ----
# C functions of the frameworks we use, asked of the compiler: is this one in macOS 10.15?
HEADERS=['Accelerate/Accelerate.h','AudioToolbox/AudioToolbox.h','AudioUnit/AudioUnit.h','CoreAudio/CoreAudio.h','CoreAudio/AudioHardwareTapping.h',
         'AppKit/AppKit.h','ApplicationServices/ApplicationServices.h','Carbon/Carbon.h','CoreFoundation/CoreFoundation.h','Security/Security.h',
         'SystemConfiguration/SystemConfiguration.h','WebKit/WebKit.h','dispatch/dispatch.h','mach/mach.h','os/lock.h','pthread.h','stdio.h','stdlib.h',
         'string.h','unistd.h','fcntl.h','time.h','math.h','sys/stat.h','sys/socket.h','sys/random.h','sys/clonefile.h','copyfile.h','spawn.h','dlfcn.h']
def ask(symbols,arch,oldest):
    """(what the compiler said, which symbols it could not make sense of)"""
    lines='\n'.join([f'#if __has_include(<{h}>)\n#import <{h}>\n#endif' for h in HEADERS]+['void ask(void) {']).split('\n')
    with tempfile.TemporaryDirectory() as d:
        with open(d+'/ask.m','w') as f: f.write('\n'.join(lines+[f'  (void)&{s};' for s in symbols]+['}']))
        r=subprocess.run(['xcrun','clang','-fsyntax-only','-ferror-limit=0','-Wunguarded-availability','-target',f'{arch}-apple-macos{oldest}',d+'/ask.m'],
                         capture_output=True,text=True).stderr
    bad={int(n)-len(lines)-1 for n in re.findall(r'ask\.m:(\d+):\d+: (?:fatal )?error: ',r)}
    return r,{symbols[i] for i in bad if 0<=i<len(symbols)}
def too_new(symbols,arch,oldest):
    # Until there is nothing it does not know: an error can keep the compiler from saying more.
    unknown=set()
    for _ in range(5):
        said,bad=ask([s for s in symbols if s not in unknown],arch,oldest)
        if not bad: break
        unknown|=bad
    ok='error: ' not in said
    if not ok: print(said[:3000])
    say(ok,'the compiler could be asked')
    return dict(re.findall(r"'(\w+)' is only available on (macOS [\d.]+)",said)),unknown
def version(v): return tuple(int(x) for x in v.split('.'))
def built_for(f):
    """the oldest macOS each part says it is for"""
    return set(re.findall(r'^\s*minos ([\d.]+)',out('otool','-l',f),re.M))|set(re.findall(r'LC_VERSION_MIN_MACOSX\n\s*cmdsize \d+\n\s*version ([\d.]+)',out('otool','-l',f)))

def main(triple,target):
    arch='x86_64' if triple.startswith('x86_64') else 'arm64'; oldest='10.15' if arch=='x86_64' else '11.0'
    base=f'{target}/{triple}/release'; app=f'{base}/hymnbeam'
    libs=sorted({os.path.realpath(p) for p in glob.glob(f'{base}/build/**/out/lib*/*.a',recursive=True) if '/whisper-rs-sys' in p})
    cpus=[p for p in libs if p.endswith('/libggml-cpu.a')]
    say(os.path.exists(app) and len(cpus)==1,f'{triple}: one app and one whisper.cpp',[app]+libs)
    if FAILED: return
    for f in [app]+libs:
        v=built_for(f); say(bool(v) and all(version(x)<=version(oldest) for x in v),f'{os.path.basename(f)} is built for macOS {oldest}',sorted(v))
    for f in [app]+libs:
        s=[x for x in out('nm','-u',f).split() if 'NEWLAPACK' in x]; say(not s,f'{os.path.basename(f)} needs no $NEWLAPACK function',s)
    if arch=='x86_64': check_cpu(cpus[0])
    # "(undefined) [weak] external _name (from CoreAudio)"
    needs=[(m[2],bool(m[1]),m[3]) for m in re.finditer(r'\(undefined[^)]*\) (weak )?external (\S+) \(from ([^)]+)\)',out('nm','-m',app))]
    strong=sorted({n[1:] for n,weak,_ in needs if not weak and re.fullmatch(r'_[A-Za-z]\w*',n) and not n.startswith('__Z')})
    new,unknown=too_new(strong,arch,oldest)
    say(bool(strong) and not new,f'every function the app must find is in macOS {oldest} ({len(strong)-len(unknown)} asked after, {len(unknown)} not known to the headers)',
        [f'{s}: {v}' for s,v in sorted(new.items())])
    print('        not known: '+' '.join(sorted(unknown)))
    print('        may be missing (weak): '+' '.join(sorted(n for n,weak,_ in needs if weak)))
    print(out('otool','-L',app))

if __name__=='__main__':
    if sys.argv[1]=='--cpu': check_cpu(sys.argv[2])
    else: main(sys.argv[1],sys.argv[2] if len(sys.argv)>2 else 'src-tauri/target')
    if FAILED: sys.exit(f'{len(FAILED)} failed')

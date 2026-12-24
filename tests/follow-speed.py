"""How long the app's own listener takes for a pass, and how much memory, on this computer. Follow needs one a second.
  python3 tests/follow-speed.py <folder for downloads>
Fetches the two models and a sound that is free to use, checks them, builds the test in release mode and runs it."""
import hashlib,json,os,platform,re,subprocess,sys,threading
ROOT=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# FUTO's fine-tuned Whisper models (Apache-2.0), as linked from https://github.com/futo-org/whisper-acft at
# f0700d0f868083d2c2b8735b54d02fc82852e688. Those links carry no version, so the checksum is what pins them.
FUTO='https://voiceinput.futo.org/VoiceInput/'
FILES={
 'tiny':(FUTO+'tiny_en_acft_q8_0.bin','4b5480aa1b14a7efc5b578ef176510970a898049671c3cd237285b3e3f6bfbfc'),
 'base':(FUTO+'base_en_acft_q8_0.bin','e9b4b7b81b8a28769e8aa9962aa39bb9f21b622cf6a63982e93f065ed5caf1c8'),
 # 11 s of John F. Kennedy's inaugural address (public domain), from whisper.cpp v1.8.3.
 'sound':('https://raw.githubusercontent.com/ggml-org/whisper.cpp/2eeeba56e9edd762b4b38467bab96c2517163158/samples/jfk.wav',
          '59dfb9a4acb36fe2a2affc14bacbee2920ff435cb13cc314a08c13f66ba7860e'),
}
def fetch(name,folder):
    url,want=FILES[name]; p=os.path.join(folder,url.rsplit('/',1)[1])
    if not os.path.exists(p): subprocess.run(['curl','-fsSL','--retry','3','-o',p,url],check=True)
    with open(p,'rb') as f: got=hashlib.sha256(f.read()).hexdigest()
    if got!=want: os.remove(p); sys.exit(f'{url}: not the file that was tested\n  {got}, not\n  {want}')
    return os.path.abspath(p)

def cpu():
    try:
        if sys.platform=='darwin': return subprocess.run(['sysctl','-n','machdep.cpu.brand_string'],capture_output=True,text=True).stdout.strip()
        if sys.platform=='win32':
            import winreg
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,r'HARDWARE\DESCRIPTION\System\CentralProcessor\0') as k: return winreg.QueryValueEx(k,'ProcessorNameString')[0].strip()
        return re.search(r'model name\s*: (.*)',open('/proc/cpuinfo').read())[1]
    except Exception as e: return f'unknown ({e})'

def two_cores():
    """This process and those it starts. macOS has no such setting."""
    if sys.platform=='win32':
        import ctypes; k=ctypes.WinDLL('kernel32',use_last_error=True)
        k.GetCurrentProcess.restype=ctypes.c_void_p; k.SetProcessAffinityMask.argtypes=[ctypes.c_void_p,ctypes.c_size_t]
        return bool(k.SetProcessAffinityMask(k.GetCurrentProcess(),3))
    if hasattr(os,'sched_setaffinity'): os.sched_setaffinity(0,sorted(os.sched_getaffinity(0))[:2]); return True
    return False

def run(exe,env):
    """(what it printed, the most memory it had, in MB)"""
    p=subprocess.Popen([exe,'--ignored','--nocapture','--exact','follow::listener::tests::how_long_a_pass_takes_here'],env={**os.environ,**env},stdout=subprocess.PIPE,text=True)
    late=threading.Timer(900,p.kill); late.start(); text=p.stdout.read(); late.cancel()
    if sys.platform=='win32':
        import ctypes; from ctypes import wintypes as w
        code=p.wait()
        class Counters(ctypes.Structure): _fields_=[('cb',w.DWORD),('faults',w.DWORD)]+[(n,ctypes.c_size_t) for n in ('peak','now','a','b','c','d','pagefile','peakpagefile')]
        c=Counters(); c.cb=ctypes.sizeof(c); f=ctypes.WinDLL('psapi').GetProcessMemoryInfo; f.argtypes=[w.HANDLE,ctypes.c_void_p,w.DWORD]
        peak=c.peak if f(int(p._handle),ctypes.byref(c),c.cb) else 0
    else:
        _,status,use=os.wait4(p.pid,0); code=p.returncode=os.waitstatus_to_exitcode(status); peak=use.ru_maxrss*(1 if sys.platform=='darwin' else 1024)
    if code: sys.exit(f'the test failed ({code})\n{text}')
    return text,peak/1e6

def main(folder):
    os.makedirs(folder,exist_ok=True); files={n:fetch(n,folder) for n in FILES}
    # From src-tauri, for its .cargo/config.toml.
    b=subprocess.run(['cargo','test','--release','--locked','--features','follow','--no-run','--message-format=json'],cwd=ROOT+'/src-tauri',check=True,stdout=subprocess.PIPE,text=True,encoding='utf-8')
    exe=[d['executable'] for d in map(json.loads,filter(lambda l:l.startswith('{'),b.stdout.splitlines())) if d.get('executable') and d.get('profile',{}).get('test')][-1]
    cores=os.cpu_count(); held=os.environ.get('FOLLOW_ALL_CORES')!='1' and two_cores()
    print(f'\n{platform.platform()}, {platform.machine()}\n{cpu()}, {cores} cores'+(', held to two of them' if held else ', all of them free to use'))
    rows=[]
    for model in ('tiny','base'):
        text,peak=run(exe,dict(FOLLOW_MODEL=files[model],FOLLOW_SOUND=files['sound']))
        for t,k,n,med,p95,most,words in re.findall(r'PASS threads=(\d) kernels="(.*?)" passes=(\d+) median=(\d+) p95=(\d+) most=(\d+) words=([\d.]+)',text): rows.append((model,k,t,med,p95,most,n,words,f'{peak:.0f}'))
    if len(rows) not in (4,8): sys.exit('the test printed no times')
    head=('Model','Processor features','Threads','Median, ms','p95, ms','Slowest, ms','Passes','Words a pass','Peak memory, MB')
    table='\n'.join('| '+' | '.join(r)+' |' for r in [head,('---',)*len(head),*rows])
    note=f'{cpu()}, {cores} cores{", held to two" if held else ", not held to two"}. The app uses AVX2 where the processor has it; AVX is what an older one would do, on this computer. It moves to less work when the usual pass takes over 800 ms.\n\n**A rented server is not an old laptop.** It says that the engine works here and roughly what it costs, not how it does on the slow computers it must also run on.'
    print(table+'\n\n'+note)
    if os.environ.get('GITHUB_STEP_SUMMARY'):
        with open(os.environ['GITHUB_STEP_SUMMARY'],'a',encoding='utf-8') as f: f.write(f'### A pass of the listener, {platform.system()} {platform.machine()}\n\n{table}\n\n{note}\n')
main(sys.argv[1])

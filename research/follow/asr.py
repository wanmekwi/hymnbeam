# windowed ASR: every HOP s decode the last WIN s, as a live follower would
import os,sys,wave,json,time,numpy as np
from faster_whisper import WhisperModel
svc,model,win,hop,thr=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4]),int(sys.argv[5])
a0=float(sys.argv[6]) if len(sys.argv)>6 else 0; a1=float(sys.argv[7]) if len(sys.argv)>7 else 1e9
w=wave.open(os.environ['FOLLOW_DATA']+f'/wav/{svc}.wav');x=np.frombuffer(w.readframes(w.getnframes()),np.int16).astype('float32')/32768
m=WhisperModel(model,device='cpu',compute_type='int8',cpu_threads=thr)
tag=f"{svc}.{model.split('/')[-1]}.w{win:g}h{hop:g}"+(f".{a0:g}" if a0 else '')
f=open(os.environ['FOLLOW_DATA']+f'/out/{tag}.jsonl','w'); t=a0+win
while t<=min(a1,len(x)/16000):
    s=time.time(); seg=x[int((t-win)*16000):int(t*16000)]
    g=seg/(np.abs(seg).max()+1e-6)*.9
    r,_=m.transcribe(g,beam_size=1,language='en',without_timestamps=True,condition_on_previous_text=False,temperature=0,max_new_tokens=int(win*7)+10)
    r=list(r); f.write(json.dumps(dict(t=t,text=' '.join(q.text.strip() for q in r),lp=r[0].avg_logprob if r else None,ns=r[0].no_speech_prob if r else None,rms=float(np.sqrt((seg**2).mean())),dt=time.time()-s))+'\n'); f.flush(); t+=hop

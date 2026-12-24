import os,sys,json,wave,numpy as np
from faster_whisper import WhisperModel
svc,a,b,thr=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4])
w=wave.open(os.environ['FOLLOW_DATA']+f'/wav/{svc}.wav');x=np.frombuffer(w.readframes(w.getnframes()),np.int16).astype('float32')/32768
m=WhisperModel('deepdml/faster-whisper-large-v3-turbo-ct2',device='cpu',compute_type='int8',cpu_threads=thr)
f=open(os.environ['FOLLOW_DATA']+f'/out/{svc}.turbo.{a}.jsonl','w')
r,_=m.transcribe(x[a*16000:b*16000]*2,language='en',beam_size=5,word_timestamps=True,condition_on_previous_text=False,vad_filter=False)
for s in r:
    f.write(json.dumps(dict(s=a+s.start,e=a+s.end,text=s.text,lp=s.avg_logprob,w=[(round(a+q.start,2),round(a+q.end,2),q.word.strip(),round(q.probability,2)) for q in s.words]))+'\n');f.flush()

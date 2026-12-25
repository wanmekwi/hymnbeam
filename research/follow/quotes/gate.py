"""gate.py SVC MODEL: the app's own singing gate over the live rows (reads only that service's rows and sound), kept in gate.SVC.MODEL.json"""
import sys,os,json; svc,m=sys.argv[1:3]; assert svc in('mar','aug')
S=os.environ['QUOTE_DATA']+'/'; os.environ['FOLLOW_DATA']=S+f'full/d.{m}'; sys.dont_write_bytecode=True; sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import drive
R=[json.loads(l) for l in open(S+f'full/d.{m}/out/{svc}.base.en.w6h1.all.jsonl')]; drive.gate(R,svc)
json.dump({d['t']:d['sing'] for d in R},open(S+f'quote/gate.{svc}.{m}.json','w')); print(svc,m,len(R),sum(d['sing'] for d in R))

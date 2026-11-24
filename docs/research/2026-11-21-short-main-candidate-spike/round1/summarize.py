from pathlib import Path
import hashlib,json,difflib,re
root=Path(__file__).parent
hashes=lambda base:{str(p.relative_to(base)):hashlib.sha256(p.read_bytes()).hexdigest() for p in base.rglob('*') if p.is_file() and 'target' not in p.parts and '.git' not in p.parts}
a=hashes(root/'baseline');b=hashes(root/'src')
repo=hashes(Path('/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src'))
old=Path('/private/tmp/concat-time-spike.zPaWUS');expected=json.loads((old/'final-hashes.json').read_text())
(root/'preservation.json').write_text(json.dumps({'repository_src_matches_captured_baseline':repo==a,'repository_differences':[p for p in sorted(repo.keys()|a.keys()) if repo.get(p)!=a.get(p)],'prior_spike_saved_final_hashes_match':all(hashlib.sha256((old/p).read_bytes()).hexdigest()==h for p,h in expected.items()),'prior_spike_checked_paths':list(expected)},indent=2))
changes=[p for p in sorted(a.keys()|b.keys()) if a.get(p)!=b.get(p)]
diff=[]
for p in changes:
 before=(root/'baseline'/p).read_text().splitlines(True) if p in a else [];after=(root/'src'/p).read_text().splitlines(True) if p in b else []
 diff.extend(difflib.unified_diff(before,after,fromfile='baseline/'+p,tofile='src/'+p))
(root/'scratch.diff').write_text(''.join(diff))
(root/'final-hashes.json').write_text(json.dumps({'src':b,'artifacts':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file() and p.name not in ['final-hashes.json','results.json']}},indent=2))
results={'source':'current repository src copied before scratch changes','modified_scratch_source_paths':changes,'attempts':{},'candidate_policy_ready':False,'blocker':'Text duplicate AddTextClip+MatchClip inflates marked short duration to ordinary 1/60 floor','unexecuted':['native export/render/mux','app save workflow','genuine Module kind/clock DAG','Video/Layer duplicate sequences','trim/split/curve/freeze/paste/redaction paths']}
for attempt in sorted((root/'logs').iterdir()):
 results['attempts'][attempt.name]={}
 for name in ['project','core']:
  p=attempt/(name+'.stdout')
  if not p.exists() or not (attempt/(name+'.exit')).exists():
   results['attempts'][attempt.name][name]={'incomplete':True};continue
  text=p.read_text();results['attempts'][attempt.name][name]={'exit':int((attempt/(name+'.exit')).read_text()),'summaries':re.findall(r'test result:.*',text),'observations':[line for line in text.splitlines() if 'OBS ' in line]}
(root/'results.json').write_text(json.dumps(results,indent=2))

from pathlib import Path
import hashlib,json,difflib,re
root=Path(__file__).parent
hashes=lambda base:{str(p.relative_to(base)):hashlib.sha256(p.read_bytes()).hexdigest() for p in base.rglob('*') if p.is_file() and 'target' not in p.parts and '.git' not in p.parts}
a=hashes(root/'baseline');b=hashes(root/'src')
repo=hashes(Path('/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src'))
old=Path('/private/tmp/concat-time-spike.zPaWUS');expected=json.loads((old/'final-hashes.json').read_text())
round1=root/'round1-preserved';round1_expected=json.loads((round1/'final-hashes.json').read_text())
round1_ok=hashes(round1/'src')==round1_expected['src'] and all(hashlib.sha256((round1/p).read_bytes()).hexdigest()==h for p,h in round1_expected['artifacts'].items())
(root/'preservation.json').write_text(json.dumps({'round1_preserved_saved_hashes_match':round1_ok,'repository_src_matches_captured_baseline':repo==a,'repository_differences':[p for p in sorted(repo.keys()|a.keys()) if repo.get(p)!=a.get(p)],'prior_spike_saved_final_hashes_match':all(hashlib.sha256((old/p).read_bytes()).hexdigest()==h for p,h in expected.items()),'prior_spike_checked_paths':list(expected)},indent=2))
changes=[p for p in sorted(a.keys()|b.keys()) if a.get(p)!=b.get(p)]
diff=[]
for p in changes:
 before=(root/'baseline'/p).read_text().splitlines(True) if p in a else [];after=(root/'src'/p).read_text().splitlines(True) if p in b else []
 diff.extend(difflib.unified_diff(before,after,fromfile='baseline/'+p,tofile='src/'+p))
(root/'scratch.diff').write_text(''.join(diff))
prior=root/'round1-preserved';round2diff=[]
for p in sorted(hashes(prior/'src').keys()|b.keys()):
 oldp=prior/'src'/p;newp=root/'src'/p
 if oldp.exists() and newp.exists() and oldp.read_bytes()==newp.read_bytes(): continue
 before=oldp.read_text().splitlines(True) if oldp.exists() else [];after=newp.read_text().splitlines(True) if newp.exists() else []
 round2diff.extend(difflib.unified_diff(before,after,fromfile='round1/src/'+p,tofile='round2/src/'+p))
for name in ['project_tests.rs','round2_tests.rs','run.sh','summarize.py','report-round2.md']:
 oldp=prior/name;newp=root/name
 before=oldp.read_text().splitlines(True) if oldp.exists() else [];after=newp.read_text().splitlines(True) if newp.exists() else []
 round2diff.extend(difflib.unified_diff(before,after,fromfile='round1/'+name,tofile='round2/'+name))
(root/'round2-incremental.diff').write_text(''.join(round2diff))
(root/'final-hashes.json').write_text(json.dumps({'src':b,'artifacts':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file() and p.name not in ['final-hashes.json','results.json']}},indent=2))
results={'round':2,'routing_seam':'test-only PrototypeDuplicateShort Command through actual Editor; Studio not wired','source':'current repository src copied before scratch changes','modified_scratch_source_paths':changes,'attempts':{},'candidate_policy_ready':False,'blocker':'Unchanged Studio AddTextClip+MatchClip still inflates short Text; specialized test-only routing seam does not wire real UI','unexecuted':['native export/render/mux','app save workflow','genuine Module kind/clock DAG','actual Studio Video/Layer duplicate sequences','trim/split/curve/freeze/paste/redaction paths']}
for attempt in sorted((root/'logs').iterdir()):
 results['attempts'][attempt.name]={}
 for name in ['project','core']:
  p=attempt/(name+'.stdout')
  if not p.exists() or not (attempt/(name+'.exit')).exists():
   results['attempts'][attempt.name][name]={'incomplete':True};continue
  text=p.read_text();results['attempts'][attempt.name][name]={'exit':int((attempt/(name+'.exit')).read_text()),'summaries':re.findall(r'test result:.*',text),'observations':[line for line in text.splitlines() if 'OBS ' in line]}
(root/'results.json').write_text(json.dumps(results,indent=2))

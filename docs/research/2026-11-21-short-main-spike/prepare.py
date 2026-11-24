from pathlib import Path
import shutil, hashlib, json
repo=Path('/Users/slc_javi/My Projects/app_develop/repo-study/Concat')
out=Path(__file__).parent
shutil.copytree(repo/'src',out/'src',ignore=shutil.ignore_patterns('target','.git'))
files={str(p.relative_to(out/'src')):hashlib.sha256(p.read_bytes()).hexdigest() for p in (out/'src').rglob('*') if p.is_file()}
(out/'provenance.json').write_text(json.dumps({'source':str(repo/'src'),'copy':'current working tree, including dirty/untracked; excludes target and .git','sha256':files},indent=2))
def extract(path,name):
 s=(out/'src'/path).read_text(); start=s.index('fn '+name+'('); start=s.rfind('\n',0,start)+1; opening=s.index('{',start); depth=1; end=opening+1
 while depth:
  depth+=(s[end]=='{')-(s[end]=='}'); end+=1
 text=s[start:end]; (out/(name+'.source.rs')).write_text(text+'\n'); return text
extent=extract('crates/concat-export/src/lib.rs','timeline_extent')
q=extract('crates/concat-export/src/resolve.rs','quantise'); qa=extract('crates/concat-export/src/resolve.rs','quantise_at')
(out/'extraction.json').write_text(json.dumps({name:hashlib.sha256((out/(name+'.source.rs')).read_bytes()).hexdigest() for name in ['timeline_extent','quantise','quantise_at']},indent=2))
# Put exact extracted export functions into core's test module: no export/native dependencies.
core=out/'src/crates/concat-core/src/lib.rs'
with core.open('a') as f:
 f.write('\n#[cfg(test)] mod spike_extent { use super::*; struct ExportClip { start:f64, duration:f64 }\n'+extent+'\n'+q+'\n'+qa+'\n'+(out/'extent_tests.rs').read_text()+'\n}\n')
p=out/'src/crates/concat-project/src/commands/linked_retime.rs'
with p.open('a') as f: f.write('\n'+(out/'project_tests.rs').read_text())

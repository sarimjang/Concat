from pathlib import Path
import hashlib,json
out=Path(__file__).parent
sources={}
def extract(path,name):
 s=(out/'baseline'/path).read_text();start=s.index('fn '+name+'(');start=s.rfind('\n',0,start)+1;opening=s.index('{',start);depth=1;end=opening+1
 while depth:
  depth+=(s[end]=='{')-(s[end]=='}');end+=1
 text=s[start:end];(out/(name+'.source.rs')).write_text(text+'\n');sources[name]={'path':path,'sha256':hashlib.sha256((text+'\n').encode()).hexdigest()};return text
parts=[extract('crates/concat-export/src/lib.rs','timeline_extent'),extract('crates/concat-export/src/resolve.rs','quantise'),extract('crates/concat-export/src/resolve.rs','quantise_at')]
(out/'core_harness.rs').write_text('use super::*; struct ExportClip { start:f64, duration:f64 }\n'+'\n'.join(parts)+'\ninclude!("/private/tmp/concat-candidate-spike.2z85kp/extent_tests.rs");\n')
legacy=extract('crates/concat-project/src/doc.rs','migrate')
(out/'legacy_harness.rs').write_text('use super::*;\n'+legacy+'\n#[test] fn candidate_legacy_gate(){ assert!(migrate(&serde_json::json!({"version":3,"prototypeRequires":"short-carry-v1"})).is_none()); println!("OBS unchanged legacy migrate rejects v3 before migrations"); }\n')
(out/'extraction.json').write_text(json.dumps(sources,indent=2))

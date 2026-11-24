from pathlib import Path
import json,hashlib,re
r=Path(__file__).parent
results={'runner':f'bash {r}/run.sh','cwd':str(r/'src'),'scope':'scratch tests; actual project funcs; exact source-extracted extent harness with actual core; no rendering','runs':{}}
for name,package in [('project','concat-project'),('core','concat-core')]:
 s=(r/f'logs/{name}.stdout').read_text()
 results['runs'][name]={'command':f'nice -n19 cargo test --offline --locked -j4 -p {package} spike_ -- --test-threads=1 --nocapture','exit':int((r/f'logs/{name}.exit').read_text()),'summary':re.findall(r'test result:.*',s),'observations':[line[line.index('OBS '):] for line in s.splitlines() if 'OBS ' in line]}
results['initial_failure']='logs/attempt1/project.stdout: missing media Video fixture dropped at document reopen; exit101; corrected metadata-only fixture, no product changes'
(r/'results.json').write_text(json.dumps(results,indent=2))
paths=['project_tests.rs','extent_tests.rs','run.sh','prepare.py','refresh_tests.py','summarize.py','src/crates/concat-project/src/commands/linked_retime.rs','src/crates/concat-core/src/lib.rs','src/Cargo.lock']
(r/'final-hashes.json').write_text(json.dumps({p:hashlib.sha256((r/p).read_bytes()).hexdigest() for p in paths},indent=2))

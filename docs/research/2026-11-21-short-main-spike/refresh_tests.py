from pathlib import Path
import shutil
r=Path(__file__).parent
if not (r/'logs/attempt1').exists():
 (r/'logs/attempt1').mkdir()
 for p in (r/'logs').glob('*.*'): shutil.copy2(p,r/'logs/attempt1'/p.name)
p=r/'src/crates/concat-project/src/commands/linked_retime.rs'
s=p.read_text().split('\n#[cfg(test)] mod spike_project {')[0]
p.write_text(s+'\n'+(r/'project_tests.rs').read_text())

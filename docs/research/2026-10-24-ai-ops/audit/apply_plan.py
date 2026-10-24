"""Apply step-0 bd-plan.json (reviewed twice). Conditional dep removals are skipped until their decision lands."""
import json
import subprocess
import sys

REPO = "/Users/slc_javi/My Projects/app_develop/repo-study/Concat"
PLAN = "/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad/audit/bd-plan.json"
DRY = "--dry" in sys.argv
with open(PLAN) as f:
    p = json.load(f)
log = []


def bd(*a):
    log.append("bd " + " ".join(a[:4]))
    if DRY:
        return "DRY"
    r = subprocess.run(["bd", *a], cwd=REPO, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"FAILED bd {' '.join(a[:5])}\n{r.stderr}")
    return r.stdout.strip()


# 1. unconditional dependency removals first (plan's stated order)
skipped = []
for d in p["remove_deps"]:
    if d.get("condition"):
        skipped.append(f"{d['id']} -> {d['on']} (waits for: {d['condition']})")
        continue
    bd("dep", "remove", d["id"], d["on"])

# 2. updates
for u in p["updates"]:
    args = ["update", u["id"]]
    for lab in u.get("add_labels") or []:
        args += ["--add-label", lab]
    for lab in u.get("remove_labels") or []:
        args += ["--remove-label", lab]
    note = u.get("append_notes")
    if note:
        args += ["--append-notes", "[step0 BOUNDARIES 2026-10-24] " + note]
    if len(args) > 2:
        bd(*args)
    for d in u.get("new_deps") or []:
        bd("dep", "add", u["id"], d["on"], "-t", d.get("type", "blocks"))

# 3. new tasks
for t in p["new_tasks"]:
    nid = bd("create", t["title"], "-t", t["type"], "--parent", t["parent"], "-d", t["description"], "--silent").splitlines()[-1]
    for d in t.get("deps") or []:
        typ = d.get("type", "blocks")
        if d.get("direction") == "this_blocks":
            bd("dep", "add", d["on"], nid, "-t", typ)
        else:
            bd("dep", "add", nid, d["on"], "-t", typ)
    print("new", nid, t["title"][:60])

print("commands", len(log))
print("skipped conditional:", skipped)

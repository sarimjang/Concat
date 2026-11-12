#!/usr/bin/env python3
"""Move `crate/src/file.rs:LINE` citations from one commit to another.

Citations in docs/spectra are pinned to a commit. After syncing with
upstream, this maps every cited line through `git diff -U0 OLD NEW` and
rewrites it in place. A cited line that falls inside a changed hunk keeps
its mapped number but is reported as CHANGED: the code it pointed at was
edited, so a person must re-read it. A cited range is CHANGED too when any
line inside it was edited or a line was inserted between its ends. Run
from the repo root.

    python3 docs/spectra/tools/reanchor.py OLD NEW [--write] [files...]

Without --write it only reports. Files default to docs/spectra/**/*.md.

Every citation is assumed to be written against OLD. On a change branch,
do not pass the change's own delta specs: they are already written against
HEAD, so mapping them would shift them a second time. Pass only the main
specs and BOUNDARIES.md.

Partial paths such as `commands/mod.rs:431` resolve to the one tracked file
under src/crates ending with that path. A partial path that matches no file
or several files, like an external crate's `src/unit.rs:212`, is reported
as unresolved. A file missing from OLD is reported as a new file and its
citations are left as is.
"""

import argparse
import glob
import re
import subprocess
import sys

CRATES = "src/crates/"
# `concat-x/src/a.rs:12`, `:12-30`, and continuations `、:40`, `, :40-41`.
REF = re.compile(
    r"(?P<path>(?:src/crates/)?concat[\w-]*/(?:src|ui|tests|cards)/[\w/.-]+\.(?:rs|slint|toml|json)"
    r"|(?<![/\w.-])(?:[\w.-]+/)+[\w.-]+\.(?:rs|slint|toml|json)"
    r"|(?<![/\w.-])[a-z_]+\.(?:rs|slint))"
    r"(?P<lines>(?::\d+(?:-\d+)?)(?:(?:[、,，]\s*|\s+vs\s+):\d+(?:-\d+)?)*)"
)
LINE = re.compile(r":(\d+)(?:-(\d+))?")
# Bare file names whose base name is not unique in src/crates.
BARE_OVERRIDES = {"store.rs": "concat-vision/src/store.rs"}


def git(*args):
    return subprocess.run(
        ["git", *args], capture_output=True, text=True, check=True
    ).stdout


class FileMap:
    """Old line -> (new line, changed?) for one file between two commits."""

    def __init__(self, old, new, path):
        self.path = path
        self.hunks = []  # (old_start, old_len, new_start, new_len)
        self.gone = False
        self.new = (
            subprocess.run(
                ["git", "cat-file", "-e", f"{old}:{path}"],
                stderr=subprocess.DEVNULL,
                check=False,
            ).returncode
            != 0
        )
        try:
            # -w: re-indenting a block (e.g. wrapping it in a loop) is not a change
            # to the code a citation points at.
            out = git("diff", "-w", "-U0", "--no-color", old, new, "--", path)
        except subprocess.CalledProcessError:
            out = ""
        if "\ndeleted file mode" in out or out.startswith("deleted file mode"):
            self.gone = True
        for m in re.finditer(
            r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", out, re.MULTILINE
        ):
            os_, ol, ns, nl = m.groups()
            self.hunks.append((int(os_), int(ol or 1), int(ns), int(nl or 1)))

    def map(self, line):
        shift = 0
        for os_, ol, ns, nl in self.hunks:
            if ol == 0:  # pure insertion after line os_
                if line > os_:
                    shift += nl
                continue
            if line < os_:
                break
            if line < os_ + ol:  # inside an edited or deleted block
                # Keep the line's offset within the block; flagged for a re-read.
                return max(ns + min(line - os_, max(nl - 1, 0)), 1), True
            shift += nl - ol
        return line + shift, False

    def touches(self, start, end):
        """Whether any hunk edits old lines start..end or inserts between them:
        a range whose ends survive can still have its middle rewritten."""
        for os_, ol, _ns, _nl in self.hunks:
            if ol == 0:  # pure insertion after line os_
                if start <= os_ < end:
                    return True
            elif os_ <= end and os_ + ol - 1 >= start:
                return True
        return False


def main():
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("old")
    ap.add_argument("new")
    ap.add_argument("--write", action="store_true")
    ap.add_argument("files", nargs="*")
    a = ap.parse_args()
    files = a.files or sorted(glob.glob("docs/spectra/**/*.md", recursive=True))
    maps = {}
    changed_report = []
    unresolved = []
    new_files = set()
    moved = 0

    tracked = git("ls-files", CRATES).split()
    by_name = {}
    for t in tracked:
        by_name.setdefault(t.rsplit("/", 1)[-1], []).append(t)

    def resolve(path):
        if "/" in path and path.startswith((CRATES, "concat")):
            return path if path.startswith(CRATES) else CRATES + path
        if "/" in path:
            hits = [t for t in tracked if t.endswith("/" + path)]
            return hits[0] if len(hits) == 1 else None
        if path in BARE_OVERRIDES:
            return CRATES + BARE_OVERRIDES[path]
        hits = by_name.get(path, [])
        return hits[0] if len(hits) == 1 else None

    def fmap(path):
        full = resolve(path)
        if full is None:
            unresolved.append(path)
            return None
        if full not in maps:
            maps[full] = FileMap(a.old, a.new, full)
        return maps[full]

    for f in files:
        with open(f, encoding="utf-8") as fh:
            text = fh.read()

        def fix(m, f=f):
            fm = fmap(m.group("path"))
            if fm is None:
                return m.group(0)
            if fm.new:
                new_files.add(fm.path)
                return m.group(0)

            def one(lm):
                nonlocal moved
                s = int(lm.group(1))
                e = int(lm.group(2)) if lm.group(2) else None
                ns, cs = fm.map(s)
                ne, ce = fm.map(e) if e else (None, False)
                if fm.gone or cs or ce or (e and fm.touches(s, e)):
                    changed_report.append(
                        f"{f}: {m.group('path')}:{lm.group(0)[1:]}"
                        + (" (file deleted)" if fm.gone else "")
                    )
                if ns != s or (e and ne != e):
                    moved += 1
                return f":{ns}" + (f"-{ne}" if e else "")

            return m.group("path") + LINE.sub(one, m.group("lines"))

        new = REF.sub(fix, text)
        if a.write and new != text:
            with open(f, "w", encoding="utf-8") as fh:
                fh.write(new)
    print(f"citations moved: {moved}")
    if unresolved:
        print("unresolved (left as is):", sorted(set(unresolved)))
    for p in sorted(new_files):
        print("new file, left as is:", p)
    print(f"citations whose code changed ({len(changed_report)}):")
    for r in changed_report:
        print("  CHANGED", r)


if __name__ == "__main__":
    sys.exit(main())

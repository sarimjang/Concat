import os
import subprocess
import sys
import tempfile
import unittest

TOOL = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "archive_refs.py"))

SPEC = """# Clips

### Requirement: Alpha

Alpha text one.
Alpha text two.

### Requirement: Beta

Beta text one.
Beta text two.
"""
# An archive inserted a requirement before Beta and rewrote Alpha's second line.
SPEC_AFTER = """# Clips

### Requirement: Alpha

Alpha text one.
Alpha text CHANGED.

### Requirement: Added

Added text.

### Requirement: Beta

Beta text one.
Beta text two.
"""


def sh(cwd, *args):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, check=True).stdout


def write(root, rel, text):
    path = os.path.join(root, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


class ArchiveRefs(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        sh(self.root, "git", "init", "-q")
        sh(self.root, "git", "config", "user.email", "t@example.com")
        sh(self.root, "git", "config", "user.name", "t")
        write(self.root, "docs/spectra/specs/clips/spec.md", SPEC)
        write(self.root, "docs/spectra/BOUNDARIES.md",
              "Beta at clips:9-10, Alpha at clips:5-6, title clips:1.\n")
        sh(self.root, "git", "add", "-A")
        sh(self.root, "git", "commit", "-qm", "base")
        write(self.root, "docs/spectra/specs/clips/spec.md", SPEC_AFTER)

    def tearDown(self):
        self.tmp.cleanup()

    def run_tool(self, *args):
        return subprocess.run([sys.executable, TOOL, *args, "docs/spectra/BOUNDARIES.md"],
                              cwd=self.root, capture_output=True, text=True)

    def boundaries(self):
        with open(os.path.join(self.root, "docs/spectra/BOUNDARIES.md"), encoding="utf-8") as fh:
            return fh.read()

    def test_a_requirement_pushed_down_is_relocated(self):
        out = self.run_tool()
        self.assertIn("RELOCATED docs/spectra/BOUNDARIES.md: clips:9-10 -> clips:13-14", out.stdout)

    def test_a_rewritten_span_is_lost(self):
        out = self.run_tool()
        self.assertIn("LOST docs/spectra/BOUNDARIES.md: clips:5-6", out.stdout)
        self.assertEqual(out.returncode, 1)

    def test_an_unmoved_reference_is_left_alone(self):
        out = self.run_tool()
        self.assertNotIn("clips:1 ", out.stdout.replace("clips:1.", "clips:1 "))
        self.assertNotIn("clips:1\n", out.stdout)

    def test_write_rewrites_only_what_it_relocated(self):
        self.run_tool("--write")
        self.assertEqual(self.boundaries(),
                         "Beta at clips:13-14, Alpha at clips:5-6, title clips:1.\n")

    def test_without_write_nothing_changes(self):
        self.run_tool()
        self.assertIn("clips:9-10", self.boundaries())

    def test_a_reference_already_past_the_end_is_not_the_archives(self):
        write(self.root, "docs/spectra/BOUNDARIES.md", "stale clips:40-50.\n")
        out = self.run_tool()
        self.assertNotIn("clips:40-50", out.stdout)
        self.assertEqual(out.returncode, 0)

    def test_bd_issues_are_exported_checked_and_imported_back(self):
        bin_dir = os.path.join(self.root, "bin")
        log = os.path.join(self.root, "bd.log")
        os.makedirs(bin_dir)
        os.makedirs(os.path.join(self.root, ".beads"))
        fake = os.path.join(bin_dir, "bd")
        with open(fake, "w", encoding="utf-8") as fh:
            fh.write(
                "#!/bin/sh\n"
                f'echo "$@" >> "{log}"\n'
                'if [ "$1" = export ]; then\n'
                '  printf \'{"id":"x-1","description":"see clips/spec.md:9-10"}\\n\' > "$3"\n'
                "fi\n"
            )
        os.chmod(fake, 0o755)
        env = dict(os.environ, PATH=bin_dir + os.pathsep + os.environ["PATH"])
        out = subprocess.run([sys.executable, TOOL, "--bd", "--write", "docs/spectra/BOUNDARIES.md"],
                             cwd=self.root, capture_output=True, text=True, env=env)
        self.assertIn("clips/spec.md:9-10 -> clips/spec.md:13-14", out.stdout)
        with open(os.path.join(self.root, ".beads/issues.jsonl"), encoding="utf-8") as fh:
            self.assertIn("clips/spec.md:13-14", fh.read())
        with open(log, encoding="utf-8") as fh:
            self.assertEqual(fh.read().splitlines(),
                             ["export -o .beads/issues.jsonl",
                              "import --allow-stale .beads/issues.jsonl"])


if __name__ == "__main__":
    unittest.main()

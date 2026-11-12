import os
import subprocess
import sys
import tempfile
import unittest

TOOL = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "reanchor.py"))

LIB_OLD = "".join(f"lib line {i}\n" for i in range(1, 11))
LIB_NEW = "new a\nnew b\nnew c\n" + LIB_OLD.replace(
    "lib line 8\n", "lib line 8 edited\n"
)
MOD_OLD = "".join(f"mod line {i}\n" for i in range(1, 11))
MOD_NEW = "new a\nnew b\n" + MOD_OLD
CLIPS = "".join(f"clips line {i}\n" for i in range(1, 11))
MARKERS = "".join(f"markers line {i}\n" for i in range(1, 1046))
INS_OLD = "".join(f"ins line {i}\n" for i in range(1, 11))
INS_NEW = INS_OLD.replace("ins line 5\n", "ins line 5\ninserted\n")


def sh(cwd, *args):
    return subprocess.run(
        args, cwd=cwd, capture_output=True, text=True, check=True
    ).stdout


def write(root, path, text):
    full = os.path.join(root, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as fh:
        fh.write(text)


class ReanchorTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        root = cls.root = cls.tmp.name
        sh(root, "git", "init", "-q")
        sh(root, "git", "config", "user.email", "t@example.com")
        sh(root, "git", "config", "user.name", "t")
        write(root, "src/crates/concat-a/src/lib.rs", LIB_OLD)
        write(root, "src/crates/concat-project/src/commands/mod.rs", MOD_OLD)
        write(root, "src/crates/concat-project/src/commands/clips.rs", CLIPS)
        write(root, "src/crates/concat-ui/src/commands/clips.rs", CLIPS)
        write(root, "src/crates/concat-a/src/ins.rs", INS_OLD)
        sh(root, "git", "add", "-A")
        sh(root, "git", "commit", "-qm", "old")
        write(root, "src/crates/concat-a/src/lib.rs", LIB_NEW)
        write(root, "src/crates/concat-project/src/commands/mod.rs", MOD_NEW)
        write(root, "src/crates/concat-a/src/markers.rs", MARKERS)
        write(root, "src/crates/concat-a/src/ins.rs", INS_NEW)
        sh(root, "git", "add", "-A")
        sh(root, "git", "commit", "-qm", "new")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def run_tool(self, spec, *extra):
        path = os.path.join(self.root, "spec.md")
        write(self.root, "spec.md", spec)
        out = subprocess.run(
            [sys.executable, TOOL, "HEAD~1", "HEAD", "--write", *extra, "spec.md"],
            cwd=self.root,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        with open(path, encoding="utf-8") as fh:
            return fh.read(), out

    def test_full_path_moves(self):
        text, _ = self.run_tool(
            "a `concat-a/src/lib.rs:5` b `src/crates/concat-a/src/lib.rs:6-7`\n"
        )
        self.assertEqual(
            text, "a `concat-a/src/lib.rs:8` b `src/crates/concat-a/src/lib.rs:9-10`\n"
        )

    def test_enumeration_continuations_move(self):
        text, _ = self.run_tool("`concat-a/src/lib.rs:2、:5`\n")
        self.assertEqual(text, "`concat-a/src/lib.rs:5、:8`\n")

    def test_partial_path_resolves_by_unique_suffix(self):
        text, out = self.run_tool("`commands/mod.rs:4` and `commands/mod.rs:1-3`\n")
        self.assertEqual(text, "`commands/mod.rs:6` and `commands/mod.rs:3-5`\n")
        self.assertNotIn("commands/mod.rs", out)

    def test_ambiguous_partial_path_is_unresolved(self):
        text, out = self.run_tool("`commands/clips.rs:4`\n")
        self.assertEqual(text, "`commands/clips.rs:4`\n")
        self.assertIn("unresolved", out)
        self.assertIn("commands/clips.rs", out)

    def test_external_path_is_unresolved_not_misresolved(self):
        text, out = self.run_tool("ureq `src/unit.rs:212`\n")
        self.assertEqual(text, "ureq `src/unit.rs:212`\n")
        self.assertIn("unresolved", out)
        self.assertIn("src/unit.rs", out)

    def test_new_file_is_left_as_is_and_reported(self):
        spec = "`concat-a/src/markers.rs:3` and `markers.rs:5`\n"
        text, out = self.run_tool(spec)
        self.assertEqual(text, spec)
        self.assertIn("new file, left as is", out)
        self.assertIn("src/crates/concat-a/src/markers.rs", out)
        self.assertNotIn("CHANGED", out)

    def test_edited_line_is_changed(self):
        text, out = self.run_tool("`lib.rs:8`\n")
        self.assertEqual(text, "`lib.rs:11`\n")
        self.assertIn("CHANGED spec.md: lib.rs:8", out)

    def test_a_range_edited_inside_is_changed(self):
        # Line 8 was edited; the range's own ends, 7 and 9, were not.
        text, out = self.run_tool("`lib.rs:7-9`\n")
        self.assertEqual(text, "`lib.rs:10-12`\n")
        self.assertIn("CHANGED spec.md: lib.rs:7-9", out)

    def test_a_line_inserted_inside_a_range_is_changed(self):
        text, out = self.run_tool("`ins.rs:3-7`\n")
        self.assertEqual(text, "`ins.rs:3-8`\n")
        self.assertIn("CHANGED spec.md: ins.rs:3-7", out)

    def test_a_line_inserted_after_a_range_leaves_it_unchanged(self):
        text, out = self.run_tool("`ins.rs:1-5`\n")
        self.assertEqual(text, "`ins.rs:1-5`\n")
        self.assertNotIn("CHANGED", out)

    def test_help_warns_against_reanchoring_change_deltas(self):
        out = subprocess.run(
            [sys.executable, TOOL, "--help"], capture_output=True, text=True, check=True
        ).stdout
        self.assertIn("written against OLD", out)
        self.assertIn("BOUNDARIES", out)


if __name__ == "__main__":
    unittest.main()

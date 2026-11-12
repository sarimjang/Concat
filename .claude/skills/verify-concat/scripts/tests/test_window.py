"""Tests for concat-verify.py's `window start|stop` (concat-bku).

A fake window stands in for concat: a script that records its environment and writes the
automation.json a real window writes. Nothing outside a temporary folder is touched.
Run: python3 -m unittest discover -s <this folder> -v
"""

import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HELPER = Path(__file__).resolve().parent.parent / "concat-verify.py"
_spec = importlib.util.spec_from_file_location("concat_verify", HELPER)
verify = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(verify)

# Lists itself as the real window does (pid and all), after a moment, and stays up.
FAKE_WINDOW = f"""#!{sys.executable}
import json, os, pathlib, time
home = pathlib.Path(os.environ["HOME"])
folder = home / "Library" / "Application Support" / "app.concat.editor"
(home / "env.json").write_text(json.dumps(dict(os.environ)))
time.sleep(0.3)
(folder / "automation.json").write_text(json.dumps(
    {{"version": 1, "address": "127.0.0.1:50123", "token": "", "pid": os.getpid()}}))
time.sleep(60)
"""
FAKE_CRASH = f"#!{sys.executable}\nimport sys\nsys.exit(3)\n"


def alive(pid):
    return bool(verify.command_of(pid))


class Window(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.lay = verify.run_layout(self.root, "w1")

    def tearDown(self):
        if (self.lay["RUN"] / "window.json").exists():
            verify.window_stop(self.lay["RUN"], wait=2)
        self.tmp.cleanup()

    def binary(self, text):
        path = self.root / "bin" / "concat"
        path.parent.mkdir(exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)
        return path

    def test_start_serves_on_a_random_port_and_waits_for_the_listing(self):
        os.environ["CONCAT_API_TOKEN"] = "the-callers-token"
        try:
            listing = verify.window_start(self.binary(FAKE_WINDOW), self.lay, nice=0, timeout=10, poll=0.05)
        finally:
            del os.environ["CONCAT_API_TOKEN"]
        self.assertTrue(alive(listing["pid"]))
        for name in verify.APP_FOLDERS:
            settings = self.lay["HOME"] / "Library" / "Application Support" / name / "settings.json"
            self.assertEqual(json.loads(settings.read_text())["server"]["listen"], "127.0.0.1:0")
        env = json.loads((self.lay["HOME"] / "env.json").read_text())
        self.assertEqual(env["HOME"], str(self.lay["HOME"]))
        self.assertNotIn("CONCAT_API_TOKEN", env)
        self.assertEqual(verify.window_alive(self.lay["RUN"]), listing["pid"])

    def test_stop_ends_the_window_it_started(self):
        pid = verify.window_start(self.binary(FAKE_WINDOW), self.lay, nice=0, timeout=10, poll=0.05)["pid"]
        self.assertEqual(verify.window_stop(self.lay["RUN"], wait=5), f"stopped {pid}")
        self.assertFalse(alive(pid))
        self.assertIsNone(verify.window_alive(self.lay["RUN"]))

    def test_stop_leaves_a_process_that_is_not_the_window_alone(self):
        other = subprocess.Popen(["sleep", "30"])
        try:
            self.lay["RUN"].mkdir(parents=True)
            (self.lay["RUN"] / "window.json").write_text(
                json.dumps({"pid": other.pid, "binary": str(self.root / "bin" / "concat")}))
            self.assertIn("left", verify.window_stop(self.lay["RUN"]))
            self.assertIsNone(other.poll())
        finally:
            other.kill()
            other.wait()

    def test_a_window_that_exits_first_is_reported(self):
        started = time.monotonic()
        with self.assertRaisesRegex(RuntimeError, "exited"):
            verify.window_start(self.binary(FAKE_CRASH), self.lay, nice=0, timeout=10, poll=0.05)
        self.assertLess(time.monotonic() - started, 5)


if __name__ == "__main__":
    unittest.main()

"""Tests for golden.py's fixture check. Standard library only; touches a temporary folder alone.
Run: python3 -m unittest discover -s <this folder> -v
"""

import importlib.util
import tempfile
import unittest
from pathlib import Path

HELPER = Path(__file__).resolve().parent.parent / "golden.py"
_spec = importlib.util.spec_from_file_location("golden", HELPER)
golden = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(golden)


class FixtureDigests(unittest.TestCase):
    def test_the_speech_clips_are_left_out(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "a.mp4").write_bytes(b"a")
            for clip in golden.cv.SPEECH_CLIPS:
                (folder / clip["file"]).write_bytes(b"speech")
            digests = golden.fixture_digests(folder)
        self.assertEqual(list(digests), ["a.mp4"])
        self.assertEqual(len(digests["a.mp4"]), 64, "a sha256")


if __name__ == "__main__":
    unittest.main()

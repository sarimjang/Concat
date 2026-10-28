"""Tests for concat-verify.py: the `run --place` checks and the `fixtures --whisper` / `--speech` helpers.

Standard library only. No network (the download is replaced by a fake) and nothing outside a
temporary folder is touched. Run: python3 -m unittest discover -s <this folder> -v
"""

import contextlib
import hashlib
import importlib.util
import io
import os
import tempfile
import unittest
from pathlib import Path

HELPER = Path(__file__).resolve().parent.parent / "concat-verify.py"  # the file name has a hyphen
_spec = importlib.util.spec_from_file_location("concat_verify", HELPER)
verify = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(verify)

DATA = b"tiny model bytes"
SHA = hashlib.sha256(DATA).hexdigest()


class TempCase(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()  # /var/folders/... is a symlink to /private/var/...
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.home = self.base / "run" / "home"  # never created up front: a refused run must not create it


class ResolvePlace(TempCase):
    def setUp(self):
        super().setUp()
        self.outside = self.base / "outside"
        self.outside.mkdir()

    def test_relative_path_inside_is_accepted(self):
        dest = "Library/Application Support/org.standalones.concat/whisper-models/ggml-tiny.bin"
        self.assertEqual(verify.resolve_place(self.home, dest), self.home.resolve() / dest)

    def test_dot_dot_that_stays_inside_is_accepted(self):
        self.assertEqual(verify.resolve_place(self.home, "a/../b.bin"), self.home.resolve() / "b.bin")

    def test_absolute_path_is_refused(self):
        with self.assertRaisesRegex(ValueError, "absolute"):
            verify.resolve_place(self.home, str(self.outside / "x.bin"))

    def test_dot_dot_escape_is_refused(self):
        for dest in ("../escape.bin", "a/../../escape.bin"):
            with self.subTest(dest=dest), self.assertRaisesRegex(ValueError, "outside"):
                verify.resolve_place(self.home, dest)

    def test_symlinked_parent_pointing_out_is_refused(self):
        self.home.mkdir(parents=True)
        (self.home / "Library").symlink_to(self.outside, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "outside"):
            verify.resolve_place(self.home, "Library/x.bin")

    def test_the_home_itself_is_refused(self):
        with self.assertRaisesRegex(ValueError, "home itself"):
            verify.resolve_place(self.home, ".")


class Place(TempCase):
    def setUp(self):
        super().setUp()
        self.src = self.base / "model.bin"
        self.src.write_bytes(b"0123456789")

    def test_one_bad_entry_refuses_the_plan_before_anything_is_written(self):
        with self.assertRaisesRegex(ValueError, "outside"):
            verify.plan_places([f"{self.src}=ok/model.bin", f"{self.src}=../escape.bin"], self.home)
        self.assertEqual([p.name for p in self.base.iterdir()], ["model.bin"])

    def test_src_must_be_an_existing_file(self):
        for src in (self.base / "missing.bin", self.base):  # absent, and a directory
            with self.subTest(src=src), self.assertRaisesRegex(ValueError, "not an existing file"):
                verify.plan_places([f"{src}=x.bin"], self.home)

    def test_both_sides_of_the_spec_are_required(self):
        for spec in ("no-equals", "=dest", "src="):
            with self.subTest(spec=spec), self.assertRaisesRegex(ValueError, "SRC=DEST"):
                verify.plan_places([spec], self.home)

    def test_copy_has_the_bytes_and_is_not_a_link(self):
        placed = verify.place_files(verify.plan_places([f"{self.src}=a/b/model.bin"], self.home))
        copy = self.home / "a" / "b" / "model.bin"
        self.assertEqual(copy.read_bytes(), b"0123456789")
        self.assertFalse(copy.is_symlink())
        self.assertNotEqual(os.stat(copy).st_ino, os.stat(self.src).st_ino)
        self.assertEqual(placed, [{"src": str(self.src.resolve()), "dest": "a/b/model.bin", "bytes": 10}])


class Digest(TempCase):
    def setUp(self):
        super().setUp()
        self.blob = self.base / "blob.bin"
        self.blob.write_bytes(DATA)

    def test_matching_file_passes(self):
        verify.verify_file(self.blob, len(DATA), SHA)

    def test_wrong_digest_is_refused(self):
        with self.assertRaisesRegex(ValueError, "sha256"):
            verify.verify_file(self.blob, len(DATA), hashlib.sha256(b"other").hexdigest())

    def test_wrong_size_is_refused(self):
        with self.assertRaisesRegex(ValueError, "bytes"):
            verify.verify_file(self.blob, len(DATA) + 1, SHA)


class EnsureWhisper(TempCase):
    def setUp(self):
        super().setUp()
        self.folder = self.base / "models"
        self.manifest = self.base / "manifest.toml"
        self.manifest.write_text(
            f'[[model]]\nid = "whisper-tiny"\nfile = "ggml-tiny.bin"\nbytes = {len(DATA)}\n'
            f'sha256 = "{SHA}"\nupstream = "https://example.invalid/ggml-tiny.bin"\n')
        self.fetched = []

    def ensure(self, content=DATA, name="tiny"):
        def fetch(url, part, limit):
            self.fetched.append(url)
            Path(part).write_bytes(content)

        with contextlib.redirect_stdout(io.StringIO()):
            return verify.ensure_whisper(name, self.folder, fetch=fetch, manifest=self.manifest)

    def test_downloads_checks_then_renames(self):
        target = self.ensure()
        self.assertEqual(target.read_bytes(), DATA)
        self.assertEqual([p.name for p in self.folder.iterdir()], ["ggml-tiny.bin"])  # no .part left
        self.assertEqual(self.fetched, ["https://example.invalid/ggml-tiny.bin"])

    def test_file_with_the_right_digest_is_kept_without_fetching(self):
        self.ensure()
        self.ensure()
        self.assertEqual(len(self.fetched), 1)

    def test_file_with_the_wrong_digest_is_replaced_by_a_checked_download(self):
        self.folder.mkdir()
        (self.folder / "ggml-tiny.bin").write_bytes(b"stale")
        self.assertEqual(self.ensure().read_bytes(), DATA)
        self.assertEqual(len(self.fetched), 1)

    def test_wrong_digest_deletes_the_part_and_fails(self):
        with self.assertRaisesRegex(ValueError, "sha256"):
            self.ensure(content=b"X" * len(DATA))  # right size, wrong bytes
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_name_outside_the_allowlist_is_refused(self):
        with self.assertRaisesRegex(ValueError, "not downloadable"):
            self.ensure(name="large-v3-turbo-q8_0")
        self.assertEqual(self.fetched, [])

    def test_manifest_entry_without_a_digest_is_refused(self):
        self.manifest.write_text('[[model]]\nid = "whisper-tiny"\nfile = "ggml-tiny.bin"\nbytes = 3\n'
                                 'upstream = "https://example.invalid/x"\n')
        with self.assertRaisesRegex(ValueError, "no sha256"):
            self.ensure()
        self.assertEqual(self.fetched, [])


class SpeechLayout(unittest.TestCase):
    def test_fixed_silences_around_the_measured_sentences(self):
        sentences, total = verify.speech_layout(["a", "b"], [2.0, 3.0])
        self.assertEqual(sentences, [{"text": "a", "start": 1.0, "end": 3.0}, {"text": "b", "start": 3.8, "end": 6.8}])
        self.assertAlmostEqual(total, 7.8)


if __name__ == "__main__":
    unittest.main()

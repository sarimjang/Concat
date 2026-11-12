"""Tests for the journey side of concat-verify.py: the `SPEECH` variable and the `engine` block.

Standard library only. Nothing outside a temporary folder is touched.
Run: python3 -m unittest discover -s <this folder> -v
"""

import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path

HELPER = Path(__file__).resolve().parent.parent / "concat-verify.py"  # the file name has a hyphen
_spec = importlib.util.spec_from_file_location("concat_verify", HELPER)
verify = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(verify)

SPEECH = [  # the shape `fixtures --speech` writes to speech.json
    {"file": "speech-zh.mp4", "voice": "Meijia", "language": "zh", "duration": 14.733, "sentences": [
        {"text": "一", "start": 1.0, "end": 5.263}, {"text": "二", "start": 6.063, "end": 9.513}]},
    {"file": "speech-en.mp4", "voice": "Samantha", "language": "en", "duration": 12.533, "sentences": [
        {"text": "one", "start": 1.0, "end": 4.386}, {"text": "two", "start": 5.186, "end": 7.967},
        {"text": "three", "start": 8.767, "end": 11.503}]},
]
SCOPE = {"vars": {"SPEECH": SPEECH}, "steps": {}}


class SpeechVariable(unittest.TestCase):
    def test_a_path_may_begin_with_a_selector(self):
        self.assertEqual(verify.substitute("${SPEECH.[language=en].sentences.1.start}", SCOPE), 5.186)
        self.assertEqual(verify.substitute("${SPEECH.[language=zh].sentences.1.text}", SCOPE), "二")

    def test_a_negative_index_is_the_last_item(self):
        self.assertEqual(verify.substitute("${SPEECH.[language=en].sentences.-1.end}", SCOPE), 11.503)

    def test_a_whole_placeholder_keeps_its_json_type(self):
        self.assertIsInstance(verify.substitute("${SPEECH.[language=en].duration}", SCOPE), float)
        self.assertEqual(verify.substitute("${SPEECH.[language=en].sentences.#len}", SCOPE), 3)
        self.assertEqual(verify.substitute("${SPEECH.[language=zh].sentences}", SCOPE), SPEECH[0]["sentences"])
        self.assertEqual(verify.substitute(["${SPEECH.[language=zh].sentences.0.start}"], SCOPE), [1.0])

    def test_inside_a_longer_string_it_becomes_text(self):
        self.assertEqual(verify.substitute("at ${SPEECH.[language=en].sentences.0.start} s", SCOPE), "at 1.0 s")

    def test_an_expectation_can_name_it(self):
        expect = [{"path": "start", "approx": "${SPEECH.[language=en].sentences.1.start}", "tol": 0.5}]
        self.assertEqual(verify.check(expect, {"start": 5.4}, SCOPE), [])
        self.assertEqual(len(verify.check(expect, {"start": 0.1}, SCOPE)), 1)

    def test_a_language_without_a_clip_is_an_error(self):
        with self.assertRaisesRegex(KeyError, "language=fr"):
            verify.substitute("${SPEECH.[language=fr].duration}", SCOPE)

    def test_load_speech_parses_the_file_and_is_none_without_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertIsNone(verify.load_speech(tmp))
            (Path(tmp) / "speech.json").write_text(json.dumps(SPEECH))
            self.assertEqual(verify.load_speech(tmp), SPEECH)


ENGINE = {"exit": 0, "logLacks": ["GGML_ASSERT", "Assertion failed", "panicked"]}  # as transcription-tiny.json has it


class EngineBlock(unittest.TestCase):
    def test_the_same_exit_code_and_a_clean_log_pass(self):
        self.assertEqual(verify.engine_failures(ENGINE, 0, "whisper_init: loading model\n"), [])

    def test_a_different_exit_code_fails(self):
        for code in (1, -15, None):  # an error, SIGTERM, never reaped after SIGKILL
            with self.subTest(code=code):
                self.assertEqual(verify.engine_failures(ENGINE, code, ""), [f"engine: exit code {code!r}, want 0"])

    def test_each_forbidden_string_in_the_log_fails(self):
        for text in ENGINE["logLacks"]:
            with self.subTest(text=text):
                [failure] = verify.engine_failures(ENGINE, 0, f"ok\n{text}: boom\n")
                self.assertIn(repr(text), failure)

    def test_exit_and_log_failures_add_up(self):
        self.assertEqual(len(verify.engine_failures(ENGINE, 2, "GGML_ASSERT then panicked")), 3)

    def test_no_engine_block_means_no_check(self):
        for spec in (None, {}):
            with self.subTest(spec=spec):
                self.assertEqual(verify.engine_failures(spec, 9, "GGML_ASSERT panicked"), [])

    def test_each_key_is_optional(self):
        self.assertEqual(verify.engine_failures({"exit": 1}, 1, "GGML_ASSERT"), [])
        self.assertEqual(verify.engine_failures({"logLacks": ["panicked"]}, 5, "fine"), [])

    def test_a_lone_string_is_one_forbidden_string_not_its_letters(self):
        self.assertEqual(verify.engine_failures({"logLacks": "panicked"}, 0, "a b c"), [])
        self.assertEqual(len(verify.engine_failures({"logLacks": "panicked"}, 0, "it panicked")), 1)

    def test_an_unknown_key_fails_instead_of_switching_a_check_off(self):
        [failure] = verify.engine_failures({"logLack": ["panicked"]}, 0, "panicked")
        self.assertIn("logLack", failure)


class JevTraces(unittest.TestCase):
    def test_a_stored_key_or_usage_folder_fails_the_run(self):
        listed = {"app.concat.editor": ["jev-usage", "recents.json", "secrets.json"]}
        failures = verify.jev_failures(listed, uses_jev=False)
        self.assertEqual(len(failures), 2, failures)
        self.assertTrue(any("secrets.json" in f for f in failures))
        self.assertTrue(any("jev-usage" in f for f in failures))

    def test_a_run_without_them_passes(self):
        self.assertEqual(verify.jev_failures({"app.concat.editor": ["recents.json"]}, uses_jev=False), [])
        self.assertEqual(verify.jev_failures({}, uses_jev=False), [])

    def test_a_journey_that_uses_jev_may_leave_them(self):
        listed = {"app.concat.editor": ["secrets.json", "jev-usage"]}
        self.assertEqual(verify.jev_failures(listed, uses_jev=True), [])


class ChosenRoot(unittest.TestCase):
    def test_no_root_stops_and_says_how_to_give_one(self):
        with contextlib.redirect_stderr(io.StringIO()) as said, self.assertRaises(SystemExit):
            verify.chosen_root(None)
        self.assertIn("CONCAT_VERIFY_ROOT", said.getvalue())
        self.assertIn("--root", said.getvalue())

    def test_a_given_root_is_used(self):
        self.assertEqual(verify.chosen_root("/scratch/verify-evidence"), "/scratch/verify-evidence")

    def test_nothing_points_at_a_fixed_session_folder(self):
        self.assertNotIn("scratchpad", HELPER.read_text(encoding="utf-8").split("def chosen_root")[0])


class BoundingBox(unittest.TestCase):
    def test_a_side_of_a_tuple_or_list_reads_by_index(self):
        self.assertEqual(verify.lookup({"bbox": (3, 4, 10, 12)}, "bbox.0"), 3)
        self.assertEqual(verify.lookup({"bbox": [3, 4, 10, 12]}, "bbox.3"), 12)

    def test_frame_diff_gives_the_changed_box_as_a_list(self):
        from PIL import Image
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / "a.png", Path(tmp) / "b.png"
            Image.new("RGB", (20, 10), "black").save(a)
            changed = Image.new("RGB", (20, 10), "black")
            for x in range(5, 9):
                for y in range(2, 4):
                    changed.putpixel((x, y), (255, 255, 255))
            changed.save(b)
            result = verify.frame_diff(str(a), str(b), None)
            same = verify.frame_diff(str(a), str(a), None)
        self.assertEqual(result["bbox"], [5, 2, 9, 4])
        self.assertEqual(verify.lookup(result, "bbox.2"), 9)
        self.assertIsNone(same["bbox"])


if __name__ == "__main__":
    unittest.main()

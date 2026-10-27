"""Tests for narrate.py.

The unit tests run it as a program against a fake Voicebox (an HTTP server in
this process) and a fake Concat (fake_concat.py), so they need neither app.

Two more groups run only when asked, and never touch the user's window, files
or Voicebox history:
  NARRATE_E2E_BIN=<concat binary>   a real `concat --mcp headless` in a
                                    scratch HOME, with the fake Voicebox
  NARRATE_LIVE_VOICEBOX=<address>   the user's real Voicebox too (needs
                                    NARRATE_E2E_BIN): one short sentence

run: python3 -m unittest discover -s .claude/skills/concat-narration/tests -v
"""

import importlib.util
import itertools
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
NARRATE = HERE.parent / "scripts" / "narrate.py"
FAKE_CONCAT = HERE / "fake_concat.py"
# What the verify-concat helper strips too: never reach the user's window.
STRIPPED_ENV = (
    "CONCAT_API_ADDRESS",
    "CONCAT_API_TOKEN",
    "CONCAT_MCP_MODE",
    "CONCAT_MCP_ROOTS",
)

_spec = importlib.util.spec_from_file_location("narrate", NARRATE)
narrate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(narrate)


def make_wav(seconds, rate=24000):
    data = b"\x00\x00" * int(seconds * rate)
    fmt = struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16)
    return (
        b"RIFF"
        + struct.pack("<I", 36 + len(data))
        + b"WAVE"
        + b"fmt "
        + fmt
        + b"data"
        + struct.pack("<I", len(data))
        + data
    )


def closed_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


class FakeVoicebox(ThreadingHTTPServer):
    """Voicebox's API as narrate.py uses it, with knobs for its failures."""

    daemon_threads = True

    def __init__(self):
        super().__init__(("127.0.0.1", 0), Handler)
        self.requests = []
        self.models = {
            "qwen-tts-0.6B": {"downloaded": True, "loaded": False},
            "qwen-tts-1.7B": {"downloaded": True, "loaded": False},
        }
        self.profiles = [
            {"id": "p1", "name": "我的聲音-平穩說明", "language": "zh"},
            {"id": "p2", "name": "我的聲音-熱情分享", "language": "zh"},
        ]
        self.fail_on = None
        self.spoken = 0
        threading.Thread(target=self.serve_forever, daemon=True).start()

    @property
    def url(self):
        return f"http://127.0.0.1:{self.server_address[1]}"

    def posts(self, prefix):
        return [r for r in self.requests if r[0] == "POST" and r[1].startswith(prefix)]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, code, body, kind="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.server.requests.append(("GET", self.path, None))
        if self.path == "/health":
            self.reply(200, {"status": "healthy"})
        elif self.path == "/profiles":
            self.reply(200, self.server.profiles)
        elif self.path == "/models/status":
            self.reply(
                200,
                {
                    "models": [
                        {"model_name": k, **v} for k, v in self.server.models.items()
                    ]
                },
            )
        else:
            self.reply(404, {"detail": "Not Found"})

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(length) or b"null")
        self.server.requests.append(("POST", self.path, body))
        if self.path == "/generate/stream":
            self.server.spoken += 1
            if self.server.spoken == self.server.fail_on:
                self.reply(500, {"detail": "generation failed"})
            else:
                self.reply(200, make_wav(0.1 * len(body["text"])), "audio/wav")
        elif self.path.startswith("/models/") and self.path.endswith("/unload"):
            self.reply(200, {"message": "unloaded"})
        else:
            self.reply(404, {"detail": "Not Found"})


def start_voicebox(case):
    voicebox = FakeVoicebox()
    case.addCleanup(voicebox.server_close)
    case.addCleanup(voicebox.shutdown)
    return voicebox


class Case(unittest.TestCase):
    def setUp(self):
        self.scratch = Path(tempfile.mkdtemp(prefix="narrate-test-"))
        self.addCleanup(shutil.rmtree, self.scratch, True)
        self.project = self.scratch / "Project"
        self.project.mkdir()
        (self.project / "concat.json").write_text("{}")
        self.voicebox = start_voicebox(self)
        self.calls_file = self.scratch / "concat-calls.jsonl"

    def narrate(self, *extra, refuse="", already_open=False):
        env = dict(
            os.environ,
            FAKE_CONCAT_LOG=str(self.calls_file),
            FAKE_CONCAT_REFUSE=refuse,
            FAKE_CONCAT_OPEN="1" if already_open else "0",
        )
        argv = [
            sys.executable,
            str(NARRATE),
            "--project",
            str(self.project),
            "--voice",
            "平穩說明",
            "--voicebox",
            self.voicebox.url,
            "--concat-bin",
            str(FAKE_CONCAT),
            *extra,
        ]
        done = subprocess.run(
            argv, check=False, env=env, capture_output=True, text=True, timeout=60
        )
        return done.returncode, json.loads(done.stdout)

    def tools(self):
        if not self.calls_file.exists():
            return []
        return [
            json.loads(line)
            for line in self.calls_file.read_text(encoding="utf-8").splitlines()
        ]

    def wavs(self):
        folder = self.project / "audio"
        return sorted(folder.glob("*.wav")) if folder.exists() else []


class Narrate(Case):
    def test_two_paragraphs_become_two_clips_one_after_the_other(self):
        code, report = self.narrate(
            "--text", "第一段，比較短。\n\n第二段\n接著上一行。"
        )
        self.assertEqual(code, 0, report)
        self.assertEqual(len(self.wavs()), 2)
        self.assertTrue(
            all(w.name.startswith("voicebox-平穩說明-") for w in self.wavs())
        )
        spoken = [r[2]["text"] for r in self.voicebox.posts("/generate/stream")]
        self.assertEqual(spoken, ["第一段，比較短。", "第二段接著上一行。"])
        calls = self.tools()
        self.assertEqual(
            [c["tool"] for c in calls],
            [
                "timeline_read",
                "project_open",
                "track_add",
                "media_import",
                "clip_add",
                "media_import",
                "clip_add",
                "project_save",
                "project_close",
            ],
        )
        self.assertEqual(
            calls[2]["arguments"], {"path": str(self.project.resolve()), "bottom": True}
        )
        # Saved, then given back so the window can open it.
        self.assertIs(calls[-1]["arguments"]["save"], False)
        first, second = report["clips"]
        self.assertEqual(first["start"], 0)
        self.assertAlmostEqual(
            second["start"], first["start"] + first["duration"], places=6
        )
        self.assertEqual((report["track"], report["trackCreated"]), ("t2", True))
        self.assertEqual(
            report["concat"], {"wasOpen": False, "saved": True, "closed": True}
        )
        self.assertEqual(len(self.voicebox.posts("/models/qwen-tts-0.6B/unload")), 1)
        self.assertTrue(report["unloaded"])

    def test_a_named_lane_a_start_a_gap_and_the_larger_model(self):
        code, report = self.narrate(
            "--text",
            "一。\n\n二。",
            "--track",
            "t1",
            "--at",
            "5",
            "--gap",
            "0.5",
            "--model",
            "1.7B",
        )
        self.assertEqual(code, 0, report)
        calls = self.tools()
        tools = [c["tool"] for c in calls]
        self.assertNotIn("track_add", tools)
        # Saved, then given back so the window can open it.
        self.assertEqual(tools[-2:], ["project_save", "project_close"])
        self.assertIs(calls[-1]["arguments"]["save"], False)
        self.assertEqual(
            report["concat"], {"wasOpen": False, "saved": True, "closed": True}
        )
        first, second = report["clips"]
        self.assertEqual(first["start"], 5)
        self.assertAlmostEqual(second["start"], 5 + first["duration"] + 0.5, places=6)
        self.assertEqual(
            {r[2]["model_size"] for r in self.voicebox.posts("/generate/stream")},
            {"1.7B"},
        )
        self.assertEqual(len(self.voicebox.posts("/models/qwen-tts-1.7B/unload")), 1)

    def test_a_text_file_and_another_language(self):
        script = self.scratch / "script.txt"
        script.write_text("Hello\nworld.\n\n第二段。\n", encoding="utf-8")
        code, report = self.narrate("--text-file", str(script), "--language", "en")
        self.assertEqual(code, 0, report)
        posts = self.voicebox.posts("/generate/stream")
        self.assertEqual([r[2]["text"] for r in posts], ["Hello world.", "第二段。"])
        self.assertEqual({r[2]["language"] for r in posts}, {"en"})

    def test_voicebox_not_running_stops_before_anything(self):
        code, report = self.narrate(
            "--text", "一。", "--voicebox", f"http://127.0.0.1:{closed_port()}"
        )
        self.assertEqual(code, 1)
        self.assertIn("Voicebox is not running", report["error"])
        self.assertEqual((self.wavs(), self.tools()), ([], []))
        self.assertNotIn("unloaded", report)

    def test_an_unknown_voice_lists_the_voices(self):
        code, report = self.narrate("--text", "一。", "--voice", "不存在")
        self.assertEqual(code, 1)
        self.assertIn("我的聲音-平穩說明", report["error"])
        self.assertIn("我的聲音-熱情分享", report["error"])
        self.assertEqual(self.voicebox.posts("/"), [])

    def test_a_model_that_is_not_downloaded_is_never_fetched(self):
        self.voicebox.models["qwen-tts-1.7B"]["downloaded"] = False
        code, report = self.narrate("--text", "一。", "--model", "1.7B")
        self.assertEqual(code, 1)
        self.assertIn("not downloaded", report["error"])
        self.assertEqual(self.voicebox.posts("/"), [])
        self.assertEqual(self.tools(), [])

    def test_a_failed_paragraph_leaves_concat_alone_and_still_unloads(self):
        self.voicebox.fail_on = 2
        code, report = self.narrate("--text", "一。\n\n二。\n\n三。")
        self.assertEqual(code, 1)
        self.assertIn("HTTP 500", report["error"])
        self.assertEqual(len(self.voicebox.posts("/generate/stream")), 2)
        self.assertEqual((len(self.wavs()), len(report["files"])), (1, 1))
        self.assertEqual(self.tools(), [])
        self.assertEqual(len(self.voicebox.posts("/models/qwen-tts-0.6B/unload")), 1)

    def test_concat_refusing_the_project_is_reported_and_the_model_unloaded(self):
        code, report = self.narrate("--text", "一。", refuse="project_open")
        self.assertEqual(code, 1)
        self.assertIn("project_open refused by the fake", report["error"])
        self.assertEqual(
            [c["tool"] for c in self.tools()], ["timeline_read", "project_open"]
        )
        self.assertEqual(len(self.wavs()), 1)
        self.assertEqual(len(self.voicebox.posts("/models/qwen-tts-0.6B/unload")), 1)

    def test_a_failed_placement_closes_the_project_it_opened_unsaved(self):
        code, report = self.narrate("--text", "一。\n\n二。", refuse="clip_add")
        self.assertEqual(code, 1)
        self.assertIn("clip_add refused by the fake", report["error"])
        calls = self.tools()
        self.assertEqual(
            [c["tool"] for c in calls],
            [
                "timeline_read",
                "project_open",
                "track_add",
                "media_import",
                "clip_add",
                "project_close",
            ],
        )
        self.assertIs(calls[-1]["arguments"]["save"], False)
        self.assertEqual((report["track"], report["clips"]), ("t2", []))
        self.assertEqual(
            report["concat"], {"wasOpen": False, "saved": False, "closed": True}
        )
        self.assertEqual(len(self.voicebox.posts("/models/qwen-tts-0.6B/unload")), 1)

    def test_a_project_open_before_the_run_stays_open(self):
        code, report = self.narrate("--text", "一。", already_open=True)
        self.assertEqual(code, 0, report)
        tools = [c["tool"] for c in self.tools()]
        self.assertEqual(tools[-1], "project_save")
        self.assertNotIn("project_close", tools)
        self.assertEqual(
            report["concat"], {"wasOpen": True, "saved": True, "closed": False}
        )

    def test_a_failed_placement_leaves_a_project_open_before_the_run_open(self):
        code, report = self.narrate(
            "--text", "一。", refuse="clip_add", already_open=True
        )
        self.assertEqual(code, 1)
        self.assertNotIn("project_close", [c["tool"] for c in self.tools()])
        self.assertEqual(report["track"], "t2")

    def test_a_model_loaded_before_the_run_stays_loaded(self):
        self.voicebox.models["qwen-tts-0.6B"]["loaded"] = True
        code, report = self.narrate("--text", "一。")
        self.assertEqual(code, 0, report)
        self.assertTrue(report["modelWasLoaded"])
        self.assertEqual(self.voicebox.posts("/models/"), [])

    def test_keep_loaded_leaves_the_model(self):
        code, report = self.narrate("--text", "一。", "--keep-loaded")
        self.assertEqual(code, 0, report)
        self.assertEqual(self.voicebox.posts("/models/"), [])
        self.assertNotIn("unloaded", report)

    def test_audio_only_writes_the_files_and_leaves_concat_alone(self):
        code, report = self.narrate("--text", "一。\n\n二。", "--audio-only")
        self.assertEqual(code, 0, report)
        self.assertEqual(len(self.wavs()), 2)
        self.assertEqual((self.tools(), report["clips"]), ([], []))

    def test_a_folder_without_concat_json_is_refused_before_speaking(self):
        (self.project / "concat.json").unlink()
        code, report = self.narrate("--text", "一。")
        self.assertEqual(code, 1)
        self.assertIn("not a Concat project folder", report["error"])
        self.assertEqual(self.voicebox.requests, [])

    def test_list_voices(self):
        done = subprocess.run(
            [
                sys.executable,
                str(NARRATE),
                "--list-voices",
                "--voicebox",
                self.voicebox.url,
            ],
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(
            [v["name"] for v in json.loads(done.stdout)["voices"]],
            ["我的聲音-平穩說明", "我的聲音-熱情分享"],
        )


class Pieces(unittest.TestCase):
    def test_blank_lines_split_and_lines_join(self):
        self.assertEqual(
            narrate.paragraphs("第一行\n第二行\n\n\nA line\nand more.\r\n\r\n  \n"),
            ["第一行第二行", "A line and more."],
        )

    def test_a_voice_by_full_name_short_name_or_id(self):
        profiles = [
            {"id": "p1", "name": "我的聲音-平穩說明"},
            {"id": "p2", "name": "旁白"},
        ]
        for wanted in ("我的聲音-平穩說明", "平穩說明", "p1"):
            self.assertEqual(narrate.find_voice(profiles, wanted)["id"], "p1")

    def test_wav_length_and_a_file_that_is_not_one(self):
        self.assertAlmostEqual(narrate.wav_seconds(make_wav(1.5)), 1.5, places=3)
        with self.assertRaises(narrate.StepError):
            narrate.wav_seconds(b"{}")

    def test_a_second_take_never_overwrites_the_first(self):
        with tempfile.TemporaryDirectory() as folder:
            first = narrate.write_audio(Path(folder), "voicebox-x", 1, b"a")
            second = narrate.write_audio(Path(folder), "voicebox-x", 1, b"b")
            self.assertNotEqual(first, second)
            self.assertEqual((first.read_bytes(), second.read_bytes()), (b"a", b"b"))
            self.assertEqual(list(Path(folder).glob("*.part")), [])


class EngineCase(unittest.TestCase):
    """A real `concat --mcp headless` in a scratch HOME, with writes held to
    a scratch folder: never the user's window, settings or projects."""

    def setUp(self):
        self.bin = os.environ["NARRATE_E2E_BIN"]
        self.root = Path(tempfile.mkdtemp(prefix="narrate-e2e-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        home, self.work = self.root / "home", self.root / "work"
        home.mkdir()
        self.work.mkdir()
        self.env = {k: v for k, v in os.environ.items() if k not in STRIPPED_ENV}
        self.env.update(
            HOME=str(home),
            USERPROFILE=str(home),
            XDG_CONFIG_HOME=str(home / ".config"),
            XDG_DATA_HOME=str(home / ".local/share"),
            CONCAT_MCP_ROOTS=str(self.work),
        )
        self.project = self.work / "Narrated"
        with self.session() as concat:
            concat.tool(
                "project_create", {"location": str(self.work), "name": "Narrated"}
            )
            concat.tool("project_save", {"path": str(self.project)})

    def session(self):
        test = self

        class Opened:
            def __enter__(self):
                self.concat = narrate.Concat(test.bin, "headless", env=test.env)
                self.concat.start()
                return self.concat

            def __exit__(self, *_):
                self.concat.close()

        return Opened()

    def timeline(self):
        with self.session() as concat:
            concat.tool("project_open", {"path": str(self.project)})
            summary = concat.tool("timeline_read", {"path": str(self.project)})
        return summary.get("timeline", summary)

    def run_narrate(self, voicebox_url, *extra):
        argv = [
            sys.executable,
            str(NARRATE),
            "--project",
            str(self.project),
            "--voicebox",
            voicebox_url,
            "--concat-bin",
            self.bin,
            "--mcp-mode",
            "headless",
            *extra,
        ]
        done = subprocess.run(
            argv, check=False, env=self.env, capture_output=True, text=True, timeout=900
        )
        return done.returncode, json.loads(done.stdout), done.stderr

    def check_placed(self, report):
        timeline = self.timeline()
        # Lanes are listed as they are stored, bottom first (index 0 is the
        # lowest; concat-project's AddTrack), whatever timeline_read's
        # description says.
        lanes = [t["id"] if isinstance(t, dict) else t for t in timeline["tracks"]]
        self.assertEqual(lanes[0], report["track"], "the new lane is the bottom one")
        placed = [c for c in timeline["clips"] if c["track"] == report["track"]]
        self.assertEqual(
            [c["id"] for c in placed], [c["clipId"] for c in report["clips"]]
        )
        for clip, file in zip(placed, report["files"], strict=True):
            self.assertAlmostEqual(clip["duration"], file["seconds"], delta=1 / 30)
        for before, after in itertools.pairwise(placed):
            self.assertAlmostEqual(
                after["start"], before["start"] + before["duration"], delta=1e-6
            )
        return placed


@unittest.skipUnless(
    os.environ.get("NARRATE_E2E_BIN"), "set NARRATE_E2E_BIN to a concat binary"
)
class RealConcat(EngineCase):
    def test_the_clips_land_on_a_new_bottom_lane_and_are_saved(self):
        voicebox = start_voicebox(self)
        code, report, err = self.run_narrate(
            voicebox.url,
            "--voice",
            "平穩說明",
            "--text",
            "第一段。\n\n第二段比較長一點。",
        )
        self.assertEqual(code, 0, (report, err))
        self.assertEqual(len(self.check_placed(report)), 2)


@unittest.skipUnless(
    os.environ.get("NARRATE_E2E_BIN") and os.environ.get("NARRATE_LIVE_VOICEBOX"),
    "set NARRATE_E2E_BIN and NARRATE_LIVE_VOICEBOX to speak with the real Voicebox",
)
class LiveVoicebox(EngineCase):
    def test_one_sentence_in_the_users_voice(self):
        url = os.environ["NARRATE_LIVE_VOICEBOX"]
        voicebox = narrate.Voicebox(url)
        history = voicebox.json("GET", "/history/stats")["total_generations"]
        loaded = voicebox.json("GET", "/health")["model_loaded"]
        voice = os.environ.get("NARRATE_LIVE_VOICE", "平穩說明")
        code, report, err = self.run_narrate(
            url, "--voice", voice, "--text", "這是旁白腳本的實機測試。"
        )
        self.assertEqual(code, 0, (report, err))
        self.assertGreater(report["files"][0]["seconds"], 1.0)
        self.assertEqual(len(self.check_placed(report)), 1)
        self.assertEqual(
            voicebox.json("GET", "/history/stats")["total_generations"],
            history,
            "no history entry",
        )
        self.assertEqual(
            voicebox.json("GET", "/health")["model_loaded"],
            loaded,
            "Voicebox left as it was",
        )


if __name__ == "__main__":
    unittest.main()

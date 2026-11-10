"""Run ocr_redaction on a copy of a real project, through `concat --mcp headless`.

The user's project is only read: its concat.json is copied into a scratch
project folder (the media stays where concat.json says, read in place), the
engine runs under a scratch HOME with writes confined to that folder, and
the OCR models are copied into the scratch HOME. Writes result.json (the
finished status with every span) and timing.json into --out.

  python3 gt_run.py --bin src/target/quick/concat --project ~/Desktop/Concat/on-and-above \
      --models <dir with the three OCR files> --out <scratch>/gt-slice --start 6500 --end 7000
"""
import argparse
import importlib.util
import json
import shutil
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
VERIFY = HERE.parents[2] / ".claude/skills/verify-concat/scripts/concat-verify.py"
MODELS = "Library/Application Support/app.concat.editor/ocr-models"
FILES = ["PP-OCRv5_mobile_det.onnx", "PP-OCRv5_mobile_rec.onnx", "PP-OCRv5_mobile_rec.yml"]

# Round 3: each anchor's region bounds the whole private area from that text
# ("regions": "intersect"), so the sidebar is cut to where its top menu and footer
# agree; "fit" keeps to the list rows that go on from the anchors. The footer's text after
# 語音 changes length (its box ends 808–848 px, or 679–718 with the window moved left), so its region reaches 48 px
# past it (the rows end by 840, or 720) and the top menu's region trims it. The shared-screen
# rule of round 2 is gone: the verdicts keep only Meet's participant tiles. The fit's 24 px pad
# is about a row: a row half under a window laid over the list is not read, and still shows.
TOP = {"left": -12, "top": -45, "right": 185, "bottom": 750}
RULES = [
    {"id": "codex-sidebar", "keywords": ["已釘選", "已钉选"], "regions": "intersect",
     "leadBelow": 0.5, "trailBelow": 0.5,
     "region": {"left": -16, "top": -30, "right": 215, "bottom": 700},
     "fit": {"pad": 24, "rowsAt": 13, "gap": 40},
     "anchors": [
         {"keywords": ["新對話", "新对话"], "region": TOP},
         {"keywords": ["已排程", "已排程"], "region": {**TOP, "top": -110}, "opens": False},
         {"keywords": ["外掛程式", "外挂程式", "外挂程序"], "region": {**TOP, "top": -140}, "opens": False},
         {"keywords": ["語音", "语音"], "minScore": 0.5,
          "region": {"left": -166, "top": -780, "right": 48, "bottom": 12}},
     ]},
    # leadBelow: a clear first match (LINE's search box at 5204 s, score 0.63 or more) starts the
    # span at the match, so Finder over the area on the sample before (5203.5 s) is not covered;
    # a faint one (crossfades at 2253.5 s and 6562.5 s, 0.07 to 0.39) keeps the sample before.
    {"id": "line-search", "keywords": ["搜尋聊天", "搜寻聊天"], "leadBelow": 0.5,
     "region": {"left": -100, "top": -100, "right": 1190, "bottom": 800}},
    # Meet's 還有另外 N 位使用者 tile, in three layouts told apart by where it is: the
    # strip of tiles over a presentation, the grid beside a shared screen (with the
    # grid seen again inside the shared screen), and the picture-in-picture window.
    {"id": "meet-tiles", "keywords": ["位使用者"], "minScore": 0.2,
     "inside": {"x0": 0, "y0": 0, "x1": 1920, "y1": 560},
     "region": {"left": -877, "top": -111, "right": 156, "bottom": 59}},
    {"id": "meet-grid", "keywords": ["位使用者"], "minScore": 0.2,
     "inside": {"x0": 1400, "y0": 600, "x1": 1920, "y1": 860},
     "region": {"left": -171, "top": -549, "right": 19, "bottom": 183},
     "anchors": [{"keywords": ["位使用者"], "minScore": 0.2,
                  "region": {"left": -691, "top": -364, "right": -443, "bottom": 43}}]},
    # Round 4: Meet re-lays out while the presenter shares its own screen (4293.0 s): the strip's
    # tile text sits 48 px higher than it does in a strip, and the stage (strip, grid and the
    # self-share mirror) is private. Only that text position is this rule's; its region is the
    # stage, [515, 205, 1672, 960], from the text; 0.5 s, the one moment this layout is seen.
    {"id": "meet-relayout", "keywords": ["位使用者"], "minScore": 0.2, "leadBelow": 0.5,
     "hold": 0.5,
     "inside": {"x0": 1400, "y0": 300, "x1": 1520, "y1": 350},
     "region": {"left": -882, "top": -116, "right": 157, "bottom": 616}},
    # A narrower picture-in-picture window breaks the tile's text after 位, so its first
    # line, 還有另外 N 位 (CTC 0.14-0.82 there), is the anchor.
    {"id": "meet-pip", "keywords": ["位使用者"], "minScore": 0.2, "leadBelow": 0.5,
     "inside": {"x0": 1400, "y0": 860, "x1": 1920, "y1": 1080},
     "region": {"left": -14, "top": -185, "right": 162, "bottom": 56},
     "anchors": [{"keywords": ["還有另外", "还有另外"], "minScore": 0.1,
                  "region": {"left": -110, "top": -195, "right": 110, "bottom": 48}}]},
    # Chrome's share picker over a Meet strip leaves the strip's ends showing either side.
    {"id": "meet-picker", "keywords": ["分享的內容", "分享的内容"],
     "region": {"left": -434, "top": 112, "right": 407, "bottom": 281}},
]

def load_session():
    spec = importlib.util.spec_from_file_location("concat_verify", VERIFY)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.Session


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", required=True)
    parser.add_argument("--project", required=True)
    parser.add_argument("--models", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--media", default="m1")
    parser.add_argument("--start", type=float)
    parser.add_argument("--end", type=float)
    parser.add_argument("--every", type=float, help="the engine's default when absent")
    parser.add_argument("--bridge", type=float, help="the engine's default when absent")
    parser.add_argument("--rules", help="a JSON file of rules; RULES above when absent")
    args = parser.parse_args()

    out = Path(args.out).resolve()
    lay = {"RUN": out, "HOME": out / "home", "WORK": out / "work", "EVIDENCE": out / "evidence"}
    copy = lay["WORK"] / Path(args.project).name
    copy.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(Path(args.project).expanduser() / "concat.json", copy / "concat.json")
    models = lay["HOME"] / MODELS
    models.mkdir(parents=True, exist_ok=True)
    for name in FILES:
        shutil.copyfile(Path(args.models) / name, models / name)
    rules = json.loads(Path(args.rules).read_text()) if args.rules else RULES

    Session = load_session()
    session = Session(Path(args.bin), lay, 19, out / "engine.log", out / "transcript.jsonl")
    try:
        session.handshake()
        opened = session.tool("project_open", {"path": str(copy)})
        assert not opened.get("isError"), opened
        call = {"path": str(copy), "mediaId": args.media, "rules": rules, "timeoutSeconds": 600}
        for name in ("every", "bridge"):
            if getattr(args, name) is not None:
                call[name] = getattr(args, name)
        if args.start is not None:
            call["start"] = args.start
        if args.end is not None:
            call["end"] = args.end
        began = time.time()
        status = session.tool("ocr_redaction", call, timeout=700)["structuredContent"]
        while status["state"] in ("fetching", "running"):
            print(f"{time.time() - began:8.0f} s  {status['read']}/{status['samples']}", flush=True)
            status = session.tool("ocr_redaction", {"job": status["job"], "timeoutSeconds": 600}, timeout=700)["structuredContent"]
        took = time.time() - began
        spans = list(status.get("spans") or [])
        while status.get("next") is not None:
            status = session.tool("ocr_redaction", {"job": status["job"], "from": status["next"], "timeoutSeconds": 0})["structuredContent"]
            spans += status.get("spans") or []
        status["spans"] = spans
        (out / "result.json").write_text(json.dumps(status, ensure_ascii=False, indent=1))
        timing = {"seconds": round(took, 1), "samples": status["samples"],
                  "perSample": round(took / max(1, status["samples"]), 4), "state": status["state"],
                  "error": status.get("error")}
        (out / "timing.json").write_text(json.dumps(timing, indent=1))
        print(json.dumps(timing))
    finally:
        session.close()


if __name__ == "__main__":
    main()

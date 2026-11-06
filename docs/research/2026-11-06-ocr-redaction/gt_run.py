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

RULES = [
    {"id": "codex-pinned", "keywords": ["已釘選", "已钉选"],
     "region": {"left": -140, "top": -100, "right": 330, "bottom": 640},
     "anchors": [
         {"keywords": ["新對話", "新对话"],
          "region": {"left": -150, "top": -20, "right": 350, "bottom": 815}},
         {"keywords": ["語音", "语音"],
          "region": {"left": -305, "top": -710, "right": 215, "bottom": 75}},
     ]},
    {"id": "line-search", "keywords": ["搜尋聊天", "搜寻聊天"],
     "region": {"left": -100, "top": -100, "right": 1190, "bottom": 800}},
    {"id": "shared-tab", "keywords": ["改為共用", "改为共用"],
     "region": {"left": -840, "top": "frame", "right": "frame", "bottom": "frame"},
     "anchors": [
         {"keywords": ["位使用者"], "minScore": 0.2,
          "region": {"left": -970, "top": "frame", "right": "frame", "bottom": "frame"}},
         {"keywords": ["搜尋聊天", "搜寻聊天"], "opens": False,
          "region": {"left": -110, "top": "frame", "right": "frame", "bottom": "frame"}},
     ]},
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
    parser.add_argument("--every", type=float, default=0.5)
    parser.add_argument("--bridge", type=float, default=2.0)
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
        call = {"path": str(copy), "mediaId": args.media, "rules": rules, "every": args.every,
                "bridge": args.bridge, "timeoutSeconds": 600}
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

"""A 1280x720, 10 s test video with known text at known places and times.

  已釘選            at (200, 150), 2 s to 6 s
  搜尋聊天和訊息    at (640, 400), 4 s to 8 s
  Pull Request 新對話 at (200, 600), all the time

Writes synth.mp4 and truth.json (each text's ink box, px, and its times)
into the folder given. Needs Pillow, ffmpeg and a CJK font (macOS STHeiti).
"""
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FONT = "/System/Library/Fonts/STHeiti Medium.ttc"
W, H = 1280, 720
TEXTS = [
    ("pinned", "已釘選", (200, 150), 40, (2.0, 6.0)),
    ("search", "搜尋聊天和訊息", (640, 400), 40, (4.0, 8.0)),
    ("other", "Pull Request 新對話", (200, 600), 32, (0.0, 10.0)),
]


def main(out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    truth = {}
    inputs, chain = [], []
    for index, (name, text, (x, y), size, (t0, t1)) in enumerate(TEXTS):
        layer = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        draw = ImageDraw.Draw(layer)
        font = ImageFont.truetype(FONT, size)
        draw.text((x, y), text, font=font, fill=(40, 40, 40, 255))
        box = layer.getbbox()
        truth[name] = {"text": text, "rect": {"x0": box[0], "y0": box[1], "x1": box[2], "y1": box[3]}, "from": t0, "to": t1}
        path = out / f"{name}.png"
        layer.save(path)
        inputs += ["-i", str(path)]
        src = "[0:v]" if index == 0 else f"[v{index}]"
        chain.append(f"{src}[{index + 1}:v]overlay=0:0:enable='between(t,{t0},{t1 - 0.001})'[v{index + 1}]")
    graph = ";".join(chain)
    subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", f"color=c=0xf0ece4:s={W}x{H}:r=30:d=10",
         *inputs, "-filter_complex", graph, "-map", f"[v{len(TEXTS)}]", "-c:v", "libx264", "-pix_fmt", "yuv420p",
         "-g", "30", "-crf", "18", str(out / "synth.mp4")],
        check=True,
    )
    (out / "truth.json").write_text(json.dumps(truth, ensure_ascii=False, indent=1))
    print(json.dumps(truth, ensure_ascii=False))


if __name__ == "__main__":
    main(Path(sys.argv[1]))

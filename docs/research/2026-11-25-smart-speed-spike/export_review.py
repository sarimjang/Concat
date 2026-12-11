#!/usr/bin/env python3
"""Generate a blind human-review kit (10s clips, 5-frame contact sheets, HTML UI).

Reads only the blind ``label-sheet.csv`` rows and slices 10-second preview
clips plus 5-frame (1600x180) horizontal contact sheets from the source video
into an output directory strictly outside the repository root.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import csv
import html
import json
import os
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Sequence

from PIL import Image

DEFAULT_CSV_PATH = Path(__file__).resolve().parent / "label-sheet.csv"
DEFAULT_VIDEO_PATH = Path(
    "/Users/slc_javi/My Projects/app_develop/video/經理人 AI Agentic工作術.webm"
)

CSV_HEADER_COLUMNS = [
    "index",
    "start",
    "end",
    "timecode",
    "label (idle/explain/demo/mixed)",
    "speed_up_ok (y/n)",
    "note",
]
CSV_HEADER_LINE = ",".join(CSV_HEADER_COLUMNS)

SHEET_FRAME_OFFSETS_SEC = (1.0, 3.0, 5.0, 7.0, 9.0)
TILE_WIDTH = 320
TILE_HEIGHT = 180
SHEET_WIDTH = TILE_WIDTH * len(SHEET_FRAME_OFFSETS_SEC)
SHEET_HEIGHT = TILE_HEIGHT


@dataclass(frozen=True)
class BlindWindow:
    """One blind review window loaded from ``label-sheet.csv``."""

    index: int
    start: float
    end: float
    start_raw: str
    end_raw: str
    timecode: str
    label: str
    speed_up_ok: str
    note: str

    @property
    def hhmmss(self) -> str:
        total_seconds = max(0, int(round(self.start)))
        hours, rem = divmod(total_seconds, 3600)
        minutes, seconds = divmod(rem, 60)
        return f"{hours:02d}{minutes:02d}{seconds:02d}"

    @property
    def stem(self) -> str:
        return f"w{self.index:04d}_{self.hhmmss}"

    @property
    def clip_relpath(self) -> str:
        return f"clips/{self.stem}.mp4"

    @property
    def sheet_relpath(self) -> str:
        return f"sheets/{self.stem}.jpg"


def find_repo_root(start_path: Path) -> Path:
    """Locate the repository root containing ``.git``."""
    resolved = start_path.resolve()
    for candidate in (resolved, *resolved.parents):
        if (candidate / ".git").exists():
            return candidate
    return resolved.parents[3]


def validate_out_outside_repo(out_arg: str, repo_root: Path) -> Path:
    """Ensure ``--out`` resolves strictly outside the repository root."""
    out_path = Path(out_arg).expanduser().resolve()
    repo_resolved = repo_root.resolve()
    if out_path == repo_resolved or out_path.is_relative_to(repo_resolved):
        raise ValueError(
            f"--out must be outside the repository root ({repo_resolved}); got {out_path}"
        )
    return out_path


def load_blind_windows(csv_path: Path) -> list[BlindWindow]:
    """Read blind rows from ``label-sheet.csv`` preserving exact row order."""
    if not csv_path.is_file():
        raise FileNotFoundError(f"Blind CSV not found: {csv_path}")

    with csv_path.open("r", encoding="utf-8-sig", newline="") as fh:
        reader = csv.DictReader(fh)
        if reader.fieldnames != CSV_HEADER_COLUMNS:
            raise ValueError(
                f"Unexpected CSV header in {csv_path}: {reader.fieldnames!r}; "
                f"expected {CSV_HEADER_COLUMNS!r}"
            )
        windows: list[BlindWindow] = []
        for row in reader:
            start_raw = (row["start"] or "").strip()
            end_raw = (row["end"] or "").strip()
            windows.append(
                BlindWindow(
                    index=int((row["index"] or "").strip()),
                    start=float(start_raw),
                    end=float(end_raw),
                    start_raw=start_raw,
                    end_raw=end_raw,
                    timecode=(row["timecode"] or "").strip(),
                    label=(row["label (idle/explain/demo/mixed)"] or "").strip(),
                    speed_up_ok=(row["speed_up_ok (y/n)"] or "").strip(),
                    note=row["note"] or "",
                )
            )
    if not windows:
        raise ValueError(f"No rows found in {csv_path}")
    return windows


def run_ffmpeg(cmd: Sequence[str]) -> bytes:
    """Execute an ffmpeg command and return stdout bytes or raise on failure."""
    proc = subprocess.run(cmd, capture_output=True, check=False)
    if proc.returncode != 0:
        stderr = proc.stderr.decode("utf-8", errors="replace").strip()
        raise RuntimeError(
            f"ffmpeg exited with {proc.returncode}: {' '.join(cmd)}\n{stderr}"
        )
    return proc.stdout


def generate_clip(video_path: Path, window: BlindWindow, clip_path: Path) -> int:
    """Encode a lightweight 10s H.264/AAC preview clip with faststart."""
    duration = max(0.1, window.end - window.start)
    tmp_path = clip_path.with_name(f".{clip_path.stem}.tmp.mp4")
    cmd = [
        "ffmpeg",
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-hwaccel",
        "videotoolbox",
        "-ss",
        f"{window.start:.3f}",
        "-t",
        f"{duration:.3f}",
        "-i",
        str(video_path),
        "-vf",
        "scale=640:-2",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "26",
        "-threads",
        "2",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "96k",
        "-ac",
        "2",
        "-movflags",
        "+faststart",
        str(tmp_path),
    ]
    try:
        run_ffmpeg(cmd)
        if not tmp_path.is_file() or tmp_path.stat().st_size == 0:
            raise RuntimeError(f"Generated empty clip for window {window.index}")
        os.replace(tmp_path, clip_path)
    finally:
        if tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
    return clip_path.stat().st_size


def extract_frame_rgb(clip_path: Path, offset_sec: float) -> Image.Image:
    """Decode one 320x180 RGB frame from ``clip_path`` at ``offset_sec``."""
    expected_bytes = TILE_WIDTH * TILE_HEIGHT * 3
    vf = (
        f"scale={TILE_WIDTH}:{TILE_HEIGHT}:force_original_aspect_ratio=decrease,"
        f"pad={TILE_WIDTH}:{TILE_HEIGHT}:(ow-iw)/2:(oh-ih)/2"
    )
    cmd = [
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-ss",
        f"{offset_sec:.3f}",
        "-i",
        str(clip_path),
        "-frames:v",
        "1",
        "-vf",
        vf,
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "pipe:1",
    ]
    raw = run_ffmpeg(cmd)
    if len(raw) < expected_bytes:
        raise RuntimeError(
            f"Expected {expected_bytes} RGB bytes from {clip_path} @ {offset_sec}s, "
            f"got {len(raw)}"
        )
    return Image.frombytes("RGB", (TILE_WIDTH, TILE_HEIGHT), raw[:expected_bytes])


def generate_contact_sheet(
    clip_path: Path, window: BlindWindow, sheet_path: Path
) -> int:
    """Stitch 5 frames (+1,+3,+5,+7,+9s) into one 1600x180 JPEG contact sheet."""
    duration = max(0.5, window.end - window.start)
    sheet = Image.new("RGB", (SHEET_WIDTH, SHEET_HEIGHT))
    for i, base_offset in enumerate(SHEET_FRAME_OFFSETS_SEC):
        offset = min(base_offset * (duration / 10.0), max(0.0, duration - 0.05))
        tile = extract_frame_rgb(clip_path, offset)
        sheet.paste(tile, (i * TILE_WIDTH, 0))

    tmp_path = sheet_path.with_name(f".{sheet_path.stem}.tmp.jpg")
    try:
        sheet.save(tmp_path, format="JPEG", quality=88, optimize=True)
        if not tmp_path.is_file() or tmp_path.stat().st_size == 0:
            raise RuntimeError(f"Generated empty contact sheet for window {window.index}")
        os.replace(tmp_path, sheet_path)
    finally:
        if tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
    return sheet_path.stat().st_size


def process_window(
    video_path: Path, out_dir: Path, window: BlindWindow
) -> tuple[int, int, int]:
    """Generate both the preview clip and contact sheet for one blind window."""
    clip_path = out_dir / window.clip_relpath
    sheet_path = out_dir / window.sheet_relpath
    clip_bytes = generate_clip(video_path, window, clip_path)
    sheet_bytes = generate_contact_sheet(clip_path, window, sheet_path)
    return window.index, clip_bytes, sheet_bytes


def render_index_html(windows: Sequence[BlindWindow]) -> str:
    """Render standalone blind labeling UI HTML containing only blind CSV fields."""
    payload = [
        {
            "index": w.index,
            "start": w.start_raw,
            "end": w.end_raw,
            "timecode": w.timecode,
            "label": w.label,
            "speed_up_ok": w.speed_up_ok,
            "note": w.note,
            "clip": w.clip_relpath,
            "sheet": w.sheet_relpath,
        }
        for w in windows
    ]
    windows_json = json.dumps(payload, ensure_ascii=False).replace("</", "<\\/")
    header_json = json.dumps(CSV_HEADER_LINE, ensure_ascii=False)
    total_count = len(windows)

    template = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Blind Window Labeling (__TOTAL__ Windows)</title>
<style>
  :root {
    --bg: #0f1217;
    --surface: #171c24;
    --surface-2: #1f2631;
    --border: #2c3545;
    --text: #e7ecf3;
    --muted: #96a2b4;
    --accent: #4c9aff;
    --done: #2ea043;
    --warn: #d29922;
    --danger: #f85149;
  }
  * { box-sizing: border-box; }
  body {
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background: var(--bg);
    color: var(--text);
    line-height: 1.45;
  }
  .topbar {
    position: sticky;
    top: 0;
    z-index: 20;
    background: rgba(15, 18, 23, 0.95);
    backdrop-filter: blur(8px);
    border-bottom: 1px solid var(--border);
    padding: 12px 20px;
  }
  .topbar-inner {
    max-width: 1260px;
    margin: 0 auto;
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
  }
  .title-group {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
  h1 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
  }
  .progress-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 4px 10px;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .progress-bar-wrap {
    width: 110px;
    height: 7px;
    background: #0b0d11;
    border-radius: 999px;
    overflow: hidden;
  }
  .progress-bar-fill {
    height: 100%;
    width: 0%;
    background: var(--done);
    transition: width 160ms ease;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .filter-group {
    display: inline-flex;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 2px;
  }
  .filter-btn {
    background: transparent;
    color: var(--muted);
    border: none;
    padding: 5px 10px;
    border-radius: 6px;
    font-size: 12.5px;
    cursor: pointer;
  }
  .filter-btn.active {
    background: var(--surface-2);
    color: var(--text);
    font-weight: 600;
  }
  button.btn {
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    border-radius: 8px;
    padding: 7px 12px;
    font-size: 13px;
    font-weight: 550;
    cursor: pointer;
  }
  button.btn:hover { border-color: #4a5870; }
  button.btn-primary {
    background: var(--accent);
    border-color: var(--accent);
    color: #071324;
    font-weight: 650;
  }
  button.btn-primary:hover { filter: brightness(1.08); }
  button.btn-danger {
    color: #ffb4ae;
    border-color: #5b2826;
    background: #281517;
  }
  .container {
    max-width: 1260px;
    margin: 0 auto;
    padding: 18px 20px 60px;
  }
  .guide {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 16px;
    margin-bottom: 18px;
    font-size: 13px;
    color: var(--muted);
    display: flex;
    flex-wrap: wrap;
    gap: 14px 24px;
    justify-content: space-between;
    align-items: center;
  }
  .guide strong { color: var(--text); }
  .status-banner {
    display: none;
    margin-bottom: 14px;
    padding: 10px 14px;
    border-radius: 8px;
    font-size: 13px;
    border: 1px solid var(--border);
    background: var(--surface-2);
  }
  .status-banner.show { display: block; }
  .status-banner.warn { border-color: var(--warn); color: #f2cc60; }
  .status-banner.ok { border-color: var(--done); color: #7ee787; }
  .cards {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 14px 16px;
    transition: border-color 140ms ease;
  }
  .card.complete {
    border-color: rgba(46, 160, 67, 0.55);
  }
  .card.partial {
    border-color: rgba(210, 153, 34, 0.55);
  }
  .card.hidden { display: none; }
  .card-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .meta-left {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .seq-badge {
    font-size: 12px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-variant-numeric: tabular-nums;
  }
  .win-id {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 13px;
    color: var(--muted);
  }
  .timecode {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 14px;
    font-weight: 650;
  }
  .state-tag {
    font-size: 12px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--border);
    color: var(--muted);
  }
  .state-tag.complete {
    color: #7ee787;
    border-color: rgba(46, 160, 67, 0.5);
    background: rgba(46, 160, 67, 0.12);
  }
  .state-tag.partial {
    color: #f2cc60;
    border-color: rgba(210, 153, 34, 0.5);
    background: rgba(210, 153, 34, 0.12);
  }
  .media-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 14px;
    align-items: start;
  }
  @media (max-width: 980px) {
    .media-grid {
      grid-template-columns: 1fr;
    }
  }
  .sheet-wrap {
    background: #090b0f;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .sheet-img {
    display: block;
    width: 100%;
    height: auto;
    aspect-ratio: 1600 / 180;
    object-fit: cover;
  }
  .sheet-ticks {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    font-size: 11px;
    color: var(--muted);
    text-align: center;
    padding: 3px 0;
    background: #0d1016;
    border-top: 1px solid var(--border);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .video-wrap video {
    display: block;
    width: 100%;
    border-radius: 8px;
    background: #000;
    border: 1px solid var(--border);
  }
  .controls-row {
    margin-top: 12px;
    display: flex;
    flex-wrap: wrap;
    gap: 12px 18px;
    align-items: center;
  }
  .field-group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .field-label {
    font-size: 12px;
    color: var(--muted);
    font-weight: 600;
    margin-right: 2px;
  }
  .choice-btn {
    border: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text);
    border-radius: 7px;
    padding: 6px 11px;
    font-size: 13px;
    cursor: pointer;
  }
  .choice-btn:hover { border-color: #53637e; }
  .choice-btn.selected[data-group="label"] {
    background: #1f4b8f;
    border-color: var(--accent);
    color: #fff;
    font-weight: 650;
  }
  .choice-btn.selected[data-group="speed"][data-value="y"] {
    background: #1b5e30;
    border-color: var(--done);
    color: #fff;
    font-weight: 650;
  }
  .choice-btn.selected[data-group="speed"][data-value="n"] {
    background: #6c2424;
    border-color: var(--danger);
    color: #fff;
    font-weight: 650;
  }
  .note-wrap {
    flex: 1 1 260px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .note-input {
    width: 100%;
    min-width: 180px;
    background: #0e1218;
    border: 1px solid var(--border);
    border-radius: 7px;
    color: var(--text);
    padding: 7px 10px;
    font-size: 13px;
  }
  .note-input:focus {
    outline: none;
    border-color: var(--accent);
  }
</style>
</head>
<body>
<header class="topbar">
  <div class="topbar-inner">
    <div class="title-group">
      <h1>Blind Window Labeling</h1>
      <div class="progress-pill">
        <span id="progressCount">0/__TOTAL__</span>
        <span>labeled</span>
        <div class="progress-bar-wrap"><div id="progressBar" class="progress-bar-fill"></div></div>
      </div>
      <div class="filter-group" role="tablist" aria-label="Filter windows">
        <button type="button" class="filter-btn active" data-filter="all">All (__TOTAL__)</button>
        <button type="button" class="filter-btn" data-filter="remaining">Remaining</button>
        <button type="button" class="filter-btn" data-filter="done">Labeled</button>
      </div>
    </div>
    <div class="actions">
      <input id="csvFileInput" type="file" accept=".csv,text/csv" hidden>
      <button type="button" id="importCsvBtn" class="btn">Import existing CSV</button>
      <button type="button" id="clearBtn" class="btn btn-danger">Reset saved</button>
      <button type="button" id="downloadBtn" class="btn btn-primary">Download label-sheet.csv</button>
    </div>
  </div>
</header>

<main class="container">
  <div class="guide">
    <div>
      <strong>label:</strong>
      <code>idle</code> (dead air / pause / nothing happening) &middot;
      <code>explain</code> (talking / slide explanation without live action) &middot;
      <code>demo</code> (active coding / UI walkthrough / typing / execution) &middot;
      <code>mixed</code> (combination in this 10s clip)
    </div>
    <div>
      <strong>speed_up_ok:</strong>
      <code>y</code> (safe to speed up) &middot;
      <code>n</code> (keep at 1x)
    </div>
  </div>

  <div id="statusBanner" class="status-banner" role="status"></div>
  <section id="cards" class="cards"></section>
</main>

<script>
(() => {
  const WINDOWS = __WINDOWS_JSON__;
  const CSV_HEADER = __CSV_HEADER__;
  const STORAGE_KEY = "concat_spike_9_6_blind_labels_v1";
  const VALID_LABELS = new Set(["idle", "explain", "demo", "mixed"]);
  const VALID_SPEED = new Set(["y", "n"]);

  const stateByIndex = new Map();
  let currentFilter = "all";
  let storageAvailable = true;

  function showStatus(msg, kind = "ok") {
    const el = document.getElementById("statusBanner");
    el.textContent = msg;
    el.className = "status-banner show " + kind;
  }

  function loadStorage() {
    try {
      const raw = window.localStorage.getItem(STORAGE_KEY);
      if (!raw) return {};
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === "object" ? parsed : {};
    } catch (_err) {
      storageAvailable = false;
      showStatus("Browser localStorage is unavailable; use Download label-sheet.csv before closing this page.", "warn");
      return {};
    }
  }

  function saveStorage() {
    if (!storageAvailable) return;
    try {
      const obj = {};
      for (const w of WINDOWS) {
        const st = stateByIndex.get(w.index);
        if (st && (st.label || st.speed_up_ok || st.note)) {
          obj[String(w.index)] = st;
        }
      }
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(obj));
    } catch (_err) {
      storageAvailable = false;
      showStatus("Unable to persist to localStorage; remember to download label-sheet.csv.", "warn");
    }
  }

  function initState() {
    const saved = loadStorage();
    for (const w of WINDOWS) {
      const s = saved[String(w.index)];
      const label = s && VALID_LABELS.has(s.label) ? s.label : (VALID_LABELS.has(w.label) ? w.label : "");
      const speed = s && VALID_SPEED.has(s.speed_up_ok) ? s.speed_up_ok : (VALID_SPEED.has(w.speed_up_ok) ? w.speed_up_ok : "");
      const note = s && typeof s.note === "string" ? s.note : (w.note || "");
      stateByIndex.set(w.index, { label, speed_up_ok: speed, note });
    }
  }

  function isComplete(st) {
    return VALID_LABELS.has(st.label) && VALID_SPEED.has(st.speed_up_ok);
  }

  function isPartial(st) {
    return !isComplete(st) && (Boolean(st.label) || Boolean(st.speed_up_ok) || Boolean(st.note));
  }

  function updateProgress() {
    let done = 0;
    for (const w of WINDOWS) {
      if (isComplete(stateByIndex.get(w.index))) done += 1;
    }
    const total = WINDOWS.length;
    document.getElementById("progressCount").textContent = `${done}/${total}`;
    const pct = total > 0 ? Math.round((done / total) * 100) : 0;
    document.getElementById("progressBar").style.width = `${pct}%`;

    const allBtn = document.querySelector('.filter-btn[data-filter="all"]');
    const remBtn = document.querySelector('.filter-btn[data-filter="remaining"]');
    const doneBtn = document.querySelector('.filter-btn[data-filter="done"]');
    if (allBtn) allBtn.textContent = `All (${total})`;
    if (remBtn) remBtn.textContent = `Remaining (${total - done})`;
    if (doneBtn) doneBtn.textContent = `Labeled (${done})`;
  }

  function updateCardDOM(index) {
    const card = document.querySelector(`.card[data-index="${index}"]`);
    if (!card) return;
    const st = stateByIndex.get(index);
    const complete = isComplete(st);
    const partial = isPartial(st);

    card.classList.toggle("complete", complete);
    card.classList.toggle("partial", partial);

    const tag = card.querySelector(".state-tag");
    if (complete) {
      tag.textContent = `${st.label} · speed=${st.speed_up_ok}`;
      tag.className = "state-tag complete";
    } else if (partial) {
      tag.textContent = "In progress";
      tag.className = "state-tag partial";
    } else {
      tag.textContent = "Unlabeled";
      tag.className = "state-tag";
    }

    for (const btn of card.querySelectorAll('.choice-btn[data-group="label"]')) {
      const selected = btn.dataset.value === st.label;
      btn.classList.toggle("selected", selected);
      btn.setAttribute("aria-pressed", selected ? "true" : "false");
    }
    for (const btn of card.querySelectorAll('.choice-btn[data-group="speed"]')) {
      const selected = btn.dataset.value === st.speed_up_ok;
      btn.classList.toggle("selected", selected);
      btn.setAttribute("aria-pressed", selected ? "true" : "false");
    }
    const noteEl = card.querySelector(".note-input");
    if (noteEl && noteEl.value !== st.note) {
      noteEl.value = st.note;
    }

    const show =
      currentFilter === "all" ||
      (currentFilter === "done" && complete) ||
      (currentFilter === "remaining" && !complete);
    card.classList.toggle("hidden", !show);
  }

  function applyFilter(filter) {
    currentFilter = filter;
    for (const btn of document.querySelectorAll(".filter-btn")) {
      btn.classList.toggle("active", btn.dataset.filter === filter);
    }
    for (const w of WINDOWS) {
      updateCardDOM(w.index);
    }
  }

  function renderCards() {
    const container = document.getElementById("cards");
    const frag = document.createDocumentFragment();

    WINDOWS.forEach((w, pos) => {
      const card = document.createElement("article");
      card.className = "card";
      card.dataset.index = String(w.index);

      const head = document.createElement("div");
      head.className = "card-head";

      const metaLeft = document.createElement("div");
      metaLeft.className = "meta-left";

      const seqBadge = document.createElement("span");
      seqBadge.className = "seq-badge";
      seqBadge.textContent = `#${pos + 1} / ${WINDOWS.length}`;

      const timecode = document.createElement("span");
      timecode.className = "timecode";
      timecode.textContent = w.timecode;

      const winId = document.createElement("span");
      winId.className = "win-id";
      winId.textContent = `window ${w.index} (${w.start}s – ${w.end}s)`;

      metaLeft.append(seqBadge, timecode, winId);

      const stateTag = document.createElement("span");
      stateTag.className = "state-tag";
      head.append(metaLeft, stateTag);

      const mediaGrid = document.createElement("div");
      mediaGrid.className = "media-grid";

      const sheetWrap = document.createElement("div");
      sheetWrap.className = "sheet-wrap";

      const img = document.createElement("img");
      img.className = "sheet-img";
      img.src = w.sheet;
      img.alt = `Window ${w.index} contact sheet (+1s, +3s, +5s, +7s, +9s)`;
      img.loading = "lazy";

      const ticks = document.createElement("div");
      ticks.className = "sheet-ticks";
      for (const offset of ["+1s", "+3s", "+5s", "+7s", "+9s"]) {
        const sp = document.createElement("span");
        sp.textContent = offset;
        ticks.appendChild(sp);
      }
      sheetWrap.append(img, ticks);

      const videoWrap = document.createElement("div");
      videoWrap.className = "video-wrap";
      const video = document.createElement("video");
      video.controls = true;
      video.preload = "none";
      video.playsInline = true;
      video.src = w.clip;
      video.addEventListener("play", () => {
        for (const other of document.querySelectorAll("video")) {
          if (other !== video && !other.paused) {
            other.pause();
          }
        }
      });
      videoWrap.appendChild(video);

      mediaGrid.append(sheetWrap, videoWrap);

      const controls = document.createElement("div");
      controls.className = "controls-row";

      const labelGroup = document.createElement("div");
      labelGroup.className = "field-group";
      const labelTitle = document.createElement("span");
      labelTitle.className = "field-label";
      labelTitle.textContent = "label:";
      labelGroup.appendChild(labelTitle);
      for (const val of ["idle", "explain", "demo", "mixed"]) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "choice-btn";
        btn.dataset.group = "label";
        btn.dataset.value = val;
        btn.setAttribute("aria-pressed", "false");
        btn.textContent = val;
        btn.addEventListener("click", () => {
          const st = stateByIndex.get(w.index);
          st.label = st.label === val ? "" : val;
          saveStorage();
          updateProgress();
          updateCardDOM(w.index);
        });
        labelGroup.appendChild(btn);
      }

      const speedGroup = document.createElement("div");
      speedGroup.className = "field-group";
      const speedTitle = document.createElement("span");
      speedTitle.className = "field-label";
      speedTitle.textContent = "speed_up_ok:";
      speedGroup.appendChild(speedTitle);
      for (const val of ["y", "n"]) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "choice-btn";
        btn.dataset.group = "speed";
        btn.dataset.value = val;
        btn.setAttribute("aria-pressed", "false");
        btn.textContent = val;
        btn.addEventListener("click", () => {
          const st = stateByIndex.get(w.index);
          st.speed_up_ok = st.speed_up_ok === val ? "" : val;
          saveStorage();
          updateProgress();
          updateCardDOM(w.index);
        });
        speedGroup.appendChild(btn);
      }

      const noteWrap = document.createElement("div");
      noteWrap.className = "note-wrap";
      const noteLabel = document.createElement("span");
      noteLabel.className = "field-label";
      noteLabel.textContent = "note:";
      const noteInput = document.createElement("input");
      noteInput.type = "text";
      noteInput.className = "note-input";
      noteInput.placeholder = "Optional note...";
      noteInput.addEventListener("input", () => {
        const st = stateByIndex.get(w.index);
        st.note = noteInput.value;
        saveStorage();
        updateCardDOM(w.index);
      });
      noteWrap.append(noteLabel, noteInput);

      controls.append(labelGroup, speedGroup, noteWrap);
      card.append(head, mediaGrid, controls);
      frag.appendChild(card);
    });

    container.appendChild(frag);
    for (const w of WINDOWS) {
      updateCardDOM(w.index);
    }
    updateProgress();
  }

  function csvEscape(value) {
    const str = value == null ? "" : String(value);
    if (/[",\\r\\n]/.test(str)) {
      return '"' + str.replace(/"/g, '""') + '"';
    }
    return str;
  }

  function buildCsvText() {
    const lines = [CSV_HEADER];
    for (const w of WINDOWS) {
      const st = stateByIndex.get(w.index);
      const row = [
        csvEscape(w.index),
        csvEscape(w.start),
        csvEscape(w.end),
        csvEscape(w.timecode),
        csvEscape(st.label),
        csvEscape(st.speed_up_ok),
        csvEscape(st.note),
      ];
      lines.push(row.join(","));
    }
    return lines.join("\\r\\n") + "\\r\\n";
  }

  function downloadCsv() {
    const csvText = buildCsvText();
    const blob = new Blob([csvText], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "label-sheet.csv";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showStatus("Exported label-sheet.csv.", "ok");
  }

  function parseCsvRows(text) {
    const clean = text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
    const rows = [];
    let row = [];
    let field = "";
    let inQuotes = false;

    for (let i = 0; i < clean.length; i += 1) {
      const ch = clean[i];
      if (inQuotes) {
        if (ch === '"') {
          if (clean[i + 1] === '"') {
            field += '"';
            i += 1;
          } else {
            inQuotes = false;
          }
        } else {
          field += ch;
        }
      } else if (ch === '"') {
        inQuotes = true;
      } else if (ch === ",") {
        row.push(field);
        field = "";
      } else if (ch === "\\r" || ch === "\\n") {
        if (ch === "\\r" && clean[i + 1] === "\\n") i += 1;
        row.push(field);
        if (row.length > 1 || row[0] !== "") {
          rows.push(row);
        }
        row = [];
        field = "";
      } else {
        field += ch;
      }
    }
    if (field !== "" || row.length > 0) {
      row.push(field);
      rows.push(row);
    }
    return rows;
  }

  function importCsvText(text, filename) {
    const rows = parseCsvRows(text);
    if (rows.length < 2) {
      showStatus(`No data rows found in ${filename}.`, "warn");
      return;
    }
    const header = rows[0].map((h) => h.trim());
    const idxCol = header.indexOf("index");
    let labelCol = header.findIndex((h) => h.startsWith("label"));
    let speedCol = header.findIndex((h) => h.startsWith("speed_up_ok"));
    let noteCol = header.indexOf("note");

    if (idxCol === -1) {
      showStatus(`Missing 'index' column in ${filename}.`, "warn");
      return;
    }
    if (labelCol === -1) labelCol = 4;
    if (speedCol === -1) speedCol = 5;
    if (noteCol === -1) noteCol = 6;

    let updated = 0;
    for (let r = 1; r < rows.length; r += 1) {
      const cols = rows[r];
      const idx = Number.parseInt((cols[idxCol] || "").trim(), 10);
      if (!stateByIndex.has(idx)) continue;
      const rawLabel = (cols[labelCol] || "").trim().toLowerCase();
      const rawSpeed = (cols[speedCol] || "").trim().toLowerCase();
      const rawNote = cols[noteCol] != null ? String(cols[noteCol]) : "";

      const st = stateByIndex.get(idx);
      st.label = VALID_LABELS.has(rawLabel) ? rawLabel : "";
      st.speed_up_ok = VALID_SPEED.has(rawSpeed) ? rawSpeed : "";
      st.note = rawNote;
      updated += 1;
    }

    saveStorage();
    updateProgress();
    for (const w of WINDOWS) {
      updateCardDOM(w.index);
    }
    showStatus(`Imported ${updated} window rows from ${filename}.`, "ok");
  }

  initState();
  renderCards();

  for (const btn of document.querySelectorAll(".filter-btn")) {
    btn.addEventListener("click", () => applyFilter(btn.dataset.filter));
  }

  document.getElementById("downloadBtn").addEventListener("click", downloadCsv);

  const fileInput = document.getElementById("csvFileInput");
  document.getElementById("importCsvBtn").addEventListener("click", () => {
    fileInput.value = "";
    fileInput.click();
  });
  fileInput.addEventListener("change", async (ev) => {
    const file = ev.target.files && ev.target.files[0];
    if (!file) return;
    const text = await file.text();
    importCsvText(text, file.name);
  });

  document.getElementById("clearBtn").addEventListener("click", () => {
    if (!window.confirm("Reset all saved labels and notes in this browser?")) return;
    for (const w of WINDOWS) {
      stateByIndex.set(w.index, { label: "", speed_up_ok: "", note: "" });
      updateCardDOM(w.index);
    }
    if (storageAvailable) {
      try {
        window.localStorage.removeItem(STORAGE_KEY);
      } catch (_err) {
        // Ignore storage cleanup error.
      }
    }
    updateProgress();
    showStatus("Cleared saved browser annotations.", "ok");
  });
})();
</script>
</body>
</html>
"""

    return (
        template.replace("__TOTAL__", html.escape(str(total_count)))
        .replace("__WINDOWS_JSON__", windows_json)
        .replace("__CSV_HEADER__", header_json)
    )


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Export blind 10s preview clips, 5-frame contact sheets, and labeling HTML UI."
    )
    parser.add_argument(
        "--out",
        required=True,
        help="Output directory outside the repository root (e.g. /tmp/concat-spike-9.6-review).",
    )
    parser.add_argument(
        "--csv",
        default=str(DEFAULT_CSV_PATH),
        help=f"Path to blind label-sheet.csv (default: {DEFAULT_CSV_PATH}).",
    )
    parser.add_argument(
        "--video",
        default=str(DEFAULT_VIDEO_PATH),
        help="Path to read-only source video.",
    )
    parser.add_argument(
        "--workers",
        type=int,
        default=4,
        help="Number of concurrent ffmpeg worker threads (default: 4).",
    )
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    t0 = time.monotonic()

    if shutil.which("ffmpeg") is None:
        print("Error: ffmpeg not found on PATH.", file=sys.stderr)
        return 1
    if args.workers < 1:
        print("Error: --workers must be >= 1.", file=sys.stderr)
        return 1

    repo_root = find_repo_root(Path(__file__))
    try:
        out_dir = validate_out_outside_repo(args.out, repo_root)
    except ValueError as exc:
        print(f"Error: {exc}", file=sys.stderr)
        return 2

    csv_path = Path(args.csv).expanduser().resolve()
    video_path = Path(args.video).expanduser().resolve()
    if not video_path.is_file():
        print(f"Error: source video not found: {video_path}", file=sys.stderr)
        return 1

    windows = load_blind_windows(csv_path)

    clips_dir = out_dir / "clips"
    sheets_dir = out_dir / "sheets"
    clips_dir.mkdir(parents=True, exist_ok=True)
    sheets_dir.mkdir(parents=True, exist_ok=True)

    total_clip_bytes = 0
    total_sheet_bytes = 0
    completed = 0

    with concurrent.futures.ThreadPoolExecutor(max_workers=args.workers) as pool:
        futures = {
            pool.submit(process_window, video_path, out_dir, window): window
            for window in windows
        }
        for future in concurrent.futures.as_completed(futures):
            window = futures[future]
            idx, clip_bytes, sheet_bytes = future.result()
            total_clip_bytes += clip_bytes
            total_sheet_bytes += sheet_bytes
            completed += 1
            if completed % 10 == 0 or completed == len(windows):
                print(
                    f"[{completed}/{len(windows)}] w{idx:04d} "
                    f"(clip={clip_bytes // 1024}KiB, sheet={sheet_bytes // 1024}KiB)"
                )

    index_path = out_dir / "index.html"
    index_html = render_index_html(windows)
    tmp_index = out_dir / ".index.html.tmp"
    try:
        tmp_index.write_text(index_html, encoding="utf-8")
        os.replace(tmp_index, index_path)
    finally:
        if tmp_index.exists():
            tmp_index.unlink(missing_ok=True)

    html_bytes = index_path.stat().st_size
    total_bytes = total_clip_bytes + total_sheet_bytes + html_bytes
    elapsed = time.monotonic() - t0
    print(
        f"Done in {elapsed:.2f}s -> {out_dir}\n"
        f"  clips:  {len(windows)} files ({total_clip_bytes / (1024 * 1024):.2f} MiB)\n"
        f"  sheets: {len(windows)} files ({total_sheet_bytes / (1024 * 1024):.2f} MiB)\n"
        f"  html:   1 file ({html_bytes / 1024:.1f} KiB)\n"
        f"  total:  {total_bytes / (1024 * 1024):.2f} MiB"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

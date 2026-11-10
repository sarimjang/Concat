"""Build a local review of where ocr_redaction redacts more than the hand-made redactions.

Three steps, each rerunnable:

  analyze  rows of over-redaction from one result and the project's ground truth
           (gt_compare.truth): time with a span on and no ground truth active, split
           per span into runs and by cause (hit, held, persisted), plus moments where a
           span reaches far outside the ground-truth box active then; and an estimate of
           capping `persisted` at 60, 120 and 300 s.
  render   through `concat --mcp headless`: copies the project's concat.json into
           <review>/project, adds a timeline playing the whole media from 0 (timeline time
           is source time), renders frames before and after `addRedactionLayers` (one call
           per rule), adds a marker per row, saves. Frames go to a scratch folder.
  page     outlines the boxes on the rendered frames, writes <review>/review.html with a
           verdict bar under every figure (可以 / 不行 / 該遮但框太大 and a note, kept in the
           browser, copied or downloaded as text in the user-verdicts format).

With --verdicts (verdicts.py --json of this result), analyze also lists the moments the user
judged last round, and render and page show them again with this result's masks and score.

  python3 review.py analyze --project ~/Desktop/Concat/on-and-above/concat.json \
      --result <run>/result.json --out <scratch>/rows.json [--verdicts <scored>.json --label r4]
  python3 review.py render --bin src/target/quick/concat --project ~/Desktop/Concat/on-and-above \
      --rows <scratch>/rows.json --result <run>/result.json --review ~/Desktop/Concat/ocr-review-20261110 \
      --scratch <scratch>
  python3 review.py page --rows <scratch>/rows.json --frames <scratch>/frames \
      --review ~/Desktop/Concat/ocr-review-20261110 --title "round 3"

No frame is written into this repository; the frames and the page live under --review
and --scratch.
"""
import argparse
import json
import shutil
import time
from pathlib import Path

from gt_compare import GRID, capped, cells, truth

STEP = 0.5
SHORT = 5.0
SPATIAL_MIN = 0.10
SPATIAL_SHOW = 0.20
CAPS = [60, 120, 300]
FRAME_W, FRAME_H = 1920, 1080


def samples_of(span):
    t, out = span["sourceStart"], []
    while t < span["sourceEnd"]:
        out.append(round(t, 6))
        t += STEP
    return out


def inside(t, stretches):
    return any(s["from"] - 1e-6 <= t <= s["to"] + 1e-6 for s in stretches or [])


def cause_of(span, t):
    if inside(t, span.get("persisted")):
        return "persisted"
    if inside(t, span.get("held")):
        return "held"
    return "hit"


def runs(points):
    out = []
    for p in points:
        if out and p["t"] - out[-1][-1]["t"] <= STEP * 1.5:
            out[-1].append(p)
        else:
            out.append([p])
    return out


def rect_list(r):
    return [r["x0"], r["y0"], r["x1"], r["y1"]]


def area_share(r):
    return (r["x1"] - r["x0"]) * (r["y1"] - r["y0"]) / (FRAME_W * FRAME_H)


def active_truth(gts, t):
    return [g for g in gts if g["sourceStart"] <= t <= g["sourceEnd"]]


def over_rows(spans, gts):
    temporal, spatial = [], []
    frame_cells = (FRAME_W // GRID) * (FRAME_H // GRID)
    for span in spans:
        mine = cells(rect_list(span["rect"]))
        idle, beside = [], []
        for t in samples_of(span):
            on = active_truth(gts, t)
            if not on:
                idle.append({"t": t, "cause": cause_of(span, t)})
                continue
            gt_cells = set()
            for g in on:
                gt_cells |= cells(g["rect"])
            outside = len(mine - gt_cells) / frame_cells
            if outside >= SPATIAL_MIN:
                beside.append({"t": t, "cause": cause_of(span, t), "outside": outside,
                               "truth": [g["id"] for g in on], "truthRects": [g["rect"] for g in on]})
        base = {"span": span["id"], "rule": span["rule"], "rect": span["rect"],
                "screenShare": round(area_share(span["rect"]), 3)}
        for run in runs(idle):
            causes = {}
            for p in run:
                causes[p["cause"]] = causes.get(p["cause"], 0) + STEP
            temporal.append({**base, "kind": "time", "from": run[0]["t"], "to": run[-1]["t"] + STEP,
                             "seconds": len(run) * STEP, "causes": causes})
        for run in runs(beside):
            causes = {}
            for p in run:
                causes[p["cause"]] = causes.get(p["cause"], 0) + STEP
            spatial.append({**base, "kind": "space", "from": run[0]["t"], "to": run[-1]["t"] + STEP,
                            "seconds": len(run) * STEP, "causes": causes,
                            "outsideShare": round(sum(p["outside"] for p in run) / len(run), 3),
                            "truth": sorted({i for p in run for i in p["truth"]}),
                            "truthRects": run[len(run) // 2]["truthRects"]})
    temporal.sort(key=lambda r: -r["seconds"])
    spatial.sort(key=lambda r: -r["seconds"] * r["outsideShare"])
    return temporal, spatial


def coverage(spans, gts):
    rows = []
    for gt in gts:
        want = cells(gt["rect"])
        n = full = 0
        missed = []
        t = gt["sourceStart"]
        while t < gt["sourceEnd"]:
            have = set()
            for s in spans:
                if s["sourceStart"] <= t <= s["sourceEnd"]:
                    have |= cells(rect_list(s["rect"]))
            n += 1
            if len(want & have) / max(1, len(want)) >= 0.999:
                full += 1
            else:
                missed.append(round(t, 2))
            t += STEP
        rows.append({"id": gt["id"], "samples": n, "uncovered": n - full, "firstUncovered": missed[:3]})
    moments = {}
    for s in spans:
        t = s["sourceStart"]
        while t < s["sourceEnd"]:
            moments[round(t / STEP)] = bool(active_truth(gts, t))
            t += STEP
    return {"redactedSeconds": len(moments) * STEP,
            "noTruthSeconds": sum(not v for v in moments.values()) * STEP,
            "uncoveredSamples": sum(r["uncovered"] for r in rows),
            "leaking": [r for r in rows if r["uncovered"]]}


def cap_causal(spans, cap, every):
    """Persisted samples kept only within `cap` s after the last hit before them."""
    out = []
    for span in spans:
        if not span.get("persisted"):
            out.append(span)
            continue
        last, keep = None, []
        for t in samples_of(span):
            cause = cause_of(span, t)
            if cause == "hit":
                last = t
            if cause != "persisted" or last is not None and t - last <= cap + 1e-6:
                keep.append(t)
        piece = []
        for x in keep + [None]:
            if piece and (x is None or x - piece[-1] > every * 1.5):
                out.append({**span, "sourceStart": piece[0], "sourceEnd": min(span["sourceEnd"], piece[-1] + every)})
                piece = []
            if x is not None:
                piece.append(x)
    return out


def cap_nearest(spans, cap, every):
    """gt_compare.capped with persisted counted as held: kept within `cap` s of the nearest hit."""
    merged = [{**s, "held": (s.get("held") or []) + (s.get("persisted") or [])} for s in spans]
    return capped(merged, cap, every)


def per_rule(spans, gts):
    out = {}
    for rule in sorted({s["rule"] for s in spans}):
        c = coverage([s for s in spans if s["rule"] == rule], gts)
        out[rule] = {"redactedSeconds": c["redactedSeconds"], "noTruthSeconds": c["noTruthSeconds"]}
    return out


def by_cause(temporal):
    out = {}
    for row in temporal:
        for cause, sec in row["causes"].items():
            out[cause] = out.get(cause, 0) + sec
    return out


def analyze(args):
    document = json.loads(Path(args.project).expanduser().read_text())
    result = json.loads(Path(args.result).read_text())
    spans, every = result["spans"], result["report"]["every"]
    gts = truth(document, None, None)
    temporal, spatial = over_rows(spans, gts)
    base = coverage(spans, gts)
    caps = []
    for cap in CAPS:
        causal = coverage(cap_causal(spans, cap, every), gts)
        nearest = coverage(cap_nearest(spans, cap, every), gts)
        caps.append({"cap": cap, "causal": causal, "nearest": nearest})
    long_rows = [r for r in temporal if r["seconds"] >= SHORT]
    short_rows = [r for r in temporal if r["seconds"] < SHORT]
    out = {"every": every, "end": result["report"]["end"], "truth": gts, "spans": spans, "base": base,
           "perRule": per_rule(spans, gts), "byCause": by_cause(temporal), "caps": caps,
           "temporal": long_rows,
           "short": {"rows": len(short_rows), "seconds": sum(r["seconds"] for r in short_rows),
                     "byRule": {k: sum(r["seconds"] for r in short_rows if r["rule"] == k)
                                for k in sorted({r["rule"] for r in short_rows})}},
           "spatial": [r for r in spatial if r["seconds"] >= SHORT],
           "recheck": recheck(args.verdicts, args.label) if args.verdicts else []}
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=1))
    print(json.dumps({"base": {k: base[k] for k in ("redactedSeconds", "noTruthSeconds", "uncoveredSamples")},
                      "rows": len(long_rows), "short": out["short"], "spatial": len(out["spatial"]),
                      "caps": [{"cap": c["cap"], **{m: {k: c[m][k] for k in ("noTruthSeconds", "uncoveredSamples")}
                                                     for m in ("causal", "nearest")}} for c in caps]},
                     ensure_ascii=False))


def recheck(path, label):
    """The moments the user judged, with this result's score for each of their verdicts."""
    scored = json.loads(Path(path).read_text())[label]["verdicts"]
    by_time = {}
    for v in scored:
        by_time.setdefault(v["t"], []).append(v)
    return [{"t": t, "verdicts": vs} for t, vs in sorted(by_time.items())]


def frame_times(row):
    a, b = row["from"], row["to"]
    pad = min(1.0, (b - a) / 4)
    ends = [round(a + pad, 1), round(b - pad, 1)]
    return ends if b - a < 60 else [ends[0], round((a + b) / 2, 1), ends[1]]


def listed_rows(rows):
    return rows["temporal"] + [r for r in rows["spatial"] if r["outsideShare"] >= SPATIAL_SHOW]


def render(args):
    import importlib.util
    here = Path(__file__).resolve().parent
    spec = importlib.util.spec_from_file_location(
        "concat_verify", here.parents[2] / ".claude/skills/verify-concat/scripts/concat-verify.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    rows = json.loads(Path(args.rows).read_text())
    review, scratch = Path(args.review).expanduser().resolve(), Path(args.scratch).resolve()
    frames = scratch / "frames"
    project = review / "project"
    project.mkdir(parents=True, exist_ok=True)
    frames.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(Path(args.project).expanduser() / "concat.json", project / "concat.json")
    lay = {"RUN": scratch, "HOME": scratch / "home", "WORK": review, "EVIDENCE": frames}
    session = module.Session(Path(args.bin).resolve(), lay, 19, scratch / "engine.log", scratch / "transcript.jsonl")

    def tool(name, arguments, timeout=600):
        reply = session.tool(name, {"path": str(project), **arguments}, timeout=timeout)
        assert not reply.get("isError"), (name, reply)
        return reply.get("structuredContent") or {}

    def edit(command):
        return tool("edit_apply", {"command": command})

    listed = listed_rows(rows)
    shots = [(f"{i:02d}", t) for i, row in enumerate(listed) for t in frame_times(row)]
    shots += [("v", item["t"]) for item in rows.get("recheck", [])]
    try:
        session.handshake()
        tool("project_open", {})
        edit({"op": "addTimeline"})
        timeline = tool("timeline_read", {})["timeline"]
        edit({"op": "renameTimeline", "timelineId": timeline["id"], "name": "OCR 審查（素材原時間）"})
        edit({"op": "addClip", "mediaId": "m1", "trackId": timeline["tracks"][0]["id"], "start": 0.0})
        timeline = tool("timeline_read", {})["timeline"]
        clip = timeline["clips"][0]
        print(json.dumps({"timeline": timeline["id"], "clips": len(timeline["clips"]),
                          "clip": {k: clip.get(k) for k in ("start", "duration", "sourceStart")}}), flush=True)
        assert len(timeline["clips"]) == 1 and clip["start"] == 0 and clip["sourceStart"] == 0, clip
        for phase in ("before", "after"):
            if phase == "after":
                for rule in sorted({s["rule"] for s in rows["spans"]}):
                    edit({"op": "addRedactionLayers", "mediaId": "m1", "name": f"OCR {rule}",
                          "spans": [s for s in rows["spans"] if s["rule"] == rule]})
            began = time.time()
            for n, (i, t) in enumerate(shots):
                out = frames / f"{phase}-{i}-{t:.1f}.png"
                if not out.exists():
                    tool("preview_frame", {"time": t, "width": 960, "height": 540, "output": str(out)})
                print(f"{phase} {n + 1}/{len(shots)} {time.time() - began:.0f} s", flush=True)
        for i, row in enumerate(listed):
            kind = "時間" if row["kind"] == "time" else "空間"
            tool("marker_add", {"time": row["from"], "label": f"#{i + 1} {kind}多遮 {row['rule']} {row['span']}",
                                "kind": "note"})
        tool("project_save", {})
        timeline = tool("timeline_read", {})["timeline"]
        layers = [c for c in timeline["clips"] if c.get("kind") == "layer"]
        print(json.dumps({"layers": len(layers), "layerSeconds": round(sum(c["duration"] for c in layers), 1),
                          "markers": len(timeline.get("markers") or [])}), flush=True)
    finally:
        session.close()


CAUSE_TC = {"persisted": "沿用（persisted）", "held": "保留（hold）", "hit": "命中（關鍵字或 anchor）"}


def hms(t):
    t = round(t)
    return f"{t // 3600}:{t % 3600 // 60:02d}:{t % 60:02d}"


def secs(x):
    return f"{x:,.1f} s".replace(".0 s", " s")


def causes_tc(causes):
    order = sorted(causes.items(), key=lambda kv: -kv[1])
    return "、".join(f"{CAUSE_TC[k]} {secs(v)}" for k, v in order)


def annotate(src, dst, rects, gts, t):
    from PIL import Image, ImageDraw
    image = Image.open(src).convert("RGB")
    sx, sy = image.width / FRAME_W, image.height / FRAME_H
    draw = ImageDraw.Draw(image)
    for g in active_truth(gts, t):
        x0, y0, x1, y1 = g["rect"]
        draw.rectangle([x0 * sx, y0 * sy, x1 * sx - 1, y1 * sy - 1], outline=(0, 200, 90), width=2)
    for r in rects:
        draw.rectangle([r["x0"] * sx, r["y0"] * sy, r["x1"] * sx - 1, r["y1"] * sy - 1], outline=(255, 40, 40), width=3)
    image.save(dst, "JPEG", quality=78)


VERDICT_CSS = """
.verdict{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin:6px 0 20px;padding:8px;border:1px dashed var(--muted);border-radius:8px}
.verdict button{font-size:14px;padding:5px 10px;border-radius:6px;border:1px solid var(--muted);background:var(--card);color:var(--fg);cursor:pointer}
.verdict button.on[data-v="ok"]{background:#2e7d32;color:#fff;border-color:#2e7d32}
.verdict button.on[data-v="remove"]{background:#c62828;color:#fff;border-color:#c62828}
.verdict button.on[data-v="shrink"]{background:#ef6c00;color:#fff;border-color:#ef6c00}
.verdict input{flex:1;min-width:160px;font-size:13px;padding:5px;border:1px solid var(--line);border-radius:6px;background:var(--card);color:var(--fg)}
.secall{font-size:13px;margin:4px 0 8px;color:var(--muted)}
.secall button{font-size:12px;padding:3px 8px;margin-left:4px;cursor:pointer}
#vbar{position:fixed;left:0;right:0;bottom:0;background:#222;color:#fff;padding:10px 16px;display:flex;gap:10px;align-items:center;flex-wrap:wrap;z-index:9}
#vbar button{font-size:15px;padding:6px 12px;border-radius:6px;border:0;cursor:pointer}
#vout{width:100%;height:90px;display:none;font-size:12px}
body{padding-bottom:140px}
"""

VERDICT_JS = """
(function(){
var PAGE=__PAGE__, KEY=PAGE+"-fig", st={};
try{st=JSON.parse(localStorage.getItem(KEY)||"{}")}catch(e){}
function save(){try{localStorage.setItem(KEY,JSON.stringify(st))}catch(e){}count()}
var LABEL={ok:"可以",remove:"不行（不該遮）",shrink:"該遮但框太大"};
var items=[];
[].forEach.call(document.querySelectorAll('section[id^="r"],section[id^="v"]'),function(sec){
  var title=((sec.querySelector("h3")||{}).textContent||sec.id).trim();
  var figs=[].slice.call(sec.querySelectorAll("figure"));
  var painters=[];
  figs.forEach(function(fig,i){
    var id=sec.id+"-"+(i+1), cap=((fig.querySelector("figcaption")||{}).textContent||"").split("左：")[0].trim();
    var box=document.createElement("div"); box.className="verdict";
    var tag=document.createElement("span"); tag.textContent="此圖 "+cap+"："; tag.style.fontSize="13px"; box.appendChild(tag);
    Object.keys(LABEL).forEach(function(v){
      var b=document.createElement("button"); b.textContent=LABEL[v]; b.dataset.v=v;
      b.onclick=function(){ st[id]=st[id]||{}; st[id].v=(st[id].v===v?null:v); paint(); save(); };
      box.appendChild(b);
    });
    var n=document.createElement("input"); n.placeholder="備註（選填）";
    n.value=(st[id]&&st[id].note)||""; n.oninput=function(){st[id]=st[id]||{}; st[id].note=n.value; save();};
    box.appendChild(n);
    function paint(){[].forEach.call(box.querySelectorAll("button"),function(b){b.classList.toggle("on",!!(st[id]&&st[id].v===b.dataset.v))})}
    paint(); painters.push(function(v){st[id]=st[id]||{}; st[id].v=v; paint();});
    fig.parentNode.insertBefore(box,fig.nextSibling);
    items.push({id:id,title:title,cap:cap});
  });
  if(figs.length>1){
    var all=document.createElement("div"); all.className="secall"; all.textContent="這一段全部套用：";
    Object.keys(LABEL).forEach(function(v){var b=document.createElement("button"); b.textContent=LABEL[v];
      b.onclick=function(){painters.forEach(function(f){f(v)}); save();}; all.appendChild(b);});
    var h=sec.querySelector("h3"); if(h){h.parentNode.insertBefore(all,h.nextSibling)}
  }
});
var bar=document.createElement("div"); bar.id="vbar";
bar.innerHTML='<span id="vcount"></span><button id="vcopy" style="background:#4caf50;color:#fff">複製結果給 Claude</button><button id="vdl" style="background:#1976d2;color:#fff">下載結果檔</button><textarea id="vout" readonly></textarea>';
document.body.appendChild(bar);
function text(){
  var lines=["OCR 審查結果（逐圖，"+PAGE+"）"];
  items.forEach(function(it){var x=st[it.id]; if(!x||(!x.v&&!x.note))return;
    lines.push(it.title+" ｜ 圖 "+it.cap+" → "+(x.v?LABEL[x.v]:"（未選）")+(x.note?"；備註："+x.note:""));});
  return lines.join("\\n");
}
function count(){var d=items.filter(function(it){return st[it.id]&&st[it.id].v}).length;
  document.getElementById("vcount").textContent="已判斷 "+d+" / "+items.length+" 張圖";}
function flash(m){var c=document.getElementById("vcount"); c.textContent=m; setTimeout(count,3000)}
document.getElementById("vcopy").onclick=function(){
  var t=text(), o=document.getElementById("vout"); o.value=t; o.style.display="block";
  if(navigator.clipboard){navigator.clipboard.writeText(t).then(function(){flash("已複製，回到 Claude 貼上即可")},function(){o.select();flash("請手動複製下方文字")})}else{o.select()}
};
document.getElementById("vdl").onclick=function(){
  var blob=new Blob([JSON.stringify({page:PAGE,granularity:"figure",verdicts:st,text:text()},null,2)],{type:"application/json"});
  var a=document.createElement("a"); a.href=URL.createObjectURL(blob); a.download="ocr-review-verdicts.json"; a.click();
  flash("已存到「下載」資料夾：ocr-review-verdicts.json");
};
count();
})();
"""


def verdict_ui(page_name):
    """The verdict bar under each figure, as the round-2 page had it injected by hand."""
    return f"<style>{VERDICT_CSS}</style>\n<script>{VERDICT_JS.replace('__PAGE__', json.dumps(page_name))}</script>"


def page(args):
    import html
    rows = json.loads(Path(args.rows).read_text())
    review, frames = Path(args.review).expanduser(), Path(args.frames)
    img = review / "img"
    img.mkdir(parents=True, exist_ok=True)
    gts = rows["truth"]
    listed = listed_rows(rows)
    base = rows["base"]
    esc = html.escape

    def figure(i, row):
        out = []
        for t in frame_times(row):
            pair = []
            for phase in ("before", "after"):
                name = f"{i + 1:02d}-{t:.1f}-{phase}.jpg"
                annotate(frames / f"{phase}-{i:02d}-{t:.1f}.png", img / name, [row["rect"]], gts, t)
                pair.append(f'<img loading="lazy" src="img/{name}" alt="{phase} {hms(t)}">')
            out.append(f'<figure><div class="pair">{"".join(pair)}</div>'
                       f'<figcaption>{hms(t)}（{t:.1f} s）左：原始畫面　右：Concat 渲染的打碼</figcaption></figure>')
        return "".join(out)

    def section(i, row):
        kind = "時間多遮" if row["kind"] == "time" else "空間多遮"
        extra = ""
        if row["kind"] == "space":
            extra = (f"<li>同時有效的 GT：{esc(', '.join(row['truth']))}；框外多遮平均佔畫面 "
                     f"{row['outsideShare'] * 100:.0f}%</li>")
        return (f'<section id="r{i + 1}"><h3>#{i + 1} {kind}　{hms(row["from"])}–{hms(row["to"])}</h3><ul>'
                f"<li>長度 {secs(row['seconds'])}；規則 <code>{esc(row['rule'])}</code>；時段 <code>{row['span']}</code></li>"
                f"<li>原因：{causes_tc(row['causes'])}</li>"
                f"<li>遮罩佔畫面 {row['screenShare'] * 100:.0f}%（x {row['rect']['x0']:.0f}–{row['rect']['x1']:.0f}，"
                f"y {row['rect']['y0']:.0f}–{row['rect']['y1']:.0f}）</li>{extra}</ul>{figure(i, row)}</section>")

    verdict_word = {"no": "不行（不該遮）", "big": "該遮但框太大"}

    def again(n, item):
        t = item["t"]
        rects = [sp["rect"] for sp in rows["spans"] if sp["sourceStart"] <= t <= sp["sourceEnd"]]
        pair = []
        for phase in ("before", "after"):
            name = f"v-{t:.1f}-{phase}.jpg"
            annotate(frames / f"{phase}-v-{t:.1f}.png", img / name, rects, gts, t)
            pair.append(f'<img loading="lazy" src="img/{name}" alt="{phase} {hms(t)}">')
        lines = "".join(
            f"<li>#{v['row']}（{esc(v['rule'])}）上次判斷「{verdict_word[v['verdict']]}」"
            f"{('，備註：' + esc(v['note'])) if v['note'] else ''} → 本輪"
            f"{'<b>符合</b>' if v['pass'] else '<b>不符合</b>：' + esc(v['why'])}</li>"
            for v in item["verdicts"])
        return (f'<section id="v{n + 1}"><h3>上次判斷的時刻 {hms(t)}（{t:.1f} s）</h3><ul>{lines}</ul>'
                f'<figure><div class="pair">{"".join(pair)}</div><figcaption>{hms(t)}（{t:.1f} s）'
                f"左：原始畫面　右：Concat 渲染的打碼（紅框：此刻所有 OCR 遮罩）</figcaption></figure></section>")

    recheck_items = rows.get("recheck", [])
    recheck_pass = sum(v["pass"] for item in recheck_items for v in item["verdicts"])
    recheck_total = sum(len(item["verdicts"]) for item in recheck_items)
    recheck_html = ""
    if recheck_items:
        recheck_html = (f"<h2>上次逐圖判斷的時刻，換成本輪的遮罩</h2><p class=\"muted\">上次判斷「不行」或「該遮但框太大」的 "
                        f"{recheck_total} 張圖（{len(recheck_items)} 個時刻），本輪符合 {recheck_pass} 張。判定方法見 "
                        f"<code>verdicts.py</code>：「不行」是該列的紅框裡沒有遮罩；「該遮但框太大」是私密內容被蓋住、"
                        f"遮罩超出允許範圍不到 15%。</p>" + "".join(again(n, item) for n, item in enumerate(recheck_items)))

    def line(i, row):
        kind = "時間" if row["kind"] == "time" else "空間"
        return (f'<tr><td><a href="#r{i + 1}">#{i + 1}</a></td><td>{kind}</td><td>{hms(row["from"])}–{hms(row["to"])}</td>'
                f"<td class=n>{secs(row['seconds'])}</td><td><code>{esc(row['rule'])}</code> {row['span']}</td>"
                f"<td>{causes_tc(row['causes'])}</td><td class=n>{row['screenShare'] * 100:.0f}%</td></tr>")

    rule_rows = "".join(f"<tr><td><code>{esc(k)}</code></td><td class=n>{secs(v['redactedSeconds'])}</td>"
                        f"<td class=n>{secs(v['noTruthSeconds'])}</td></tr>" for k, v in rows["perRule"].items())
    cause_rows = "".join(f"<tr><td>{CAUSE_TC[k]}</td><td class=n>{secs(v)}</td></tr>"
                         for k, v in sorted(rows["byCause"].items(), key=lambda kv: -kv[1]))

    def leaks(c):
        if not c["leaking"]:
            return "無"
        return "、".join(f"{r['id']} {r['uncovered']} 個（{hms(r['firstUncovered'][0])} 起）" for r in c["leaking"])

    cap_rows = [(f"<tr><td>不設上限（現況）</td><td class=n>{secs(base['noTruthSeconds'])}</td><td class=n>0</td>"
                 f"<td class=n>{base['uncoveredSamples']}</td><td>無</td><td class=n>{base['uncoveredSamples']}</td></tr>")]
    for c in rows["caps"]:
        a, b = c["causal"], c["nearest"]
        cap_rows.append(f"<tr><td>{c['cap']} s</td><td class=n>{secs(a['noTruthSeconds'])}</td>"
                        f"<td class=n>{secs(base['noTruthSeconds'] - a['noTruthSeconds'])}</td>"
                        f"<td class=n>{a['uncoveredSamples']}</td><td>{leaks(a)}</td>"
                        f"<td class=n>{b['uncoveredSamples']}</td></tr>")
    caps_html = ""
    if any(sp.get("persisted") for sp in rows["spans"]):
        caps_html = f"""<h3>如果給「沿用」設上限（估計值）</h3>
<div class="box scroll"><table>
<tr><th>上限</th><th class=n>無 GT 秒數</th><th class=n>少遮</th><th class=n>漏遮取樣點</th><th>漏遮的 GT 段</th><th class=n>漏遮（寬鬆算法）</th></tr>
{''.join(cap_rows)}</table>
<p class="muted">估計值，不是重跑 OCR。用最終結果，把每個時段裡「沿用」的取樣點只留下距上一次命中 N 秒以內的部分，再用 <code>gt_compare.py</code> 的覆蓋判定重算。寬鬆算法是 <code>gt_compare.py --hold-cap</code> 的做法（離前後任一命中 N 秒內都留），漏遮只會更少，是下限。<code>--hold-cap</code> 本身只截 <code>held</code>，不截 <code>persisted</code>，所以這裡把沿用併入 held 來算。</p></div>

"""
    short = rows["short"]
    short_rule = "、".join(f"<code>{esc(k)}</code> {secs(v)}" for k, v in short["byRule"].items())
    body = f"""<!doctype html>
<html lang="zh-Hant"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>OCR 多遮審查 {esc(args.title)}</title>
<style>
:root {{ --bg:#fbfbfa; --fg:#1d1d1f; --muted:#6b6b70; --line:#e2e2e0; --card:#fff; --accent:#c62828; }}
@media (prefers-color-scheme: dark) {{ :root:not([data-theme="light"]) {{ --bg:#161617; --fg:#ececec; --muted:#9a9aa0; --line:#333336; --card:#1f1f21; --accent:#ff6b6b; }} }}
:root[data-theme="dark"] {{ --bg:#161617; --fg:#ececec; --muted:#9a9aa0; --line:#333336; --card:#1f1f21; --accent:#ff6b6b; }}
* {{ box-sizing:border-box; }}
body {{ margin:0; background:var(--bg); color:var(--fg); font:15px/1.6 -apple-system,"PingFang TC","Noto Sans TC",sans-serif; }}
main {{ max-width:1180px; margin:0 auto; padding:20px 16px 60px; }}
h1 {{ font-size:22px; margin:0 0 4px; }} h2 {{ font-size:18px; margin:32px 0 8px; }} h3 {{ font-size:16px; margin:0 0 6px; }}
.muted {{ color:var(--muted); }}
.box {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:12px 16px; margin:12px 0; }}
.scroll {{ overflow-x:auto; }}
table {{ border-collapse:collapse; width:100%; font-size:14px; }}
th, td {{ text-align:left; padding:6px 8px; border-bottom:1px solid var(--line); vertical-align:top; }}
td.n {{ text-align:right; white-space:nowrap; font-variant-numeric:tabular-nums; }}
code {{ font-size:13px; }}
section {{ background:var(--card); border:1px solid var(--line); border-radius:10px; padding:14px 16px; margin:16px 0; }}
section ul {{ margin:0 0 10px; padding-left:20px; }}
figure {{ margin:10px 0; }}
.pair {{ display:grid; grid-template-columns:1fr 1fr; gap:6px; }}
.pair img {{ width:100%; height:auto; display:block; border-radius:4px; }}
figcaption {{ font-size:13px; color:var(--muted); margin-top:4px; }}
.key span {{ display:inline-block; width:14px; height:10px; border:3px solid; margin-right:4px; vertical-align:middle; }}
a {{ color:var(--accent); }}
@media (max-width:700px) {{ .pair {{ grid-template-columns:1fr; }} }}
</style></head><body><main>
<h1>OCR 自動打碼：多遮審查（{esc(args.title)}）</h1>
<p class="muted">素材：經理人 AI Agentic工作術（10,230.6 s）。OCR 結果：{esc(args.title)}（{len(rows['spans'])} 個時段）。對照：專案裡 21 段手做馬賽克（GT）。時間一律是素材原始時間。</p>

<div class="box"><b>在 Concat 打開審查專案</b><ol>
<li>用 <code>change/ocr-redaction</code> 分支建出的 Concat（舊版可能讀不懂打碼 Layer）開啟專案資料夾 <code>{esc(str(review / 'project'))}</code>。</li>
<li>視窗標題仍會顯示專案名稱 on-and-above，這是複本，不是原專案。切到時間軸分頁「OCR 審查（素材原時間）」。這條時間軸從 0 s 播整支素材，時間軸時間等於素材時間，所以下表的時間可以直接跳。</li>
<li>最上面幾條 lane 是 OCR 打碼 Layer，名稱是 {'、'.join(f'<code>OCR {esc(k)}</code>' for k in rows['perRule'])}。</li>
<li>每列多遮在起點有一個標記「#編號 …」，編號和本頁相同。</li>
<li>原本的 EP1–EP3 時間軸沒改過；手做馬賽克（GT）在那三條時間軸上。素材是以絕對路徑引用，沒有複製。</li>
</ol></div>

<h2>總表</h2>
<div class="box scroll"><table>
<tr><th>項目</th><th class=n>數值</th></tr>
<tr><td>帶遮罩的時間（任一時段開著）</td><td class=n>{secs(base['redactedSeconds'])}</td></tr>
<tr><td>其中 GT 沒有東西要遮（時間多遮，聯集）</td><td class=n><b>{secs(base['noTruthSeconds'])}</b></td></tr>
<tr><td>GT 漏遮的取樣點（每 0.5 s，21 段）</td><td class=n>{base['uncoveredSamples']}</td></tr>
</table></div>

<h3>各規則的貢獻</h3>
<div class="box scroll"><table><tr><th>規則</th><th class=n>帶遮罩</th><th class=n>其中無 GT</th></tr>{rule_rows}</table>
<p class="muted">各規則各自算聯集；不同規則會同時開著，所以加總大於上面的總數。</p></div>

<h3>依原因（時間多遮，逐時段加總）</h3>
<div class="box scroll"><table><tr><th>原因</th><th class=n>秒數</th></tr>{cause_rows}</table>
<p class="muted">逐時段加總，時段重疊處重複計算。命中＝那一刻讀到規則的關鍵字或 anchor（含前後各一個取樣格，以及 bridge 秒內兩次命中之間）；保留＝沒讀到，但框內還有字，最多為規則的 hold 秒；沿用＝上一次命中的框仍在原位，最多為規則的 persist 秒。</p></div>

{caps_html}
<h2>多遮清單</h2>
<p class="muted">時間多遮：時段開著、但沒有任何 GT 段在那一刻有效，依秒數排序。空間多遮：GT 有效、但框外多遮平均至少佔畫面 {SPATIAL_SHOW * 100:.0f}%，依「秒數 × 框外比例」排序。短於 {SHORT:.0f} s 的時間碎段 {short['rows']} 段、共 {secs(short['seconds'])}（{short_rule}），不逐列列出。</p>
<div class="box scroll"><table>
<tr><th>#</th><th>類型</th><th>起訖</th><th class=n>長度</th><th>規則／時段</th><th>原因</th><th class=n>佔畫面</th></tr>
{''.join(line(i, r) for i, r in enumerate(listed))}</table></div>
<p class="key muted"><span style="border-color:#ff2828"></span>OCR 遮罩框　<span style="border-color:#00c85a"></span>同一刻的 GT 框。框線是本頁加上的標註；右圖的馬賽克是 Concat <code>preview_frame</code> 實際渲染（套用 <code>addRedactionLayers</code> 寫入的 Layer）。</p>
{''.join(section(i, r) for i, r in enumerate(listed))}
{recheck_html}
</main>
{verdict_ui(review.name)}
</body></html>
"""
    (review / "review.html").write_text(body)
    print(json.dumps({"sections": len(listed), "images": len(list(img.glob('*.jpg'))),
                      "bytes": sum(f.stat().st_size for f in img.glob('*.jpg'))}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="step", required=True)
    a = sub.add_parser("analyze")
    a.add_argument("--project", required=True)
    a.add_argument("--result", required=True)
    a.add_argument("--out", required=True)
    r = sub.add_parser("render")
    for name in ("--bin", "--project", "--rows", "--review", "--scratch"):
        r.add_argument(name, required=True)
    a.add_argument("--verdicts", help="verdicts.py --json output scoring this result")
    a.add_argument("--label", help="the result's label in that file")
    p = sub.add_parser("page")
    for name in ("--rows", "--frames", "--review"):
        p.add_argument(name, required=True)
    p.add_argument("--title", default="")
    args = parser.parse_args()
    {"analyze": analyze, "render": render, "page": page}[args.step](args)

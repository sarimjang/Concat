#!/usr/bin/env python3
"""Writes features/golden/S2-S7.json (S1 is hand-written: a slice of a real doc).

    golden-scenarios.py [OUT_DIR]   # default: ../features/golden
"""
import json, sys
from pathlib import Path

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "features" / "golden"
P = "${WORK}/G"
VIDEO = {"width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1}


def base(seconds=6.0):
    return [
        {"tool": "project_create", "as": "created", "args": {"location": "${WORK}", "name": "G", "video": VIDEO}},
        {"tool": "media_import", "as": "m", "args": {"path": P, "file": "${FIXTURES}/long1080.mp4"}},
        {"tool": "clip_add", "as": "v", "args": {"path": P, "mediaId": "${steps.m.createdId}",
                                                 "trackId": "${steps.created.timeline.tracks.0.id}", "start": 0.0}},
        {"tool": "clip_trim", "args": {"path": P, "clipId": "${steps.v.createdId}", "edge": "end", "delta": -(60.0 - seconds)}},
    ]


def shape(name, start, dur, style, track=None):
    cmd = {"op": "addShapeClip", "start": start, "duration": dur, "name": name, "style": style}
    if track:
        cmd["trackId"] = track
    else:
        cmd["above"] = True
    return {"tool": "edit_apply", "as": name, "args": {"path": P, "command": cmd}}


def title(name, start, dur, style, offset_y=None):
    a = {"path": P, "start": start, "duration": dur, "above": True, "style": style}
    if offset_y is not None:
        a["offsetY"] = offset_y
    return {"tool": "title_add", "as": name, "args": a}


def xf(name, **kw):
    return {"tool": "clip_transform", "args": {"path": P, "clipId": "${steps.%s.createdId}" % name, **kw}}


def upd(name, **patch):
    return {"tool": "clip_update", "args": {"path": P, "clipId": "${steps.%s.createdId}" % name, "patch": patch}}


def key(name, prop, at, value, ease=None):
    a = {"path": P, "clipId": "${steps.%s.createdId}" % name, "property": prop, "at": at, "value": value}
    if ease:
        a["ease"] = ease
    return {"tool": "keyframe_set", "args": a}


def mask(name, **m):
    return {"tool": "clip_mask", "args": {"path": P, "clipId": "${steps.%s.createdId}" % name, "mask": m}}


EASE = [0.42, 0.0, 0.58, 1.0]
scen = {}

scen["S2"] = {
    "id": "S2", "name": "shapes: rotation, scale, offset, stretch, keyframed position/opacity/scale/rotation",
    "covers": ["B: a still reused across frames while its transform changes", "C: rotated/scaled block bounds"],
    "steps": base() + [
        shape("sqA", 0.5, 4.0, {"kind": "square", "size": 0.2, "fill": "#ff2020"}),
        xf("sqA", rotation=30.0, scale=1.3, offsetX=0.2, offsetY=-0.1),
        shape("ring", 0.0, 6.0, {"kind": "circle", "size": 0.25, "fill": "", "stroke": "#00ffcc", "strokeWidth": 0.02}),
        key("ring", "offsetX", 0.0, -0.35), key("ring", "offsetX", 1.0, 0.35, EASE),
        key("ring", "offsetY", 0.0, 0.25), key("ring", "offsetY", 0.5, -0.25), key("ring", "offsetY", 1.0, 0.25),
        key("ring", "opacity", 0.2, 1.0), key("ring", "opacity", 0.8, 0.3),
        key("ring", "scale", 0.0, 0.5), key("ring", "scale", 1.0, 1.5),
        key("ring", "rotation", 0.0, 0.0), key("ring", "rotation", 1.0, 180.0),
        shape("arrow", 1.0, 4.0, {"kind": "arrow", "size": 0.4, "stroke": "#ffff00", "strokeWidth": 0.03}),
        xf("arrow", rotation=-15.0, offsetX=-0.25, offsetY=0.3, stretchX=2.0),
        shape("tri", 2.0, 3.0, {"kind": "triangle", "size": 0.3, "fill": "#3366ffcc", "stroke": "#ffffff", "strokeWidth": 0.01}),
        xf("tri", offsetX=0.35, offsetY=0.3),
        upd("tri", fadeIn=0.5, fadeOut=0.5),
    ],
}

scen["S3"] = {
    "id": "S3", "name": "titles: fade in/out, plate + wrap + stroke, word-by-word reveal (successive titles), keyed move/scale/rotation/opacity",
    "covers": ["B: a title still under changing opacity", "C: block size vs shadow/stroke/plate margins"],
    "notes": "No shipped effect package reads reveal_order(), so a per-word reveal cannot be built through MCP; "
             "a mask on a title is accepted but not drawn (preview and export ignore it), so no mask wipe either. "
             "The reveal here is three successive titles (WORD / WORD BY / WORD BY WORD, left-aligned at one anchor) "
             "plus an opacity key on the plate title.",
    "steps": base() + [
        title("fade", 0.5, 5.0, {"content": "Fade In / Out", "fontSize": 0.08}, offset_y=0.0),
        upd("fade", fadeIn=1.0, fadeOut=1.0),
        title("plate", 0.0, 6.0, {"content": "多行字幕 plate wrap 測試 with stroke and a long line that wraps",
                                     "fontFamily": "\"Hanken Grotesk\"", "fontSize": 0.035, "fontWeight": 600,
                                     "align": "left", "background": "#202020cc", "maxWidth": 0.3,
                                     "strokeWidth": 0.003, "strokeColor": "#ff0000", "shadow": True}, offset_y=0.3),
        xf("plate", offsetX=-0.25),
        key("plate", "opacity", 0.0, 0.0), key("plate", "opacity", 0.3, 1.0),
        # word-by-word reveal, built as successive titles (see notes)
        title("w1", 0.5, 0.5, {"content": "WORD", "fontSize": 0.07, "color": "#ffd000", "align": "left"}, offset_y=-0.3),
        xf("w1", offsetX=-0.3),
        title("w2", 1.0, 0.5, {"content": "WORD BY", "fontSize": 0.07, "color": "#ffd000", "align": "left"}, offset_y=-0.3),
        xf("w2", offsetX=-0.3),
        title("w3", 1.5, 4.0, {"content": "WORD BY WORD", "fontSize": 0.07, "color": "#ffd000", "align": "left"}, offset_y=-0.3),
        xf("w3", offsetX=-0.3),
        upd("w3", fadeOut=0.5),
        title("mover", 0.0, 6.0, {"content": "MOVING", "fontSize": 0.05, "color": "#00e0ff"}, offset_y=0.15),
        key("mover", "offsetX", 0.0, -0.3), key("mover", "offsetX", 1.0, 0.3, EASE),
        key("mover", "scale", 0.0, 0.8), key("mover", "scale", 1.0, 1.2),
        key("mover", "rotation", 0.0, 0.0), key("mover", "rotation", 1.0, 10.0),
    ],
}

scen["S4"] = {
    "id": "S4", "name": "effects on overlays that spread past the block, and an effect layer over them",
    "covers": ["C: blur/glow reach outside the title/shape block"],
    "steps": base() + [
        title("blurT", 0.0, 6.0, {"content": "BLUR TEXT", "fontSize": 0.08}, offset_y=-0.25),
        upd("blurT", videoEffects=[{"id": "concat.gaussian-blur", "params": {"radius": 40.0}}]),
        shape("blurS", 0.0, 6.0, {"kind": "square", "size": 0.2, "fill": "#ffffff"}),
        xf("blurS", offsetX=-0.3, offsetY=0.1),
        upd("blurS", videoEffects=[{"id": "concat.gaussian-blur", "params": {"radius": 30.0}}]),
        title("glowT", 0.5, 5.0, {"content": "GLOW", "fontSize": 0.1, "color": "#ff60ff"}, offset_y=0.25),
        upd("glowT", videoEffects=[{"id": "concat.glow", "params": {}}]),
        {"tool": "effect_layer_add", "as": "layer", "args": {"path": P, "effectId": "concat.gaussian-blur", "name": "Blur layer", "start": 3.0, "duration": 2.0}},
    ],
}

scen["S5"] = {
    "id": "S5", "name": "overlay sandwiched between video lanes (video - shape - video) + a masked pixelate cover",
    "covers": ["B/C: an overlay that is not the top layer", "privacy: masked mosaic stays covered"],
    "privacy": {"effect": "concat.pixelate"},
    "steps": base() + [
        {"tool": "media_import", "as": "mb", "args": {"path": P, "file": "${FIXTURES}/b.mp4"}},
        {"tool": "track_add", "as": "L2", "args": {"path": P}},
        {"tool": "track_add", "as": "L3", "args": {"path": P}},
        {"tool": "track_add", "as": "L4", "args": {"path": P}},
        shape("mid", 0.0, 6.0, {"kind": "square", "size": 0.5, "fill": "#ff00ff"}, track="${steps.L2.createdId}"),
        xf("mid", offsetX=0.1),
        {"tool": "clip_add", "as": "top", "args": {"path": P, "mediaId": "${steps.mb.createdId}", "trackId": "${steps.L3.createdId}", "start": 1.0}},
        xf("top", scale=0.5, offsetX=0.15, offsetY=0.05),
        {"tool": "clip_add", "as": "cover", "args": {"path": P, "mediaId": "${steps.m.createdId}", "trackId": "${steps.L4.createdId}", "start": 0.0}},
        {"tool": "clip_trim", "args": {"path": P, "clipId": "${steps.cover.createdId}", "edge": "end", "delta": -54.0}},
        upd("cover", videoEffects=[{"id": "concat.pixelate", "params": {"size": 24}}], muted=True),
        mask("cover", shape="rectangle", x=-0.4, y=-0.4, width=0.4, height=0.3, feather=0.0),
    ],
}

s6 = base() + [
    shape("bar", 0.0, 6.0, {"kind": "line", "size": 1.7777777777777777, "fill": "", "stroke": "#ffffff4d", "strokeWidth": 0.0056}),
    xf("bar", offsetY=0.48519),
    shape("prog", 0.0, 6.0, {"kind": "line", "size": 1.7777777777777777, "fill": "", "stroke": "#f97316", "strokeWidth": 0.0056}),
    xf("prog", offsetY=0.48519),
    key("prog", "offsetX", 0.0, -1.0), key("prog", "offsetX", 1.0, -0.2),
]
for i, x in enumerate([-0.347, -0.304, -0.212, -0.036, 0.060, 0.227, 0.273, 0.354]):
    n = f"tick{i}"
    s6 += [shape(n, 0.0, 6.0, {"kind": "square", "size": 0.011, "fill": "#000000", "stroke": "", "strokeWidth": 0.0}),
           xf(n, offsetX=x, offsetY=0.48519)]
for i in range(3):
    n = f"seg{i}"
    s6 += [shape(n, 2.0 * i, 2.0, {"kind": "line", "size": 0.3, "fill": "", "stroke": "#22c55e", "strokeWidth": 0.01}),
           xf(n, offsetX=-0.3 + 0.3 * i, offsetY=0.44)]
scen["S6"] = {
    "id": "S6", "name": "10+ shapes at once (progress bar: rule, keyed fill, 8 ticks, 3 staggered segments)",
    "covers": ["B: many small stills uploaded every frame", "C: tiny blocks, overlapping blocks"],
    "steps": s6,
}

scen["S7"] = {
    "id": "S7", "name": "overlays appearing/disappearing exactly on clip boundaries, off-grid and 1-frame overlays",
    "covers": ["B: cache invalidation at a still's first/last frame", "frame rounding at boundaries"],
    "steps": base(3.0) + [
        {"tool": "media_import", "as": "ma", "args": {"path": P, "file": "${FIXTURES}/a.mp4"}},
        {"tool": "clip_add", "as": "v2", "args": {"path": P, "mediaId": "${steps.ma.createdId}", "trackId": "${steps.created.timeline.tracks.0.id}", "start": 3.0}},
        {"tool": "clip_trim", "args": {"path": P, "clipId": "${steps.v2.createdId}", "edge": "end", "delta": -1.0}},
        {"tool": "clip_frame", "args": {"path": P, "clipId": "${steps.v2.createdId}", "framing": "fill"}},
        shape("toCut", 0.0, 3.0, {"kind": "square", "size": 0.15, "fill": "#ff0000"}),
        xf("toCut", offsetX=-0.35, offsetY=-0.3),
        title("fromCut", 3.0, 3.0, {"content": "FROM CUT TO END", "fontSize": 0.06}, offset_y=0.3),
        shape("offGrid", 2.016, 1.0, {"kind": "circle", "size": 0.15, "fill": "#00ff00"}),
        xf("offGrid", offsetX=0.35, offsetY=-0.3),
        shape("oneFrame", 1.0, 1.0 / 30.0, {"kind": "square", "size": 0.2, "fill": "#0000ff"}),
        title("edges", 0.0, 6.0, {"content": "EDGE FADES", "fontSize": 0.05}, offset_y=-0.1),
        upd("edges", fadeIn=0.5, fadeOut=0.5),
        shape("blink", 1.5, 0.5, {"kind": "triangle", "size": 0.15, "fill": "#ffffff"}),
        xf("blink", offsetX=0.0, offsetY=-0.35),
        upd("blink", fadeIn=0.25, fadeOut=0.25),
    ],
}

for sid, s in scen.items():
    s.setdefault("video", VIDEO)
    s["project"] = P
    (OUT / f"{sid}.json").write_text(json.dumps(s, indent=1, ensure_ascii=False) + "\n")
    print("wrote", OUT / f"{sid}.json", len(s["steps"]), "steps")

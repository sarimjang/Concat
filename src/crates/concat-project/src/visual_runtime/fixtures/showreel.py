#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""Every element of one scene at every output frame, from the formulas of
node-wire-v1.md §5.3 and sample-evaluation-v1.md §3 to §6.

    python3 -B showreel.py > showreel.tsv

Times are exact fractions; numbers are binary64, worked out in the order the
formulas are written in. The scene is the one `sample_table.rs` builds, told
again by hand, and nothing here comes from the crate. A row holds a frame, a
node by its call path (`-` for the frame itself) and what is known of it.
"""
import math
from fractions import Fraction as F

ONE_BELOW = math.nextafter(1.0, 0.0)

def rn(exact):  # int / int rounds once, ties to even
    value = exact.numerator / exact.denominator
    return ONE_BELOW if exact < 1 and value == 1.0 else value

def dec(value):  # the shortest decimal that reads back as `value`
    return F(repr(value))

def stagger(phase, index, delay, span):
    return rn((dec(phase) - dec(index) * dec(delay)) / dec(span))

def bezier(y1, y2, t):  # with x1 = 1/3 and x2 = 2/3 the x of a bezier is t
    u = 1.0 - t
    return 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t

def curve(phase, *keys):  # (at, value), or (at, value, y1, y2) with an ease
    if phase <= keys[0][0]:
        return keys[0][1]
    for a, b in zip(keys, keys[1:]):
        if phase == b[0]:
            return b[1]
        if phase < b[0]:
            local = (phase - a[0]) / (b[0] - a[0])
            local = bezier(b[2], b[3], local) if len(b) > 2 else local
            value = a[1] + (b[1] - a[1]) * local
            return min(max(value, min(a[1], b[1])), max(a[1], b[1]))
    return keys[-1][1]

def line(phase, low, high):
    return curve(phase, (0.0, low), (1.0, high))

# Timestamps in decoding order, 1/90000 s each; the last frame lasts 4000.
PTS = [1000 + 3600 * i + 600 * (i % 3) for i in range(60)]
SHOWN = sorted(PTS)
TIMES = [F(pts - SHOWN[0], 90000) for pts in SHOWN] + [F(SHOWN[-1] - SHOWN[0] + 4000, 90000)]

def told(value):
    if isinstance(value, F):
        return f"{value.numerator}/{value.denominator}"
    return repr(value) if isinstance(value, float) else str(value)

def frame(n):
    rows, frames = {}, []

    def put(node, time, off=None, **known):
        assert node not in rows, node
        rows[node] = dict(time=time, **({"off": off} if off else {}), **known)

    def placed(node, *values):
        names = ["positionX", "positionY", "pivotX", "pivotY", "scaleX", "scaleY", "rotationDeg"]
        rows[node].update({f"{at}.{name}": value for at, item in enumerate(values) for name, value in zip(names, item)})

    # The root: content [0, 8) with speed 1 to 3, eased, which takes 4 s and
    # is stretched to 8 s, from output time 1/2 on.
    instant = F(n, 2)
    x = (instant - F(1, 2)) * F(4, 8) / 4
    now = 4 * (x + 2 * x**3 - x**4)
    phase = rn(now / 8)
    lead = curve(phase, (0.0, 0.2), (0.5, 1.0, 0.1, 0.9), (1.0, 0.4))
    put("top", now, amount=lead)
    put("lead", now, phase=phase)
    put("comp", now)
    whole = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0]
    placed("comp", whole, [10.0, 5.0, 100.0, 50.0, 0.5, 0.5, 15.0], whole)

    # Three tiles that slide, grow, turn and fade in one after the other.
    put("list", now)
    put("lag", now, phase=phase)
    lag, tiles = line(phase, 0.05, 0.15), []
    for index in range(3):
        at = f"rep/{index}/"
        put(at + "late", now, phase=phase, index=float(index), delay=lag, span=0.5)
        late = stagger(phase, float(index), lag, 0.5)
        slide = line(late, -40.0, 0.0)
        grow = curve(late, (0.0, 0.5), (1.0, 1.0, 0.0, 1.0))
        turn, fade = line(late, 90.0, 0.0), line(late, 0.0, 1.0)
        for node in ["slide", "grow", "turn", "fade"]:
            put(at + node, now, phase=late)
        put(at + "shift", now, x=float(index), gain=70.0, offset=slide)
        tile = [float(index) * 70.0 + slide, 8.0, 25.0, 25.0, grow, grow, turn]
        names = ["positionX", "positionY", "pivotX", "pivotY", "scaleX", "scaleY", "rotationDeg"]
        put(at + "place", now, **dict(zip(names, tile)))
        placed(at + "place", tile)
        put(at + "dim", now, amount=fade)
        put(at + "rect", now, x=0.0, y=0.0, width=50.0, height=50.0)
        tiles.append(tile)
    placed("list", *tiles)

    # A reel at half speed over [1, 5) of the root.
    if not 1 <= now < 5:
        put("reel", now, off="CallInactive")
    else:
        put("reel", now)
        inner = (now - 1) * F(1, 2)
        part = rn(inner / 2)
        put("reel/all", inner)
        placed("reel/all", whole, whole)
        put("reel/streak", inner, length=line(part, 2.0, 30.0), angleDeg=line(part, -45.0, 45.0))
        put("room", now, phase=phase)  # bound by the root, on its clock
        cut = dict(centerX=line(part, 50.0, 150.0), centerY=40.0, width=line(phase, 20.0, 60.0), height=30.0,
            rotationDeg=line(part, 0.0, 360.0), feather=line(part, 0.0, 40.0), roundness=0.5)
        put("reel/cut", inner, **cut)
        W, H, S = 200.0, 100.0, 100.0
        rows["reel/cut"].update({"mask.x": (cut["centerX"] - W / 2.0) / W, "mask.y": (cut["centerY"] - H / 2.0) / H,
            "mask.width": cut["width"] / S, "mask.height": cut["height"] / S, "mask.rotation": cut["rotationDeg"],
            "mask.feather": cut["feather"] / S, "mask.roundness": cut["roundness"], "mask.pixel": 1.0 / S})
        for node in ["length", "angle", "across", "spin", "soft", "size"]:
            put("reel/" + node, inner, phase=part)
        put("reel/mix", inner)
        placed("reel/mix", [20.0, 0.0, 0.0, 0.0, 0.25, 0.25, 0.0], whole)
        put("reel/title", inner, x=4.0, y=6.0, width=180.0, height=80.0, fontSize=line(part, 12.0, 48.0), lineHeight=1.25)
        # Source [1/2, 2) at 3/2 speed, on over [1/4, 5/4) of the reel.
        if not F(1, 4) <= inner < F(5, 4):
            put("reel/shot", inner, off="VideoInactive")
        else:
            source = F(1, 2) + (inner - F(1, 4)) * F(3, 2)
            at = max(i for i, time in enumerate(TIMES) if time <= source)
            put("reel/shot", inner, source=source, ordinal=at, pts=SHOWN[at], start=TIMES[at], end=TIMES[at + 1])
            frames.append(at)
        # A dot at double speed over [1/2, 1) of the reel.
        if not F(1, 2) <= inner < 1:
            put("reel/dot", inner, off="CallInactive")
        else:
            put("reel/dot", inner)
            dot = (inner - F(1, 2)) * 2
            open_ = 0.25 <= rn(dot) < 0.75
            put("reel/dot/show", dot, None if open_ else "WindowClosed", start=0.25, end=0.75, phase=rn(dot))
            if open_:
                put("reel/dot/round", dot, x=0.0, y=0.0, width=line(rn(dot), 5.0, 50.0), height=50.0)
                put("reel/dot/grow", dot, phase=rn(dot))

    # A definition two calls down keeps the clock of the root.
    put("outer/inner/dim", now, amount=line(phase, 1.0, 0.0))
    put("outer/inner/fade", now, phase=phase)
    put("outer/inner/card", now, x=0.0, y=0.0, width=50.0, height=50.0)
    rows["-"] = dict(instant=instant, time=now, frames=",".join(map(str, frames)) or "none")
    return rows

for n in range(1, 17):
    for node, known in sorted(frame(n).items()):
        print(n, node, *(f"{name}={told(value)}" for name, value in known.items()), sep="\t")

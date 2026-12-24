#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""phase.stagger from node-wire-v1.md §5.3 in exact fractions.

    python3 -B stagger.py > stagger.tsv

Every whole frame of each length is a phase frame/length in binary64. A row holds
length, delay, span, index, the first frame at 0 or later, the first at 1 or
later (`length` when none is) and the SHA-256 of all its values, 8 LE bytes each.
Nothing here comes from the crate.
"""
import hashlib, math, struct
from fractions import Fraction

LENGTHS = [24, 25, 30, 60, 300]
TIMINGS = [("0.1", "0.7", 1), ("0.1", "0.7", 3), ("0.3", "0.7", 1), ("0.05", "0.5", 2), ("0.125", "0.25", 5),
    ("0.2", "0.4", 3), ("0.07", "0.3", 9), ("0", "1", 4), ("0.15", "0.55", 3), ("0.3333333333333333", "0.3333333333333333", 2)]

def dec(value):  # the shortest decimal that reads back as `value`
    return Fraction(repr(value))

def stagger(phase, index, delay, span):
    exact = (dec(phase) - dec(index) * dec(delay)) / dec(span)
    rounded = exact.numerator / exact.denominator  # int / int rounds once, ties to even
    return math.nextafter(1.0, 0.0) if exact < 1 and rounded == 1.0 else rounded

for length in LENGTHS:
    for delay, span, index in TIMINGS:
        values = [stagger(frame / length, float(index), float(delay), float(span)) for frame in range(length)]
        first = lambda bound: next((at for at, v in enumerate(values) if v >= bound), length)
        sha = hashlib.sha256(b"".join(struct.pack("<d", v or 0.0) for v in values)).hexdigest()
        print(length, delay, span, index, first(0.0), first(1.0), sha, sep="\t")

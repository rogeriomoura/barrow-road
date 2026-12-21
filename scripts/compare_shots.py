"""Compares shots from scripts/shots.sh.

usage: python3 scripts/compare_shots.py REF1,REF2,... NEW1,NEW2,...

Scenes that render the same in every reference dir must match byte for byte.
Scenes where wandering NPCs move between reference runs may differ only inside
the motion envelope: the boxes where the references differ from REF1, grown by
PAD pixels. Use at least three reference runs.
"""

import os
import struct
import sys
import zlib

PAD = 24


def load(path):
    data = open(path, "rb").read()
    i, idat, width, height = 8, b"", 0, 0
    while i < len(data):
        n = struct.unpack(">I", data[i : i + 4])[0]
        kind, body = data[i + 4 : i + 8], data[i + 8 : i + 8 + n]
        i += 12 + n
        if kind == b"IHDR":
            width, height = struct.unpack(">II", body[:8])
        if kind == b"IDAT":
            idat += body
    raw = zlib.decompress(idat)
    stride = width * 3 + 1
    rows = b"".join(raw[y * stride + 1 : (y + 1) * stride] for y in range(height))
    return width, height, rows


def differing(a, b, n):
    if a == b:
        return []
    return [i for i in range(n) if a[i * 3 : i * 3 + 3] != b[i * 3 : i * 3 + 3]]


def main():
    refs = sys.argv[1].split(",")
    news = sys.argv[2].split(",")
    passed = True
    for name in sorted(os.listdir(refs[0])):
        if not name.endswith(".png"):
            continue
        width, height, base = load(os.path.join(refs[0], name))
        n = width * height
        boxes, worst = [], 0
        for ref in refs[1:]:
            diff = differing(load(os.path.join(ref, name))[2], base, n)
            worst = max(worst, len(diff))
            cells = {}
            for i in diff:
                x, y = i % width, i // width
                b = cells.get((x // 64, y // 64), [x, y, x, y])
                cells[(x // 64, y // 64)] = [min(b[0], x), min(b[1], y), max(b[2], x), max(b[3], y)]
            boxes += cells.values()

        def inside(i):
            x, y = i % width, i // width
            return any(b[0] - PAD <= x <= b[2] + PAD and b[1] - PAD <= y <= b[3] + PAD for b in boxes)

        for new in news:
            diff = differing(load(os.path.join(new, name))[2], base, n)
            if not diff:
                print(f"{name:16} {new}: IDENTICAL")
                continue
            outside = [i for i in diff if not inside(i)]
            ok = bool(boxes) and not outside
            passed &= ok
            print(
                f"{name:16} {new}: {len(diff)} px differ (references differ by up to {worst});"
                f" outside motion envelope: {len(outside)} {'OK' if ok else 'FAIL'}"
            )
    print("PASS" if passed else "FAIL")
    sys.exit(0 if passed else 1)


main()

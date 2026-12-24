"""What stands outside the town: ruins, the quarry's scaffold, racks, the
boat, the barrow door, the hermit's hut and reeds. One tile is one unit."""

import numpy as np

from clay import vec

from props import IRON, OAK, STONE, THATCH, TIMBER, stones
from works import Works, raise_up, tone

RUINS = (("town", 0xA48C6A), ("barrow", 0x6B665F))
MOSS = 0x55703A


def ruin_wall(kind, color, form):
    """A tile of wall along x, broken off at a different height each time."""
    w = Works(70 + form)
    course, long, half = 0.15, 0.25, 0.19
    crest = [(3, 5, 6, 4), (6, 7, 4, 2), (2, 3, 5, 7)][form]
    if kind == "barrow":
        crest = [max(2, rows - 2) for rows in crest]
    for row in range(max(crest)):
        for i in range(-1, 5):
            lo = max(-0.5, -0.5 + (i + 0.5 * (row % 2)) * long)
            hi = min(0.5, -0.5 + (i + 1 + 0.5 * (row % 2)) * long)
            if hi - lo < 0.05 or row >= crest[min(3, int((lo + hi) / 2 * 4 + 2))]:
                continue
            top = row + 1 >= crest[min(3, int((lo + hi) / 2 * 4 + 2))]
            shade = w.vary(color, 0.14)
            at = vec((lo + hi) / 2, w.dice.uniform(-0.012, 0.012), (row + 0.5) * course - 0.03)
            w.box(at, ((hi - lo) / 2 - 0.006, half * w.dice.uniform(0.94, 1.05), course / 2 - 0.005), shade, top=(0.92, 0.85) if top else (1, 1), skip="b")
            if top and w.dice.random() < 0.6:
                w.box(at + vec(0, 0, course / 2 + 0.006), ((hi - lo) * 0.4, half * 0.8, 0.014), w.vary(MOSS, 0.12), top=(0.7, 0.7), skip="b")
    for _ in range(5):
        x, side, r = w.dice.uniform(-0.45, 0.45), w.dice.choice((-1, 1)), w.dice.uniform(0.04, 0.085)
        turn = w.dice.uniform(0, 3)
        axes = np.array([(np.cos(turn), np.sin(turn), 0), (-np.sin(turn), np.cos(turn), 0), (0, 0, 1)])
        w.box((x, side * w.dice.uniform(0.27, 0.42), r * 0.6), (r, r * 0.8, r * 0.7), w.vary(color, 0.14), axes, top=(0.8, 0.8), skip="b")
    raise_up(f"ruin_wall_{kind}_{form}", w)


def ruin_tower(kind, color):
    """A tile of a tower that has lost its top."""
    w = Works(75)
    high = 2.25
    w.box((0, 0, high / 2 - 0.05), (0.485, 0.485, high / 2), tone(color, 0.55))
    for a, b, out in (((-0.5, 0.48), (0.5, 0.48), (0, 1, 0)), ((-0.5, -0.48), (0.5, -0.48), (0, -1, 0)), ((0.48, -0.5), (0.48, 0.5), (1, 0, 0)), ((-0.48, -0.5), (-0.48, 0.5), (-1, 0, 0))):
        stones(w, (*a, -0.05), (*b, -0.05), high, 14, color, out, 0.03, 0.27)
    w.box((0, 0.5, 1.45), (0.07, 0.024, 0.24), 0x1A1714)
    for i in range(4):
        for j in range(4):
            up = max(0.0, w.dice.uniform(-0.12, 0.6))
            at = vec(-0.375 + i * 0.25, -0.375 + j * 0.25, high - 0.05 + up / 2)
            if up > 0.05:
                w.box(at, (0.122, 0.122, up / 2), w.vary(color, 0.14), top=(0.9, 0.9), skip="b")
            if w.dice.random() < 0.5:
                w.box(at + vec(0, 0, up / 2 + 0.008), (0.1, 0.1, 0.016), w.vary(MOSS, 0.12), top=(0.7, 0.7), skip="b")
    raise_up(f"ruin_tower_{kind}", w)


def scaffold():
    w = Works(80)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.tube((0.38 * sx, 0.38 * sy, -0.05), (0.37 * sx, 0.37 * sy, 2.35), 0.04, 0.034, w.vary(0x7A5E3E, 0.1), 7)
            for z in (0.92, 1.82):
                w.tube((0.38 * sx, 0.38 * sy, z - 0.05), (0.38 * sx, 0.38 * sy, z + 0.05), 0.05, 0.05, 0xA08C62, 7)
    for z in (0.92, 1.82):
        for s in (-1, 1):
            w.tube((-0.48, 0.38 * s, z), (0.48, 0.38 * s, z), 0.028, 0.028, 0x7A5E3E, 6)
        for i in range(5):
            w.box((w.dice.uniform(-0.02, 0.02), -0.34 + i * 0.17, z + 0.045), (0.46, 0.078, 0.015), w.vary(OAK, 0.14))
    w.tube((-0.38, -0.42, 0.1), (0.38, -0.42, 0.92), 0.025, 0.025, 0x7A5E3E, 6)
    w.tube((0.38, 0.42, 0.95), (-0.38, 0.42, 1.8), 0.025, 0.025, 0x7A5E3E, 6)
    for s in (-1, 1):
        w.tube((0.44, 0.13 * s, 0), (0.41, 0.13 * s, 1.15), 0.02, 0.02, TIMBER, 6)
    for i in range(5):
        w.tube((0.44, -0.13, 0.15 + i * 0.2), (0.44, 0.13, 0.15 + i * 0.2), 0.014, 0.014, TIMBER, 5)
    w.box((-0.12, -0.08, 1.97), (0.13, 0.12, 0.09), w.vary(0xA8A090), top=(0.95, 0.95))
    w.box((0.14, 0.12, 1.95), (0.09, 0.1, 0.07), w.vary(0xA8A090), top=(0.95, 0.95))
    raise_up("scaffold", w)


def racks():
    for name, hang in (("rack_fish", 0xA9B2B4), ("rack_herbs", 0x5F7F3E)):
        w = Works(82)
        for s in (-1, 1):
            for t in (-1, 1):
                w.tube((0.42 * s, 0.26 * t, -0.03), (0.42 * s, -0.02 * t, 1.2), 0.03, 0.024, 0x6E5236, 6)
            w.tube((0.42 * s, -0.14, 0.55), (0.42 * s, 0.14, 0.55), 0.018, 0.018, 0x6E5236, 6)
        w.tube((-0.5, 0, 1.12), (0.5, 0, 1.12), 0.024, 0.024, 0x7E6040, 6)
        for i in range(6):
            x = -0.32 + i * 0.128
            long = w.dice.uniform(0.27, 0.36)
            color = w.vary(hang, 0.12)
            w.tube((x, 0, 1.11), (x, 0, 1.04), 0.006, 0.006, 0xC9B98E, 4)
            if name == "rack_fish":
                w.tube((x, 0, 1.05), (x, 0, 1.05 - long * 0.45), 0.012, 0.045, color, 6)
                w.tube((x, 0, 1.05 - long * 0.45), (x, 0, 1.05 - long), 0.045, 0.01, color, 6)
                w.box((x, 0, 1.035 - long), (0.035, 0.006, 0.025), tone(color, 0.8), top=(0.2, 1))
            else:
                for j in range(4):
                    a = 1.6 * j
                    w.tube((x, 0, 1.05), (x + 0.045 * np.cos(a), 0.045 * np.sin(a), 1.05 - long), 0.008, 0.028, w.vary(hang, 0.2), 5)
        raise_up(name, w)


def boat():
    """Afloat: the waterline is at zero, and the bow points along +x."""
    w = Works(84)
    at = np.linspace(-1, 1, 11)

    def rib(t, inset=0.0):
        wide = (0.2 - inset) * (1 - abs(t) ** 2.6) ** 0.6 + 0.004
        rise = 0.05 * abs(t) ** 3
        keel = -0.09 + 0.13 * abs(t) ** 4 + inset * 0.6
        x = 0.46 * t * (1 - inset * 0.4)
        return [vec(x, -wide, 0.12 + rise), vec(x, -wide * 0.72, 0.01 + inset * 0.3 + rise), vec(x, 0, keel), vec(x, wide * 0.72, 0.01 + inset * 0.3 + rise), vec(x, wide, 0.12 + rise)]

    for a, b in zip(at, at[1:]):
        out, on = rib(a), rib(b)
        inside, inner = rib(a, 0.022), rib(b, 0.022)
        for k in range(4):
            plank = tone(0x7A5636, (1.06, 0.92, 0.92, 1.06)[k])
            w.face([out[k + 1], on[k + 1], on[k], out[k]], plank)
            w.face([inside[k], inner[k], inner[k + 1], inside[k + 1]], tone(0x9A7650, 0.85))
        for k in (0, 4):
            w.beam(out[k] * 0.98, on[k] * 0.98, 0.03, 0.022, 0x5A3E26)
    for x in (-0.2, 0.12):
        w.box((x, 0, 0.085), (0.045, 0.175, 0.011), OAK)
    w.tube((-0.26, -0.06, 0.12), (0.4, 0.07, 0.15), 0.011, 0.011, 0xA9835A, 6)
    w.box((-0.31, -0.07, 0.118), (0.07, 0.035, 0.007), 0xA9835A)
    raise_up("boat", w, ground=False)


def barrow_door():
    """A sealed doorway in a mound that rises behind it, to the north."""
    w = Works(86)
    wall, jamb = 0x6E685E, 0x837D72
    w.box((0, -0.42, 0.5), (0.95, 0.1, 0.56), tone(wall, 0.6))
    stones(w, (-0.95, -0.33, -0.05), (0.95, -0.33, -0.05), 1.12, 6, wall, (0, 1, 0), 0.05, 0.3)
    for s in (-1, 1):
        w.box((0.27 * s, -0.24, 0.6), (0.115, 0.14, 0.66), w.vary(jamb), top=(0.88, 0.92))
        for row, (reach, high) in enumerate(((-0.05, 0.86), (0.2, 0.6), (0.43, 0.34))):
            stones(w, (0.5 * s, reach - 0.14, -0.05), (0.5 * s, reach + 0.12, -0.05), high, max(2, 5 - row), wall, (-s, 0, 0), 0.09, 0.2)
    w.box((0, -0.22, 1.36), (0.52, 0.18, 0.13), jamb, top=(0.95, 0.9))
    w.box((0, -0.3, 0.6), (0.17, 0.02, 0.62), 0x14120F)
    w.box((0.012, -0.22, 0.52), (0.145, 0.05, 0.53), 0x757066, top=(0.94, 0.9))
    for z, wide in ((0.78, 0.05), (0.66, 0.075), (0.54, 0.05)):
        w.box((0.012, -0.172, z), (wide, 0.008, 0.012), 0x3C3933)
    w.box((0.012, -0.172, 0.66), (0.01, 0.008, 0.18), 0x3C3933)
    for x in (-0.3, 0.05, 0.36):
        w.box((x, -0.24, 1.5), (0.13, 0.13, 0.014), w.vary(MOSS, 0.12), top=(0.7, 0.7))
    w.box((0, 0.1, 0.0), (0.36, 0.3, 0.02), w.vary(jamb))
    raise_up("barrow_door", w)


def hut():
    w = Works(88)
    w.tube((0, 0, -0.03), (0, 0, 0.8), 0.43, 0.4, 0x8E7A5C, 14, caps=False)
    for i in range(14):
        a = 2 * np.pi * (i + 0.5) / 14
        w.tube((0.44 * np.cos(a), 0.44 * np.sin(a), -0.03), (0.41 * np.cos(a), 0.41 * np.sin(a), 0.8), 0.024, 0.02, w.vary(TIMBER, 0.15), 5, caps=False)
    for row in range(6):
        t = row / 6
        w.tube((0, 0, 0.68 + 0.95 * t), (0, 0, 0.68 + 0.95 * t + 0.32), 0.62 * (1 - t) + 0.03, 0.62 * (1 - t) * 0.42, w.vary(THATCH, 0.1), 14, caps=row == 5, turn=row * 0.2)
    w.tube((0, 0, 1.6), (0, 0, 1.78), 0.07, 0.02, 0x7A5C34, 7)
    w.box((0, 0.42, 0.3), (0.13, 0.04, 0.33), 0x1E1813)
    for s in (-1, 1):
        w.box((0.15 * s, 0.44, 0.32), (0.026, 0.05, 0.36), TIMBER)
    w.box((0, 0.44, 0.68), (0.2, 0.055, 0.03), TIMBER)
    w.box((-0.05, 0.47, 0.32), (0.07, 0.008, 0.3), 0x7C6A4C)
    w.box((0.27, 0.5, 0.08), (0.07, 0.07, 0.08), STONE, top=(0.8, 0.8))
    w.tube((-0.33, 0.42, 0), (-0.33, 0.42, 0.13), 0.06, 0.07, IRON, 8)
    raise_up("hut", w)


def reeds():
    w = Works(90)
    for _ in range(13):
        x, y = w.dice.uniform(-0.34, 0.34), w.dice.uniform(-0.12, 0.12)
        high, lean = w.dice.uniform(0.34, 0.68), w.dice.uniform(-0.07, 0.07)
        w.tube((x, y, -0.12), (x + lean, y, high), 0.011, 0.005, w.vary(0x6F8A42, 0.18), 4, caps=False)
        if w.dice.random() < 0.45:
            w.tube((x + lean, y, high - 0.02), (x + lean * 1.1, y, high + 0.1), 0.02, 0.017, 0x5C3F28, 6)
    raise_up("reeds", w)


def everything():
    for kind, color in RUINS:
        ruin_tower(kind, color)
        for form in range(3):
            ruin_wall(kind, color, form)
    scaffold()
    racks()
    boat()
    barrow_door()
    hut()
    reeds()

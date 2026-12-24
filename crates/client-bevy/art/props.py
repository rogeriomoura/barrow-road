"""The town's houses, walls, trees and furniture. One tile is one unit, the
ground is at zero, and the game's south is +y."""

import numpy as np

from clay import Clay, ball, box, cast, chain, half_space, limb, unit, vec

from works import Works, raise_up, tone

TIMBER, OAK, PLASTER = 0x4A3422, 0x7A5A38, 0xDDD0B4
STONE, SLATE, TILE, THATCH = 0x8F897E, 0x56657F, 0xB9502E, 0xC09A55
SAND, KEEP, IRON = 0xB59B74, 0x6A6963, 0x3A3A40


def stones(w, a, b, up, rows, color, out, thick=0.03, long=0.27):
    """Courses of dressed stone over a wall from `a` to `b`, `up` high."""
    a, b, out = np.asarray(a, float), np.asarray(b, float), np.asarray(out, float)
    run = np.linalg.norm(b - a)
    along = (b - a) / run
    tall = up / rows
    axes = np.array([along, -out, vec(0, 0, 1)])
    if np.linalg.det(axes) < 0:
        axes[1] = -axes[1]
    for row in range(rows):
        at = -(row % 2) * long * 0.5
        while at < run - 1e-3:
            step = long * w.dice.uniform(0.8, 1.25)
            lo, hi = max(at, 0), min(at + step, run)
            if run - hi < 0.07:
                hi = run
            if hi - lo > 0.02:
                mid = a + along * (lo + hi) / 2 + vec(0, 0, (row + 0.5) * tall) + out * thick * 0.5
                w.box(mid, ((hi - lo) / 2 - 0.006, thick * w.dice.uniform(0.8, 1.15), tall / 2 - 0.006), w.vary(color, 0.13), axes)
            at = hi if hi == run else at + step


def roof(w, long, out, low, high, color, rows=7, thick=0.032, each=0.2):
    """A ridge roof along x: `out` is how far the eaves stand from the ridge."""
    for s in (-1, 1):
        foot, ridge = vec(0, s * out, low), vec(0, 0, high)
        slope = ridge - foot
        size = np.linalg.norm(slope)
        up = slope / size
        normal = unit(np.cross((1, 0, 0), up)) * (1 if s < 0 else -1)
        normal = normal if normal[2] > 0 else -normal
        axes = np.array([vec(1, 0, 0), up, normal])
        if np.linalg.det(axes) < 0:
            axes[0] = -axes[0]
        w.box(foot + slope * 0.5 - normal * 0.03, (long, size / 2, 0.022), tone(color, 0.55), axes)
        for row in range(rows):
            at = -long - (row % 2) * each * 0.5
            while at < long:
                lo, hi = max(at, -long), min(at + each, long)
                if hi - lo > 0.03:
                    tilt = unit(up * 1.0 + normal * -0.07)
                    lean = np.array([axes[0], tilt, unit(np.cross(axes[0], tilt))])
                    mid = foot + up * size * (row + 0.55) / rows + vec((lo + hi) / 2, 0, 0) + normal * (thick * 0.6 + w.dice.uniform(0, 0.006))
                    w.box(mid, ((hi - lo) / 2 - 0.004, size / rows * 0.62, thick / 2), w.vary(color, 0.14), lean, skip="b" if lean[2][2] > 0 else "t")
                at += each
    w.beam((-long - 0.01, 0, high + 0.03), (long + 0.01, 0, high + 0.03), 0.11, 0.07, tone(color, 0.75))


def window(w, at, out, wide=0.17, tall=0.19, shutters=0x3F6884, frame=TIMBER):
    at, out = np.asarray(at, float), np.asarray(out, float)
    side = np.cross((0, 0, 1), out)
    axes = np.array([side, out, vec(0, 0, 1)])
    if np.linalg.det(axes) < 0:
        axes[0] = -axes[0]
    w.panes.append((at + out * 0.025, (wide - 0.004, 0.004, tall - 0.004), axes))
    w.box(at + out * 0.012, (wide, 0.012, tall), 0x9FC2CC, axes)
    for s in (-1, 1):
        w.box(at + side * s * wide + out * 0.022, (0.022, 0.03, tall + 0.02), frame, axes)
        w.box(at + vec(0, 0, s * tall) + out * 0.024, (wide + 0.035, 0.036, 0.022), frame, axes)
        if shutters:
            w.box(at + side * s * (wide + 0.095) + out * 0.018, (0.07, 0.014, tall), shutters, axes)
    w.box(at + out * 0.022, (0.01, 0.012, tall), frame, axes)
    w.box(at + out * 0.022, (wide, 0.012, 0.01), frame, axes)


def raise_house(name, w):
    """The house, and apart from it the light behind its windows."""
    raise_up(name, w)
    lit = Works(1)
    for at, half, axes in w.panes:
        lit.box(at, half, 0xFFC65A, axes)
    raise_up(f"{name}:panes", lit, "glow", 0.0)


def door(w, x, y, color=0x5B7040, frame=TIMBER):
    for i in range(4):
        w.box((x + (i - 1.5) * 0.09, y + 0.012, 0.42), (0.042, 0.02, 0.34), w.vary(color, 0.08))
    for s in (-1, 1):
        w.box((x + 0.2 * s, y + 0.02, 0.44), (0.028, 0.04, 0.37), frame)
    w.box((x, y + 0.02, 0.8), (0.24, 0.046, 0.034), frame)
    w.box((x + 0.12, y + 0.04, 0.42), (0.014, 0.014, 0.03), 0xC9A24A)
    w.box((x, y + 0.1, 0.04), (0.25, 0.13, 0.04), tone(STONE, 0.9))


def chimney(w, x, y, low, high, color=STONE):
    w.box((x, y, (low + high) / 2), (0.1, 0.1, (high - low) / 2), tone(color, 0.8))
    for z in np.arange(low, high, 0.09):
        for sx, sy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            w.box((x + sx * 0.1, y + sy * 0.1, z + 0.045), (0.105 if sy else 0.012, 0.105 if sx else 0.012, 0.038), w.vary(color, 0.14))
    w.box((x, y, high + 0.02), (0.135, 0.135, 0.03), tone(color, 0.85))
    for s in (-1, 1):
        w.tube((x + 0.045 * s, y, high + 0.03), (x + 0.045 * s, y, high + 0.14), 0.034, 0.03, 0x9A5234, 7)


def gables(w, half, deep, low, high, color):
    for s in (-1, 1):
        x = half * s
        ends = [(x, -deep, low), (x, deep, low), (x, 0, high)]
        w.face(ends if s > 0 else ends[::-1], color)


def timber_house(name, tiles, seed, wall=1.12, ridge=1.92, shutters=0x3F6884, rows=7):
    w = Works(seed)
    half, deep = 0.88, 0.84
    w.box((0, 0, 0.6), (half, deep, 0.6 * wall / 1.12), PLASTER)
    for a, b, out in (((-half, deep), (half, deep), (0, 1, 0)), ((-half, -deep), (half, -deep), (0, -1, 0)), ((half, -deep), (half, deep), (1, 0, 0)), ((-half, -deep), (-half, deep), (-1, 0, 0))):
        stones(w, (*a, 0), (*b, 0), 0.17, 2, STONE, out, 0.034)
    gables(w, half, deep, wall, ridge - 0.04, PLASTER)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.box((half * sx, deep * sy, 0.17 + (wall - 0.17) / 2), (0.055, 0.055, (wall - 0.17) / 2), TIMBER)
    for s in (-1, 1):
        for z in (0.2, wall - 0.03):
            w.beam((-half, deep * s, z), (half, deep * s, z), 0.05, 0.07, TIMBER)
            w.beam((half * s, -deep, z), (half * s, deep, z), 0.05, 0.07, TIMBER)
        w.beam((0, deep * s, 0.2), (0, deep * s, wall), 0.07, 0.04, TIMBER)
        x = (half + 0.008) * s
        w.beam((x, 0, wall), (x, 0, ridge - 0.08), 0.04, 0.07, TIMBER, (0, 1, 0))
        for t in (-1, 1):
            w.beam((x, 0.45 * t, wall), (x, 0.08 * t, wall + 0.42), 0.04, 0.055, TIMBER, (1, 0, 0))
            w.beam((x, deep * t * 0.96, 0.24), (x, 0.42 * t, wall - 0.06), 0.04, 0.055, TIMBER, (1, 0, 0))
    y = deep + 0.006
    w.beam((0.05, -y, 0.24), (0.36, -y, wall - 0.06), 0.055, 0.035, TIMBER, (0, 1, 0))
    door(w, -0.45, deep, shutters and tone(shutters, 0.9))
    window(w, (0.45, deep, 0.62), (0, 1, 0), shutters=shutters)
    window(w, (-0.45, -deep, 0.62), (0, -1, 0), shutters=shutters)
    window(w, (half, 0, 0.62), (1, 0, 0), 0.15, shutters=0)
    window(w, (-half, 0, 0.62), (-1, 0, 0), 0.15, shutters=0)
    roof(w, half + 0.13, deep + 0.17, wall - 0.12, ridge, tiles, rows)
    for s in (-1, 1):
        x = (half + 0.13) * s
        for t in (-1, 1):
            w.beam((x, (deep + 0.18) * t, wall - 0.14), (x, 0, ridge - 0.01), 0.035, 0.09, TIMBER, (1, 0, 0))
    chimney(w, 0.5, -0.32, 1.3, 2.05)
    raise_house(name, w)


def stone_walls(w, half, deep, wall, color, rows=6):
    w.box((0, 0, wall / 2), (half, deep, wall / 2), tone(color, 0.6))
    for a, b, out in (((-half, deep), (half, deep), (0, 1, 0)), ((-half, -deep), (half, -deep), (0, -1, 0)), ((half, -deep), (half, deep), (1, 0, 0)), ((-half, -deep), (-half, deep), (-1, 0, 0))):
        stones(w, (*a, 0), (*b, 0), wall, rows, color, out, 0.03)


def stone_house():
    w = Works(5)
    half, deep, wall, ridge = 0.86, 0.82, 0.98, 1.62
    stone_walls(w, half, deep, wall, STONE)
    gables(w, half + 0.02, deep, wall, ridge - 0.04, tone(STONE, 0.9))
    door(w, -0.45, deep + 0.03, OAK)
    for at, out in (((0.42, deep + 0.03, 0.56), (0, 1, 0)), ((-0.42, -deep - 0.03, 0.56), (0, -1, 0)), ((half + 0.03, 0, 0.56), (1, 0, 0)), ((-half - 0.03, 0, 0.56), (-1, 0, 0))):
        window(w, at, out, 0.15, 0.16, 0, OAK)
    roof(w, half + 0.12, deep + 0.16, wall - 0.1, ridge, SLATE, 6, each=0.23)
    chimney(w, 0.5, -0.3, 1.1, 1.78)
    raise_house("house_stone", w)


def chapel():
    w = Works(6)
    half, deep, wall, ridge = 0.88, 0.8, 1.05, 1.82
    stone_walls(w, half, deep, wall, 0x98948C, 7)
    gables(w, half + 0.02, deep, wall, ridge - 0.04, 0x8A867E)
    for s in (-1, 1):
        for x in (-half, 0.02, half):
            w.box((x, (deep + 0.07) * s, 0.4), (0.07, 0.08, 0.4), 0x837F78, top=(1, 0.5))
    door(w, -0.45, deep + 0.03, 0x6A3A2A)
    for x, y, out in ((0.46, deep + 0.03, (0, 1, 0)), (-0.44, -deep - 0.03, (0, -1, 0)), (0.46, -deep - 0.03, (0, -1, 0))):
        window(w, (x, y, 0.6), out, 0.1, 0.25, 0, 0x837F78)
    roof(w, half + 0.1, deep + 0.15, wall - 0.1, ridge, tone(SLATE, 0.95), 7, each=0.19)
    x = 0.42
    w.box((x, 0, 1.92), (0.2, 0.2, 0.26), 0x8A867E)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.box((x + 0.18 * sx, 0.18 * sy, 2.3), (0.035, 0.035, 0.16), TIMBER)
    w.box((x, 0, 2.17), (0.24, 0.24, 0.025), TIMBER)
    w.tube((x, 0, 2.2), (x, 0, 2.34), 0.09, 0.045, 0xB08A3A, 8)
    w.tube((x, 0, 2.44), (x, 0, 3.02), 0.34, 0.0, SLATE, 4, turn=0.79)
    w.beam((x, 0, 2.98), (x, 0, 3.26), 0.035, 0.035, 0xD8B040)
    w.beam((x - 0.09, 0, 3.16), (x + 0.09, 0, 3.16), 0.035, 0.035, 0xD8B040)
    raise_house("chapel", w)


def ramparts():
    for name, color, tall in (("town", SAND, 1.35), ("keep", KEEP, 1.7)):
        w = Works(8)
        w.box((0, 0, tall / 2), (0.5, 0.5, tall / 2), tone(color, 0.65), skip="b")
        for a, b, out in (((-0.5, 0.5), (0.5, 0.5), (0, 1, 0)), ((-0.5, -0.5), (0.5, -0.5), (0, -1, 0)), ((0.5, -0.5), (0.5, 0.5), (1, 0, 0)), ((-0.5, -0.5), (-0.5, 0.5), (-1, 0, 0))):
            stones(w, (*a, 0), (*b, 0), tall, round(tall / 0.17), color, out, 0.022, 0.3)
        for i in range(4):
            w.box(((i - 1.5) * 0.25, 0, tall + 0.012), (0.119, 0.5, 0.018), w.vary(0x8A6B46 if name == "town" else color, 0.1))
        raise_up(f"wall_{name}", w)
        w = Works(9)
        w.box((0, 0.47, tall + 0.08), (0.5, 0.075, 0.09), tone(color, 1.04))
        for s in (-1, 1):
            w.box((0.25 * s, 0.47, tall + 0.26), (0.14, 0.075, 0.1), w.vary(color, 0.08))
            w.box((0.25 * s, 0.47, tall + 0.375), (0.16, 0.095, 0.02), tone(color, 1.1))
        raise_up(f"crenel_{name}", w, ground=False)
        w = Works(10)
        high = tall + 0.75
        w.box((0, 0, high / 2), (0.56, 0.56, high / 2), tone(color, 0.65), skip="b")
        for a, b, out in (((-0.56, 0.56), (0.56, 0.56), (0, 1, 0)), ((-0.56, -0.56), (0.56, -0.56), (0, -1, 0)), ((0.56, -0.56), (0.56, 0.56), (1, 0, 0)), ((-0.56, -0.56), (-0.56, 0.56), (-1, 0, 0))):
            stones(w, (*a, 0), (*b, 0), high, round(high / 0.17), color, out, 0.024, 0.31)
        w.box((0, 0, high + 0.03), (0.64, 0.64, 0.05), tone(color, 1.05))
        for sx in (-1, 0, 1):
            for sy in (-1, 0, 1):
                if sx or sy:
                    w.box((0.53 * sx, 0.53 * sy, high + 0.18), (0.115, 0.115, 0.12), w.vary(color, 0.08))
        for sx, sy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            w.box((0.59 * sx, 0.59 * sy, high - 0.42), (0.03 + 0.012 * abs(sy), 0.03 + 0.012 * abs(sx), 0.16), 0x241F1C)
        raise_up(f"tower_{name}", w)
    w = Works(11)
    high = 2.1
    for row in range(5):
        wide = 0.86 * (1 - row / 5)
        w.tube((0, 0, high + 0.28 + row * 0.14), (0, 0, high + 0.28 + row * 0.14 + 0.16), wide, wide - 0.17 if row < 4 else 0.0, w.vary(0x44618C, 0.07), 4, turn=0.79 + 0.31)
    w.beam((0, 0, high + 1.0), (0, 0, high + 1.5), 0.03, 0.03, TIMBER)
    w.quad((0.01, 0, high + 1.47), (0.36, 0.04, high + 1.42), (0.34, 0.03, high + 1.3), (0.01, 0, high + 1.25), 0xB23A30)
    w.quad((0.01, 0, high + 1.25), (0.34, 0.03, high + 1.3), (0.36, 0.04, high + 1.42), (0.01, 0, high + 1.47), 0xB23A30)
    raise_up("spire", w)


def furniture():
    w = Works(20)
    for i in range(12):
        a = 2 * np.pi * i / 12
        axes = np.array([vec(-np.sin(a), np.cos(a), 0), vec(-np.cos(a), -np.sin(a), 0), vec(0, 0, 1)])
        for row in range(3):
            w.box((0.33 * np.cos(a + 0.13 * row), 0.33 * np.sin(a + 0.13 * row), 0.07 + row * 0.13), (0.085, 0.055, 0.06), w.vary(STONE, 0.14), axes)
    w.tube((0, 0, 0.02), (0, 0, 0.26), 0.29, 0.29, 0x2C5A70, 12)
    for s in (-1, 1):
        w.beam((0.33 * s, 0, 0.0), (0.33 * s, 0, 1.12), 0.06, 0.06, TIMBER)
    w.tube((-0.38, 0, 0.86), (0.4, 0, 0.86), 0.035, 0.035, OAK, 7)
    w.tube((0, 0, 0.86), (0, 0, 0.6), 0.008, 0.008, 0xC8B48A, 5)
    w.tube((0, 0, 0.62), (0, 0, 0.48), 0.07, 0.055, OAK, 8)
    roof(w, 0.45, 0.36, 1.02, 1.38, TILE, 3, 0.03, 0.18)
    raise_up("well", w)

    w = Works(21)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.beam((0.43 * sx, 0.36 * sy, 0), (0.43 * sx, 0.36 * sy, 1.02 if sy < 0 else 0.9), 0.05, 0.05, OAK)
    w.box((0, 0.1, 0.4), (0.46, 0.27, 0.025), tone(OAK, 1.15))
    for i in range(6):
        w.box((-0.38 + i * 0.152, 0.34, 0.2), (0.07, 0.016, 0.19), w.vary(OAK, 0.1))
    for i in range(6):
        x = -0.5 + (i + 0.5) / 6
        cloth = 0xC8382E if i % 2 == 0 else 0xEFE8DA
        w.quad((x - 1 / 12, 0.52, 0.86), (x + 1 / 12, 0.52, 0.86), (x + 1 / 12, -0.42, 1.12), (x - 1 / 12, -0.42, 1.12), cloth)
        w.quad((x - 1 / 12, -0.42, 1.1), (x + 1 / 12, -0.42, 1.1), (x + 1 / 12, 0.52, 0.84), (x - 1 / 12, 0.52, 0.84), tone(cloth, 0.75))
        w.box((x, 0.525, 0.81), (1 / 12, 0.01, 0.05), cloth)
    for i, color in enumerate((0xC23A2A, 0xD8A030, 0x6A9A3A)):
        x = -0.3 + i * 0.3
        w.box((x, 0.12, 0.45), (0.125, 0.16, 0.035), tone(OAK, 0.85))
        for j in range(7):
            at = (x + w.dice.uniform(-0.08, 0.08), 0.12 + w.dice.uniform(-0.11, 0.11), 0.5)
            w.tube(at, (at[0], at[1], at[2] + 0.055), 0.036, 0.018, w.vary(color, 0.12), 6)
    raise_up("stall", w)

    w = Works(22)
    for x, y, z, h, turn in ((-0.2, -0.12, 0.2, 0.2, 0.2), (-0.17, -0.1, 0.53, 0.13, 0.7)):
        axes = np.array([vec(np.cos(turn), np.sin(turn), 0), vec(-np.sin(turn), np.cos(turn), 0), vec(0, 0, 1)])
        w.box((x, y, z), (h * 0.93, h * 0.93, h * 0.93), tone(OAK, 0.8), axes)
        for s in (-1, 1):
            for t in (-1, 0, 1):
                w.box(vec(x, y, z + t * h * 0.66) + axes[1] * h * s, (h, 0.014, h * 0.29), w.vary(OAK, 0.12), axes)
                w.box(vec(x, y, z + t * h * 0.66) + axes[0] * h * s, (0.014, h, h * 0.29), w.vary(OAK, 0.12), axes)
                w.box(vec(x, y, z + h) + axes[0] * h * 0.66 * t, (h * 0.31, h, 0.012), w.vary(OAK, 0.12), axes)
    barrel = [(0, 0.13), (0.1, 0.16), (0.24, 0.172), (0.38, 0.16), (0.48, 0.13)]
    for (z0, r0), (z1, r1) in zip(barrel, barrel[1:]):
        w.tube((0.24, 0.16, z0), (0.24, 0.16, z1), r0, r1, w.vary(0x7A5230, 0.06), 11, caps=z1 > 0.4)
    for z in (0.1, 0.37):
        w.tube((0.24, 0.16, z), (0.24, 0.16, z + 0.035), 0.168, 0.17, IRON, 11, caps=False)
    raise_up("crates", w)

    w = Works(23)
    w.beam((0, 0, 0), (0, 0, 0.66), 0.09, 0.09, 0x6A4B2C)
    w.box((0, 0, 0.68), (0.05, 0.05, 0.03), 0x7A5834, top=(0.3, 0.3))
    raise_up("fence", w)
    w = Works(24)
    for z in (0.26, 0.5):
        w.beam((0, 0, z), (0, 0.52, z + 0.015), 0.035, 0.075, w.vary(0x7A5834, 0.1))
    raise_up("rail", w)

    w = Works(25)
    w.box((0, 0, 0.05), (0.11, 0.11, 0.05), STONE)
    w.tube((0, 0, 0.1), (0, 0, 1.28), 0.032, 0.026, IRON, 7)
    w.box((0, 0, 1.3), (0.085, 0.085, 0.015), IRON)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.box((0.066 * sx, 0.066 * sy, 1.4), (0.009, 0.009, 0.09), IRON)
    w.tube((0, 0, 1.49), (0, 0, 1.62), 0.13, 0.0, IRON, 4, turn=1.1)
    raise_up("lamp", w)
    w = Works(25).box((0, 0, 1.395), (0.055, 0.055, 0.075), 0xFFD27A)
    raise_up("lamp:glow", w, "glow", 0.0)

    w = Works(26)
    for i in range(5):
        w.box(((i - 2) * 0.112, -0.03, 0.4), (0.053, 0.4, 0.018), w.vary(OAK, 0.12))
    for s in (-1, 1):
        w.box((0.29 * s, -0.03, 0.5), (0.016, 0.4, 0.075), w.vary(OAK, 0.1))
        w.beam((0.2 * s, 0.34, 0.38), (0.17 * s, 0.86, 0.12), 0.04, 0.045, TIMBER)
        rim = [(0.35 * s, -0.05 + 0.24 * np.cos(a), 0.25 + 0.24 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 13)]
        for a, b in zip(rim, rim[1:]):
            w.beam(a, b, 0.045, 0.045, TIMBER, (1, 0, 0))
        for a in rim[:12:2]:
            w.beam((0.35 * s, -0.05, 0.25), a, 0.025, 0.025, OAK, (1, 0, 0))
    w.tube((-0.4, -0.05, 0.25), (0.4, -0.05, 0.25), 0.03, 0.03, TIMBER, 7)
    raise_up("cart", w)

    w = Works(27)
    for a, b, out in (((-0.42, 0.4), (0.42, 0.4), (0, 1, 0)), ((-0.42, -0.4), (0.42, -0.4), (0, -1, 0)), ((0.42, -0.4), (0.42, 0.4), (1, 0, 0)), ((-0.42, -0.4), (-0.42, 0.4), (-1, 0, 0))):
        stones(w, (*a, 0), (*b, 0), 0.62, 4, 0x7C6F62, out, 0.034, 0.24)
    w.box((0, 0, 0.31), (0.42, 0.4, 0.31), 0x4A423A)
    w.box((0, 0, 0.72), (0.36, 0.34, 0.12), 0x75685C, top=(0.62, 0.62))
    w.box((0, 0, 1.0), (0.17, 0.16, 0.22), 0x6E6258)
    w.box((0, 0, 1.24), (0.21, 0.2, 0.035), 0x7C6F62)
    w.box((0, 0.44, 0.25), (0.17, 0.03, 0.19), 0x171210)
    for i in range(5):
        a = np.pi * i / 4
        w.box((0.2 * np.cos(a), 0.45, 0.33 + 0.16 * np.sin(a)), (0.05, 0.045, 0.05), w.vary(0x8A7C6E, 0.1))
    raise_up("furnace", w)
    w = Works(27).box((0, 0.455, 0.17), (0.14, 0.022, 0.09), 0xFF8A2A)
    raise_up("furnace:glow", w, "glow", 0.0)

    w = Works(28)
    w.tube((0, 0, 0), (0, 0, 0.3), 0.22, 0.2, 0x6A4B2C, 10)
    w.box((0, 0, 0.34), (0.13, 0.09, 0.04), IRON, top=(0.6, 0.7))
    w.box((0, 0, 0.42), (0.07, 0.055, 0.05), IRON)
    w.box((0.01, 0, 0.51), (0.2, 0.085, 0.045), 0x565860)
    w.tube((-0.18, 0, 0.525), (-0.39, 0, 0.545), 0.05, 0.008, 0x565860, 7)
    w.beam((0.02, -0.02, 0.575), (0.2, 0.05, 0.575), 0.03, 0.03, OAK)
    w.box((0.02, -0.02, 0.585), (0.035, 0.06, 0.03), 0x6A6C74)
    raise_up("anvil", w)

    w = Works(29)
    w.beam((0, 0, 0), (0, 0, 1.05), 0.08, 0.08, TIMBER)
    for z, turn, color in ((0.88, 0.35, OAK), (0.68, -0.6, tone(OAK, 1.12))):
        way = vec(np.cos(turn), np.sin(turn), 0)
        w.beam(vec(0, 0, z) - way * 0.12, vec(0, 0, z) + way * 0.36, 0.03, 0.12, color)
        w.beam(vec(0, 0, z) + way * 0.36, vec(0, 0, z) + way * 0.44, 0.03, 0.06, color)
    raise_up("signpost", w)

    w = Works(30)
    for x, y, z, half, turn in ((-0.14, 0.02, 0.13, (0.22, 0.16, 0.13), 0.2), (0.24, 0.14, 0.1, (0.14, 0.13, 0.1), 0.9), (-0.06, 0.02, 0.35, (0.16, 0.13, 0.09), -0.3)):
        axes = np.array([vec(np.cos(turn), np.sin(turn), 0), vec(-np.sin(turn), np.cos(turn), 0), vec(0, 0, 1)])
        w.box((x, y, z), half, w.vary(0xC2BDB2, 0.06), axes, top=(0.96, 0.95))
    raise_up("cut_stone", w)

    w = Works(31)
    for i, (y, z) in enumerate(((-0.24, 0.11), (0, 0.11), (0.24, 0.11), (-0.12, 0.31), (0.12, 0.31), (0, 0.5))):
        w.tube((-0.42, y, z), (0.42, y, z), 0.115, 0.11, w.vary(0x6A4B2C, 0.12), 9, caps=False)
        for s in (-1, 1):
            w.tube((0.4 * s, y, z), (0.425 * s, y, z), 0.108, 0.104, 0xC9A06A, 9)
    raise_up("logs", w)

    w = Works(32)
    w.tube((0, 0, 0), (0, 0, 0.3), 0.23, 0.21, 0x6A4B2C, 10, caps=False)
    w.tube((0, 0, 0.28), (0, 0, 0.31), 0.2, 0.2, 0xC9A06A, 10)
    w.beam((0.02, 0, 0.36), (0.32, 0.12, 0.6), 0.03, 0.035, OAK)
    w.box((0.01, 0, 0.35), (0.07, 0.018, 0.06), 0x9AA0A8)
    raise_up("chopping_block", w)

    w = Works(33)
    w.beam((0, 0, 0), (0, 0, 1.0), 0.07, 0.07, TIMBER)
    w.beam((-0.34, 0, 0.7), (0.34, 0, 0.7), 0.06, 0.06, TIMBER)
    w.tube((0, 0, 0.4), (0, 0, 0.78), 0.13, 0.17, THATCH, 9)
    w.tube((0, 0, 0.84), (0, 0, 1.06), 0.1, 0.09, THATCH, 9)
    w.tube((0, 0, 0.55), (0, 0, 0.59), 0.162, 0.166, TIMBER, 9, caps=False)
    raise_up("dummy", w)

    w = Works(34)
    canvas = 0xCDBE9C
    for s in (-1, 1):
        for i in range(4):
            x0, x1 = -0.82 + i * 0.41, -0.82 + (i + 1) * 0.41
            sag = lambda x: 0.05 * np.sin((x + 0.82) / 1.64 * np.pi)
            ends = [(x0, 0.74 * s, 0.02), (x1, 0.74 * s, 0.02), (x1, 0, 1.18 - sag(x1)), (x0, 0, 1.18 - sag(x0))]
            shade = w.vary(canvas, 0.05)
            w.quad(*(ends if s > 0 else ends[::-1]), shade)
            w.quad(*(ends[::-1] if s > 0 else ends), tone(shade, 0.5))
    w.face([(-0.8, -0.72, 0.02), (-0.8, 0, 1.16), (-0.8, 0.72, 0.02)][::-1], tone(canvas, 0.85))
    w.face([(0.8, -0.72, 0.02), (0.8, -0.12, 0.02), (0.8, 0, 1.16)], tone(canvas, 0.9))
    w.face([(0.8, 0.12, 0.02), (0.8, 0.72, 0.02), (0.8, 0, 1.16)], tone(canvas, 0.9))
    w.face([(0.78, -0.2, 0.01), (0.78, 0.2, 0.01), (0.78, 0, 1.1)], 0x2A2119)
    for s in (-1, 1):
        w.beam((0.85 * s, 0, 0), (0.85 * s, 0, 1.3), 0.05, 0.05, TIMBER)
    raise_up("tent", w)

    w = Works(35)
    for i in range(9):
        a = 2 * np.pi * i / 9
        w.box((0.26 * np.cos(a), 0.26 * np.sin(a), 0.05), (0.07, 0.055, 0.055), w.vary(STONE, 0.15), top=(0.7, 0.7))
    for i in range(4):
        a = 2 * np.pi * i / 4 + 0.4
        w.tube((0.19 * np.cos(a), 0.19 * np.sin(a), 0.04), (-0.03 * np.cos(a), -0.03 * np.sin(a), 0.2), 0.035, 0.03, 0x3A2A1E, 6)
    raise_up("campfire", w)
    w = Works(35)
    for i, (h, r) in enumerate(((0.42, 0.1), (0.3, 0.08), (0.27, 0.07))):
        a = 2.1 * i
        x, y = 0.06 * np.cos(a) * (i > 0), 0.06 * np.sin(a) * (i > 0)
        w.tube((x, y, 0.08), (x, y, h * 0.45), r * 0.6, r, 0xFF7A20, 6, caps=False)
        w.tube((x, y, h * 0.45), (x * 1.5, y * 1.5, h + 0.06), r, 0.0, 0xFFB040, 6, caps=False)
    raise_up("campfire:glow", w, "glow", 0.0)

    w = Works(36)
    for i in range(4):
        x = (i - 1.5) * 0.25
        h = 1.25 + 0.06 * (i % 2)
        w.tube((x, 0, 0), (x, 0, h), 0.12, 0.115, w.vary(0x6A4B2C, 0.12), 8, caps=False)
        w.tube((x, 0, h), (x, 0, h + 0.2), 0.115, 0.0, 0x9A754A, 8, caps=False)
    raise_up("palisade", w)

    w = Works(37)
    for sx in (-1, 1):
        for sy in (-1, 1):
            w.beam((0.42 * sx, 0.42 * sy, 0), (0.36 * sx, 0.36 * sy, 2.0), 0.075, 0.075, TIMBER)
            w.beam((0.38 * sx, 0.38 * sy, 2.0), (0.38 * sx, 0.38 * sy, 2.75), 0.06, 0.06, TIMBER)
        w.beam((0.42 * sx, -0.42, 0.25), (0.37 * sx, 0.37, 1.7), 0.045, 0.045, OAK, (1, 0, 0))
        w.beam((-0.42, 0.42 * sx, 0.25), (0.37, 0.37 * sx, 1.7), 0.045, 0.045, OAK, (0, 1, 0))
        w.beam((-0.46, 0.46 * sx, 2.32), (0.46, 0.46 * sx, 2.32), 0.04, 0.09, OAK)
        w.beam((0.46 * sx, -0.46, 2.32), (0.46 * sx, 0.46, 2.32), 0.04, 0.09, OAK)
    w.box((0, 0, 2.02), (0.5, 0.5, 0.035), OAK)
    w.tube((0, 0, 2.72), (0, 0, 3.15), 0.78, 0.0, THATCH, 4, turn=1.1)
    raise_up("lookout", w)

    w = Works(38)
    w.tube((0, 0, 0), (0, 0, 0.1), 0.13, 0.12, 0xB89A64, 8, caps=False)
    w.tube((0, 0, 0.1), (0, 0, 0.17), 0.12, 0.035, 0xC6A870, 8, caps=False)
    w.tube((0, 0, 0.17), (0, 0, 0.21), 0.035, 0.055, 0xC6A870, 8)
    raise_up("drop", w)


def floors():
    for k in range(3):
        w = Works(50 + k)
        rows = 4
        for row in range(rows):
            y = -0.5 + (row + 0.5) / rows
            at = -0.5
            step0 = w.dice.uniform(0.16, 0.3)
            while at < 0.5 - 1e-3:
                step = step0 if at == -0.5 else w.dice.uniform(0.22, 0.34)
                hi = min(at + step, 0.5)
                if 0.5 - hi < 0.12:
                    hi = 0.5
                lift = w.dice.uniform(0.012, 0.026)
                w.box(((at + hi) / 2, y, lift / 2), ((hi - at) / 2 - 0.009, 0.5 / rows - 0.009, lift), w.vary(0x9C988F, 0.13), top=(0.93, 0.9), skip="b")
                at = hi
        raise_up(f"cobbles_{k}", w, shadow=0.35)
        w = Works(60 + k)
        for _ in range(9):
            x, y = w.dice.uniform(-0.48, 0.48, 2)
            base = w.vary(0x64883C, 0.18)
            for _ in range(4):
                a, h = w.dice.uniform(0, 2 * np.pi), w.dice.uniform(0.045, 0.1)
                side = vec(np.cos(a), np.sin(a), 0) * 0.011
                foot = vec(x, y, 0) + vec(np.cos(a * 3), np.sin(a * 3), 0) * 0.02
                tip = foot + vec(np.cos(a * 3) * 0.035, np.sin(a * 3) * 0.035, h)
                w.face([foot - side, foot + side, tip], base)
                w.face([foot + side, foot - side, tip], base)
        raise_up(f"tufts_{k}", w, shadow=0.0)
    for k, color in enumerate((0xE8D44A, 0xD84A3A, 0x9A6AD0, 0xF0EEE6)):
        w = Works(70 + k)
        for _ in range(3):
            x, y = w.dice.uniform(-0.3, 0.3, 2)
            w.tube((x, y, 0), (x, y, 0.09), 0.006, 0.005, 0x5A8A3A, 4, caps=False)
            for i in range(5):
                a = 2 * np.pi * i / 5
                w.box((x + 0.019 * np.cos(a), y + 0.019 * np.sin(a), 0.095), (0.011, 0.011, 0.005), color)
            w.box((x, y, 0.1), (0.009, 0.009, 0.006), 0xF0C040)
        raise_up(f"flowers_{k}", w, shadow=0.0)
    w = Works(80)
    for _ in range(7):
        x, y = w.dice.uniform(-0.45, 0.45, 2)
        r = w.dice.uniform(0.018, 0.045)
        w.box((x, y, r * 0.3), (r, r * 0.8, r * 0.45), w.vary(0x9A948A, 0.15), top=(0.6, 0.6), skip="b")
    raise_up("pebbles", w, shadow=0.3)
    w = Works(81)
    for row in range(3):
        for i in range(6):
            x, y = -0.42 + i * 0.168 + w.dice.uniform(-0.02, 0.02), (row - 1) * 0.32
            for j in range(4):
                a = w.dice.uniform(0, 6.28)
                w.tube((x, y, 0), (x + 0.05 * np.cos(a), y + 0.05 * np.sin(a), w.dice.uniform(0.25, 0.36)), 0.009, 0.013, w.vary(0xC9A848, 0.14), 4)
    raise_up("crop", w, shadow=0.3)
    w = Works(82)
    for i in range(5):
        w.box(((i - 2) * 0.2, 0, 0.0), (0.094, 0.5, 0.025), w.vary(OAK, 0.13))
    raise_up("deck", w, ground=False)


def leaves(clay, lumps, color, seed, count, size):
    for at, r in lumps:
        clay.add(ball(at, (r, r, r * 0.82)), 0.05, color)
    lowest = min(at[2] - r * 0.8 for at, r in lumps)
    clay.tufts(count, seed, lambda p: p[:, 2] > lowest, lambda p: (p[0], p[1], -0.25), size, 0.45, 0.02, color, 0.12)


def greenery():
    for name, bark, green, seed, tall, wide in (("tree_pale", 0x8A7A5E, 0x5F9A3E, 41, 1.0, 1.0), ("tree_thorn", 0x55432F, 0x4A7A34, 42, 1.12, 1.12), ("tree_iron", 0x3E3834, 0x35614A, 43, 1.3, 1.2)):
        clay = Clay(bark)
        clay.add(chain([(0, 0, -0.03), (0.015, 0.01, 0.3 * tall), (-0.01, 0, 0.75 * tall)], [0.095 * wide, 0.06 * wide, 0.05 * wide]))
        for i in range(5):
            a = 2 * np.pi * i / 5 + 0.3
            clay.add(limb((0.03 * np.cos(a), 0.03 * np.sin(a), 0.07), (0.15 * wide * np.cos(a), 0.15 * wide * np.sin(a), -0.01), 0.035, 0.012), 0.03)
        dice = np.random.default_rng(seed)
        lumps = [((0, 0, 1.02 * tall), 0.31 * wide)]
        for i in range(5):
            a = 2 * np.pi * i / 5 + dice.uniform(-0.3, 0.3)
            lumps.append(((0.24 * wide * np.cos(a), 0.24 * wide * np.sin(a), (0.84 + dice.uniform(-0.05, 0.12)) * tall), dice.uniform(0.18, 0.25) * wide))
        leaves(clay, lumps, green, seed, 230, (0.085, 0.045))
        cast(name, clay, "matte", h=0.02, tris=2200, sharp=40, shadow=0.55)
        stump = Clay(bark)
        stump.add(limb((0, 0, -0.03), (0, 0, 0.2), 0.1 * wide, 0.085 * wide))
        for i in range(5):
            a = 2 * np.pi * i / 5 + 0.3
            stump.add(limb((0.03 * np.cos(a), 0.03 * np.sin(a), 0.06), (0.17 * wide * np.cos(a), 0.17 * wide * np.sin(a), -0.01), 0.035, 0.012), 0.03)
        stump.cut(half_space((0, 0, 0.17), (0.1, 0, 1)), 0.003, 0xCBA670)
        cast(name.replace("tree", "stump"), stump, "matte", h=0.013, tris=500, sharp=45)

    bush = Clay(0x4C8236)
    leaves(bush, [((0, 0, 0.2), 0.25), ((0.17, 0.08, 0.16), 0.18), ((-0.15, 0.1, 0.15), 0.17), ((0.02, -0.17, 0.14), 0.17)], 0x4C8236, 44, 170, (0.07, 0.04))
    bush.keep(half_space((0, 0, 0), (0, 0, -1)))
    cast("bush", bush, "matte", h=0.018, tris=1100, sharp=40)

    dead = Clay(0x7A6E60)
    dead.add(chain([(0, 0, -0.03), (0.03, 0, 0.45), (-0.02, 0.02, 0.95), (0.05, 0, 1.35)], [0.1, 0.065, 0.045, 0.008]))
    for a, z, long in ((0.4, 0.55, 0.42), (2.5, 0.7, 0.38), (4.3, 0.85, 0.34), (1.6, 1.0, 0.26)):
        way = vec(np.cos(a), np.sin(a), 0)
        dead.add(chain([(0, 0, z), way * long * 0.6 + vec(0, 0, z + 0.12), way * long + vec(0, 0, z + 0.34)], [0.035, 0.024, 0.005]), 0.02)
        dead.add(chain([way * long * 0.6 + vec(0, 0, z + 0.12), way * long * 1.05 + vec(0.08, -0.05, z + 0.16)], [0.018, 0.004]), 0.01)
    cast("dead_tree", dead, "matte", h=0.014, tris=1000)

    for k in range(2):
        w = Works(45 + k)
        tall = (2.6, 3.2)[k]
        w.tube((0, 0, 0), (0, 0, 0.5), 0.08, 0.07, 0x4A3828, 6, caps=False)
        for row in range(5):
            t = row / 5
            z = 0.34 + t * (tall - 0.7)
            r = (0.62 - 0.5 * t) * (1, 1.1)[k]
            w.tube((0, 0, z), (0.02 * (row % 2), 0, z + tall * 0.29), r, 0.0, w.vary(tone(0x2F5E34, 0.85 + 0.35 * t), 0.06), 8, turn=row * 0.7)
        raise_up(f"pine_{k}", w)

    hay = Clay(0xD0AC58)
    hay.add(ball((0, 0, 0.26), (0.4, 0.4, 0.46)))
    hay.tufts(260, 46, lambda p: np.ones(len(p)), lambda p: (p[0], p[1], -1.2), (0.09, 0.012), 0.12, 0.006, 0xDDBB68, 0.05)
    hay.keep(half_space((0, 0, 0), (0, 0, -1)))
    cast("haystack", hay, "matte", h=0.016, tris=1500, sharp=45)


def crag(seed, size, color, tall=0.8):
    clay = Clay(color)
    dice = np.random.default_rng(seed)
    clay.add(ball((0, 0, size * 0.3), (size, size * 0.9, size * tall)))
    for _ in range(3):
        a = dice.uniform(0, 6.28)
        r = size * dice.uniform(0.4, 0.6)
        clay.add(ball((size * 0.6 * np.cos(a), size * 0.6 * np.sin(a), r * 0.4), (r, r, r * 0.9)), 0.03)
    for _ in range(13):
        way = unit(dice.normal(size=3) + vec(0, 0, 0.3))
        clay.keep(half_space(way * size * dice.uniform(0.78, 0.95) + vec(0, 0, size * 0.25), way))
    clay.keep(half_space((0, 0, -0.02), (0, 0, -1)))
    return clay


def rocks():
    for ch, ore, seed in (("copper", 0xC8743A, 52), ("tin", 0xC9CED6, 53), ("iron", 0x9A4B34, 54), ("coal", 0x1C1B1E, 55)):
        clay = crag(seed, 0.33, 0x857F76)
        dice = np.random.default_rng(seed)
        ways = dice.normal(size=(60, 3)) + vec(0, 0, 0.5)
        ways /= np.linalg.norm(ways, axis=1)[:, None]
        p = ways * 0.6 + vec(0, 0, 0.1)
        for _ in range(24):
            p = p - ways * np.clip(clay.dist(p), 0, 0.1)[:, None]
        for at in p[p[:, 2] > 0.06][:17]:
            clay.add(ball(at, dice.uniform(0.026, 0.052)), 0.004, ore)
        cast(f"rock_{ch}", clay, "matte", h=0.012, tris=1500, sharp=28)
    cast("rock_spent", crag(56, 0.27, 0x7A756D, 0.6), "matte", h=0.014, tris=500, sharp=28)
    cast("boulder", crag(57, 0.5, 0x6E6A64, 1.15), "matte", h=0.022, tris=700, sharp=28)
    stone = Clay(0x7F7C78)
    stone.add(limb((0, 0, -0.05), (0.05, 0, 1.15), 0.2, 0.13, (1.1, 0.62, 1)))
    for i, way in enumerate(((1, 0.2, 0.2), (-1, 0.1, 0.35), (0.1, 1, 0.1), (0, -1, 0.15), (0.3, 0.1, 1))):
        stone.keep(half_space(vec(0.02, 0, 0.55) + unit(way) * (0.17, 0.16, 0.1, 0.1, 0.56)[i], way), 0.015)
    cast("standing_stone", stone, "matte", h=0.018, tris=500, sharp=35)
    grave = Clay(0x8A8781)
    grave.add(box((0, 0, 0.27), (0.17, 0.05, 0.28), 0.02))
    grave.add(limb((0, -0.05, 0.53), (0, 0.05, 0.53), 0.15, 0.15), 0.01)
    grave.cut([box((0, 0.06, 0.42), (0.016, 0.02, 0.12)), box((0, 0.06, 0.46), (0.07, 0.02, 0.016))], 0.003, (0.6,) * 3)
    cast("grave", grave, "matte", h=0.013, tris=600, sharp=40)


def everything():
    timber_house("house_town", TILE, 2)
    timber_house("house_cottage", THATCH, 3, 1.0, 1.85, 0x6E3A2E, 5)
    stone_house()
    chapel()
    ramparts()
    furniture()
    floors()
    greenery()
    rocks()

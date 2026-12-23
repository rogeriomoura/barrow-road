"""One person with every garment, tool and head of hair in the valley, as
separate parts on one rig. The game shows the parts a figure wears.

A part is called `name:paint`. The paint says which of the figure's colours
tints it; the clay itself carries only shading.
"""

import numpy as np
from mathutils import Vector

from clay import Clay, Rig, Shape, bake, ball, box, chain, disc, frame, half_space, limb, ring, stack, unit, vec
from motion import Puppet, about, aside, clip, ease, fore, keyed, twist

SHOULDER = vec(0.114, 0.005, 0.702)
ARM = unit((0.5, 0, -0.866))
OUT = unit((0.866, 0, 0.5))
FORE = vec(0, -1, 0)
ELBOW = SHOULDER + ARM * 0.155 + vec(0, 0.006, 0)
WRIST = ELBOW + ARM * 0.14 + vec(0, -0.012, 0)
FIST = WRIST + ARM * 0.042
HIP, KNEE, ANKLE = vec(0.06, 0, 0.455), vec(0.066, -0.01, 0.255), vec(0.07, 0.012, 0.065)


def skeleton():
    return Rig(
        {
            "root": ((0, 0, 0), (0, 0, 0.1), None, 0),
            "hips": ((0, 0, 0.47), (0, 0, 0.54), "root", 0.09),
            "spine": ((0, 0, 0.54), (0, 0, 0.62), "hips", 0.09),
            "chest": ((0, 0, 0.62), (0, 0, 0.735), "spine", 0.1),
            "neck": ((0, 0.004, 0.735), (0, 0.004, 0.79), "chest", 0.035),
            "head": ((0, 0.004, 0.79), (0, 0.004, 0.95), "neck", 0.07),
            "upper_arm.L": (SHOULDER, ELBOW, "chest", 0.045),
            "forearm.L": (ELBOW, WRIST, "upper_arm.L", 0.036),
            "hand.L": (WRIST, WRIST + ARM * 0.07, "forearm.L", 0.03),
            "thigh.L": (HIP, KNEE, "hips", 0.058),
            "shin.L": (KNEE, ANKLE, "thigh.L", 0.044),
            "foot.L": (ANKLE, (0.076, -0.08, 0.02), "shin.L", 0.035),
            "cloak1": ((0, 0.1, 0.72), (0, 0.14, 0.45), "chest", 0.02),
            "cloak2": ((0, 0.14, 0.45), (0, 0.17, 0.14), "cloak1", 0.02),
            "string": (FIST - ARM * 0.09, FIST - ARM * 0.13, "hand.L", 0.01),
        }
    )


TRUNK = ["hips", "spine", "chest"]
ARMS = ["upper_arm.L", "upper_arm.R", "forearm.L", "forearm.R"]
LEGS = ["thigh.L", "thigh.R", "shin.L", "shin.R"]


class Wardrobe:
    def __init__(self, rig):
        self.rig = rig
        self.flesh, self.faults = {}, []

    def part(self, name, clay, **how):
        thing = bake(self.rig, name, clay, name.split(":")[1], **how)
        self.flesh[name] = np.array([v.co[:] for v in thing.data.vertices])

    def covers(self, outer, inner, low, high, wide=0.16, slack=0.0):
        """Notes a fault if `inner` shows through the clay `outer` between
        two heights, `wide` keeping the arms out of it."""
        p = self.flesh[inner]
        p = p[(p[:, 2] > low) & (p[:, 2] < high) & (np.abs(p[:, 0]) < wide)]
        gap = outer.dist(p)
        bare = gap > -slack
        if bare.any():
            worst = p[np.argmax(gap)].round(3)
            self.faults.append(f"{inner} shows through at {int(bare.sum())} of {len(p)} points, worst {gap.max():.4f} at {worst}")


def head(w):
    clay = Clay()
    clay.add(ball((0, 0.012, 0.878), (0.08, 0.09, 0.083)))
    clay.add(ball((0, -0.02, 0.833), (0.06, 0.063, 0.052)), 0.035)
    clay.add(ball((0, -0.066, 0.801), (0.024, 0.02, 0.018)), 0.024)
    clay.both(ball((0.043, -0.05, 0.842), (0.022, 0.024, 0.016)), 0.02)
    clay.add(limb((-0.036, -0.077, 0.883), (0.036, -0.077, 0.883), 0.012, 0.012), 0.016)
    clay.cut_both(ball((0.031, -0.093, 0.863), (0.017, 0.016, 0.0125)), 0.012, (0.8, 0.72, 0.7))
    clay.both(limb((0.0175, -0.0855, 0.8735), (0.0455, -0.0765, 0.8725), 0.0052, 0.005), 0.004, (0.9, 0.8, 0.77))
    clay.add(limb((0, -0.081, 0.876), (0, -0.103, 0.844), 0.0075, 0.011), 0.011)
    clay.both(ball((0.011, -0.093, 0.84), 0.0085), 0.007, (0.95, 0.84, 0.8))
    clay.add(limb((-0.017, -0.083, 0.8195), (0.017, -0.083, 0.8195), 0.0065, 0.0065), 0.006, (0.95, 0.74, 0.7))
    clay.add(limb((-0.013, -0.082, 0.811), (0.013, -0.082, 0.811), 0.007, 0.007), 0.006, (0.95, 0.74, 0.7))
    clay.cut(chain([(-0.022, -0.089, 0.8175), (0, -0.0925, 0.8152), (0.022, -0.089, 0.8175)], [0.0024, 0.003, 0.0024]), 0.003, (0.5, 0.32, 0.3))
    clay.both(ball((0.081, 0.014, 0.858), (0.012, 0.02, 0.028)), 0.008, (0.97, 0.88, 0.85))
    clay.cut_both(ball((0.094, 0.009, 0.862), (0.008, 0.011, 0.016)), 0.006, (0.75, 0.6, 0.55))
    clay.add(limb((0, 0.014, 0.72), (0, 0.012, 0.815), 0.043, 0.041), 0.018)
    w.part("head:skin", clay, h=0.0042, tris=3200, bones=["neck", "head", "chest"], soft=0.01)

    white = Clay(0xC9C0B2)
    white.both(ball((0.031, -0.0715, 0.8625), (0.0155, 0.0135, 0.0125)), 0.001)
    white.both(ball((0.0302, -0.0822, 0.8625), (0.0078, 0.0045, 0.0085)), 0.0005, 0x24160E)
    w.part("eyes:eye", white, h=0.0024, tris=900, bones=["head"], shadow=0.0)
    brows = Clay()
    brows.both(limb((0.0165, -0.09, 0.8865), (0.046, -0.0795, 0.8885), 0.0052, 0.0036, (1, 1, 0.9)), 0.002)
    w.part("brows:hair", brows, h=0.003, tris=200, bones=["head"])


def scalp(clay, drop=0.0, thick=0.0):
    """The cap of hair every style starts from, open at the face."""
    clay.add(ball((0, 0.017, 0.885), (0.083 + thick, 0.092 + thick, 0.082 + thick)))
    clay.add(ball((0, 0.045, 0.85 - drop), (0.077 + thick, 0.062 + thick, 0.062)), 0.03)
    clay.cut(ball((0, -0.095, 0.838), (0.072, 0.076, 0.071)), 0.012)
    clay.cut_both(ball((0.09, -0.012, 0.842), (0.024, 0.03, 0.034)), 0.008)
    return clay


def hair(w):
    crown = vec(0, 0.045, 0.965)
    comb = lambda p: (p - crown) * vec(1, 1, 0.9) + vec(0, 0.02, -0.03)
    over = lambda p: ease((p[:, 2] - 0.845) / 0.05) * (p[:, 1] > -0.075)
    short = scalp(Clay())
    short.tufts(120, 11, over, comb, (0.042, 0.014), 0.1, 0.007, jitter=0.01)
    short.tufts(16, 12, lambda p: (p[:, 1] < -0.045) & (p[:, 2] > 0.915), (0.7, -1, -0.35), (0.032, 0.013), 0.16, 0.006, jitter=0.2)
    w.part("hair_short:hair", short, h=0.005, tris=2600, bones=["head"], sharp=50)


    long = scalp(Clay(), 0.02)
    long.add(chain([(0, 0.06, 0.87), (0, 0.088, 0.75), (0, 0.086, 0.655)], [0.068, 0.07, 0.034], (1.12, 0.5, 1)), 0.03)
    long.both(chain([(0.07, -0.022, 0.885), (0.081, -0.012, 0.8), (0.085, -0.015, 0.735)], [0.02, 0.017, 0.006]), 0.012)
    down = lambda p: ((p[0]) * 0.6, 0.1 if p[1] > 0 else -0.05, -1) if p[2] < 0.88 else comb(p)
    long.tufts(150, 13, lambda p: (p[:, 1] > -0.06) * ease((p[:, 2] - 0.65) / 0.04), down, (0.06, 0.014), 0.06, 0.007, jitter=0.03)
    w.part("hair_long:hair", long, h=0.0052, tris=2800, bones=["head", "neck", "chest"], soft=0.03, sharp=50)

    knot = vec(0, 0.095, 0.945)
    swept = scalp(Clay(), 0.0, -0.003)
    swept.add(ball(knot, (0.04, 0.036, 0.036)), 0.008)
    swept.tufts(110, 14, lambda p: (p[:, 2] > 0.84) & (np.linalg.norm(p - knot, axis=1) > 0.05), lambda p: knot - p, (0.045, 0.012), 0.03, 0.007, jitter=0.004)
    swept.tufts(26, 15, lambda p: np.linalg.norm(p - knot, axis=1) < 0.045, lambda p: np.cross(p - knot, (0.4, -0.5, 1)), (0.04, 0.011), 0.08, 0.005, jitter=0.004)
    swept.add(ring(knot - vec(0, 0.022, 0.012), (0, 0.8, 0.5), 0.027, 0.006), 0.003, (0.5, 0.45, 0.45))
    w.part("hair_bun:hair", swept, h=0.005, tris=2400, bones=["head"], sharp=50)

    crop = scalp(Clay(), 0.0, -0.004)
    crop.tufts(150, 16, lambda p: p[:, 2] > 0.85, comb, (0.017, 0.01), 0.3, 0.006, jitter=0.02)
    w.part("hair_crop:hair", crop, h=0.005, tris=1700, bones=["head"], sharp=50)

    crown_shaven = scalp(Clay())
    crown_shaven.tufts(90, 17, over, comb, (0.036, 0.013), 0.1, 0.007, jitter=0.01)
    crown_shaven.cut(ball((0, 0.012, 0.99), (0.066, 0.072, 0.07)), 0.008)
    w.part("tonsure:hair", crown_shaven, h=0.005, tris=1700, bones=["head"], sharp=50)

    for hat, top in (("cap", 0.905), ("brim", 0.905), ("hide_cap", 0.875)):
        fringe = scalp(Clay(), 0.0, -0.002)
        fringe.tufts(70, 18, lambda p: (p[:, 2] < 0.9) & (p[:, 1] > -0.06), (0, 0.15, -1), (0.036, 0.013), 0.1, 0.007, jitter=0.05)
        fringe.keep(half_space((0, 0, top), (0, 0, 1)))
        w.part(f"{hat}:hair", fringe, h=0.0055, tris=1000, bones=["head"], sharp=50)


def beards(w):
    for name, reach in (("beard_short", 0.02), ("beard_long", 0.05)):
        clay = Clay()
        clay.add(ball((0, -0.024, 0.828), (0.0655, 0.0665, 0.05)))
        clay.add(ball((0, -0.07, 0.8), (0.034, 0.03, 0.026)), 0.02)
        clay.keep(half_space((0, 0, 0.848), (0, -0.22, 1)), 0.008)
        clay.both(limb((0.005, -0.1015, 0.8295), (0.03, -0.087, 0.8175), 0.0075, 0.0035), 0.004)
        clay.cut(ball((0, -0.107, 0.8175), (0.017, 0.016, 0.0055)), 0.004)
        if name == "beard_long":
            clay.add(chain([(0, -0.07, 0.8), (0, -0.095, 0.725), (0, -0.1, 0.655)], [0.044, 0.036, 0.008], (1.1, 0.75, 1)), 0.02)
        below = lambda p: ease((0.838 - p[:, 2]) / 0.02) * (p[:, 1] < 0.01)
        clay.tufts(70 if name == "beard_short" else 110, 19, below, (0, -0.25, -1), (reach, 0.01), 0.12, 0.006, jitter=0.08)
        w.part(f"{name}:hair", clay, h=0.0046, tris=1500, bones=["head"], sharp=50)


def hands(w):
    clay = Clay()
    fist = []
    fist.append(box(WRIST + ARM * 0.034 + OUT * 0.008, (0.014, 0.026, 0.026), 0.012, np.array([OUT, FORE, ARM])))
    fist.append(limb(WRIST - ARM * 0.03, WRIST + ARM * 0.02, 0.024, 0.024, (1, 1.1, 1)))
    clay.both(fist, 0.012)
    for i in range(4):
        side = FORE * (0.0235 - i * 0.0155)
        length = (0.95, 1.05, 1.0, 0.85)[i]
        knuckle = WRIST + ARM * 0.056 + OUT * 0.012 + side
        tip = knuckle + (ARM * 0.017 - OUT * 0.014) * length
        inner = tip + (-ARM * 0.012 - OUT * 0.02) * length
        clay.both(chain([knuckle, tip, inner, inner - ARM * 0.014], [0.0105, 0.0098, 0.009, 0.0085]), 0.0035)
    root = WRIST + ARM * 0.022 + FORE * 0.024
    clay.both(chain([root, root + ARM * 0.018 + FORE * 0.012 - OUT * 0.012, root + ARM * 0.03 - OUT * 0.028 - FORE * 0.002], [0.012, 0.011, 0.0095]), 0.005)
    w.part("hands:skin", clay, h=0.0036, tris=2400, bones=["hand.L", "hand.R", "forearm.L", "forearm.R"], soft=0.008)


def girth(rows, z):
    """The middle, half width and half depth of a stack at a height."""
    rows = sorted(rows)
    return [np.interp(z, [row[0] for row in rows], [row[i] for row in rows]) for i in (1, 2, 3)]


def sleeves(clay, wide=1.0, long=0.86):
    cuff = ELBOW + (WRIST - ELBOW) * long
    clay.both(ball(SHOULDER + vec(-0.004, 0, -0.002), (0.045 * wide, 0.048, 0.044)), 0.03)
    clay.both(limb(SHOULDER, ELBOW, 0.042 * wide, 0.037 * wide), 0.02)
    clay.both(limb(ELBOW, cuff, 0.037 * wide, 0.033 * wide), 0.012)
    for i, along in enumerate((-0.024, -0.008, 0.01)):
        lean = ARM + vec(0, 0.35 if i % 2 else -0.3, 0)
        clay.both(ring(ELBOW + ARM * along, lean, 0.033 * wide, 0.006), 0.011)
    return cuff


def tunic(w, name, shoulder, waist, hip, bust):
    rows = [
        (0.335, 0.004, 0.138 * hip, 0.112 * hip, 1.0),
        (0.40, 0.002, 0.13 * hip, 0.104 * hip, 0.7),
        (0.465, 0, 0.117 * hip, 0.092 * hip, 0.2),
        (0.507, 0, 0.1 * waist, 0.077 * waist, 0.15),
        (0.56, -0.002, 0.108 * waist, 0.083, 0.1),
        (0.63, -0.002, 0.12 * shoulder, 0.09, 0),
        (0.69, 0.002, 0.121 * shoulder, 0.081, 0),
        (0.726, 0.006, 0.096 * shoulder, 0.063, 0),
        (0.76, 0.01, 0.056, 0.05, 0),
    ]
    clay = Clay()
    clay.add(stack(rows, folds=11, depth=0.075))
    cuff = sleeves(clay)
    if bust:
        clay.both(ball((0.042, -0.064, 0.64), (0.046, 0.037, 0.04)), 0.03)
    else:
        clay.both(ball((0.05, -0.062, 0.662), (0.054, 0.03, 0.04)), 0.035)
    for x, z, lean in ((0.05, 0.545, 0.03), (-0.035, 0.55, -0.025), (0.01, 0.575, 0.05), (-0.07, 0.54, 0.02)):
        ends = []
        for u, v in ((x, z), (x + lean, z + 0.035)):
            y, rx, ry = girth(rows, v)
            ends.append((u, y - ry * np.sqrt(max(1 - (u / rx) ** 2, 0)) + 0.0045, v))
        clay.add(limb(*ends, 0.008, 0.004), 0.012)
    clay.cut(limb((0, 0.0, 0.73), (0, -0.02, 0.83), 0.044, 0.062), 0.006)
    clay.cut(limb((0, -0.075, 0.768), (0, -0.1, 0.7), 0.013, 0.004), 0.006)
    w.covers(clay, "trousers:trim", 0.36, 0.49)
    clay.cut(stack([(row[0] - 0.02, row[1], row[2] * 0.86, row[3] * 0.86, row[4]) for row in rows[:3]], 11, 0.075), 0.004, (0.45, 0.45, 0.45))
    bones = TRUNK + ARMS + ["thigh.L", "thigh.R"]
    w.part(f"{name}:cloth", clay, h=0.0068, tris=5200, bones=bones, soft=0.022)

    trim = Clay()
    band = [(z, y, rx * 1.025, ry * 1.03, fold) for z, y, rx, ry, fold in rows[:3]]
    trim.add(stack([(0.331, *band[0][1:]), *band[1:]], 11, 0.075))
    trim.keep(half_space((0, 0, 0.352), (0, 0, 1)))
    trim.cut(stack([(z - 0.02, y, rx * 0.9, ry * 0.9, f) for z, y, rx, ry, f in rows[:3]], 11, 0.075), 0.002)
    trim.both(ring(cuff, ARM, 0.031, 0.008), 0.004)
    trim.add(ring((0, -0.004, 0.752), (0, -0.28, 1), 0.05, 0.0075), 0.004)
    w.part(f"{name}:trim", trim, h=0.0055, tris=1700, bones=bones, soft=0.022)


def trousers(w):
    clay = Clay()
    clay.add(ball((0, 0.004, 0.45), (0.088, 0.07, 0.055)))
    clay.both(limb(HIP + vec(-0.007, 0.002, -0.015), KNEE, 0.055, 0.049), 0.016)
    clay.both(limb(KNEE, ANKLE + vec(0, 0, 0.04), 0.049, 0.043), 0.014)
    clay.both(ball(KNEE + vec(0, -0.02, 0.004), (0.036, 0.032, 0.034)), 0.02)
    for z, lean in ((0.225, 0.3), (0.2, -0.35), (0.275, -0.25)):
        clay.both(ring((0.068, 0.002, z), (0.1, lean, 1), 0.043, 0.0065), 0.013)
    w.part("trousers:trim", clay, h=0.0075, tris=2400, bones=["hips", *LEGS], soft=0.022)


def boots(w):
    clay = Clay()
    clay.both(limb((0.068, 0.006, 0.19), ANKLE, 0.052, 0.041), 0.01)
    clay.both(limb((0.071, 0.022, 0.034), (0.077, -0.076, 0.03), 0.036, 0.034, (1, 1, 0.92)), 0.018)
    clay.both(limb((0.071, 0.0, 0.07), (0.076, -0.05, 0.045), 0.034, 0.026), 0.018)
    clay.cut(half_space((0, 0, 0.004), (0, 0, 1)), 0.003)
    clay.both(ring((0.068, 0.006, 0.186), (0, 0.08, 1), 0.047, 0.011), 0.004, (1.25, 1.2, 1.15))
    clay.both(ring((0.07, 0.004, 0.085), (0, 0.5, 1), 0.04, 0.0065), 0.004, (0.62, 0.6, 0.58))
    clay.both(limb((0.071, 0.024, 0.009), (0.077, -0.08, 0.009), 0.04, 0.038, (1, 1, 0.28)), 0.002, (0.5, 0.48, 0.46))
    w.part("boots:leather", clay, h=0.0062, tris=2600, bones=["shin.L", "shin.R", "foot.L", "foot.R"], soft=0.012)


def belt(w):
    clay = Clay()
    clay.add(stack([(0.49, 0, 0.1105, 0.0875), (0.522, 0, 0.1085, 0.0855)], edge=0.004))
    clay.add(limb((0.03, -0.088, 0.5), (0.052, -0.09, 0.43), 0.011, 0.009, (1, 0.5, 1)), 0.004)
    clay.add(box((-0.088, -0.05, 0.482), (0.026, 0.024, 0.03), 0.011), 0.003, (1.35, 1.25, 1.15))
    w.part("belt:belt", clay, h=0.0055, tris=1000, bones=["hips", "spine"])
    brass = Clay()
    brass.add(box((0, -0.0895, 0.506), (0.021, 0.006, 0.0195), 0.004))
    brass.cut(box((0, -0.095, 0.506), (0.012, 0.01, 0.011), 0.003), 0.002, (0.3, 0.25, 0.2))
    brass.add(limb((0, -0.096, 0.506), (0.016, -0.096, 0.506), 0.0028, 0.0028), 0.001)
    w.part("belt:brass", brass, h=0.0026, tris=450, bones=["hips", "spine"], sharp=40)


def grip_right(v):
    return vec(-v[0], v[1], v[2])


def blades(w):
    at = grip_right(FIST)
    up = grip_right(-ARM)
    turned = np.array([grip_right(OUT), up, FORE])
    for name, reach, wide in (("blade", 0.36, 0.021), ("longblade", 0.52, 0.026), ("dagger", 0.21, 0.018)):
        metal = Clay()
        start, tip = at + FORE * 0.05, at + FORE * (0.05 + reach)
        body = box((start + tip) / 2 - FORE * 0.02, (0.0062, wide, reach / 2 - 0.02), 0.002, turned)
        metal.add(body)
        metal.add(limb(tip - FORE * 0.045, tip, wide * 0.98, 0.003, (1, 1, 1)), 0.004)
        slim = OUT * vec(-1, 1, 1)
        metal.keep(half_space(at + slim * 0.0062, slim))
        metal.keep(half_space(at - slim * 0.0062, -slim))
        for s in (-1, 1):
            metal.cut(limb(at + slim * 0.0095 * s + FORE * 0.05, at + slim * 0.0095 * s + FORE * (0.05 + reach * 0.72), 0.0055, 0.005), 0.002, (0.62, 0.64, 0.7))
        w.part(f"{name}:metal", metal, h=0.0042, tris=700, bones=["hand.R"], sharp=32, shadow=0.25)
        fit = Clay()
        cross = 0.05 + wide * 0.5
        fit.add(limb(at + FORE * 0.045 + up * cross, at + FORE * 0.045 - up * cross, 0.0085, 0.0085))
        fit.add(ball(at + FORE * 0.045, 0.014), 0.008)
        for s in (-1, 1):
            fit.add(ball(at + FORE * 0.045 + up * cross * s, 0.0115), 0.004)
        fit.add(ball(at - FORE * 0.052, 0.0155), 0.004)
        fit.add(limb(at + FORE * 0.045, at - FORE * 0.05, 0.0105, 0.0095), 0.003, (0.45, 0.4, 0.36))
        w.part(f"{name}:fitting", fit, h=0.004, tris=700, bones=["hand.R"])


def bow(at, along, out):
    """A strung bow through `at`, its limbs running along `along` and its
    belly facing away from `out`. Returns the wood and where the string ties."""
    along, out = unit(along), unit(out)
    wood = Clay()
    for s in (-1, 1):
        path = [at, at + along * 0.1 * s + out * 0.012, at + along * 0.22 * s - out * 0.022, at + along * 0.31 * s - out * 0.085, at + along * 0.325 * s - out * 0.068]
        wood.add(chain(path, [0.0125, 0.0115, 0.0085, 0.0055, 0.0035]), 0.006)
    wood.add(limb(at - along * 0.028, at + along * 0.028, 0.0145, 0.0145), 0.003, (0.45, 0.38, 0.34))
    return wood, [at + along * 0.31 * s - out * 0.085 for s in (-1, 1)]


def bows(w):
    wood, ties = bow(FIST, FORE, ARM)
    w.part("bow:wood", wood, h=0.0042, tris=800, bones=["hand.L"])
    nock = FIST - ARM * 0.085
    cord = Clay(0xE6DEC8)
    cord.add([limb(ties[0], nock, 0.0024, 0.0024), limb(nock, ties[1], 0.0024, 0.0024)], 0.001)

    def pulled(p):
        share = np.clip(1 - np.abs((p - FIST) @ FORE) / 0.31, 0, 1)
        return ["hand.L", "string"], np.array([1 - share, share])

    w.part("bow:cord", cord, h=0.002, tris=500, shadow=0.0, weigh=pulled)
    slung = vec(-0.01, 0.142, 0.6)
    wood, ties = bow(slung, (0.55, 0, 0.84), (0, 1, 0))
    w.part("bow_back:wood", wood, h=0.0042, tris=800, bones=["chest"])
    cord = Clay(0xE6DEC8).add(limb(*ties, 0.0024, 0.0024))
    w.part("bow_back:cord", cord, h=0.002, tris=300, bones=["chest"], shadow=0.0)

    foot, mouth = vec(0.055, 0.128, 0.5), vec(-0.075, 0.122, 0.735)
    lie = unit(mouth - foot)
    tube = Clay()
    tube.add(limb(foot, mouth, 0.029, 0.036))
    tube.keep(half_space(mouth, lie))
    tube.cut(limb(mouth, mouth - lie * 0.03, 0.029, 0.029), 0.002, (0.3, 0.3, 0.3))
    for along in (0.04, 0.14, 0.255):
        tube.add(ring(foot + lie * along, lie, 0.03 + along * 0.025, 0.005), 0.002, (1.5, 1.35, 1.2))
    tube.add(strap(-1, 0.007), 0.002, (0.75, 0.7, 0.7))
    w.part("quiver:leather", tube, h=0.0052, tris=1500, bones=TRUNK)
    shafts = Clay(0xD9C49A)
    for i, (a, b) in enumerate(((0.0, 0.0), (0.016, 0.008), (-0.015, 0.01), (0.007, -0.016), (-0.01, -0.013))):
        root = mouth + vec(a, b, 0) - lie * 0.03
        tip = root + lie * (0.1 + 0.012 * (i % 3))
        shafts.add(limb(root, tip, 0.0032, 0.0032), 0.001)
        shafts.add(box(tip - lie * 0.02, (0.0095, 0.0016, 0.02), 0.001, frame(lie, (1, 0.6 * (i % 3), 0))), 0.001, 0xB5402C if i % 2 else 0xE8E0CC)
    w.part("quiver:cord", shafts, h=0.0028, tris=900, bones=["chest"], shadow=0.0)


def strap(over, r):
    """A band across the body, over the shoulder on side `over` (1 is left)."""
    points = []
    for i in range(25):
        a = 2 * np.pi * i / 24
        x, y = np.cos(a) * over, np.sin(a)
        high = 0.5 + 0.5 * np.cos(a)
        z = 0.488 + 0.262 * high ** 0.85
        rx = 0.124 - 0.036 * high ** 3
        points.append((x * rx, 0.002 + y * (0.099 - 0.014 * high**2), z))
    return chain(points, [r] * 25)


def tools(w):
    at = grip_right(FIST)
    down = grip_right(ARM)
    out = grip_right(OUT)
    cross = np.array([out, FORE, down])

    def haft(clay, back, reach, r, k=0.003, tint=None):
        clay.add(limb(at - FORE * back, at + FORE * reach, r, r * 0.92), k, tint)

    wood, head = Clay(), Clay()
    haft(wood, 0.11, 0.31, 0.0115)
    wood.add(ball(at - FORE * 0.11, 0.015), 0.006)
    top = at + FORE * 0.275
    head.add(box(top, (0.012, 0.024, 0.026), 0.005, cross))
    head.add(box(top + down * 0.045, (0.006, 0.03, 0.026), 0.003, cross), 0.012)
    head.add(box(top + down * 0.072, (0.0028, 0.05, 0.014), 0.002, cross), 0.014, (1.25, 1.25, 1.28))
    head.keep(ball(top + down * 0.005, (0.2, 0.085, 0.085)))
    w.part("axe:wood", wood, h=0.0045, tris=500, bones=["hand.R"])
    w.part("axe:steel", head, h=0.0036, tris=700, bones=["hand.R"], sharp=35, shadow=0.25)

    wood, head = Clay(), Clay()
    haft(wood, 0.13, 0.33, 0.0115)
    top = at + FORE * 0.315
    head.add(box(top, (0.014, 0.02, 0.024), 0.005, cross))
    for s in (-1, 1):
        head.add(chain([top, top + down * 0.075 * s - FORE * 0.008, top + down * 0.145 * s - FORE * 0.04], [0.013, 0.011, 0.0025]), 0.006)
    w.part("pick:wood", wood, h=0.0045, tris=500, bones=["hand.R"])
    w.part("pick:steel", head, h=0.004, tris=600, bones=["hand.R"], sharp=40, shadow=0.25)

    wood = Clay()
    wood.add(chain([at - FORE * 0.13, at + FORE * 0.25, at + FORE * 0.72], [0.0105, 0.0075, 0.0028]))
    wood.add(limb(at - FORE * 0.13, at - FORE * 0.04, 0.0135, 0.0125), 0.003, (0.6, 0.5, 0.42))
    for along in (0.1, 0.28, 0.46):
        wood.add(ring(at + FORE * along, FORE, 0.0075, 0.0035), 0.001, (0.5, 0.5, 0.55))
    w.part("rod:wood", wood, h=0.0036, tris=900, bones=["hand.R"])
    line = Clay(0xE6E4DC).add(limb(at + FORE * 0.72, at + FORE * 0.77 + down * 0.42, 0.0016, 0.0016))
    line.add(ball(at + FORE * 0.77 + down * 0.42, 0.013), 0.002, 0xC23A2A)
    w.part("rod:cord", line, h=0.0022, tris=500, bones=["hand.R"], shadow=0.0)

    wood, head = Clay(), Clay()
    haft(wood, 0.075, 0.19, 0.0115)
    top = at + FORE * 0.185
    head.add(box(top, (0.021, 0.023, 0.05), 0.006, cross))
    head.cut(ring(top, down, 0.029, 0.004), 0.003, (0.7, 0.7, 0.72))
    w.part("hammer:wood", wood, h=0.0045, tris=400, bones=["hand.R"])
    w.part("hammer:steel", head, h=0.004, tris=400, bones=["hand.R"], sharp=35, shadow=0.25)

    staff = Clay()
    points = [at + FORE * f + out * 0.009 * np.sin(f * 17) for f in np.linspace(-0.47, 0.53, 9)]
    staff.add(chain(points, [0.01, 0.0115, 0.012, 0.0125, 0.013, 0.0125, 0.0135, 0.0145, 0.018]), 0.006)
    crook = [at + FORE * (0.53 + 0.05 * np.sin(a)) + down * (0.045 - 0.045 * np.cos(a)) for a in np.linspace(0, 4.4, 9)]
    staff.add(chain(crook, np.linspace(0.017, 0.008, 9)), 0.006)
    w.part("staff:wood", staff, h=0.0055, tris=1200, bones=["hand.R"])


def baggage(w):
    inward = -OUT
    book = Clay()
    middle = FIST + inward * 0.012 + ARM * 0.03
    axes = np.array([OUT, FORE, ARM])
    book.add(box(middle, (0.017, 0.055, 0.07), 0.004, axes))
    book.cut(box(middle + ARM * 0.004 + FORE * 0.006, (0.0115, 0.056, 0.0715), 0.002, axes), 0.001)
    w.part("book:book", book, h=0.0042, tris=500, bones=["hand.L"], sharp=35)
    leaves = Clay(0xE8DFC6).add(box(middle, (0.0118, 0.049, 0.065), 0.002, axes))
    w.part("book:cord", leaves, h=0.005, tris=150, bones=["hand.L"], sharp=35)

    pail = Clay()
    mouth, base = FIST + ARM * 0.075, FIST + ARM * 0.195
    pail.add(limb(mouth - ARM * 0.02, base + ARM * 0.02, 0.064, 0.052))
    pail.keep([half_space(mouth, -ARM), half_space(base, ARM)])
    pail.cut(limb(mouth - ARM * 0.03, base - ARM * 0.03, 0.054, 0.045), 0.002, (0.45, 0.4, 0.38))
    for i in range(12):
        a = 2 * np.pi * i / 12
        way = OUT * np.cos(a) + FORE * np.sin(a)
        pail.cut(limb(mouth + way * 0.064, base + way * 0.054, 0.0022, 0.0022), 0.002, (0.6, 0.55, 0.5))
    w.part("bucket:wood", pail, h=0.0048, tris=1200, bones=["hand.L"], sharp=45)
    iron = Clay()
    iron.add([ring(mouth + ARM * 0.018, ARM, 0.0625, 0.0045), ring(mouth + ARM * 0.09, ARM, 0.056, 0.0045)])
    arc = [mouth + FORE * 0.062 * np.cos(a) - ARM * 0.075 * np.sin(a) for a in np.linspace(0, np.pi, 9)]
    iron.add(chain(arc, [0.004] * 9), 0.002)
    w.part("bucket:steel", iron, h=0.0036, tris=700, bones=["hand.L"])

    sack = Clay()
    sack.add(ball((0.105, 0.085, 0.79), (0.082, 0.105, 0.075)))
    sack.add(ball((0.1, 0.15, 0.735), (0.07, 0.065, 0.075)), 0.05)
    sack.add(limb((0.105, -0.005, 0.815), (0.105, -0.055, 0.83), 0.026, 0.036), 0.02)
    sack.cut(limb((0.105, -0.062, 0.832), (0.105, -0.09, 0.84), 0.024, 0.036), 0.004, (0.6, 0.55, 0.5))
    for a in range(5):
        sack.add(limb((0.07 + a * 0.017, 0.0, 0.838 - abs(a - 2) * 0.006), (0.05 + a * 0.027, 0.08, 0.862 - abs(a - 2) * 0.012), 0.008, 0.002), 0.012)
    w.part("sack:sack", sack, h=0.0062, tris=1500, bones=["chest"])

    bag = Clay()
    bag.add(box((0.152, 0.004, 0.418), (0.03, 0.062, 0.05), 0.016))
    bag.add(box((0.166, 0.004, 0.44), (0.021, 0.066, 0.034), 0.009), 0.002, (0.82, 0.8, 0.78))
    bag.add(strap(-1, 0.0085), 0.003, (0.7, 0.68, 0.66))
    w.part("satchel:satchel", bag, h=0.0055, tris=1500, bones=TRUNK, soft=0.02)
    clasp = Clay().add(ball((0.187, 0.004, 0.414), (0.006, 0.013, 0.012)))
    w.part("satchel:brass", clasp, h=0.0035, tris=150, bones=["hips"])

    star = Clay().add(disc((-0.052, -0.094, 0.668), (0.1, -1, 0.1), 0.013, 0.005))
    for i in range(6):
        a = 2 * np.pi * i / 6 + np.pi / 2
        star.add(limb((-0.052, -0.095, 0.668), (-0.052 + 0.027 * np.cos(a), -0.093, 0.668 + 0.027 * np.sin(a)), 0.007, 0.0015), 0.002)
    w.part("badge:brass", star, h=0.0028, tris=400, bones=["chest"], sharp=35)

    sheath = Clay()
    top, tip = vec(0.128, -0.045, 0.485), vec(0.158, 0.2, 0.27)
    along = unit(tip - top)
    sheath.add(limb(top, tip, 0.021, 0.013, (0.55, 1, 1)))
    w.part("scabbard:leather", sheath, h=0.005, tris=500, bones=["hips"])
    hilt = Clay()
    hilt.add(limb(top, top - along * 0.085, 0.0095, 0.0095), 0.002, (0.5, 0.45, 0.4))
    hilt.add(ball(top - along * 0.095, 0.0145), 0.003)
    up = unit(np.cross(along, (1, 0, 0)))
    hilt.add(limb(top - along * 0.012 - up * 0.045, top - along * 0.012 + up * 0.045, 0.0075, 0.0075), 0.003)
    hilt.add(ball(tip, (0.0095, 0.016, 0.016)), 0.003)
    w.part("scabbard:brass", hilt, h=0.0042, tris=600, bones=["hips"])


def shields(w):
    held = (WRIST - ARM * 0.05 + OUT * 0.05, np.array([OUT, FORE, ARM]), ["forearm.L"])
    slung = (vec(0.0, 0.135, 0.6), np.array([vec(0, 1, 0), vec(1, 0, 0), vec(0, 0, -1)]), ["chest"])
    for name, (at, axes, bones) in (("shield", held), ("shield_back", slung)):
        face, across, down = axes

        def outline(clay, grow, half, bulge=0.0):
            clay.add(box(at + face * bulge - down * 0.03, (half, 0.108 + grow, 0.16 + grow), 0.003, axes))
            for s in (-1, 1):
                clay.keep(disc(at + across * 0.105 * s - down * 0.075, face, 0.232 + grow, 0.1), 0.004)
            clay.keep(half_space(at - down * (0.125 + grow), -down), 0.004)

        plate = Clay()
        outline(plate, -0.004, 0.0075)
        plate.add(limb(at - down * 0.115 + face * 0.007, at + down * 0.12 + face * 0.007, 0.007, 0.004), 0.01, (1.12, 1.12, 1.14))
        w.part(f"{name}:metal", plate, h=0.0052, tris=900, bones=bones, sharp=35, shadow=0.2)
        rim = Clay()
        outline(rim, 0.008, 0.0115)
        inner = Clay()
        outline(inner, -0.007, 0.05)
        hole = Shape(inner.dist, at - 0.3, at + 0.3)
        rim.cut(hole, 0.002)
        rim.add(ball(at + face * 0.008 - down * 0.02, 0.026), 0.003)
        w.part(f"{name}:edge", rim, h=0.0052, tris=1200, bones=bones, sharp=40, shadow=0.2)


def side(point, s):
    """A point given as (toward that side, forward, up)."""
    return (point[0] * (1 if s == "L" else -1), -point[1], point[2])


HANG = (0.185, 0.03, 0.43)
READY = (0.17, 0.12, 0.5)


class Person(Puppet):
    def hand(self, s, at, grip=None):
        self.reach(f"upper_arm.{s}", f"forearm.{s}", side(at, s), side((0.55, -1, -0.35), s))
        if grip is not None:
            self.point(f"hand.{s}", FORE, side(grip, s))
        return self

    def foot(self, s, along=0.0, up=0.0, tip=0.0, wide=0.0):
        x, y, z = ANKLE
        self.reach(f"thigh.{s}", f"shin.{s}", side((x + wide, along - y, z + up), s), (0, -1, 0))
        return self.level(f"foot.{s}", fore(tip))

    def feet(self, stance=0.0):
        return self.foot("L", stance, wide=abs(stance) * 0.2).foot("R", -stance, wide=abs(stance) * 0.2)


def clips(rig):
    # Where the right hand rests, and which way what it holds points: empty,
    # with a weapon, or with a long tool carried upright.
    rests = {
        "": (HANG, (-0.15, 1, -0.25)),
        "_armed": (READY, (-0.12, 1, 0.42)),
        "_tool": ((0.185, 0.13, 0.5), (0.1, 0.12, 1)),
    }

    def idle(held):
        at, way = rests[held]

        def pose(t):
            breath = np.sin(2 * np.pi * t)
            shift = np.sin(2 * np.pi * t + 1.1)
            look = keyed([(0, 0), (0.3, 0), (0.42, 14), (0.6, 14), (0.74, -7), (0.9, -7), (1, 0)], t)
            p = Person(
                rig,
                {
                    "hips": twist(1.5 * shift),
                    "spine": fore(-0.6 * breath),
                    "chest": fore(-1.2 * breath) @ twist(-1.5 * shift),
                    "head": twist(look) @ fore(1.2 * breath),
                    "cloak1": fore(1.5 * breath),
                    "cloak2": fore(2 * shift),
                },
                {"hips": (0.005 * shift, 0, -0.006 + 0.002 * breath)},
            )
            p.feet(0.012)
            lift = 0.004 * breath
            p.hand("L", (HANG[0], HANG[1], HANG[2] + lift), (-0.15, 1, -0.25))
            p.hand("R", (at[0], at[1], at[2] + lift), (way[0], way[1], way[2] + 0.02 * breath))
            return p.done()

        return pose

    def walk(held):
        reach = 0.19
        at, way = rests[held]

        def pose(t):
            wave = np.cos(2 * np.pi * t)
            rise = -0.02 + 0.014 * -np.cos(4 * np.pi * t + 0.5)
            p = Person(
                rig,
                {
                    "hips": twist(-8 * wave) @ fore(-5) @ aside(2.5 * np.sin(2 * np.pi * t)),
                    "spine": twist(5 * wave) @ fore(-3),
                    "chest": twist(10 * wave) @ fore(-2),
                    "neck": fore(5) @ twist(-5 * wave),
                    "head": twist(-2 * wave) @ fore(3),
                    "cloak1": fore(-11 + 3 * np.sin(4 * np.pi * t)),
                    "cloak2": fore(-13 + 6 * np.sin(4 * np.pi * t - 1.0)),
                },
                {"hips": (0, -0.012, rise)},
            )
            for s, offset in (("L", 0.0), ("R", 0.5)):
                phase = (t + offset) % 1.0
                stance = 0.42
                if phase < stance:
                    k = phase / stance
                    along, up = reach * (1 - 2 * k), 0.0
                    tip = 16 * (1 - ease(k * 4)) - 34 * ease((k - 0.62) / 0.38)
                    up = 0.028 * ease((k - 0.62) / 0.38)
                else:
                    k = (phase - stance) / (1 - stance)
                    along = -reach + 2 * reach * ease(k)
                    up = 0.028 * (1 - k) ** 2 + 0.085 * np.sin(np.pi * k**0.8)
                    tip = -34 * (1 - ease(k * 1.6)) + 16 * ease((k - 0.5) * 2)
                p.foot(s, along, up, tip)
            swing = 0.13 * wave
            p.hand("L", (0.17, 0.05 - swing, 0.455 + abs(swing) * 0.35), (-0.25, 1, 0.1 - swing * 2))
            if held:
                p.hand("R", (at[0], at[1] + swing * 0.35, at[2]), (way[0], way[1], way[2] + swing * 0.6))
            else:
                p.hand("R", (0.17, 0.05 + swing, 0.455 + abs(swing) * 0.35), (-0.25, 1, 0.1 + swing * 2))
            return p.done()

        return pose

    def attack(t):
        at = keyed([(0, READY), (0.3, (0.17, -0.05, 0.87)), (0.36, (0.17, -0.06, 0.88)), (0.54, (0.03, 0.29, 0.62)), (0.72, (-0.08, 0.2, 0.47)), (1, READY)], t)
        edge = keyed([(0, (-0.12, 1, 0.42)), (0.3, (0.25, -0.55, 0.8)), (0.36, (0.25, -0.6, 0.75)), (0.52, (-0.1, 1, 0.1)), (0.7, (-0.8, 0.45, -0.45)), (1, (-0.12, 1, 0.42))], t)
        turn = keyed([(0, 0), (0.32, -30), (0.54, 26), (0.74, 30), (1, 0)], t)
        step = keyed([(0, 0), (0.3, -0.3), (0.52, 1), (0.76, 0.85), (1, 0)], t)
        p = Person(
            rig,
            {
                "hips": twist(turn * 0.35) @ fore(-7 * step),
                "spine": twist(turn * 0.3) @ fore(-5 * step),
                "chest": twist(turn * 0.45) @ fore(-4 * step),
                "neck": twist(-turn * 0.45),
                "head": twist(-turn * 0.45) @ fore(10 * step),
                "cloak1": fore(-10 * abs(step)),
                "cloak2": fore(-8 * abs(step)),
            },
            {"hips": (0, -0.075 * step, -0.03 * max(step, 0) - 0.006)},
        )
        p.foot("L", 0.012 + 0.13 * max(step, 0), 0.05 * np.sin(np.pi * np.clip((t - 0.3) / 0.2, 0, 1)))
        p.foot("R", -0.012 - 0.05 * max(step, 0), 0.018 * max(step, 0), -22 * max(step, 0))
        p.hand("L", keyed([(0, HANG), (0.32, (0.15, 0.2, 0.6)), (0.56, (0.22, -0.06, 0.52)), (1, HANG)], t), (-0.3, 1, 0.1))
        p.hand("R", at, edge)
        return p.done()

    def hit(t):
        k = keyed([(0, 0), (0.25, 1), (1, 0)], t)
        p = Person(
            rig,
            {"hips": fore(5 * k), "spine": fore(-10 * k) @ twist(12 * k), "chest": fore(-10 * k), "head": fore(14 * k) @ twist(-10 * k)},
            {"hips": (0, 0.05 * k, -0.022 * k - 0.006)},
        )
        p.foot("L", 0.012).foot("R", -0.012 - 0.06 * k)
        p.hand("L", np.array(HANG) + np.array((0.03, 0.1, 0.13)) * k, (-0.3, 1, 0.1))
        p.hand("R", np.array(READY) + np.array((0.03, 0.02, 0.05)) * k, (-0.12, 1, 0.42))
        return p.done()

    def die(t):
        k = keyed([(0, 0), (0.25, 0.12), (0.78, 1.0), (0.87, 0.965), (1, 1)], t)
        slack = keyed([(0, 0), (0.3, 1), (0.8, 0.5), (1, 0.25)], t)
        p = Person(
            rig,
            {
                "root": fore(82 * k),
                "spine": fore(-10 * slack),
                "chest": fore(-6 * slack),
                "neck": fore(4 * k),
                "head": fore(-20 * slack + 8 * k) @ twist(16 * k),
                "thigh.L": fore(26 * slack) @ aside(5 * k),
                "shin.L": fore(-40 * slack),
                "thigh.R": fore(10 * slack) @ aside(-8 * k),
                "shin.R": fore(-20 * slack),
                "foot.L": fore(-20 * k),
                "foot.R": fore(-24 * k),
                "upper_arm.L": aside(34 * k) @ fore(22 * slack),
                "upper_arm.R": aside(-28 * k) @ fore(15 * slack),
                "forearm.L": fore(18 * slack),
                "forearm.R": fore(28 * slack),
            },
            {"root": (0, -0.3 * k, 0.095 * k)},
        )
        p.point("hand.R", FORE, side((1, 0.25, 0.02), "R"), k)
        return p.done()

    def both_hands(p, along):
        """Brings the left hand to the haft, `along` it from the right."""
        haft = p.carried("hand.R")
        grip = haft.to_quaternion() @ Vector(FORE)
        fist = haft @ Vector(grip_right(FIST) + FORE * along)
        p.reach("upper_arm.L", "forearm.L", fist + Vector((0.02, 0.02, 0.035)), (0.6, 0.6, -0.6))
        p.point("hand.L", FORE, grip)

    def shoot(t):
        turn = keyed([(0, 0), (0.22, 1), (0.8, 1), (1, 0)], t)
        pull = keyed([(0, 0), (0.24, 0), (0.48, 1), (0.52, 1)], t) if t <= 0.52 else 0.0
        p = Person(
            rig,
            {
                "hips": twist(-28 * turn),
                "spine": twist(-14 * turn),
                "chest": twist(-22 * turn) @ fore(2 * pull),
                "neck": twist(28 * turn),
                "head": twist(32 * turn) @ aside(-5 * turn),
            },
            {"hips": (0, 0, -0.012 * turn - 0.006), "string": tuple(-ARM * 0.2 * pull)},
        )
        p.foot("L", 0.012 + 0.1 * turn).foot("R", -0.012 - 0.09 * turn, wide=0.02 * turn)
        aim = np.array((0.035, 0.34, 0.715))
        p.hand("L", np.array(HANG) * (1 - turn) + aim * turn, np.array((-0.15, 1, -0.25)) * (1 - turn) + np.array((-0.12, 0.05, 1)) * turn)
        nock = p.carried("string") @ Vector(FIST - ARM * 0.085)
        rest = Vector(side(HANG, "R"))
        ready = ease(t / 0.24) if t < 0.52 else ease((1 - t) / 0.4)
        near = nock + Vector((-0.02, 0.045, 0.0)) if t < 0.52 else Vector((-0.07, 0.03, 0.75))
        p.reach("upper_arm.R", "forearm.R", rest.lerp(near, ready), (-0.8, 0.7, 0.1))
        p.point("hand.R", FORE, (0.4, -0.4, 0.8), ready * 0.6)
        return p.done()

    def chop(t):
        k = keyed([(0, 0), (0.36, -1), (0.42, -1), (0.6, 1), (0.72, 0.92), (1, 0)], t)
        at = keyed([(0, (0.12, 0.2, 0.56)), (0.36, (0.21, 0.02, 0.8)), (0.42, (0.21, 0.01, 0.81)), (0.6, (0.0, 0.27, 0.54)), (0.72, (0.0, 0.265, 0.545)), (1, (0.12, 0.2, 0.56))], t)
        edge = keyed([(0, (-0.3, 1, 0.5)), (0.36, (0.45, -0.35, 0.85)), (0.42, (0.5, -0.4, 0.8)), (0.6, (-0.45, 1, -0.05)), (0.72, (-0.42, 1, 0.0)), (1, (-0.3, 1, 0.5))], t)
        p = Person(
            rig,
            {
                "hips": twist(12 * k) @ fore(-4),
                "spine": twist(12 * k) @ fore(-5 - 4 * k),
                "chest": twist(16 * k) @ fore(-4 - 4 * k),
                "neck": twist(-16 * k),
                "head": twist(-18 * k) @ fore(4),
            },
            {"hips": (0, -0.02 * k, -0.02)},
        )
        p.foot("L", 0.09, wide=0.012).foot("R", -0.07, wide=0.02)
        p.hand("R", at, edge)
        both_hands(p, 0.115)
        return p.done()

    def mine(t):
        k = keyed([(0, 0), (0.36, -1), (0.42, -1), (0.6, 1), (0.74, 0.9), (1, 0)], t)
        at = keyed([(0, (0.1, 0.2, 0.56)), (0.36, (0.12, 0.04, 0.93)), (0.42, (0.12, 0.03, 0.94)), (0.6, (0.06, 0.29, 0.47)), (0.74, (0.06, 0.28, 0.48)), (1, (0.1, 0.2, 0.56))], t)
        edge = keyed([(0, (-0.1, 1, 0.6)), (0.36, (0.05, -0.5, 0.85)), (0.42, (0.05, -0.6, 0.8)), (0.6, (-0.05, 1, -0.55)), (0.74, (-0.05, 1, -0.5)), (1, (-0.1, 1, 0.6))], t)
        p = Person(
            rig,
            {
                "hips": fore(-6 - 5 * k),
                "spine": fore(-7 - 10 * k) @ twist(3 * k),
                "chest": fore(-5 - 9 * k) @ twist(4 * k),
                "neck": fore(6 * k),
                "head": fore(6 + 8 * k),
            },
            {"hips": (0, 0.01 * k, -0.02 - 0.02 * max(k, 0))},
        )
        p.foot("L", 0.09, wide=0.012).foot("R", -0.06, wide=0.02)
        p.hand("R", at, edge)
        both_hands(p, 0.125)
        return p.done()

    def fish(t):
        sway = np.sin(2 * np.pi * t)
        tug = keyed([(0, 0), (0.6, 0), (0.66, 1), (0.74, 0.2), (0.8, 0.8), (0.9, 0), (1, 0)], t)
        p = Person(
            rig,
            {"spine": fore(-3 + 2 * tug), "chest": fore(-3 + 3 * tug) @ twist(3 * sway), "head": fore(-7) @ twist(-4 * sway)},
            {"hips": (0, 0, -0.008)},
        )
        p.feet(0.03)
        p.hand("R", (0.08, 0.19 - 0.02 * tug, 0.55 + 0.02 * tug), (-0.05, 1, 0.42 + 0.03 * sway + 0.22 * tug))
        both_hands(p, -0.085)
        return p.done()

    for held in rests:
        clip(rig, f"idle{held}", 3.2, idle(held))
        clip(rig, f"walk{held}", 0.7, walk(held))
    clip(rig, "attack", 0.6, attack)
    clip(rig, "shoot", 0.6, shoot)
    clip(rig, "chop", 0.9, chop)
    clip(rig, "mine", 0.9, mine)
    clip(rig, "fish", 3.0, fish)
    clip(rig, "hit", 0.35, hit)
    clip(rig, "die", 0.8, die)


def human():
    import armour

    rig = skeleton()
    w = Wardrobe(rig)
    head(w)
    hair(w)
    hands(w)
    trousers(w)
    tunic(w, "tunic", 1.0, 1.0, 1.0, False)
    boots(w)
    belt(w)
    tunic(w, "tunic_f", 0.9, 0.9, 1.02, True)
    beards(w)
    blades(w)
    bows(w)
    tools(w)
    baggage(w)
    shields(w)
    armour.everything(w)
    if w.faults:
        raise SystemExit("\n".join(w.faults))
    clips(rig)



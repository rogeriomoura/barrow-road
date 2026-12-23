"""One person with every garment, tool and head of hair in the valley, as
separate parts on one rig. The game shows the parts a figure wears.

A part is called `name:paint`. The paint says which of the figure's colours
tints it; the clay itself carries only shading.
"""

import numpy as np

from clay import Clay, Rig, bake, ball, box, chain, disc, half_space, limb, ring, stack, unit, vec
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
        self.flesh = {}

    def part(self, name, clay, **how):
        thing = bake(self.rig, name, clay, name.split(":")[1], **how)
        self.flesh[name] = np.array([v.co[:] for v in thing.data.vertices])

    def covers(self, outer, inner, low, high, wide=0.16, slack=0.0015):
        """Stops the build if `inner` shows through the clay `outer` between
        two heights, `wide` keeping the arms out of it."""
        p = self.flesh[inner]
        p = p[(p[:, 2] > low) & (p[:, 2] < high) & (np.abs(p[:, 0]) < wide)]
        gap = outer.dist(p)
        bare = gap > -slack
        if bare.any():
            worst = p[np.argmax(gap)].round(3)
            raise SystemExit(f"{inner} shows through at {int(bare.sum())} of {len(p)} points, worst {gap.max():.4f} at {worst}")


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
        clay.both(ball((0.042, -0.07, 0.638), (0.046, 0.038, 0.04)), 0.03)
    else:
        clay.both(ball((0.05, -0.062, 0.662), (0.054, 0.03, 0.04)), 0.035)
    for x, z, lean in ((0.05, 0.545, 0.03), (-0.035, 0.55, -0.025), (0.01, 0.575, 0.05), (-0.07, 0.54, 0.02)):
        clay.add(limb((x, -0.078, z), (x + lean, -0.084, z + 0.035), 0.008, 0.003), 0.014)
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
        fit.both([], 0.001)
        for s in (-1, 1):
            fit.add(ball(at + FORE * 0.045 + up * cross * s, 0.0115), 0.004)
        fit.add(ball(at - FORE * 0.052, 0.0155), 0.004)
        fit.add(limb(at + FORE * 0.045, at - FORE * 0.05, 0.0105, 0.0095), 0.003, (0.45, 0.4, 0.36))
        w.part(f"{name}:fitting", fit, h=0.004, tris=700, bones=["hand.R"])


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
    def idle(armed):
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
            if armed:
                p.hand("R", (READY[0], READY[1], READY[2] + lift), (-0.12, 1, 0.42 + 0.03 * breath))
            else:
                p.hand("R", (HANG[0], HANG[1], HANG[2] + lift), (-0.15, 1, -0.25))
            return p.done()

        return pose

    def walk(armed):
        reach = 0.19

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
            if armed:
                p.hand("R", (0.175, 0.12 + swing * 0.35, 0.505), (-0.1, 1, 0.5 + swing))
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

    clip(rig, "idle", 3.2, idle(False))
    clip(rig, "idle_armed", 3.2, idle(True))
    clip(rig, "walk", 0.7, walk(False))
    clip(rig, "walk_armed", 0.7, walk(True))
    clip(rig, "attack", 0.6, attack)
    clip(rig, "hit", 0.35, hit)
    clip(rig, "die", 0.8, die)


def human():
    rig = skeleton()
    w = Wardrobe(rig)
    head(w)
    hair(w)
    hands(w)
    trousers(w)
    tunic(w, "tunic", 1.0, 1.0, 1.0, False)
    boots(w)
    belt(w)
    blades(w)
    clips(rig)


VIEWS = [
    (None, 0, 0),
    ("idle_armed", 0, 35),
    ("idle_armed", 0, 180),
    ("walk_armed", 0.0, 90),
    ("walk_armed", 0.3, 90),
    ("attack", 0.33, 50),
    ("attack", 0.54, 50),
    ("die", 1.0, 60),
]
PREVIEW_TINTS = {"skin": 0xD7A67A, "hair": 0x5A3A22, "cloth": 0x3A6FA8, "trim": 0x2A3A4C, "leather": 0x4A3424, "belt": 0x3A2616, "brass": 0xC9A24A, "metal": 0xB8C0C8, "fitting": 0x9A7A3A}
HIDDEN = ("longblade:metal", "longblade:fitting", "dagger:metal", "dagger:fitting")

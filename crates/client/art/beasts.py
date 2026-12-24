"""The four-legged creatures of the valley, each its own sculpture on the same
kind of rig, coloured in full."""

import numpy as np

from clay import Clay, Rig, bake, ball, box, chain, limb
from motion import about, aside, clip, ease, fore, keyed, leg_angles, twist


def shade(color, amount):
    return sum(min(255, int(((color >> s) & 255) * amount)) << s for s in (16, 8, 0))


def mix(a, b, t):
    return sum(
        int(((a >> s) & 255) * (1 - t) + ((b >> s) & 255) * t) << s for s in (16, 8, 0)
    )


def between(v, lo, hi):
    return ease((v - lo) / (hi - lo))


def four_legs(spine, front, hind, tail):
    """`spine` is hips, back, chest, neck, head and snout; the legs are given
    for the left side from the body down to the toes."""
    hips, back, chest, neck, head, snout = spine
    bones = {
        "root": ((0, 0, 0), (0, 0, 0.1), None, 0.0),
        "hips": (hips, back, "root", 0.085),
        "chest": (back, chest, "hips", 0.1),
        "neck": (chest, neck, "chest", 0.07),
        "head": (neck, head, "neck", 0.05),
        "snout": (head, snout, "head", 0.03),
        "jaw": (
            (0, head[1] * 0.8 + snout[1] * 0.2, head[2] - 0.035),
            (0, snout[1], snout[2] - 0.028),
            "head",
            0.008,
        ),
    }
    parent = "hips"
    for i, (a, b) in enumerate(zip(tail, tail[1:])):
        bones[f"tail{i + 1}"] = (a, b, parent, 0.02)
        parent = f"tail{i + 1}"
    for label, joints, root in (("fore", front, "chest"), ("hind", hind, "hips")):
        parent = root
        for i, part in enumerate(("upper", "lower", "foot")):
            name = f"{label}_{part}.L"
            bones[name] = (joints[i], joints[i + 1], parent, (0.035, 0.02, 0.016)[i])
            parent = name
    return Rig(bones)


def stride(rig, reach, lift, crouch=0.0):
    """Returns a function giving the turns of one leg with its paw `along`
    ahead of rest and `up` above the ground."""

    def leg(label, side, along, up, sink):
        upper, lower, foot = (f"{label}_{part}.{side}" for part in ("upper", "lower", "foot"))
        a, b, ankle = (rig.bones[name][0] for name in (upper, lower, foot))
        flat = lambda v: (-v[1], v[2])
        rest = flat(ankle)
        first, second = leg_angles(
            flat(a),
            flat(b),
            rest,
            (rest[0] + along, rest[1] + up + sink),
            1.0 if flat(b)[0] > (flat(a)[0] + rest[0]) / 2 else -1.0,
        )
        return {upper: fore(first), lower: fore(second), foot: fore(-(first + second))}

    return leg


def gait(rig, reach, lift, offsets, bounce):
    leg = stride(rig, reach, lift)

    def pose(t):
        turns, moves = {}, {}
        sway = np.sin(2 * np.pi * t)
        rise = bounce * np.cos(4 * np.pi * t)
        moves["hips"] = (0, 0, rise)
        turns["hips"] = twist(3 * sway) @ fore(1.5 * np.cos(4 * np.pi * t))
        turns["chest"] = twist(-5 * sway)
        turns["neck"] = fore(4 * np.cos(4 * np.pi * t + 0.6)) @ twist(2 * sway)
        turns["head"] = fore(-3 * np.cos(4 * np.pi * t + 0.6))
        for i in range(1, 4):
            if f"tail{i}" in rig.bones:
                turns[f"tail{i}"] = twist(9 * np.sin(2 * np.pi * t - i * 0.8)) @ fore(-3)
        for (label, side), offset in offsets.items():
            phase = (t + offset) % 1.0
            if phase < 0.5:
                along, up = reach * (1 - 4 * phase), 0.0
            else:
                swing = (phase - 0.5) * 2
                along = -reach + 2 * reach * ease(swing)
                up = lift * np.sin(np.pi * swing)
            step = leg(label, side, along, up, -rise)
            foot = f"{label}_foot.{side}"
            if phase >= 0.5:
                curl = np.sin(np.pi * (phase - 0.5) * 2)
                step[foot] = fore(-45 * curl) @ step[foot]
            turns.update(step)
        return turns, moves

    return pose


TROT = {("fore", "L"): 0.0, ("hind", "R"): 0.04, ("fore", "R"): 0.5, ("hind", "L"): 0.54}


def beast_clips(rig, gait_of, lunge=0.3, rear=30, pace=0.6, lie=0.05):
    leg = stride(rig, 0, 0)
    feet = [(label, side) for label in ("fore", "hind") for side in "LR"]

    def planted(turns, forward, sink):
        for label, side in feet:
            turns.update(leg(label, side, -forward, 0.0, -sink))

    def idle(t):
        breath = np.sin(2 * np.pi * t)
        look = keyed([(0, 0), (0.25, 0), (0.38, 18), (0.55, 18), (0.7, -10), (0.85, -10), (1, 0)], t)
        turns = {
            "chest": fore(0.8 * breath),
            "neck": twist(look * 0.5) @ fore(2 * breath),
            "head": twist(look * 0.5) @ aside(look * 0.2),
        }
        for i in range(1, 4):
            if f"tail{i}" in rig.bones:
                turns[f"tail{i}"] = twist(7 * np.sin(2 * np.pi * t * 2 - i * 0.7))
        sink = -0.004 + 0.004 * breath
        planted(turns, 0, sink)
        return turns, {"hips": (0, 0, sink)}

    def attack(t):
        go = keyed([(0, 0), (0.28, -0.35), (0.5, 1), (0.68, 0.8), (1, 0)], t)
        jaw = keyed([(0, 0), (0.25, 10), (0.42, 38), (0.56, 0), (1, 0)], t)
        pitch = keyed([(0, 0), (0.28, -0.6), (0.48, 1), (0.7, 0.4), (1, 0)], t)
        forward, sink = go * lunge, -0.05 * abs(go)
        turns = {
            "hips": fore(rear * 0.35 * pitch),
            "chest": fore(rear * 0.4 * pitch),
            "neck": fore(-30 * pitch),
            "head": fore(34 * pitch) @ aside(12 * max(pitch, 0)),
            "jaw": fore(-jaw),
            "tail1": fore(-14 * pitch),
        }
        planted(turns, forward, sink)
        return turns, {"hips": (0, -forward, sink)}

    def hit(t):
        k = keyed([(0, 0), (0.25, 1), (1, 0)], t)
        turns = {
            "hips": aside(6 * k),
            "chest": fore(-7 * k),
            "neck": fore(16 * k) @ twist(14 * k),
            "head": fore(-10 * k),
        }
        planted(turns, -0.05 * k, -0.02 * k)
        return turns, {"hips": (0, 0.05 * k, -0.02 * k)}

    height = rig.bones["hips"][0][2]

    def die(t):
        k = keyed([(0, 0), (0.18, 0.06), (0.7, 1.0), (0.82, 0.96), (1, 1)], t)
        turns = {"root": aside(84 * k), "neck": fore(-14 * k), "head": fore(-8 * k), "jaw": fore(-12 * k)}
        for label, side in feet:
            curl = 1 if label == "fore" else -1
            turns[f"{label}_upper.{side}"] = fore(16 * curl * k + (9 if side == "L" else -7) * k)
            turns[f"{label}_lower.{side}"] = fore(-24 * curl * k)
        return turns, {"root": (height * 0.9 * k, 0, lie * k)}

    clip(rig, "idle", 3.0, idle)
    clip(rig, "walk", pace, gait_of)
    clip(rig, "attack", 0.6, attack)
    clip(rig, "hit", 0.35, hit)
    clip(rig, "die", 0.8, die)


def eyes(rig, at, r, iris, look=(0.5, -0.85, 0.1), more=()):
    clay = Clay(iris)
    clay.both(ball(at, r), 0.001)
    for spot, size in more:
        clay.both(ball(spot, size), 0.001)
    way = np.array(look) / np.linalg.norm(look)
    clay.both(ball(np.array(at) + way * r * 0.62, r * 0.62), 0.001, 0x0A0806)
    bake(rig, "eyes:eye", clay, "eye", h=r / 3.5, tris=500, bones=["head"], shadow=0.0)


def wolf(fur, dark, ruff=1.0, iris=0xB87820):
    pale = mix(fur, 0xF0E4CC, 0.5)
    rig = four_legs(
        [(0, 0.24, 0.43), (0, 0.04, 0.44), (0, -0.2, 0.45), (0, -0.335, 0.555), (0, -0.43, 0.6), (0, -0.55, 0.575)],
        [(0.066, -0.17, 0.38), (0.07, -0.13, 0.245), (0.068, -0.15, 0.1), (0.068, -0.2, 0.02)],
        [(0.062, 0.22, 0.4), (0.07, 0.17, 0.24), (0.066, 0.262, 0.125), (0.066, 0.21, 0.02)],
        [(0, 0.31, 0.45), (0, 0.4, 0.4), (0, 0.49, 0.31), (0, 0.55, 0.22)],
    )
    body = Clay(fur)
    body.add(ball((0, -0.17, 0.41), (0.092, 0.15, 0.13)))
    body.add(chain([(0, -0.1, 0.4), (0, 0.08, 0.425), (0, 0.22, 0.43)], [0.112, 0.088, 0.09], (0.92, 1, 1.05)), 0.05)
    body.both(ball((0.04, 0.22, 0.4), (0.055, 0.085, 0.1)), 0.03)
    body.add(chain([(0, -0.2, 0.47), (0, -0.3, 0.535), (0, -0.39, 0.595)], [0.105, 0.085, 0.062], (0.9, 1, 1)), 0.05)
    body.add(ball((0, -0.405, 0.605), (0.06, 0.066, 0.054)), 0.02)
    body.both(ball((0.034, -0.4, 0.585), (0.032, 0.04, 0.032)), 0.02, pale)
    body.both(limb((0.074, -0.17, 0.37), (0.07, -0.13, 0.245), 0.05, 0.03), 0.03)
    body.both(limb((0.07, -0.13, 0.245), (0.068, -0.15, 0.1), 0.029, 0.021), 0.015)
    body.both(limb((0.068, -0.15, 0.1), (0.068, -0.165, 0.04), 0.021, 0.022), 0.012, dark)
    body.both(ball((0.068, -0.185, 0.02), (0.028, 0.04, 0.021)), 0.012, dark)
    body.both(limb((0.066, 0.21, 0.38), (0.07, 0.17, 0.245), 0.066, 0.038), 0.03)
    body.both(limb((0.07, 0.17, 0.245), (0.066, 0.258, 0.13), 0.034, 0.02), 0.015)
    body.both(limb((0.066, 0.258, 0.13), (0.066, 0.235, 0.035), 0.019, 0.02), 0.01, dark)
    body.both(ball((0.066, 0.212, 0.02), (0.026, 0.038, 0.02)), 0.012, dark)
    body.add(chain([(0, 0.3, 0.45), (0, 0.4, 0.4), (0, 0.49, 0.31), (0, 0.55, 0.22)], [0.03, 0.045, 0.042, 0.008]), 0.03)
    body.add(limb((0, -0.44, 0.6), (0, -0.548, 0.582), 0.04, 0.024, (0.95, 1, 0.85)), 0.018)
    body.add(limb((0, -0.46, 0.578), (0, -0.54, 0.566), 0.03, 0.02), 0.01, pale)

    flow = lambda p: (p[0] * 1.2, 1.0, -0.55 if p[2] > 0.3 else -1.0)
    neck = lambda p: between(p[:, 1], -0.1, -0.26) * between(p[:, 1], -0.42, -0.35) * between(p[:, 2], 0.33, 0.4)
    back = lambda p: between(p[:, 2], 0.45, 0.5) * between(p[:, 1], -0.34, -0.2) * between(p[:, 1], 0.36, 0.28)
    side = lambda p: between(p[:, 2], 0.27, 0.34) * between(p[:, 1], -0.24, -0.12) * between(p[:, 1], 0.34, 0.28) * 0.6
    tail = lambda p: between(p[:, 1], 0.33, 0.38)
    body.tufts(150, 1, side, flow, (0.07, 0.02), 0.12, 0.014)
    body.tufts(110, 2, back, flow, (0.065, 0.017), 0.18, 0.014, dark)
    body.tufts(int(150 * ruff), 3, neck, flow, (0.085 * ruff, 0.022), 0.4, 0.01)
    body.tufts(55, 4, tail, (0, 0.55, -0.8), (0.085, 0.02), 0.25, 0.01)
    body.both(chain([(0.055, -0.385, 0.585), (0.085, -0.345, 0.555)], [0.024, 0.004]), 0.01)
    body.both(limb((0.036, -0.385, 0.64), (0.05, -0.372, 0.728), 0.03, 0.006, (1, 0.6, 1)), 0.01)
    body.cut_both(limb((0.039, -0.401, 0.65), (0.05, -0.386, 0.71), 0.014, 0.003, (1, 0.6, 1)), 0.005, dark)
    body.cut_both(ball((0.041, -0.462, 0.618), 0.0125), 0.008, dark)
    body.cut_both(limb((0.012, -0.572, 0.569), (0.036, -0.475, 0.571), 0.0028, 0.003), 0.003, 0x1A1010)
    bake(rig, "body:fur", body, "fur", h=0.0075, tris=9000, soft=0.02)

    nose = Clay(0x15110F)
    nose.add(ball((0, -0.571, 0.59), (0.015, 0.011, 0.011)))
    bake(rig, "nose:wet", nose, "wet", h=0.003, tris=160, bones=["snout"])
    eyes(rig, (0.035, -0.456, 0.6165), 0.0105, iris)
    beast_clips(rig, gait(rig, 0.2, 0.08, TROT, 0.01))
    return rig


WALK = {("hind", "L"): 0.0, ("fore", "L"): 0.25, ("hind", "R"): 0.5, ("fore", "R"): 0.75}


def fox():
    fur, dark, pale = 0xC2622A, 0x2A1A14, 0xF1E6D6
    rig = four_legs(
        [(0, 0.15, 0.27), (0, 0.02, 0.275), (0, -0.13, 0.28), (0, -0.225, 0.35), (0, -0.29, 0.38), (0, -0.395, 0.352)],
        [(0.04, -0.115, 0.24), (0.043, -0.09, 0.15), (0.042, -0.1, 0.06), (0.042, -0.13, 0.012)],
        [(0.04, 0.14, 0.25), (0.045, 0.105, 0.15), (0.042, 0.165, 0.08), (0.042, 0.13, 0.012)],
        [(0, 0.19, 0.28), (0, 0.29, 0.25), (0, 0.4, 0.2), (0, 0.5, 0.17)],
    )
    body = Clay(fur)
    body.add(ball((0, -0.11, 0.26), (0.056, 0.09, 0.075)))
    body.add(chain([(0, -0.06, 0.258), (0, 0.05, 0.268), (0, 0.14, 0.272)], [0.066, 0.054, 0.056], (0.92, 1, 1.05)), 0.035)
    body.both(ball((0.026, 0.14, 0.25), (0.034, 0.052, 0.062)), 0.02)
    body.add(chain([(0, -0.125, 0.292), (0, -0.19, 0.335), (0, -0.255, 0.37)], [0.06, 0.05, 0.042]), 0.03)
    body.add(ball((0, -0.09, 0.225), (0.036, 0.075, 0.04)), 0.015, pale)
    body.add(ball((0, -0.268, 0.377), (0.045, 0.044, 0.037)), 0.014)
    body.both(ball((0.03, -0.262, 0.36), (0.026, 0.03, 0.024)), 0.014, pale)
    body.both(limb((0.045, -0.115, 0.235), (0.043, -0.09, 0.15), 0.031, 0.018), 0.02)
    body.both(limb((0.043, -0.09, 0.15), (0.042, -0.1, 0.06), 0.0175, 0.013), 0.01, dark)
    body.both(limb((0.042, -0.1, 0.06), (0.042, -0.108, 0.025), 0.013, 0.013), 0.008, dark)
    body.both(ball((0.042, -0.122, 0.013), (0.017, 0.026, 0.0135)), 0.008, dark)
    body.both(limb((0.04, 0.135, 0.24), (0.045, 0.105, 0.153), 0.041, 0.024), 0.02)
    body.both(limb((0.045, 0.105, 0.153), (0.042, 0.163, 0.083), 0.021, 0.013), 0.01, dark)
    body.both(limb((0.042, 0.163, 0.083), (0.042, 0.146, 0.024), 0.012, 0.0125), 0.007, dark)
    body.both(ball((0.042, 0.132, 0.013), (0.016, 0.025, 0.013)), 0.008, dark)
    body.add(chain([(0, 0.185, 0.28), (0, 0.27, 0.258), (0, 0.36, 0.215), (0, 0.43, 0.19)], [0.022, 0.044, 0.055, 0.046]), 0.02)
    body.add(chain([(0, 0.425, 0.19), (0, 0.47, 0.177), (0, 0.52, 0.17)], [0.043, 0.032, 0.006]), 0.012, pale)
    body.add(limb((0, -0.29, 0.372), (0, -0.392, 0.354), 0.0255, 0.0115, (1, 1, 0.9)), 0.014)
    body.add(limb((0, -0.3, 0.355), (0, -0.384, 0.346), 0.019, 0.01), 0.006, pale)
    body.tufts(90, 5, lambda p: between(p[:, 1], 0.2, 0.26), (0, 1, -0.45), (0.055, 0.017), 0.2, 0.009)
    body.tufts(60, 6, lambda p: between(p[:, 1], -0.08, -0.14) * between(p[:, 1], -0.25, -0.2) * between(p[:, 2], 0.22, 0.26), lambda p: (p[0], 0.8, -0.8), (0.04, 0.014), 0.25, 0.007)
    body.both(limb((0.027, -0.255, 0.4), (0.04, -0.246, 0.476), 0.024, 0.004, (1, 0.55, 1)), 0.007)
    body.both(limb((0.036, -0.247, 0.45), (0.041, -0.2455, 0.478), 0.0135, 0.0045, (1, 0.6, 1)), 0.002, dark)
    body.cut_both(limb((0.029, -0.27, 0.41), (0.039, -0.259, 0.457), 0.012, 0.002, (1, 0.6, 1)), 0.004, dark)
    body.cut_both(ball((0.0285, -0.303, 0.386), 0.0085), 0.005, dark)
    body.cut_both(limb((0.008, -0.399, 0.345), (0.026, -0.315, 0.35), 0.002, 0.002), 0.002, dark)
    bake(rig, "body:fur", body, "fur", h=0.0056, tris=7000, soft=0.014)
    nose = Clay(0x15110F).add(ball((0, -0.402, 0.359), (0.0085, 0.007, 0.007)))
    bake(rig, "nose:wet", nose, "wet", h=0.002, tris=120, bones=["snout"])
    eyes(rig, (0.0245, -0.3, 0.3855), 0.0074, 0xD08A20)
    beast_clips(rig, gait(rig, 0.13, 0.05, TROT, 0.008), 0.2, 26, 0.42)
    return rig


def boar():
    fur, dark = 0x5A4433, 0x2B2019
    rig = four_legs(
        [(0, 0.25, 0.39), (0, 0.05, 0.42), (0, -0.19, 0.42), (0, -0.29, 0.41), (0, -0.37, 0.39), (0, -0.56, 0.29)],
        [(0.08, -0.18, 0.31), (0.083, -0.15, 0.19), (0.08, -0.165, 0.08), (0.08, -0.19, 0.012)],
        [(0.075, 0.24, 0.33), (0.083, 0.19, 0.2), (0.078, 0.25, 0.1), (0.078, 0.225, 0.012)],
        [(0, 0.35, 0.42), (0, 0.39, 0.36), (0, 0.395, 0.28)],
    )
    body = Clay(fur)
    body.add(ball((0, -0.14, 0.39), (0.138, 0.19, 0.175)))
    body.add(ball((0, 0.06, 0.37), (0.13, 0.19, 0.145)), 0.06)
    body.add(ball((0, 0.23, 0.36), (0.11, 0.125, 0.13)), 0.05)
    body.add(chain([(0, -0.22, 0.41), (0, -0.33, 0.395), (0, -0.4, 0.375)], [0.14, 0.105, 0.085], (0.9, 1, 1.05)), 0.05)
    body.add(limb((0, -0.4, 0.36), (0, -0.555, 0.296), 0.066, 0.04, (0.95, 1, 1)), 0.03)
    body.add(limb((0, -0.548, 0.297), (0, -0.573, 0.288), 0.043, 0.042, (1.05, 1, 0.92)), 0.004, 0x8A5F52)
    body.cut_both(ball((0.0145, -0.589, 0.288), (0.0085, 0.014, 0.0115)), 0.003, 0x2A1512)
    for top, knee, ankle, r in (((0.08, -0.18, 0.31), (0.083, -0.15, 0.19), (0.08, -0.165, 0.08), 0.062), ((0.074, 0.24, 0.32), (0.083, 0.19, 0.2), (0.078, 0.25, 0.1), 0.076)):
        body.both(limb(top, knee, r, 0.037), 0.03)
        body.both(limb(knee, ankle, 0.035, 0.022), 0.014, dark)
        toe = (ankle[0], ankle[1] - 0.02, 0.04)
        body.both(limb(ankle, toe, 0.022, 0.022), 0.01, dark)
        for s in (-1, 1):
            body.both(limb((toe[0] + 0.0115 * s, toe[1], 0.038), (toe[0] + 0.013 * s, toe[1] - 0.022, 0.012), 0.0155, 0.0125), 0.003, 0x17120F)
    body.both(limb((0.055, -0.345, 0.45), (0.088, -0.345, 0.53), 0.036, 0.008, (1, 0.5, 1)), 0.012)
    body.cut_both(limb((0.061, -0.364, 0.47), (0.086, -0.36, 0.515), 0.018, 0.004, (1, 0.6, 1)), 0.005, 0x4A2F28)
    body.cut_both(ball((0.0615, -0.432, 0.392), 0.0115), 0.007, dark)
    body.cut_both(limb((0.02, -0.565, 0.258), (0.06, -0.44, 0.31), 0.0035, 0.003), 0.004, dark)
    ridge = lambda p: between(np.abs(p[:, 0]), 0.045, 0.02) * between(p[:, 2], 0.42, 0.47) * between(p[:, 1], 0.27, 0.15)
    body.tufts(120, 7, ridge, (0, 0.75, 0.55), (0.085, 0.015), 0.5, 0.008, dark)
    coat = lambda p: between(p[:, 2], 0.24, 0.32) * between(p[:, 1], -0.42, -0.34)
    body.tufts(240, 8, coat, lambda p: (p[0] * 1.5, 1, -0.7), (0.05, 0.014), 0.12, 0.009)
    body.add(chain([(0, 0.34, 0.42), (0, 0.385, 0.37), (0, 0.395, 0.29)], [0.017, 0.011, 0.009]), 0.012, dark)
    body.tufts(14, 9, lambda p: (p[:, 1] > 0.37) & (p[:, 2] < 0.31), (0, 0.2, -1), (0.05, 0.012), 0.3, 0.004, dark)
    bake(rig, "body:fur", body, "fur", h=0.0078, tris=9000, soft=0.02)
    tusks = Clay(0xE9DDBE).both(chain([(0.035, -0.515, 0.275), (0.062, -0.54, 0.285), (0.066, -0.555, 0.325), (0.054, -0.56, 0.355)], [0.0125, 0.0115, 0.0085, 0.002]), 0.004)
    bake(rig, "tusks:bone", tusks, "bone", h=0.004, tris=500, bones=["snout"])
    eyes(rig, (0.0575, -0.426, 0.392), 0.0092, 0x5A2A14, (0.75, -0.6, 0.15))
    beast_clips(rig, gait(rig, 0.15, 0.055, TROT, 0.01), 0.34, 14, 0.5, 0.09)
    return rig


def rat():
    fur, skin = 0x6E6258, 0xB98A7C
    rig = four_legs(
        [(0, 0.14, 0.14), (0, 0.03, 0.165), (0, -0.09, 0.135), (0, -0.15, 0.14), (0, -0.2, 0.145), (0, -0.295, 0.115)],
        [(0.04, -0.09, 0.105), (0.052, -0.065, 0.065), (0.05, -0.085, 0.022), (0.05, -0.115, 0.008)],
        [(0.045, 0.13, 0.12), (0.062, 0.085, 0.07), (0.058, 0.14, 0.025), (0.058, 0.09, 0.008)],
        [(0, 0.2, 0.11), (0, 0.32, 0.05), (0, 0.45, 0.025), (0, 0.6, 0.03)],
    )
    body = Clay(fur)
    body.add(ball((0, 0.1, 0.135), (0.082, 0.115, 0.09)))
    body.add(ball((0, -0.03, 0.138), (0.066, 0.115, 0.074)), 0.04)
    body.add(chain([(0, -0.1, 0.135), (0, -0.17, 0.142), (0, -0.21, 0.143)], [0.057, 0.05, 0.043]), 0.03)
    body.add(limb((0, -0.21, 0.138), (0, -0.29, 0.117), 0.036, 0.013), 0.015)
    body.both(ball((0.022, -0.205, 0.127), (0.024, 0.032, 0.022)), 0.012)
    body.both(ball((0.05, 0.12, 0.105), (0.042, 0.062, 0.056)), 0.02)
    body.both(limb((0.045, -0.085, 0.1), (0.052, -0.065, 0.062), 0.025, 0.014), 0.014)
    body.both(limb((0.052, -0.065, 0.062), (0.05, -0.085, 0.022), 0.013, 0.0085), 0.008, skin)
    body.both(limb((0.062, 0.085, 0.07), (0.058, 0.138, 0.025), 0.018, 0.0095), 0.01, skin)
    for y, long in ((-0.09, 0.034), (0.13, 0.058)):
        for i in range(3):
            x = 0.0535 + (i - 1) * 0.004
            body.both(limb((x, y, 0.014), (0.0535 + (i - 1) * 0.014, y - long, 0.006), 0.0075, 0.0045), 0.004, skin)
    body.both(ball((0.043, -0.178, 0.19), (0.027, 0.009, 0.029)), 0.005, skin)
    body.cut_both(ball((0.044, -0.189, 0.19), (0.02, 0.007, 0.022)), 0.003, 0x8A5A50)
    body.cut_both(ball((0.0325, -0.236, 0.15), 0.0085), 0.004, 0x2A2420)
    body.add(chain([(0, 0.19, 0.12), (0, 0.32, 0.05), (0, 0.45, 0.022), (0, 0.6, 0.026)], [0.021, 0.0135, 0.0095, 0.003]), 0.02, skin)
    coat = lambda p: between(p[:, 1], -0.19, -0.13) * between(p[:, 1], 0.23, 0.19) * between(p[:, 2], 0.075, 0.11)
    body.tufts(230, 10, coat, lambda p: (p[0], 1, -0.5), (0.036, 0.0105), 0.18, 0.006)
    bake(rig, "body:fur", body, "fur", h=0.0052, tris=7000, soft=0.013)
    nose = Clay(0xC98678).add(ball((0, -0.302, 0.119), (0.0095, 0.007, 0.0075)))
    nose.both(box((0.0042, -0.287, 0.095), (0.0038, 0.0032, 0.0105), 0.001), 0.0008, 0xE8D49A)
    bake(rig, "nose:wet", nose, "wet", h=0.002, tris=300, bones=["snout"])
    eyes(rig, (0.0325, -0.2375, 0.1505), 0.0088, 0x7A1A12, (0.8, -0.5, 0.3))
    beast_clips(rig, gait(rig, 0.075, 0.03, TROT, 0.006), 0.2, 24, 0.34)
    return rig


def bear():
    fur, dark, pale = 0x5B3F28, 0x33231A, 0x9A7650
    rig = four_legs(
        [(0, 0.38, 0.62), (0, 0.08, 0.68), (0, -0.28, 0.68), (0, -0.46, 0.7), (0, -0.58, 0.72), (0, -0.8, 0.645)],
        [(0.145, -0.29, 0.53), (0.155, -0.25, 0.31), (0.15, -0.28, 0.09), (0.15, -0.38, 0.03)],
        [(0.135, 0.37, 0.53), (0.15, 0.27, 0.31), (0.145, 0.37, 0.1), (0.145, 0.25, 0.03)],
        [(0, 0.55, 0.62), (0, 0.61, 0.57)],
    )
    body = Clay(fur)
    body.add(ball((0, -0.22, 0.61), (0.225, 0.29, 0.235)))
    body.add(ball((0, -0.24, 0.76), (0.13, 0.18, 0.13)), 0.08)
    body.add(ball((0, 0.1, 0.585), (0.225, 0.3, 0.225)), 0.09)
    body.add(ball((0, 0.36, 0.58), (0.21, 0.21, 0.23)), 0.08)
    body.add(chain([(0, -0.36, 0.68), (0, -0.49, 0.7), (0, -0.57, 0.71)], [0.185, 0.15, 0.125]), 0.07)
    body.add(ball((0, -0.61, 0.72), (0.125, 0.12, 0.112)), 0.03)
    body.both(ball((0.068, -0.6, 0.69), (0.066, 0.08, 0.066)), 0.03)
    body.add(limb((0, -0.68, 0.69), (0, -0.8, 0.657), 0.072, 0.048, (1, 1, 0.92)), 0.03, pale)
    for top, knee, ankle, paw, r in (((0.145, -0.29, 0.53), (0.155, -0.25, 0.31), (0.15, -0.28, 0.1), -0.33, 0.115), ((0.135, 0.37, 0.52), (0.15, 0.27, 0.31), (0.145, 0.35, 0.11), 0.295, 0.14)):
        body.both(limb(top, knee, r, 0.086), 0.06)
        body.both(limb(knee, ankle, 0.084, 0.066), 0.03)
        body.both(ball((ankle[0], paw, 0.043), (0.075, 0.105, 0.044)), 0.03, dark)
        for i in range(4):
            x = ankle[0] + (i - 1.5) * 0.034
            body.both(ball((x, paw - 0.085, 0.034), (0.0195, 0.03, 0.028)), 0.012, dark)
    body.both(ball((0.094, -0.565, 0.822), (0.043, 0.023, 0.043)), 0.018)
    body.cut_both(ball((0.098, -0.59, 0.824), (0.027, 0.014, 0.027)), 0.008, dark)
    body.cut_both(ball((0.058, -0.712, 0.74), 0.016), 0.01, dark)
    body.cut_both(limb((0.014, -0.845, 0.632), (0.072, -0.7, 0.645), 0.004, 0.004), 0.004, 0x1A1010)
    body.add(ball((0, 0.565, 0.61), (0.045, 0.045, 0.045)), 0.03)
    coat = lambda p: between(p[:, 2], 0.2, 0.42) * between(p[:, 1], -0.62, -0.5)
    body.tufts(330, 11, coat, lambda p: (p[0] * 0.8, 1, -0.9), (0.1, 0.03), 0.12, 0.018)
    body.tufts(70, 12, lambda p: between(p[:, 2], 0.78, 0.84) * between(p[:, 1], -0.5, -0.4), (0, 1, -0.1), (0.09, 0.024), 0.25, 0.016, dark)
    bake(rig, "body:fur", body, "fur", h=0.0125, tris=9500, soft=0.035)
    claws = Clay(0xD8CBAE)
    for x0, paw in ((0.15, -0.33), (0.145, 0.295)):
        for i in range(4):
            x = x0 + (i - 1.5) * 0.034
            claws.both(chain([(x, paw - 0.105, 0.035), (x, paw - 0.135, 0.03), (x, paw - 0.152, 0.008)], [0.0085, 0.0075, 0.002]), 0.002)
    bake(rig, "claws:bone", claws, "bone", h=0.0052, tris=900, bones=["fore_foot.L", "fore_foot.R", "hind_foot.L", "hind_foot.R"], shadow=0.0)
    nose = Clay(0x15110F).add(ball((0, -0.846, 0.676), (0.028, 0.017, 0.02)))
    bake(rig, "nose:wet", nose, "wet", h=0.0045, tris=200, bones=["snout"])
    eyes(rig, (0.056, -0.707, 0.739), 0.0135, 0x4A2810)
    beast_clips(rig, gait(rig, 0.24, 0.09, WALK, 0.012), 0.32, 34, 0.72, 0.15)
    return rig


def spider():
    shell, dark, mark = 0x3A2B2A, 0x1C1415, 0xA83A22
    hub = 0.17
    ways = [(0.72, -0.7), (0.98, -0.24), (0.97, 0.26), (0.66, 0.76)]
    long = [0.42, 0.37, 0.37, 0.45]
    bones = {
        "root": ((0, 0, 0), (0, 0, 0.08), None, 0.0),
        "hips": ((0, 0.04, hub), (0, -0.1, hub), "root", 0.07),
        "belly": ((0, 0.06, hub + 0.01), (0, 0.27, hub + 0.05), "hips", 0.1),
        "jaw": ((0, -0.13, hub), (0, -0.17, hub - 0.06), "hips", 0.02),
    }
    legs = []
    for i, ((x, y), reach) in enumerate(zip(ways, long)):
        at = lambda r, z: (0.03 + x * r, -0.03 + y * r, z)
        joints = [at(0.045, hub), at(reach * 0.42, hub + 0.17), at(reach * 0.8, hub * 0.7), at(reach, 0.006)]
        legs.append(joints)
        parent = "hips"
        for part, a, b in zip(("upper", "lower", "foot"), joints, joints[1:]):
            bones[f"leg{i}_{part}.L"] = (a, b, parent, 0.016)
            parent = f"leg{i}_{part}"  + ".L"
    rig = Rig(bones)
    body = Clay(shell)
    body.add(ball((0, -0.05, hub), (0.075, 0.095, 0.055)))
    body.add(ball((0, 0.05, hub + 0.005), (0.03, 0.04, 0.028)), 0.015)
    body.add(ball((0, 0.2, hub + 0.05), (0.125, 0.155, 0.112)), 0.012)
    for i, (y, size) in enumerate(((0.12, 0.024), (0.18, 0.034), (0.245, 0.026), (0.295, 0.016))):
        height = hub + 0.05 + 0.112 * np.sqrt(max(1 - ((y - 0.2) / 0.155) ** 2, 0))
        body.both(ball((size * 0.55, y, height - 0.003), (size, 0.02, 0.011)), 0.004, mark)
    body.both(ball((0.022, -0.137, hub - 0.012), (0.021, 0.026, 0.03)), 0.01, dark)
    body.both(chain([(0.032, -0.12, hub - 0.01), (0.05, -0.185, hub + 0.012), (0.045, -0.215, hub - 0.05)], [0.012, 0.0095, 0.008]), 0.006, dark)
    for joints in legs:
        body.both(chain(joints[:2], [0.021, 0.0165]), 0.01)
        body.both(chain(joints[1:3], [0.0165, 0.0115]), 0.004, dark)
        body.both(chain(joints[2:], [0.0112, 0.0035]), 0.003)
        body.both(ball(joints[1], 0.0185), 0.004, mark)
    hair = lambda p: 0.35 + 0.65 * (p[:, 1] > 0.07)
    body.tufts(260, 13, hair, lambda p: (p[0], 0.7, 0.1), (0.026, 0.006), 0.6, 0.002, jitter=0.2)
    bake(rig, "body:fur", body, "fur", h=0.0062, tris=9500, soft=0.008)
    fangs = Clay(0x120C0C).both(chain([(0.02, -0.15, hub - 0.03), (0.019, -0.165, hub - 0.062), (0.012, -0.152, hub - 0.088)], [0.0095, 0.007, 0.0015]), 0.002)
    bake(rig, "fangs:wet", fangs, "wet", h=0.003, tris=300, bones=["jaw"])
    front = [((0.036, -0.128, hub + 0.03), 0.009), ((0.047, -0.108, hub + 0.037), 0.0075), ((0.016, -0.128, hub + 0.041), 0.0068)]
    gems = Clay(0xD03A20).both(ball((0.0145, -0.14, hub + 0.021), 0.0128), 0.001)
    for at, r in front:
        gems.both(ball(at, r), 0.001)
    bake(rig, "eyes:eye", gems, "eye", h=0.003, tris=800, bones=["hips"], shadow=0.0)

    def lifted(turns, i, side, up, swing=0.0):
        """Raises one leg by degrees at the hip and swings it fore and aft."""
        x, y = ways[i]
        s = 1 if side == "L" else -1
        axis = (-y, x * s, 0)
        turns[f"leg{i}_upper.{side}"] = twist(swing * s) @ about(axis, -up)
        turns[f"leg{i}_lower.{side}"] = about(axis, up * 0.45)

    pairs = [(i, side) for i in range(4) for side in "LR"]

    def walk(t):
        turns = {"belly": fore(3 * np.sin(4 * np.pi * t)) @ twist(4 * np.sin(2 * np.pi * t))}
        for i, side in pairs:
            phase = (t + (0.5 if (i + (side == "R")) % 2 else 0.0) + i * 0.04) % 1.0
            if phase < 0.5:
                swing, up = 1 - 4 * phase, 0.0
            else:
                k = (phase - 0.5) * 2
                swing, up = -1 + 2 * ease(k), 20 * np.sin(np.pi * k)
            lifted(turns, i, side, up, -swing * (17 if i in (1, 2) else 12))
        return turns, {"hips": (0, 0, 0.006 * np.cos(4 * np.pi * t))}

    def idle(t):
        turns = {"belly": fore(2.5 * np.sin(2 * np.pi * t)), "jaw": fore(8 * np.sin(4 * np.pi * t))}
        tap = keyed([(0, 0), (0.3, 0), (0.38, 1), (0.46, 0), (0.54, 1), (0.62, 0), (1, 0)], t)
        lifted(turns, 0, "L", 14 * tap, 0)
        return turns, {}

    def attack(t):
        k = keyed([(0, 0), (0.3, 1), (0.42, 1), (0.54, 0.0), (0.7, 0.0), (1, 0)], t)
        go = keyed([(0, 0), (0.3, -0.25), (0.42, -0.2), (0.54, 1), (0.7, 0.8), (1, 0)], t)
        turns = {"hips": fore(24 * k), "belly": fore(-16 * k), "jaw": fore(-38 * k)}
        for i, side in pairs:
            lifted(turns, i, side, (62, 14, -16, -20)[i] * k, (-14 * go if i == 0 else 9 * go))
        return turns, {"hips": (0, -0.16 * go, 0.035 * k)}

    def hit(t):
        k = keyed([(0, 0), (0.25, 1), (1, 0)], t)
        turns = {"hips": fore(-9 * k), "belly": fore(12 * k)}
        for i, side in pairs:
            lifted(turns, i, side, 12 * k)
        return turns, {"hips": (0, 0.05 * k, -0.035 * k)}

    def die(t):
        k = keyed([(0, 0), (0.45, 1), (1, 1)], t)
        curl = keyed([(0, 0), (0.35, 0.1), (1, 1)], t)
        turns = {"root": aside(180 * k)}
        for i, side in pairs:
            lifted(turns, i, side, -48 * curl)
            x, y = ways[i]
            axis = (-y, x * (1 if side == "L" else -1), 0)
            turns[f"leg{i}_lower.{side}"] = about(axis, 52 * curl)
            turns[f"leg{i}_foot.{side}"] = about(axis, 38 * curl)
        rise = 0.3 * np.sin(np.pi * min(k, 1.0)) * 0.5
        return turns, {"root": (0, 0, 0.33 * k + rise)}

    clip(rig, "idle", 3.0, idle)
    clip(rig, "walk", 0.5, walk)
    clip(rig, "attack", 0.6, attack)
    clip(rig, "hit", 0.35, hit)
    clip(rig, "die", 0.8, die)
    return rig

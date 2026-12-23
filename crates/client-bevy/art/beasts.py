"""The four-legged creatures of the valley, each its own sculpture on the same
kind of rig, coloured in full."""

import numpy as np
from mathutils import Quaternion

from clay import Clay, Rig, bake, ball, chain, half_space, limb, vec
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


def beast_clips(rig, gait_of, lunge=0.24, rear=22):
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
        return turns, {"root": (-height * 0.75 * k, 0, 0.075 * k)}

    clip(rig, "idle", 3.0, idle)
    clip(rig, "walk", 0.6, gait_of)
    clip(rig, "attack", 0.6, attack)
    clip(rig, "hit", 0.35, hit)
    clip(rig, "die", 0.8, die)


def eyes(rig, at, r, iris, look=(0.5, -0.85, 0.1)):
    clay = Clay(iris)
    clay.both(ball(at, r), 0.001)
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
    beast_clips(rig, gait(rig, 0.15, 0.07, TROT, 0.01))
    return rig

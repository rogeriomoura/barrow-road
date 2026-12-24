"""Hats, armour, robes and cloaks: what goes on over the tunic."""

import numpy as np

from clay import Clay, ball, box, chain, half_space, limb, ring, stack, vec
from motion import ease
from people import ARM, ARMS, ELBOW, FORE, HIP, KNEE, LEGS, OUT, SHOULDER, TRUNK, WRIST, girth, sleeves

FACE = ball((0, -0.1, 0.852), (0.066, 0.08, 0.07))


def hats(w):
    hood = Clay()
    hood.add(ball((0, 0.022, 0.888), (0.099, 0.106, 0.102)))
    hood.add(limb((0, 0.075, 0.925), (0, 0.165, 0.9), 0.052, 0.012), 0.04)
    hood.add(stack([(0.672, 0.0, 0.16, 0.122, 1), (0.71, 0.002, 0.148, 0.108, 0.7), (0.752, 0.006, 0.112, 0.088, 0.3), (0.79, 0.008, 0.09, 0.086, 0), (0.85, 0.012, 0.101, 0.098, 0)], 9, 0.05), 0.02)
    hood.cut(ball((0, -0.105, 0.86), (0.07, 0.095, 0.08)), 0.006, (0.4, 0.4, 0.42))
    hood.both(chain([(0.03, -0.086, 0.79), (0.066, -0.07, 0.84), (0.055, -0.076, 0.91), (0.0, -0.088, 0.945)], [0.009, 0.01, 0.01, 0.01]), 0.008, (0.82, 0.82, 0.82))
    w.part("hood:hood", hood, h=0.0068, tris=2800, bones=["head", "neck", "chest"], soft=0.02)

    mask = Clay()
    mask.add(ball((0, -0.022, 0.831), (0.0665, 0.0695, 0.054)))
    mask.add(ball((0, -0.082, 0.84), (0.024, 0.026, 0.02)), 0.02)
    mask.add(limb((0, -0.065, 0.79), (0, -0.075, 0.765), 0.03, 0.006), 0.02)
    mask.keep(half_space((0, 0, 0.853), (0, -0.05, 1)))
    for z in (0.803, 0.82):
        mask.both(limb((0.012, -0.093, z), (0.05, -0.066, z + 0.012), 0.004, 0.002), 0.008)
    w.part("mask:mask", mask, h=0.0052, tris=900, bones=["head"])

    cap = Clay()
    cap.add(stack([(0.89, 0.012, 0.09, 0.099), (0.918, 0.013, 0.0905, 0.0995)], edge=0.004), tint=(0.78, 0.76, 0.74))
    cap.add(ball((0.006, 0.02, 0.936), (0.103, 0.11, 0.042)), 0.01)
    cap.add(ball((0.03, 0.055, 0.945), (0.07, 0.065, 0.034)), 0.03)
    for a in range(9):
        angle = 2 * np.pi * a / 9
        cap.add(limb((0.03 * np.cos(angle), 0.02 + 0.03 * np.sin(angle), 0.978), (0.095 * np.cos(angle), 0.02 + 0.1 * np.sin(angle), 0.936), 0.006, 0.004), 0.016)
    w.part("cap:cap", cap, h=0.006, tris=1300, bones=["head"])

    straw = Clay()
    straw.add(stack([(0.896, 0.012, 0.176, 0.182, 1), (0.908, 0.012, 0.15, 0.156, 0.5)], 7, 0.03, edge=0.005))
    straw.add(stack([(0.9, 0.013, 0.091, 0.1), (0.945, 0.013, 0.083, 0.091), (0.982, 0.014, 0.066, 0.072)], edge=0.016), 0.012)
    for i in range(4):
        straw.add(ring((0, 0.013, 0.909 - i * 0.0012), (0, 0, 1), 0.105 + i * 0.017, 0.0042, (1, 1.04, 0.8)), 0.004, (0.86 + 0.1 * (i % 2),) * 3)
    straw.add(stack([(0.911, 0.013, 0.0915, 0.1005), (0.929, 0.013, 0.0885, 0.0975)], edge=0.003), 0.002, (0.42, 0.3, 0.26))
    w.part("brim:brim", straw, h=0.0058, tris=2000, bones=["head"])

    steel = Clay()
    steel.add(ball((0, 0.014, 0.89), (0.0955, 0.1045, 0.097)))
    steel.add(stack([(0.79, 0.045, 0.09, 0.071), (0.83, 0.024, 0.099, 0.086), (0.87, 0.014, 0.1, 0.1015)], edge=0.004), 0.01)
    steel.cut(ball((0, -0.105, 0.846), (0.062, 0.09, 0.064)), 0.003, (0.3, 0.3, 0.32))
    steel.cut(box((0, -0.12, 0.78), (0.052, 0.1, 0.07), 0.01), 0.004)
    steel.add(stack([(0.899, 0.014, 0.0985, 0.1075), (0.917, 0.014, 0.0965, 0.1055)], edge=0.003), 0.002, (0.72, 0.72, 0.74))
    steel.add(box((0, -0.0985, 0.878), (0.0085, 0.0075, 0.034), 0.004), 0.003, (0.8, 0.8, 0.82))
    steel.add(chain([(0, -0.09, 0.925), (0, -0.045, 0.975), (0, 0.02, 0.992), (0, 0.08, 0.965), (0, 0.115, 0.91)], [0.007, 0.009, 0.0095, 0.009, 0.007]), 0.006, (1.12, 1.12, 1.14))
    for a in range(10):
        angle = 2 * np.pi * (a + 0.5) / 10
        steel.add(ball((0.0985 * np.cos(angle), 0.014 + 0.1075 * np.sin(angle), 0.908), 0.0052), 0.001, (1.2, 1.2, 1.2))
    w.part("helm:metal", steel, h=0.0052, tris=2600, bones=["head"], sharp=45, shadow=0.35)

    plume = Clay()
    plume.add(chain([(0, -0.05, 1.0), (0, 0.02, 1.03), (0, 0.09, 1.01), (0, 0.15, 0.94), (0, 0.17, 0.85)], [0.012, 0.022, 0.026, 0.024, 0.006], (0.6, 1, 1)), 0.02)
    plume.tufts(70, 21, lambda p: np.ones(len(p)), lambda p: (0, 1, 0.3) if p[1] < 0.06 else (0, 0.6, -1), (0.05, 0.012), 0.3, 0.007, jitter=0.12)
    w.part("crest:crest", plume, h=0.0055, tris=1400, bones=["head"], sharp=50)

    hide = Clay()
    hide.add(ball((0, 0.015, 0.888), (0.092, 0.101, 0.094)))
    hide.both(limb((0.081, 0.0, 0.87), (0.074, -0.02, 0.812), 0.026, 0.014, (0.55, 1, 1)), 0.016)
    hide.cut(ball((0, -0.105, 0.843), (0.07, 0.088, 0.074)), 0.004)
    hide.keep(half_space((0, 0, 0.8), (0, 0, -1)))
    hide.cut(chain([(0, -0.09, 0.95), (0, 0.01, 0.988), (0, 0.1, 0.94)], [0.003] * 3), 0.005, (0.5, 0.46, 0.42))
    w.part("hide_cap:hide", hide, h=0.0058, tris=1500, bones=["head"])
    band = Clay()
    band.add(stack([(0.899, 0.0145, 0.0955, 0.1045), (0.916, 0.0145, 0.094, 0.103)], edge=0.004))
    w.part("hide_cap:edge", band, h=0.0055, tris=600, bones=["head"])


MAIL = [
    (0.385, 0.002, 0.142, 0.116, 0.6),
    (0.43, 0.001, 0.131, 0.105, 0.4),
    (0.47, 0, 0.123, 0.0975, 0.2),
    (0.507, 0, 0.1095, 0.0855, 0),
    (0.56, -0.002, 0.119, 0.094, 0),
    (0.63, -0.002, 0.128, 0.099, 0),
    (0.69, 0.002, 0.129, 0.09, 0),
    (0.728, 0.006, 0.105, 0.073, 0),
    (0.757, 0.009, 0.07, 0.06, 0),
]


def mail(w):
    clay = Clay((0.8, 0.8, 0.82))
    clay.add(stack(MAIL, 11, 0.05))
    clay.both(ball((0.047, -0.069, 0.65), (0.055, 0.037, 0.05)), 0.035)
    half = SHOULDER + (ELBOW - SHOULDER) * 0.72
    clay.both(limb(SHOULDER, half, 0.05, 0.048), 0.02)
    w.covers(clay, "tunic:cloth", 0.42, 0.72, wide=0.09)
    w.covers(clay, "tunic_f:cloth", 0.42, 0.72, wide=0.085)
    for row, z in enumerate(np.arange(0.402, 0.735, 0.0205)):
        y, rx, ry = girth(MAIL, z)
        count = 28
        for i in range(count):
            a = 2 * np.pi * (i + 0.5 * (row % 2)) / count
            at = vec(rx * 1.01 * np.cos(a), y + ry * 1.01 * np.sin(a), z)
            push = 0.004 if at[1] < -0.05 and 0.62 < z < 0.7 else 0.0
            shine = 0.92 + 0.16 * ((i * 7 + row * 3) % 5) / 4
            clay.add(ball(at - vec(0, push, 0), (0.0135, 0.0135, 0.0135)), 0.0025, (shine, shine, shine * 1.02))
    for row in range(5):
        at = SHOULDER + (half - SHOULDER) * (0.2 + row * 0.19)
        for i in range(12):
            a = 2 * np.pi * (i + 0.5 * (row % 2)) / 12
            shine = 0.92 + 0.16 * ((i * 5 + row) % 4) / 3
            clay.both(ball(at + (OUT * np.cos(a) + FORE * np.sin(a)) * 0.0475, 0.0125), 0.0025, (shine,) * 3)
    clay.cut(limb((0, 0.0, 0.735), (0, -0.02, 0.83), 0.05, 0.066), 0.004)
    clay.cut(stack([(0.36, 0.002, 0.125, 0.1, 0.6), (0.4, 0.002, 0.121, 0.096, 0.5)], 11, 0.05), 0.003, (0.3, 0.3, 0.3))
    bones = TRUNK + ARMS + ["thigh.L", "thigh.R"]
    w.part("mail:metal", clay, h=0.0056, tris=9000, bones=bones, soft=0.022, shadow=0.75)

    edge = Clay()
    hem = [(z, y, rx * 1.03, ry * 1.035, f) for z, y, rx, ry, f in MAIL[:2]]
    edge.add(stack([(0.38, *hem[0][1:]), hem[1]], 11, 0.05))
    edge.keep(half_space((0, 0, 0.402), (0, 0, 1)))
    edge.cut(stack([(0.36, 0.002, 0.127, 0.102, 0.6), (0.42, 0.002, 0.123, 0.098, 0.5)], 11, 0.05), 0.002)
    edge.add(ring((0, -0.003, 0.757), (0, -0.25, 1), 0.058, 0.0095), 0.004)
    cap = Clay()
    for i, along in enumerate((0.0, 0.03, 0.058)):
        cap.both(ball(SHOULDER + ARM * along + OUT * 0.006, (0.058 - i * 0.003, 0.0615 - i * 0.003, 0.043)), 0.0015, (1.08 - i * 0.07,) * 3)
    cap.cut_both(limb(SHOULDER - OUT * 0.05 - ARM * 0.06, SHOULDER - OUT * 0.05 + ARM * 0.12, 0.052, 0.052), 0.003)
    w.part("mail:plate", cap, h=0.0055, tris=1600, bones=["upper_arm.L", "upper_arm.R", "chest"], soft=0.02, sharp=45, shadow=0.35)
    w.part("mail:edge", edge, h=0.0055, tris=1500, bones=bones, soft=0.022)


JERKIN = [(z, y, rx - 0.0015, ry - 0.001, f) for z, y, rx, ry, f in MAIL]


def hides(w):
    clay = Clay()
    clay.add(stack(JERKIN, 7, 0.03))
    clay.both(ball((0.047, -0.069, 0.65), (0.055, 0.037, 0.05)), 0.035)
    clay.both(ball(SHOULDER + vec(-0.006, 0, 0.004), (0.054, 0.058, 0.046)), 0.025)
    w.covers(clay, "tunic:cloth", 0.42, 0.7, wide=0.085)
    clay.cut(limb((0, 0.0, 0.735), (0, -0.02, 0.83), 0.05, 0.068), 0.004)
    clay.cut(limb((0, -0.11, 0.73), (0, -0.118, 0.4), 0.0065, 0.0065), 0.004, (0.35, 0.32, 0.3))
    for i in range(7):
        z = 0.7 - i * 0.027
        depth = girth(JERKIN, z)
        front = depth[0] - depth[2] - 0.005 - (0.006 if 0.63 < z < 0.69 else 0)
        for s in (-1, 1):
            clay.add(limb((-0.017 * s, front, z), (0.017 * s, front, z - 0.016), 0.0036, 0.0036), 0.001, (1.7, 1.6, 1.4))
    for x in (0.066, -0.066):
        clay.cut(chain([(x, -0.1, 0.62), (x * 1.05, -0.1, 0.52), (x * 1.3, -0.1, 0.4)], [0.003] * 3), 0.005, (0.6, 0.56, 0.52))
    clay.cut(stack([(0.36, 0.002, 0.123, 0.098, 0.6), (0.4, 0.002, 0.119, 0.094, 0.5)], 7, 0.03), 0.003, (0.4, 0.4, 0.4))
    bones = TRUNK + ["upper_arm.L", "upper_arm.R", "thigh.L", "thigh.R"]
    w.part("hide_body:hide", clay, h=0.006, tris=3600, bones=bones, soft=0.022)
    edge = Clay()
    hem = [(z, y, rx * 1.025, ry * 1.03, f) for z, y, rx, ry, f in JERKIN[:2]]
    edge.add(stack([(0.38, *hem[0][1:]), hem[1]], 7, 0.03))
    edge.keep(half_space((0, 0, 0.4), (0, 0, 1)))
    edge.cut(stack([(0.36, 0.002, 0.127, 0.101, 0.6), (0.42, 0.002, 0.122, 0.097, 0.5)], 7, 0.03), 0.002)
    edge.add(ring((0, -0.003, 0.756), (0, -0.25, 1), 0.0575, 0.009), 0.004)
    edge.both(ring(SHOULDER + ARM * 0.026, ARM, 0.05, 0.007), 0.003)
    w.part("hide_body:edge", edge, h=0.0055, tris=1500, bones=bones, soft=0.022)
    studs = Clay()
    for z in (0.44, 0.555, 0.6, 0.645):
        y, rx, ry = girth(JERKIN, z)
        for i in range(14):
            a = 2 * np.pi * (i + 0.5) / 14
            swell = 0.008 if np.sin(a) < -0.5 and z > 0.62 else 0.002
            studs.add(ball((rx * np.cos(a) * 1.01, y + (ry + swell) * np.sin(a), z), 0.0085), 0.001)
    w.part("hide_studs:steel", studs, h=0.004, tris=1800, bones=bones, soft=0.022, shadow=0.2)

    chaps = Clay()
    chaps.both(limb(HIP + vec(0, 0.002, -0.03), KNEE, 0.064, 0.058), 0.01)
    chaps.both(limb(KNEE, (0.068, 0.004, 0.17), 0.058, 0.06), 0.01)
    chaps.keep(half_space((0, 0, 0.17), (0, 0, -1)))
    chaps.tufts(90, 31, lambda p: ease((np.abs(p[:, 0]) - 0.1) / 0.015) * (p[:, 2] < 0.36), lambda p: (np.sign(p[0]) * 0.5, 0, -1), (0.04, 0.0065), 0.25, 0.003, (0.8, 0.76, 0.72), 0.1)
    w.part("chaps:hide", chaps, h=0.0062, tris=2600, bones=LEGS, soft=0.02)
    edge = Clay()
    edge.both(ring((0.068, 0.004, 0.178), (0, 0, 1), 0.057, 0.007), 0.003)
    edge.both(ring((0.0665, -0.008, 0.262), (0, 0, 1), 0.0555, 0.006), 0.003)
    w.part("chaps:edge", edge, h=0.005, tris=1000, bones=LEGS, soft=0.02)


def greaves(w):
    clay = Clay()
    clay.both(limb(HIP + vec(0.001, 0, -0.035), KNEE + vec(0, 0, 0.03), 0.064, 0.056), 0.004)
    clay.both(ball(KNEE + vec(0.001, -0.02, 0.002), (0.05, 0.05, 0.044)), 0.004, (1.14, 1.14, 1.16))
    clay.both(ball(KNEE + vec(0.04, -0.006, 0.002), (0.024, 0.034, 0.034)), 0.004, (1.05,) * 3)
    clay.both(limb((0.0675, -0.001, 0.215), (0.07, 0.008, 0.085), 0.0605, 0.049), 0.003)
    clay.keep(half_space((0, 0, 0.055), (0, 0, -1)))
    clay.both(limb((0.068, -0.058, 0.215), (0.071, -0.036, 0.09), 0.0075, 0.005), 0.009, (1.15,) * 3)
    clay.both(ball((0.074, -0.038, 0.058), (0.036, 0.05, 0.024)), 0.004, (0.95,) * 3)
    w.part("greaves:metal", clay, h=0.0056, tris=3400, bones=[*LEGS, "foot.L", "foot.R"], soft=0.01, sharp=45, shadow=0.35)
    edge = Clay()
    edge.both(ring((0.0675, -0.001, 0.212), (0, 0.06, 1), 0.0585, 0.0068), 0.002)
    edge.both(ring((0.07, 0.007, 0.092), (0, 0.06, 1), 0.0475, 0.006), 0.002)
    edge.both(ring(KNEE + vec(0, 0.002, 0.036), (0, 0, 1), 0.0555, 0.0062), 0.002)
    w.part("greaves:edge", edge, h=0.005, tris=1400, bones=LEGS, soft=0.01)


def robes(w):
    rows = [
        (0.03, 0.006, 0.18, 0.158, 1.0),
        (0.14, 0.005, 0.163, 0.142, 1.0),
        (0.3, 0.002, 0.142, 0.119, 0.8),
        (0.43, 0, 0.124, 0.1, 0.5),
        (0.507, 0, 0.104, 0.081, 0.25),
        (0.56, -0.002, 0.11, 0.085, 0.1),
        (0.63, -0.002, 0.121, 0.091, 0),
        (0.69, 0.002, 0.122, 0.082, 0),
        (0.728, 0.006, 0.097, 0.064, 0),
        (0.765, 0.01, 0.054, 0.05, 0),
    ]
    clay = Clay()
    clay.add(stack(rows, 13, 0.075))
    sleeves(clay, 1.12, 0.6)
    cuff = ELBOW + (WRIST - ELBOW) * 0.92
    clay.both(limb(ELBOW + ARM * 0.03, cuff + vec(0, 0.012, 0), 0.043, 0.06), 0.02)
    clay.both(ball((0.045, -0.06, 0.66), (0.05, 0.03, 0.042)), 0.035)
    clay.cut_both(limb(cuff + vec(0, 0.012, 0) - ARM * 0.012, cuff + vec(0, 0.016, 0) + ARM * 0.08, 0.046, 0.075), 0.003, (0.4, 0.4, 0.42))
    clay.cut(limb((0, 0.0, 0.735), (0, -0.02, 0.83), 0.044, 0.062), 0.006)
    clay.cut(limb((0.01, -0.1, 0.72), (-0.012, -0.175, 0.04), 0.004, 0.007), 0.012, (0.75,) * 3)
    clay.cut(stack([(0.0, 0.006, 0.164, 0.142, 1), (0.05, 0.006, 0.16, 0.138, 1)], 13, 0.075), 0.004, (0.35,) * 3)
    bones = [*TRUNK, *ARMS, *LEGS]
    w.part("robe:cloth", clay, h=0.0078, tris=6000, bones=bones, soft=0.04)
    trim = Clay()
    hem = [(z, y, rx * 1.022, ry * 1.025, f) for z, y, rx, ry, f in rows[:2]]
    trim.add(stack([(0.026, *hem[0][1:]), hem[1]], 13, 0.075))
    trim.keep(half_space((0, 0, 0.056), (0, 0, 1)))
    trim.cut(stack([(0.0, 0.006, 0.168, 0.146, 1), (0.08, 0.006, 0.162, 0.14, 1)], 13, 0.075), 0.002)
    trim.both(ring(cuff + vec(0, 0.012, 0) + ARM * 0.01, ARM, 0.056, 0.0085), 0.004)
    trim.add(ring((0, -0.004, 0.755), (0, -0.28, 1), 0.05, 0.0085), 0.004)
    w.part("robe:trim", trim, h=0.0068, tris=2400, bones=bones, soft=0.04)

    shawl = Clay()
    front = [(z, y, rx + 0.006, ry + 0.007, f * 0.4) for z, y, rx, ry, f in rows]
    shawl.add(stack(front[2:-1], 13, 0.075))
    shawl.both(ball((0.045, -0.066, 0.66), (0.05, 0.032, 0.042)), 0.035)
    shawl.add(ring((0, 0.006, 0.742), (0, -0.2, 1), 0.075, 0.015, (1, 0.95, 1)), 0.01)
    shawl.cut(box((0, -0.1, 0.45), (0.022, 0.2, 0.32), 0.002), 0.002)
    for s in (-1, 1):
        shawl.cut(box((0.165 * s, 0, 0.44), (0.103, 0.3, 0.29), 0.002), 0.002)
    shawl.cut(box((0, 0.13, 0.42), (0.3, 0.14, 0.3), 0.002), 0.002)
    shawl.keep(half_space((0, 0, 0.31), (0, 0, -1)))
    w.part("stole:stole", shawl, h=0.0058, tris=1700, bones=bones, soft=0.04)


def aprons(w):
    rows = [
        (0.24, 0.0, 0.15, 0.13, 0.7),
        (0.335, 0.004, 0.146, 0.121, 0.8),
        (0.40, 0.002, 0.138, 0.113, 0.6),
        (0.465, 0, 0.125, 0.101, 0.2),
        (0.507, 0, 0.112, 0.0905, 0.1),
        (0.56, -0.002, 0.114, 0.091, 0),
        (0.63, -0.002, 0.127, 0.099, 0),
        (0.70, 0.002, 0.12, 0.085, 0),
    ]
    clay = Clay()
    clay.add(stack(rows, 11, 0.06))
    clay.both(ball((0.05, -0.068, 0.662), (0.054, 0.032, 0.04)), 0.035)
    clay.both(ball((0.042, -0.075, 0.638), (0.047, 0.039, 0.041)), 0.03)
    clay.keep([half_space((0, -0.035, 0), (0, 1, 0)), half_space((0, 0, 0.675), (0, 0, 1))], 0.004)
    for s in (-1, 1):
        clay.cut(box((0.17 * s, -0.1, 0.62), (0.105, 0.2, 0.098), 0.01), 0.004)
    clay.cut(stack([(0.2, 0.0, 0.138, 0.118, 0.7), (0.4, 0.0, 0.128, 0.103, 0.6)], 11, 0.06), 0.003, (0.7,) * 3)
    clay.both(chain([(0.055, -0.093, 0.668), (0.07, -0.05, 0.742), (0.055, 0.03, 0.765), (0, 0.062, 0.76)], [0.008] * 4), 0.002)
    clay.add(ring((0, 0, 0.514), (0, 0, 1), 0.112, 0.0085, (1, 0.8, 1)), 0.002, (0.85,) * 3)
    clay.add(box((0.05, -0.128, 0.4), (0.036, 0.012, 0.03), 0.008), 0.004, (0.9,) * 3)
    w.part("apron:apron", clay, h=0.006, tris=2800, bones=[*TRUNK, *LEGS], soft=0.022)


def cloaks(w):
    rows = [
        (0.1, 0.075, 0.215, 0.105, 1),
        (0.3, 0.06, 0.195, 0.096, 1),
        (0.5, 0.04, 0.172, 0.098, 0.8),
        (0.64, 0.02, 0.168, 0.11, 0.4),
        (0.71, 0.008, 0.155, 0.1, 0.1),
        (0.75, 0.006, 0.112, 0.084, 0),
        (0.782, 0.01, 0.066, 0.064, 0),
    ]
    clay = Clay()
    clay.add(stack(rows, 11, 0.075))
    clay.cut(stack([(0.05, 0.04, 0.2, 0.112, 1), (0.3, 0.03, 0.178, 0.1, 1), (0.52, 0.012, 0.15, 0.098, 0.8), (0.63, 0.0, 0.135, 0.095, 0.3)], 11, 0.075), 0.006, (0.5, 0.48, 0.48))
    clay.cut(box((0, -0.135, 0.36), (0.3, 0.17, 0.335), 0.03), 0.012)
    clay.cut(limb((0, -0.01, 0.75), (0, -0.03, 0.84), 0.052, 0.07), 0.006)
    clay.add(ring((0, 0.0, 0.757), (0, -0.25, 1), 0.066, 0.014), 0.008, (0.85,) * 3)
    w.part("cloak:cloak", clay, h=0.0078, tris=4600, bones=["chest", "cloak1", "cloak2"], soft=0.045)
    clasp = Clay().add(ball((0, -0.09, 0.735), (0.017, 0.01, 0.017)))
    clasp.both(ball((0.025, -0.084, 0.738), (0.009, 0.007, 0.009)), 0.003)
    w.part("cloak:brass", clasp, h=0.0035, tris=300, bones=["chest"])


def skeletons(w):
    clay = Clay()
    dark = (0.12, 0.1, 0.09)
    clay.add(ball((0, 0.014, 0.888), (0.073, 0.086, 0.075)))
    clay.add(ball((0, -0.045, 0.845), (0.047, 0.04, 0.036)), 0.025)
    clay.both(chain([(0.03, -0.07, 0.846), (0.056, -0.045, 0.85), (0.068, 0.0, 0.858)], [0.011, 0.01, 0.008]), 0.008)
    clay.add(limb((-0.034, -0.071, 0.884), (0.034, -0.071, 0.884), 0.011, 0.011), 0.014)
    clay.both(chain([(0.06, 0.004, 0.845), (0.052, -0.012, 0.803), (0.022, -0.066, 0.793), (0, -0.074, 0.793)], [0.01, 0.0115, 0.0125, 0.0125]), 0.008)
    clay.cut_both(ball((0.028, -0.084, 0.864), (0.0195, 0.026, 0.0175)), 0.005, dark)
    clay.cut(limb((0, -0.092, 0.85), (0, -0.088, 0.838), 0.0045, 0.009), 0.003, dark)
    clay.cut(box((0, -0.075, 0.8145), (0.031, 0.03, 0.0065), 0.003), 0.003, dark)
    for i in range(6):
        x = (i - 2.5) * 0.0098
        front = -0.0815 + abs(x) * 0.32
        clay.add(box((x, front, 0.8205), (0.0041, 0.004, 0.0068), 0.002), 0.001, (1.1, 1.08, 1))
        clay.add(box((x, front - 0.001, 0.8085), (0.0038, 0.004, 0.0058), 0.002), 0.001, (1.05, 1.02, 0.95))
    for i, z in enumerate(np.linspace(0.475, 0.8, 13)):
        y = 0.028 + 0.012 * np.sin((z - 0.47) * 11)
        clay.add(ball((0, y, z), (0.0185, 0.017, 0.0115)), 0.003)
        clay.add(limb((0, y + 0.01, z), (0, y + 0.032, z - 0.008), 0.006, 0.003), 0.004)
    for i, z in enumerate((0.58, 0.61, 0.64, 0.67, 0.7)):
        rx, ry = (0.086, 0.094, 0.098, 0.092, 0.075)[i], (0.062, 0.068, 0.07, 0.066, 0.055)[i]
        arc = [(rx * np.sin(a), 0.008 + ry * np.cos(a), z + 0.018 * np.cos(a)) for a in np.linspace(0.15, 2.85 if i > 0 else 2.3, 9)]
        clay.both(chain(arc, [0.0088] * 9), 0.002)
    clay.add(limb((0, -0.056, 0.695), (0, -0.063, 0.612), 0.013, 0.009, (1, 0.6, 1)), 0.005)
    clay.both(limb((0.006, -0.05, 0.716), SHOULDER + vec(-0.004, -0.004, 0.014), 0.0085, 0.01), 0.004)
    clay.both(ball((0.068, 0.06, 0.672), (0.032, 0.009, 0.042)), 0.006)
    clay.both(limb((0.07, 0.062, 0.7), SHOULDER, 0.009, 0.012), 0.008)
    clay.both(ball((0.05, 0.012, 0.487), (0.046, 0.04, 0.034)), 0.012)
    clay.add(ball((0, 0.034, 0.47), (0.03, 0.018, 0.034)), 0.01)
    clay.cut(ball((0, -0.03, 0.51), (0.055, 0.052, 0.05)), 0.008, (0.5, 0.45, 0.42))
    clay.cut_both(ball((0.032, -0.02, 0.45), (0.013, 0.03, 0.014)), 0.004, dark)

    def long_bone(a, b, r, knob):
        clay.both([limb(a, b, r, r), ball(a, knob), ball(b, knob)], 0.008)

    long_bone(SHOULDER, ELBOW, 0.0115, 0.019)
    side = vec(0, 0.012, 0)
    long_bone(ELBOW + side * 0.6, WRIST + side, 0.0072, 0.0115)
    long_bone(ELBOW - side * 0.6, WRIST - side, 0.0078, 0.0125)
    long_bone(HIP, KNEE, 0.0145, 0.025)
    long_bone(KNEE - vec(0, 0, 0.018), (0.07, 0.008, 0.06), 0.0125, 0.021)
    long_bone(KNEE + vec(0.018, 0.012, -0.03), (0.084, 0.014, 0.062), 0.006, 0.0095)
    clay.both(ball(KNEE + vec(0, -0.024, 0), (0.017, 0.011, 0.018)), 0.004)
    clay.both(ball((0.07, 0.03, 0.024), (0.018, 0.024, 0.022)), 0.01)
    for i in range(4):
        x = 0.054 + i * 0.0145
        clay.both(chain([(0.066 + i * 0.004, -0.004, 0.044), (x, -0.045, 0.026), (x + 0.001, -0.088, 0.011)], [0.0098, 0.0078, 0.0068]), 0.004)
    clay.both(ball(WRIST + ARM * 0.012, (0.017, 0.02, 0.015)), 0.006)
    for i in range(4):
        spread = FORE * (0.023 - i * 0.0155)
        knuckle = WRIST + ARM * 0.052 + OUT * 0.012 + spread
        tip = knuckle + ARM * 0.017 - OUT * 0.014
        inner = tip - ARM * 0.013 - OUT * 0.021
        clay.both(chain([WRIST + ARM * 0.014 + spread * 0.5, knuckle, tip, inner, inner - ARM * 0.013], [0.006, 0.0082, 0.0072, 0.0066, 0.0055]), 0.002)
    thumb = WRIST + ARM * 0.02 + FORE * 0.02
    clay.both(chain([thumb, thumb + ARM * 0.02 + FORE * 0.013 - OUT * 0.012, thumb + ARM * 0.03 - OUT * 0.03], [0.007, 0.0072, 0.006]), 0.003)
    w.part("bones:bone", clay, h=0.0048, tris=12000, soft=0.005, shadow=0.7)
    glow = Clay().both(ball((0.028, -0.0655, 0.863), 0.0088), 0.001)
    w.part("bones:glow", glow, h=0.003, tris=250, bones=["head"], shadow=0.0)


def everything(w):
    hats(w)
    mail(w)
    hides(w)
    greaves(w)
    robes(w)
    aprons(w)
    cloaks(w)
    skeletons(w)

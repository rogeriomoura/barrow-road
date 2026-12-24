"""Animation clips written as poses over time.

A pose maps a bone to a turn given in the model's own axes, as it would be if
the bone's parent had not moved, so the same numbers work for any rest pose.
"""

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

FPS = 30


def about(axis, degrees):
    return Quaternion(Vector(axis), np.radians(degrees))


def fore(degrees):
    """Swings something that hangs down toward the front."""
    return about((1, 0, 0), -degrees)


def aside(degrees):
    """Swings something that hangs down toward the model's left."""
    return about((0, 1, 0), -degrees)


def twist(degrees):
    """Turns the front toward the model's left."""
    return about((0, 0, 1), degrees)


def ease(t):
    t = np.clip(t, 0.0, 1.0)
    return t * t * (3 - 2 * t)


def keyed(keys, t):
    """Eases between (time, value) keys; a value is a number or a tuple."""
    if t <= keys[0][0]:
        return np.asarray(keys[0][1], float)
    for (t0, a), (t1, b) in zip(keys, keys[1:]):
        if t <= t1:
            mix = ease((t - t0) / (t1 - t0))
            return np.asarray(a, float) * (1 - mix) + np.asarray(b, float) * mix
    return np.asarray(keys[-1][1], float)


def leg_angles(hip, knee, ankle, foot, bend=1.0):
    """How far the upper and lower bone of a leg must swing forward so its
    ankle lands on `foot`. Points are (forward, up); `bend` is 1 for a knee
    that points forward and -1 for one that points back."""
    hip, knee, ankle, foot = (np.asarray(v, float) for v in (hip, knee, ankle, foot))
    upper, lower = np.linalg.norm(knee - hip), np.linalg.norm(ankle - knee)
    span = foot - hip
    d = np.clip(np.linalg.norm(span), abs(upper - lower) + 1e-4, (upper + lower) * 0.999)
    aim = np.arctan2(span[0], -span[1])
    at_hip = np.arccos(np.clip((upper**2 + d**2 - lower**2) / (2 * upper * d), -1, 1))
    at_knee = np.pi - np.arccos(np.clip((upper**2 + lower**2 - d**2) / (2 * upper * lower), -1, 1))
    want_upper = aim + bend * at_hip
    want_lower = want_upper - bend * at_knee
    rest = lambda a, b: np.arctan2(b[0] - a[0], -(b[1] - a[1]))
    first = want_upper - rest(hip, knee)
    second = want_lower - rest(knee, ankle) - first
    return np.degrees(first), np.degrees(second)


class Puppet:
    """A pose in the making. Turn the body first, then send hands and feet to
    points in model space; the limbs bend to get there."""

    def __init__(self, rig, turns=None, moves=None):
        self.rig, self.turns, self.moves = rig, dict(turns or {}), dict(moves or {})

    def carried(self, bone):
        """Where a bone's flesh has gone from rest, its own turn included."""
        head, _, parent, _ = self.rig.bones[bone]
        before = self.carried(parent) if parent else Matrix()
        head = Vector(head)
        move = Vector(self.moves.get(bone, (0, 0, 0)))
        turn = self.turns.get(bone, Quaternion()).to_matrix().to_4x4()
        return before @ Matrix.Translation(head + move) @ turn @ Matrix.Translation(-head)

    def _aim(self, bone, way):
        head, tail, parent, _ = self.rig.bones[bone]
        rest = Vector(tail - head)
        before = self.carried(parent).to_quaternion()
        self.turns[bone] = before.inverted() @ (before @ rest).rotation_difference(way) @ before

    def reach(self, upper, lower, target, hint):
        """Bends two bones so the far end of `lower` meets `target`, with the
        joint pushed toward `hint`."""
        target, hint = Vector(target), Vector(hint)
        head, middle, parent, _ = self.rig.bones[upper]
        a = (Vector(middle) - Vector(head)).length
        b = float(np.linalg.norm(self.rig.bones[lower][1] - self.rig.bones[lower][0]))
        root = self.carried(parent) @ Vector(head)
        span = target - root
        d = min(max(span.length, abs(a - b) + 1e-4), (a + b) * 0.998)
        way = span.normalized()
        along = (a * a - b * b + d * d) / (2 * d)
        out = (hint - way * hint.dot(way)).normalized()
        joint = root + way * along + out * max(a * a - along * along, 0) ** 0.5
        self._aim(upper, joint - root)
        self._aim(lower, root + way * d - joint)
        return self

    def point(self, bone, rest, way, share=1.0):
        """Turns a bone so its `rest` direction points `way`."""
        parent = self.rig.bones[bone][2]
        before = self.carried(parent).to_quaternion()
        turn = (before @ Vector(rest)).rotation_difference(Vector(way).normalized())
        turn = Quaternion().slerp(turn, share)
        self.turns[bone] = before.inverted() @ turn @ before
        return self

    def level(self, bone, turn=None):
        """Undoes what the parents did, so a foot stays flat on the ground."""
        before = self.carried(self.rig.bones[bone][2]).to_quaternion()
        self.turns[bone] = before.inverted() @ (turn or Quaternion())
        return self

    def done(self):
        return self.turns, self.moves


def clip(rig, name, seconds, pose):
    """Keys `pose(t)`, t from 0 to 1, as an action on the rig. A pose returns
    ({bone: turn}, {bone: move})."""
    arm = rig.object
    arm.animation_data_create()
    action = bpy.data.actions.new(name)
    action.use_fake_user = True
    arm.animation_data.action = action
    rest = {bone.name: bone.matrix_local.to_3x3() for bone in arm.data.bones}
    frames = max(2, round(seconds * FPS))
    last = {}
    for frame in range(frames + 1):
        turns, moves = pose(frame / frames)
        for bone in arm.pose.bones:
            bone.rotation_mode = "QUATERNION"
            axes = rest[bone.name]
            turn = turns.get(bone.name, Quaternion()).to_matrix()
            quat = (axes.inverted() @ turn @ axes).to_quaternion()
            if bone.name in last and last[bone.name].dot(quat) < 0:
                quat.negate()
            last[bone.name] = quat
            bone.rotation_quaternion = quat
            bone.keyframe_insert("rotation_quaternion", frame=frame)
            if bone.name in ("root", "hips", "string"):
                bone.location = axes.inverted() @ Vector(moves.get(bone.name, (0, 0, 0)))
                bone.keyframe_insert("location", frame=frame)
    arm.animation_data.action = None
    for bone in arm.pose.bones:
        bone.matrix_basis = Matrix()
    return action

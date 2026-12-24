"""Hard-edged things: houses, walls, carts. A `Works` gathers flat coloured
faces; `raise_up` shades their corners by how much open air each one sees."""

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from clay import linear, material, unit, vec

GRAIN = 0.34
REACH = 0.55
RAYS = 24


def tone(color, amount):
    return sum(max(0, min(255, int(((color >> s) & 255) * amount))) << s for s in (16, 8, 0))


class Works:
    def __init__(self, seed=1):
        self.points, self.faces, self.colors = [], [], []
        self.panes = []
        self.dice = np.random.default_rng(seed)

    def vary(self, color, by=0.1):
        return tone(color, 1 + self.dice.uniform(-by, by))

    def face(self, corners, color):
        start = len(self.points)
        self.points.extend(np.asarray(c, float) for c in corners)
        self.faces.append(list(range(start, start + len(corners))))
        self.colors.append(color)
        return self

    def quad(self, a, b, c, d, color):
        """A four-sided face, cut fine enough to hold a soft shadow."""
        a, b, c, d = (np.asarray(p, float) for p in (a, b, c, d))
        across = max(np.linalg.norm(b - a), np.linalg.norm(c - d))
        along = max(np.linalg.norm(d - a), np.linalg.norm(c - b))
        n, m = (max(1, int(np.ceil(size / GRAIN))) for size in (across, along))
        at = lambda u, v: (a * (1 - u) + b * u) * (1 - v) + (d * (1 - u) + c * u) * v
        for i in range(n):
            for j in range(m):
                self.face([at(i / n, j / m), at((i + 1) / n, j / m), at((i + 1) / n, (j + 1) / m), at(i / n, (j + 1) / m)], color)
        return self

    def box(self, at, half, color, axes=None, top=(1, 1), skip=""):
        """`top` narrows the upper end; `skip` leaves out sides: b bottom,
        t top."""
        axes = np.eye(3) if axes is None else np.asarray(axes, float)
        at = np.asarray(at, float)

        def corner(x, y, z):
            sx, sy = (top if z > 0 else (1, 1))
            return at + axes[0] * half[0] * x * sx + axes[1] * half[1] * y * sy + axes[2] * half[2] * z

        ring = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        for (x0, y0), (x1, y1) in zip(ring, ring[1:] + ring[:1]):
            self.quad(corner(x0, y0, -1), corner(x1, y1, -1), corner(x1, y1, 1), corner(x0, y0, 1), color)
        if "t" not in skip:
            self.quad(*(corner(x, y, 1) for x, y in ring), color)
        if "b" not in skip:
            self.quad(*(corner(x, y, -1) for x, y in reversed(ring)), color)
        return self

    def beam(self, a, b, wide, thick, color, up=(0, 0, 1)):
        """A squared timber from `a` to `b`."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        way = unit(b - a)
        side = np.cross(up, way)
        side = unit(side) if np.linalg.norm(side) > 1e-4 else vec(1, 0, 0)
        axes = np.array([side, np.cross(way, side), way])
        return self.box((a + b) / 2, (wide / 2, thick / 2, np.linalg.norm(b - a) / 2), color, axes)

    def tube(self, a, b, ra, rb, color, sides=8, caps=True, turn=0.0):
        a, b = np.asarray(a, float), np.asarray(b, float)
        way = unit(b - a)
        side = unit(np.cross(way, (0.31, 0.95, 0.05) if abs(way[1]) < 0.9 else (1, 0, 0)))
        other = np.cross(way, side)
        spin = [turn + 2 * np.pi * i / sides for i in range(sides)]
        out = [side * np.cos(t) + other * np.sin(t) for t in spin]
        low, high = [a + o * ra for o in out], [b + o * rb for o in out]
        for i in range(sides):
            k = (i + 1) % sides
            if rb < 1e-3:
                self.face([low[i], low[k], b], color)
            else:
                self.quad(low[i], low[k], high[k], high[i], color)
        if caps:
            self.face(low[::-1], color)
            if rb >= 1e-3:
                self.face(high, color)
        return self


def raise_up(name, works, mat="matte", shadow=0.75, ground=True):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for p in works.points], [], works.faces)
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    tree = BVHTree.FromPolygons([tuple(p) for p in works.points], works.faces)
    dice = np.random.default_rng(4)
    rays = dice.normal(size=(RAYS, 3))
    rays /= np.linalg.norm(rays, axis=1)[:, None]
    seen = {}

    def open_air(p, n):
        key = (*np.round(p, 3), *np.round(n, 2))
        if key in seen:
            return seen[key]
        start = p + n * 0.006
        blocked = 0.0
        for ray in rays:
            way = ray + n * 1.02
            way = way / np.linalg.norm(way)
            _, _, _, far = tree.ray_cast(Vector(start), Vector(way), REACH)
            if ground and way[2] < 0:
                floor = max(start[2], 0) / -way[2]
                far = min(far if far is not None else REACH, floor)
            if far is not None:
                blocked += 1 - min(far, REACH) / REACH
        seen[key] = 1 - shadow * blocked / RAYS
        return seen[key]

    colors = np.ones((sum(len(f) for f in works.faces), 4))
    row = 0
    for poly, face, color in zip(mesh.polygons, works.faces, works.colors):
        tint = linear(color)
        normal = np.array(poly.normal)
        middle = np.mean([works.points[i] for i in face], axis=0)
        for i in face:
            p = works.points[i]
            inward = p + (middle - p) * 0.06
            colors[row, :3] = tint * open_air(inward, normal)
            row += 1
    layer = mesh.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
    layer.data.foreach_set("color", colors.ravel())
    mesh.color_attributes.active_color = layer
    mesh.materials.append(material(mat))
    return thing

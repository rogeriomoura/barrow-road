"""Sculpting kit for Blender: shapes are distance fields that melt into each
other, turned into one closed mesh, thinned, coloured and bound to bones.

Axes are Blender's: +x is the model's left, -y its front, +z up. One unit is
one tile.
"""

import bpy
import numpy as np
import openvdb


def vec(*v):
    return np.array(v, dtype=np.float64)


def unit(v):
    v = np.asarray(v, dtype=np.float64)
    return v / max(np.linalg.norm(v), 1e-9)


def linear(color):
    rgb = np.array([(color >> 16) & 255, (color >> 8) & 255, color & 255]) / 255.0
    return np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)


def frame(z, x=(1, 0, 0)):
    """Rows are the local x, y and z axes of a shape whose z runs along `z`."""
    z = unit(z)
    x = np.asarray(x, dtype=np.float64)
    if abs(np.dot(unit(x), z)) > 0.95:
        x = vec(0, 1, 0)
    y = unit(np.cross(z, x))
    return np.array([np.cross(y, z), y, z])


class Shape:
    """A distance function and the box that holds it."""

    def __init__(self, dist, lo, hi):
        self.dist, self.lo, self.hi = dist, np.asarray(lo, float), np.asarray(hi, float)


def ball(c, r, rot=None):
    c = np.asarray(c, float)
    r = np.broadcast_to(np.asarray(r, float), 3)

    def dist(p):
        q = p - c
        if rot is not None:
            q = q @ rot.T
        k0 = np.linalg.norm(q / r, axis=1)
        k1 = np.linalg.norm(q / (r * r), axis=1)
        return np.where(k1 > 1e-9, k0 * (k0 - 1.0) / np.maximum(k1, 1e-9), -r.min())

    reach = r if rot is None else np.full(3, r.max())
    return Shape(dist, c - reach, c + reach)


def limb(a, b, ra, rb, squash=(1, 1, 1)):
    """A tapered capsule. `squash` widens or flattens it along the axes."""
    s = np.asarray(squash, float)
    a0, b0 = np.asarray(a, float), np.asarray(b, float)
    a1, b1 = a0 / s, b0 / s
    ab = b1 - a1
    ll = max(ab @ ab, 1e-12)

    def dist(p):
        q = p / s - a1
        t = np.clip(q @ ab / ll, 0, 1)
        return (np.linalg.norm(q - t[:, None] * ab, axis=1) - (ra + (rb - ra) * t)) * s.min()

    r = max(ra, rb) * s
    return Shape(dist, np.minimum(a0, b0) - r, np.maximum(a0, b0) + r)


def chain(points, radii, squash=(1, 1, 1)):
    return [
        limb(points[i], points[i + 1], radii[i], radii[i + 1], squash)
        for i in range(len(points) - 1)
    ]


def box(c, half, edge=0.004, rot=None):
    c, half = np.asarray(c, float), np.asarray(half, float)

    def dist(p):
        q = p - c
        if rot is not None:
            q = q @ rot.T
        q = np.abs(q) - half + edge
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - edge

    reach = half if rot is None else np.full(3, np.linalg.norm(half))
    return Shape(dist, c - reach, c + reach)


def disc(c, axis, r, half, edge=0.002):
    c, axis = np.asarray(c, float), unit(axis)

    def dist(p):
        q = p - c
        h = q @ axis
        rho = np.linalg.norm(q - h[:, None] * axis, axis=1)
        d = np.stack([rho - r + edge, np.abs(h) - half + edge], axis=1)
        return np.linalg.norm(np.maximum(d, 0), axis=1) + np.minimum(d.max(axis=1), 0) - edge

    return Shape(dist, c - r - half, c + r + half)


def ring(c, axis, r, thick, squash=(1, 1, 1)):
    s = np.asarray(squash, float)
    c, axis = np.asarray(c, float), unit(axis)

    def dist(p):
        q = (p - c) / s
        h = q @ axis
        rho = np.linalg.norm(q - h[:, None] * axis, axis=1)
        return (np.hypot(rho - r, h) - thick) * s.min()

    reach = (r + thick) * s
    return Shape(dist, c - reach, c + reach)


def stack(rows, folds=0, depth=0.0, turn=0.0, edge=0.006):
    """An upright tube of ellipses. Each row is (z, y, rx, ry[, fold]); `fold`
    scales the pleats at that height."""
    rows = sorted(rows)
    z = np.array([row[0] for row in rows])
    cols = np.array([[*row[1:4], row[4] if len(row) > 4 else 0.0] for row in rows])

    def at(h):
        h = np.clip(h, z[0], z[-1])
        i = np.clip(np.searchsorted(z, h) - 1, 0, len(z) - 2)
        t = ((h - z[i]) / (z[i + 1] - z[i]))[:, None]
        p1, p2 = cols[i], cols[i + 1]
        p0, p3 = cols[np.maximum(i - 1, 0)], cols[np.minimum(i + 2, len(z) - 1)]
        m1, m2 = (p2 - p0) * 0.5, (p3 - p1) * 0.5
        t2, t3 = t * t, t * t * t
        return (
            (2 * t3 - 3 * t2 + 1) * p1
            + (t3 - 2 * t2 + t) * m1
            + (3 * t2 - 2 * t3) * p2
            + (t3 - t2) * m2
        )

    def dist(p):
        row = at(p[:, 2])
        rx, ry = np.maximum(row[:, 1], 0.004), np.maximum(row[:, 2], 0.004)
        x, y = p[:, 0], p[:, 1] - row[:, 0]
        if folds:
            wave = np.cos(folds * np.arctan2(y / ry, x / rx) + turn)
            swell = 1.0 + depth * np.clip(row[:, 3], 0, 1) * wave
            rx, ry = rx * swell, ry * swell
        k0 = np.hypot(x / rx, y / ry)
        k1 = np.hypot(x / (rx * rx), y / (ry * ry))
        side = np.where(k1 > 1e-6, k0 * (k0 - 1) / np.maximum(k1, 1e-6), -np.minimum(rx, ry))
        cap = np.maximum(p[:, 2] - z[-1], z[0] - p[:, 2])
        q = np.stack([side + edge, cap + edge], axis=1)
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - edge

    wide = (cols[:, 1].max(), cols[:, 2].max())
    pad = 1.0 + depth
    lo = (-wide[0] * pad, (cols[:, 0] - cols[:, 2]).min() * pad - 0.01, z[0])
    hi = (wide[0] * pad, (cols[:, 0] + cols[:, 2]).max() * pad + 0.01, z[-1])
    return Shape(dist, lo, hi)


def half_space(c, normal):
    """Everything behind the plane through `c` that faces `normal`."""
    c, n = np.asarray(c, float), unit(normal)
    return Shape(lambda p: (p - c) @ n, np.full(3, -9.0), np.full(3, 9.0))


def mirrored(shape):
    flip = np.array([-1.0, 1.0, 1.0])
    lo, hi = shape.lo * flip, shape.hi * flip
    return Shape(lambda p: shape.dist(p * flip), np.minimum(lo, hi), np.maximum(lo, hi))


class Clay:
    """Shapes added, cut and trimmed in order, each with a tint."""

    def __init__(self, tint=(1.0, 1.0, 1.0)):
        self.ops, self.tint = [], self._rgb(tint)

    @staticmethod
    def _rgb(tint):
        if isinstance(tint, int):
            return linear(tint)
        return np.broadcast_to(np.asarray(tint, float), 3).copy()

    def _push(self, op, shapes, k, tint):
        tint = None if tint is None else self._rgb(tint)
        for shape in shapes if isinstance(shapes, (list, tuple)) else [shapes]:
            self.ops.append((op, shape, max(k, 1e-6), tint))
        return self

    def add(self, shapes, k=0.012, tint=None):
        return self._push("add", shapes, k, self.tint if tint is None else tint)

    def both(self, shapes, k=0.012, tint=None):
        """Adds the shapes and their mirror images."""
        shapes = shapes if isinstance(shapes, (list, tuple)) else [shapes]
        return self.add([s for shape in shapes for s in (shape, mirrored(shape))], k, tint)

    def cut(self, shapes, k=0.006, tint=None):
        return self._push("cut", shapes, k, tint)

    def cut_both(self, shapes, k=0.006, tint=None):
        shapes = shapes if isinstance(shapes, (list, tuple)) else [shapes]
        return self.cut([s for shape in shapes for s in (shape, mirrored(shape))], k, tint)

    def keep(self, shapes, k=0.004):
        return self._push("keep", shapes, k, None)

    def bounds(self):
        adds = [shape for op, shape, _, _ in self.ops if op == "add"]
        return np.min([s.lo for s in adds], axis=0), np.max([s.hi for s in adds], axis=0)

    @staticmethod
    def _blend(op, a, b, k):
        """How far a shape takes over at each point, and the new distance."""
        if op == "add":
            h = np.clip(0.5 + 0.5 * (a - b) / k, 0, 1)
            return h, a + (b - a) * h - k * h * (1 - h)
        b = b if op == "keep" else -b
        h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
        return h, a + (b - a) * h + k * h * (1 - h)

    def sample(self, p, band=0.05):
        """Distance and tint at each point; far from the surface both are
        rough. Points are sorted front to back, so a small shape only looks
        at the slice it can touch."""
        order = np.argsort(p[:, 1])
        q = p[order]
        d = np.full(len(q), 1.0)
        c = np.broadcast_to(self.tint, (len(q), 3)).copy()
        for op, shape, k, tint in self.ops:
            pad = band + k
            lo, hi = shape.lo - pad, shape.hi + pad
            first, last = np.searchsorted(q[:, 1], (lo[1], hi[1]))
            if op == "keep":
                near = np.arange(len(q))
            else:
                x, z = q[first:last, 0], q[first:last, 2]
                near = first + np.nonzero((x > lo[0]) & (x < hi[0]) & (z > lo[2]) & (z < hi[2]))[0]
            if len(near) == 0:
                continue
            h, d[near] = self._blend(op, d[near], shape.dist(q[near]), k)
            if tint is not None:
                c[near] += (tint - c[near]) * h[:, None]
        back = np.empty(len(q), dtype=int)
        back[order] = np.arange(len(q))
        return d[back], c[back]

    def _field(self, lo, n, h):
        """Distances on a grid, each shape worked out only in its own box."""
        field = np.full(n, 1.0)
        for op, shape, k, _ in self.ops:
            pad = 4 * h + k
            first = np.maximum(np.floor((shape.lo - pad - lo) / h).astype(int), 0)
            last = np.minimum(np.ceil((shape.hi + pad - lo) / h).astype(int) + 1, n)
            if op == "keep":
                first, last = np.zeros(3, int), n
            if np.any(last <= first):
                continue
            axes = [lo[i] + np.arange(first[i], last[i]) * h for i in range(3)]
            grid = np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1)
            block = tuple(slice(a, b) for a, b in zip(first, last))
            b = shape.dist(grid.reshape(-1, 3)).reshape(grid.shape[:3])
            _, field[block] = self._blend(op, field[block], b, k)
        return field

    def dist(self, p):
        return self.sample(p)[0]

    def slope(self, p, eps=0.0015):
        g = np.zeros_like(p)
        for axis in range(3):
            step = np.zeros(3)
            step[axis] = eps
            g[:, axis] = self.dist(p + step) - self.dist(p - step)
        return g / np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None], np.linalg.norm(g, axis=1) / (2 * eps)

    def surface(self, h):
        lo, hi = self.bounds()
        lo, hi = lo - 3 * h, hi + 3 * h
        n = np.ceil((hi - lo) / h).astype(int) + 1
        field = self._field(lo, n, h).astype(np.float32)
        field = np.clip(field, -3 * h, 3 * h)
        grid = openvdb.FloatGrid(background=3 * h)
        grid.copyFromArray(field)
        points, tris, quads = grid.convertToPolygons(isovalue=0.0, adaptivity=0.0)
        points = lo + np.asarray(points, float) * h
        for _ in range(2):
            n_, s = self.slope(points, h * 0.4)
            step = self.dist(points) / np.maximum(s, 0.3)
            points -= n_ * np.clip(step, -h * 0.5, h * 0.5)[:, None]
        return points, [*map(tuple, tris.tolist()), *map(tuple, quads.tolist())]

    def tufts(self, count, seed, region, flow, size, lift=0.35, k=0.01, tint=None, jitter=0.25):
        """Scatters locks of fur over the surface as it is now. `region(p)` is
        the chance of one at a point, `flow` the way it lies, and `size` is
        (length, root radius)."""
        rng = np.random.default_rng(seed)
        points, _ = self.surface(0.014)
        chance = np.clip(region(points), 0, 1)
        if chance.sum() <= 0:
            return self
        take = min(count, int((chance > 0).sum()))
        picks = rng.choice(len(points), take, replace=False, p=chance / chance.sum())
        roots = points[picks]
        normals, _ = self.slope(roots)
        _, under = self.sample(roots)
        locks = []
        for root, normal, base in zip(roots, normals, under):
            way = np.asarray(flow(root) if callable(flow) else flow, float) + rng.normal(0, jitter, 3)
            along = unit(way - normal * (way @ normal))
            length, radius = size[0] * rng.uniform(0.7, 1.25), size[1] * rng.uniform(0.8, 1.2)
            tip = root + unit(along + normal * lift) * length
            shade = base * rng.uniform(0.82, 1.16) if tint is None else self._rgb(tint)
            locks.append((limb(root - normal * radius * 0.6, tip, radius, radius * 0.12), shade))
        for lock, shade in locks:
            self.add(lock, k, shade)
        return self


class Rig:
    """Bones as name: (head, tail, parent, radius). The radius is how thick the
    flesh around the bone is, for sharing out skin weights."""

    def __init__(self, bones):
        self.bones = {}
        for name, (head, tail, parent, radius) in bones.items():
            self.bones[name] = (np.asarray(head, float), np.asarray(tail, float), parent, radius)
            if name.endswith(".L"):
                flip = np.array([-1.0, 1.0, 1.0])
                other = parent[:-2] + ".R" if parent and parent.endswith(".L") else parent
                self.bones[name[:-2] + ".R"] = (head * flip, tail * flip, other, radius)
        self.object = self._build("rig")

    def _build(self, name):
        armature = bpy.data.armatures.new(name)
        self.object = bpy.data.objects.new(name, armature)
        bpy.context.scene.collection.objects.link(self.object)
        bpy.context.view_layer.objects.active = self.object
        bpy.ops.object.mode_set(mode="EDIT")
        made = {}
        for bone, (head, tail, parent, _) in self.bones.items():
            edit = armature.edit_bones.new(bone)
            edit.head, edit.tail = head, tail
            if parent:
                edit.parent = made[parent]
            made[bone] = edit
        bpy.ops.object.mode_set(mode="OBJECT")
        return self.object

    def weights(self, p, only, soft):
        names = [name for name in self.bones if name != "root" and (only is None or name in only)]
        gaps = []
        for name in names:
            a, b, _, radius = self.bones[name]
            ab = b - a
            t = np.clip((p - a) @ ab / (ab @ ab), 0, 1)
            gaps.append(np.linalg.norm(p - a - t[:, None] * ab, axis=1) - radius)
        gaps = np.array(gaps)
        w = np.exp(-(gaps - gaps.min(axis=0)) / soft)
        if len(names) > 4:
            w[w < np.sort(w, axis=0)[-4]] = 0
        w /= w.sum(axis=0)
        w[w < 0.02] = 0
        return names, w / w.sum(axis=0)


def material(name):
    found = bpy.data.materials.get(name)
    if found is None:
        found = bpy.data.materials.new(name)
        found.use_nodes = True
        nodes, links = found.node_tree.nodes, found.node_tree.links
        paint = nodes.new("ShaderNodeVertexColor")
        paint.layer_name = "Color"
        shader = next(node for node in nodes if node.type == "BSDF_PRINCIPLED")
        links.new(paint.outputs["Color"], shader.inputs["Base Color"])
        shader.inputs["Roughness"].default_value = 0.85
    return found


def cast(name, clay, mat, h=0.008, tris=1500, sharp=None, shadow=0.5):
    """Turns clay into a coloured mesh object called `name`, and returns it
    with its points."""
    points, faces = clay.surface(h)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points.tolist(), [], faces)
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    count = sum(len(face) - 2 for face in faces)
    if count > tris:
        thin = thing.modifiers.new("thin", "DECIMATE")
        thin.ratio = tris / count
        graph = bpy.context.evaluated_depsgraph_get()
        thinned = bpy.data.meshes.new_from_object(thing.evaluated_get(graph))
        thing.modifiers.clear()
        thing.data = thinned
        bpy.data.meshes.remove(mesh)
        mesh = thinned
        mesh.name = name
    mesh.validate()

    n = len(mesh.vertices)
    p = np.empty(n * 3)
    mesh.vertices.foreach_get("co", p)
    p = p.reshape(-1, 3)
    normals, _ = clay.slope(p)
    centre = np.array([v[:] for v in (poly.center for poly in mesh.polygons)])
    facing = np.array([v[:] for v in (poly.normal for poly in mesh.polygons)])
    outward, _ = clay.slope(centre)
    if (facing * outward).sum() < 0:
        mesh.flip_normals()

    _, tint = clay.sample(p)
    dark = np.zeros(n)
    for step in (0.012, 0.03, 0.06):
        dark += np.clip(step - clay.sample(p + normals * step, step)[0], 0, step) / step
    under = np.clip(-normals[:, 2], 0, 1) * 0.12
    light = np.clip(1.0 - dark / 3.0 * shadow - under, 0.25, 1.0)
    color = np.ones((n, 4))
    color[:, :3] = np.clip(tint * light[:, None], 0, 1)
    layer = mesh.color_attributes.new("Color", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", color.ravel())
    mesh.color_attributes.active_color = layer
    mesh.materials.append(material(mat))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    if sharp is not None:
        mesh.set_sharp_from_angle(angle=np.radians(sharp))
    return thing, p


def bake(rig, name, clay, mat, h=0.008, tris=1500, bones=None, soft=0.016, sharp=None, shadow=0.5, weigh=None):
    """Casts clay and hangs it on a rig. Weights come from the nearest
    `bones`, or from `weigh(points)` as (names, rows)."""
    thing, p = cast(name, clay, mat, h, tris, sharp, shadow)
    names, w = weigh(p) if weigh else rig.weights(p, bones, soft)
    for row, bone in enumerate(names):
        group = thing.vertex_groups.new(name=bone)
        for i in np.nonzero(w[row])[0]:
            group.add([int(i)], float(w[row, i]), "REPLACE")
    thing.parent = rig.object
    skin = thing.modifiers.new("rig", "ARMATURE")
    skin.object = rig.object
    return thing


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def triangles():
    return sum(
        len(poly.vertices) - 2
        for thing in bpy.data.objects
        if thing.type == "MESH"
        for poly in thing.data.polygons
    )


def export(path):
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        export_vertex_color="ACTIVE",
        export_all_vertex_colors=False,
        export_animation_mode="ACTIONS",
        export_optimize_animation_size=False,
        export_texcoords=False,
        export_yup=True,
    )

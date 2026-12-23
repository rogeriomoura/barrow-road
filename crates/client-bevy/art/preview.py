"""Quick contact sheets from Blender, for judging a model before the game."""

import bpy
import numpy as np
from mathutils import Vector

from clay import linear


def light(strength, energy_dir):
    lamp = bpy.data.lights.new("sun", "SUN")
    lamp.energy = strength
    lamp.angle = 0.1
    thing = bpy.data.objects.new("sun", lamp)
    thing.rotation_euler = Vector(energy_dir).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(thing)
    return thing


def sheet(path, views, size=(1600, 1000), hide=(), columns=4, tints=None):
    """`views` are (clip or None, moment 0..1, yaw degrees). Poses are rendered
    one at a time and tiled left to right."""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.5, 0.6, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.75
    scene.world = world
    extra = [light(3.0, (0.5, 0.7, -0.9))]
    camera = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    scene.collection.objects.link(camera)
    extra.append(camera)
    scene.camera = camera
    camera.data.lens = 85
    for thing in bpy.data.objects:
        if thing.type == "MESH":
            thing.hide_render = thing.name in hide
    for name, color in (tints or {}).items():
        paint = bpy.data.materials.get(name)
        if paint is None:
            continue
        nodes, links = paint.node_tree.nodes, paint.node_tree.links
        shader = next(node for node in nodes if node.type == "BSDF_PRINCIPLED")
        source = next(node for node in nodes if node.type == "VERTEX_COLOR")
        mult = nodes.new("ShaderNodeVectorMath")
        mult.operation = "MULTIPLY"
        mult.inputs[1].default_value = linear(color)
        links.new(source.outputs["Color"], mult.inputs[0])
        links.new(mult.outputs[0], shader.inputs["Base Color"])
    rig = next(thing for thing in bpy.data.objects if thing.type == "ARMATURE")
    corners = np.array([thing.matrix_world @ Vector(c) for thing in bpy.data.objects
                        if thing.type == "MESH" and not thing.hide_render for c in thing.bound_box])
    lo, hi = corners.min(axis=0), corners.max(axis=0)
    centre, reach = Vector((lo + hi) / 2), float(np.linalg.norm(hi - lo))
    rows = -(-len(views) // columns)
    cell = (size[0] // columns, size[1] // rows)
    scene.render.resolution_x, scene.render.resolution_y = cell
    tiles = []
    for index, (clip, moment, yaw) in enumerate(views):
        rig.animation_data_create()
        rig.animation_data.action = bpy.data.actions.get(clip) if clip else None
        if rig.animation_data.action:
            action = rig.animation_data.action
            if action.slots:
                rig.animation_data.action_slot = action.slots[0]
            scene.frame_set(round(action.frame_range[1] * moment))
        else:
            for bone in rig.pose.bones:
                bone.matrix_basis.identity()
        angle = np.radians(yaw)
        way = Vector((np.sin(angle), -np.cos(angle), 0.42)).normalized()
        narrow = min(1.0, cell[0] / cell[1])
        camera.location = centre + way * reach * 2.3 / narrow
        camera.rotation_euler = (centre - camera.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{path}.{index}.png"
        bpy.ops.render.render(write_still=True)
        picture = bpy.data.images.load(scene.render.filepath)
        tiles.append(np.array(picture.pixels[:]).reshape(cell[1], cell[0], 4))
        bpy.data.images.remove(picture)
    blank = np.ones_like(tiles[0])
    tiles += [blank] * (rows * columns - len(tiles))
    whole = np.concatenate([np.concatenate(tiles[r * columns : (r + 1) * columns], axis=1) for r in reversed(range(rows))])
    out = bpy.data.images.new("sheet", whole.shape[1], whole.shape[0])
    out.pixels = whole.ravel().tolist()
    out.filepath_raw, out.file_format = str(path), "PNG"
    out.save()
    for thing in extra:
        bpy.data.objects.remove(thing)

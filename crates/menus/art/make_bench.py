#!/usr/bin/env python3
"""The bench that hand work lies on where the engine draws none: the game's own oak and shaping bench, 2560 x 1440.

    python3 crates/menus/art/make_bench.py MODELS      needs bpy, pillow and numpy; about 15 minutes

MODELS holds models-3, models-4-machines and rebuilt-near-150k with the finished game files and their surfaces."""
import math
import random
import sys
import tempfile
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image, ImageEnhance

MODELS = Path(sys.argv[1])
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def find(name, kind):
    files = (MODELS / folder / f"{name}_{kind}.png" for folder in ("models-4-machines", "models-3"))
    return next((str(f) for f in files if f.exists()), None)


def surface(material, name, tint=1.0, rough=0.0, times=1.0):
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new
    shade = new("ShaderNodeBsdfPrincipled")
    link(shade.outputs[0], new("ShaderNodeOutputMaterial").inputs[0])
    if not find(name, "colour"):
        shade.inputs["Base Color"].default_value = (.1, .09, .08, 1)
        return
    where = new("ShaderNodeMapping")
    where.inputs["Scale"].default_value = (times,) * 3
    link(new("ShaderNodeUVMap").outputs[0], where.inputs[0])

    def picture(kind, space):
        one = new("ShaderNodeTexImage")
        one.image = bpy.data.images.load(find(name, kind), check_existing=True)
        one.image.colorspace_settings.name = space
        link(where.outputs[0], one.inputs[0])
        return one.outputs[0]
    tone = new("ShaderNodeHueSaturation")
    tone.inputs["Value"].default_value, tone.inputs["Saturation"].default_value = tint, .85
    link(picture("colour", "sRGB"), tone.inputs["Color"])
    link(tone.outputs[0], shade.inputs["Base Color"])
    parts = new("ShaderNodeSeparateColor")
    link(picture("orm", "Non-Color"), parts.inputs[0])
    more = new("ShaderNodeMath")
    more.operation, more.use_clamp, more.inputs[1].default_value = "ADD", True, rough
    link(parts.outputs[1], more.inputs[0])
    link(more.outputs[0], shade.inputs["Roughness"])
    link(parts.outputs[2], shade.inputs["Metallic"])
    normal = new("ShaderNodeNormalMap")
    link(picture("normal", "Non-Color"), normal.inputs["Color"])
    link(normal.outputs[0], shade.inputs["Normal"])


# The boards of the table.
random.seed(4)
table = bpy.data.materials.new("table")
surface(table, "oak_dark", .42, .2)
y = -1.2
while y < .75:
    wide = random.uniform(.24, .34)
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, y + wide / 2, -.05))
    board = bpy.context.object
    board.scale = (4.4, wide - .006, .1)
    bpy.ops.object.transform_apply(location=False, scale=True)
    edge = board.modifiers.new("edge", "BEVEL")
    edge.width, edge.segments = .006, 3
    x_, y_ = random.random(), random.random()
    for loop in board.data.loops:
        v = board.data.vertices[loop.vertex_index].co
        board.data.uv_layers[0].data[loop.index].uv = (v.y + y_, v.x + x_)
    board.data.materials.append(table)
    y += wide

# The workshop behind it, out of focus.
bpy.ops.import_scene.gltf(filepath=str(MODELS / "rebuilt-near-150k/shaping_bench.glb"))
behind = bpy.data.objects.new("behind", None)
scene.collection.objects.link(behind)
for thing in list(scene.objects):
    above, names = thing, []
    while above:
        names.append(above.name)
        above = above.parent
    thing.hide_render = any(f"lod{k}" in name for name in names for k in (1, 2, 3))
    if thing.parent is None and thing is not behind and not thing.name.startswith("Cube"):
        thing.parent = behind
behind.location, behind.rotation_euler = (.6, 5.2, -1.0), (0, 0, math.radians(62))
for material in bpy.data.materials:
    if material != table:
        surface(material, material.name)
for name, tint, place, turn in (("cobble", .6, (0, 10, -1), 0), ("stone_cut", .35, (0, 10, 0), math.pi / 2)):
    material = bpy.data.materials.new("around")
    surface(material, name, tint, times=8)
    bpy.ops.mesh.primitive_plane_add(size=40, location=place, rotation=(turn, 0, 0))
    bpy.context.object.data.materials.append(material)


def window(at, to, size, power, colour, spread=110):
    light = bpy.data.lights.new("window", "AREA")
    light.shape, light.size, light.size_y = "RECTANGLE", *size
    light.energy, light.color, light.spread = power, colour, math.radians(spread)
    thing = bpy.data.objects.new("window", light)
    thing.location = at
    thing.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(thing)


window((-1.25, 1.25, 1.45), (.08, -.02, .05), (.4, .8), 46, (1, .88, .72), 48)      # tall, at the back left
window((1.8, -.6, 1.4), (0, 0, .1), (1.5, 1), 5, (.62, .75, 1))                     # the cool sky
window((-3.5, 6, 3), (.6, 5.5, .6), (1, 2), 420, (1, .74, .46))                     # the workshop beyond
world = scene.world = bpy.data.worlds.new("world")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (.35, .42, .55, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = .035
eye = bpy.data.cameras.new("eye")
camera = scene.camera = bpy.data.objects.new("eye", eye)
scene.collection.objects.link(camera)
eye.lens, camera.location = 50, (.03, -2.0, 1.02)
camera.rotation_euler = (Vector((.03, 0, .07)) - camera.location).to_track_quat("-Z", "Y").to_euler()
eye.dof.use_dof, eye.dof.aperture_fstop = True, 2.8
eye.dof.focus_distance = (camera.location - Vector((0, -.02, .12))).length
scene.render.engine, scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = "CYCLES", 96, True, 6
scene.render.resolution_x, scene.render.resolution_y = 2560, 1440
scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
scene.view_settings.exposure = .05
with tempfile.TemporaryDirectory() as folder:
    scene.render.filepath = f"{folder}/bench.png"
    bpy.ops.render.render(write_still=True)
    image = Image.open(scene.render.filepath).convert("RGB")
# Brighter and warmer, as the window lights it.
image = ImageEnhance.Color(ImageEnhance.Brightness(image).enhance(1.12)).enhance(1.05)
image = Image.fromarray(np.clip(np.asarray(image, np.float32) * (1.02, 1.0, .95), 0, 255).astype(np.uint8))
image.save(Path(__file__).parent / "bench.webp", quality=88, method=6)

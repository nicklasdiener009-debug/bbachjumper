"""The picture of the private world in the start menu: a small wooden model of a home, lit from within, under a glass bell.

    python bell.py GAME OUT.webp [RAYS]      GAME is the folder with the finished game files (NAME.glb)

Everything in it is ours: the house is the game's own, cut in wood. Goes to crates/menus/art/private_world.webp.
"""
import math
import sys

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image

SIZE = (640, 720)
HOUSE, WIDE = "keepsake_house", 1.15


def wood(name, colour, rough=.5, rings=9.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, link = m.node_tree.nodes, m.node_tree.links
    shader = n["Principled BSDF"]
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Coat Weight"].default_value = .25
    at, grain, ramp = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeTexWave"), n.new("ShaderNodeValToRGB")
    grain.inputs["Scale"].default_value, grain.inputs["Distortion"].default_value = rings, 5.0
    grain.inputs["Detail"].default_value, grain.inputs["Detail Scale"].default_value = 3.0, 2.0
    dark, light = ramp.color_ramp.elements
    dark.color, light.color = [*(c * .55 for c in colour), 1], [*colour, 1]
    link.new(at.outputs["Object"], grain.inputs["Vector"])
    link.new(grain.outputs["Fac"], ramp.inputs["Fac"])
    link.new(ramp.outputs["Color"], shader.inputs["Base Color"])
    return m


def plain(name, colour, rough, metal=0.0, glow=0.0, through=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    s = m.node_tree.nodes["Principled BSDF"].inputs
    s["Base Color"].default_value = [*colour, 1]
    s["Roughness"].default_value, s["Metallic"].default_value = rough, metal
    s["Emission Color"].default_value, s["Emission Strength"].default_value = [*colour, 1], glow
    s["Transmission Weight"].default_value = through
    return m


def turned(name, outline, material, at=(0, 0, 0), sides=96):
    """A shape from the lathe: pairs of radius and height."""
    ring = [(math.cos(math.tau * i / sides), math.sin(math.tau * i / sides)) for i in range(sides)]
    points = [(r * x, r * y, z) for r, z in outline for x, y in ring]
    faces = [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i)
             for k in range(len(outline) - 1) for i in range(sides)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    mesh.shade_smooth()
    mesh.materials.append(material)
    thing = bpy.data.objects.new(name, mesh)
    thing.location = at
    bpy.context.collection.objects.link(thing)
    return thing


def house(game, oak, dark, lit):
    bpy.ops.import_scene.gltf(filepath=f"{game}/{HOUSE}.glb")
    come = [o for o in bpy.context.selected_objects]
    shown = [o for o in come if o.type == "MESH" and not any(w in o.name for w in ("_far", "lod1", "lod2", "lod3"))]
    print([(o.name, len(o.data.polygons)) for o in come if o.type == "MESH"])
    for o in come:
        if o.type == "MESH" and o not in shown:
            bpy.data.objects.remove(o)
    bpy.context.view_layer.update()
    corners = np.array([o.matrix_world @ Vector(c) for o in shown for c in o.bound_box])
    low, high = corners.min(0), corners.max(0)
    scale = WIDE / max(high[0] - low[0], high[1] - low[1])
    middle = Vector(((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, low[2]))
    root = bpy.data.objects.new("house", None)
    bpy.context.collection.objects.link(root)
    for o in shown:
        for slot in o.material_slots:
            name = slot.material.name if slot.material else ""
            slot.material = lit if any(w in name for w in ("glass", "coals")) else \
                dark if any(w in name for w in ("dark", "iron", "leather", "tile")) else oak
        if o.parent is None or o.parent not in shown:
            there = o.matrix_world.copy()
            o.parent = root
            o.matrix_world = there
    root.scale = (scale,) * 3
    root.location = (-middle.x * scale, -middle.y * scale, .10 - middle.z * scale)
    turn = bpy.data.objects.new("turn", None)
    bpy.context.collection.objects.link(turn)
    root.parent = turn
    turn.rotation_euler.z = math.radians(TURN)
    turn.location = (.06, .06, 0)
    print("high", (high[2] - low[2]) * scale)


TURN = 28


def light(kind, at, power, colour, size=1.0):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = power, colour
    if kind == "AREA":
        data.size = size
    else:
        data.shadow_soft_size = size
    o = bpy.data.objects.new(kind, data)
    o.visible_camera = o.visible_transmission = o.visible_glossy = kind == "AREA"
    o.location = at
    o.rotation_euler = (Vector((0, 0, .6)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


def main(game, out, rays=160):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    oak, dark = wood("oak", (.46, .25, .105)), wood("dark", (.25, .115, .05))
    green = wood("tree", (.26, .19, .07), rings=14)
    brass = plain("brass", (.78, .5, .18), .28, metal=1.0)
    lit = plain("lit", (1.0, .55, .2), .5, glow=9.0)
    glass = plain("glass", (1, 1, 1), .0, through=1.0)
    house(game, oak, dark, lit)
    turned("foot", [(0, -.17), (1.06, -.17), (1.08, -.13), (1.02, -.09), (1.02, -.05), (.98, 0), (0, 0)], dark)
    turned("rim", [(.96, 0), (.96, .035), (.93, .045), (.9, .035), (.9, 0)], brass)
    # The land it stands on, one gentle hill cut in steps as on a model.
    for n, (wide, high) in enumerate([(.86, .035), (.8, .07), (.72, .1)]):
        turned(f"land{n}", [(wide, 0), (wide, high - .006), (wide - .006, high), (0, high)], oak if n % 2 else green)
    for x, y, high in [(-.66, -.18, .44), (-.55, .3, .6), (.64, .2, .5), (.5, .5, .62), (.62, -.34, .32), (-.34, -.62, .26)]:
        turned("trunk", [(.018, .06), (.018, .2)], dark, (x, y, 0), 12)
        for k in range(3):
            r, z = high * (.3 - .07 * k), .12 + high * .27 * k
            turned("tree", [(0, z), (r, z), (r * .96, z + .015), (.0, z + high * .42)], green, (x, y, 0), 24)
    # Thin glass: an outer and an inner wall.
    def dome(r, top):
        side = [(r, .03), (r, top - r)]
        return side + [(r * math.cos(a), top - r + r * math.sin(a)) for a in np.linspace(0, math.pi / 2, 28)[1:]]
    outer, inner = dome(.925, 1.86), dome(.91, 1.845)
    turned("bell", outer + inner[::-1] + [outer[0]], glass, sides=128)
    turned("knob", [(0, 1.84), (.05, 1.85), (.035, 1.885), (.06, 1.92), (.065, 1.95), (.045, 1.985), (0, 2.0)], brass)
    light("AREA", (-2.6, -2.2, 3.4), 130, (1, .86, .7), 1.6)
    light("AREA", (2.8, 1.6, 2.4), 110, (.62, .76, 1), 1.2)
    light("POINT", (0, -.55, .5), 5, (1, .62, .28), .05)
    scene = bpy.context.scene
    world = scene.world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (.05, .045, .04, 1)
    eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    bpy.context.collection.objects.link(eye)
    eye.location, eye.data.lens = (0, -6.4, 2.5), 78
    eye.rotation_euler = (Vector((0, 0, .9)) - eye.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = eye
    r, c = scene.render, scene.cycles
    r.engine, c.device, c.samples, c.use_denoising = "CYCLES", "CPU", rays, True
    c.max_bounces, c.transparent_max_bounces, c.transmission_bounces = 12, 16, 12
    c.sample_clamp_indirect = 4
    r.film_transparent, c.film_transparent_glass = True, True
    r.resolution_x, r.resolution_y = SIZE
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGBA"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    r.filepath = out + ".png"
    bpy.ops.render.render(write_still=True)
    Image.open(out + ".png").save(out, quality=88, method=6)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], *(int(a) for a in sys.argv[3:4]))

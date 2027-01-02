"""Builds areas of a model, takes pictures of them and writes them for Unreal.

    python make.py build OUT hearth/furnace hearth/drive ...     OUT/<area>.blend and what it weighs
    python make.py look OUT PICTURE.jpg AREA... [--eye x y z --on x y z --lens 35 --size 1280 800 --grey --rays 48 --evening]
    python make.py job OUT FOLDER NAME AREA... [--error m]        one .glb with its pictures, as the Unreal project takes it

FF_SURFACES is the folder with NAME_colour.png, NAME_normal.png, NAME_orm.png and materials.json.
Each corner carries: red worn edge, green shade in corners, blue soot, alpha damp and dirt. A second set of
places holds a number for each piece (0..1), to make one plank differ from the next.
"""
import argparse
import importlib
import json
import math
import os
import shutil
import sys
import time
from pathlib import Path

import bpy
import bmesh  # only there once bpy is
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import kit  # noqa: E402
import levels  # noqa: E402

SURFACES = Path(os.environ.get("FF_SURFACES", "surfaces"))
GLOW = {"fire": ((1.0, .30, .05), 14), "hot": ((1.0, .42, .10), 22), "hot_red": ((1.0, .13, .02), 5), "heart": ((1.0, .55, .16), 9)}
GRID = .09      # flat parts longer than this get points in between, so that shade can fall off along them


# ------------------------------------------------------------------------------------------------ build

def joined(name, things):
    """All parts of one node as one mesh, in the node's own directions."""
    place = kit.nodes[name][0] if name else Matrix()
    seen = bpy.context.evaluated_depsgraph_get()
    names, whole, number = [], bmesh.new(), []
    for thing in things:
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(seen))
        size = thing.dimensions
        if max(size) > GRID * 2 and not thing.get("coarse"):      # tiles and straw say so themselves
            fine = bmesh.new()
            fine.from_mesh(mesh)
            low = [min(v.co[i] for v in fine.verts) for i in range(3)]
            high = [max(v.co[i] for v in fine.verts) for i in range(3)]
            for i in range(3):
                steps = int((high[i] - low[i]) / GRID)
                if steps > 1:
                    way = Vector([float(j == i) for j in range(3)])
                    for s in range(1, steps):
                        bmesh.ops.bisect_plane(fine, geom=fine.verts[:] + fine.edges[:] + fine.faces[:], dist=2e-4, plane_no=way,
                                               plane_co=way * (low[i] + (high[i] - low[i]) * s / steps))
            fine.to_mesh(mesh)
            fine.free()
        surface = thing.name.split(".")[0]
        if surface not in names:
            names.append(surface)
        turn = place.inverted() @ thing.matrix_world
        mesh.transform(turn)
        if turn.determinant() < 0:
            mesh.flip_normals()
        mesh.polygons.foreach_set("material_index", [names.index(surface)] * len(mesh.polygons))
        before = len(whole.faces)
        whole.from_mesh(mesh)
        number.append((len(whole.faces) - before, kit.dice().random()))
        bpy.data.meshes.remove(mesh)
    mesh = bpy.data.meshes.new(name or "still")
    whole.to_mesh(mesh)
    whole.free()
    for surface in names:
        mesh.materials.append(bpy.data.materials[surface])
    pieces = mesh.uv_layers.new(name="piece")
    faces = np.repeat([p for _, p in number], [n for n, _ in number])
    corners = np.empty(len(mesh.polygons), "i4")
    mesh.polygons.foreach_get("loop_total", corners)
    each = np.repeat(faces, corners)
    pieces.data.foreach_set("uv", np.stack([each, np.zeros_like(each)], -1).astype("f4").ravel())
    mesh.uv_layers.active = mesh.uv_layers["UVMap"]
    thing = bpy.data.objects.new(name or "still", mesh)
    bpy.context.scene.collection.objects.link(thing)
    thing.matrix_world = place
    even(thing)
    return thing


def convex(mesh):
    """How sharply the surface turns outwards at each point, 0..1: only the round edges of parts."""
    count = len(mesh.edges)
    ends = np.empty(count * 2, "i4")
    mesh.edges.foreach_get("vertices", ends)
    ends = ends.reshape(-1, 2)
    edge_of = np.empty(len(mesh.loops), "i4")
    mesh.loops.foreach_get("edge_index", edge_of)
    totals = np.empty(len(mesh.polygons), "i4")
    mesh.polygons.foreach_get("loop_total", totals)
    face_of = np.repeat(np.arange(len(totals)), totals)
    normal, middle = np.empty(len(totals) * 3, "f4"), np.empty(len(totals) * 3, "f4")
    mesh.polygons.foreach_get("normal", normal)
    mesh.polygons.foreach_get("center", middle)
    normal, middle = normal.reshape(-1, 3), middle.reshape(-1, 3)
    order = np.argsort(edge_of, kind="stable")
    e, f = edge_of[order], face_of[order]
    pair = np.nonzero(e[1:] == e[:-1])[0]
    a, b, edge = f[pair], f[pair + 1], e[pair]
    turn = np.degrees(np.arccos(np.clip((normal[a] * normal[b]).sum(-1), -1, 1)))
    out = ((middle[b] - middle[a]) * normal[a]).sum(-1) < 0
    sharp = np.where(out, np.clip((turn - 26) / 16, 0, 1), 0)
    at = np.zeros(len(mesh.vertices))
    for side in (0, 1):
        np.maximum.at(at, ends[edge, side], sharp)
    return at


def narrow(mesh):
    """For each corner 1 if its face is a narrow one, as along a round edge, down to .12 on a broad one. Without this the
    wear of an edge would run on into the middle of a plank."""
    totals, area = np.empty(len(mesh.polygons), "i4"), np.empty(len(mesh.polygons), "f4")
    mesh.polygons.foreach_get("loop_total", totals)
    mesh.polygons.foreach_get("area", area)
    ends, edge_of = np.empty(len(mesh.edges) * 2, "i4"), np.empty(len(mesh.loops), "i4")
    mesh.edges.foreach_get("vertices", ends)
    mesh.loops.foreach_get("edge_index", edge_of)
    points = np.empty(len(mesh.vertices) * 3, "f4")
    mesh.vertices.foreach_get("co", points)
    points, ends = points.reshape(-1, 3), ends.reshape(-1, 2)
    long = np.linalg.norm(points[ends[:, 0]] - points[ends[:, 1]], axis=1)[edge_of]
    face = np.repeat(np.arange(len(totals)), totals)
    longest = np.zeros(len(totals))
    np.maximum.at(longest, face, long)
    wide = area / np.maximum(longest, 1e-9)
    return (1 - .88 * np.clip((wide - .006) / .016, 0, 1))[face].astype("f4")


def noise(p, size, seed=0):
    """Smooth noise in space, 0..1."""
    q = p / size + seed * 17.3
    i = np.floor(q).astype("i8")
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for c in range(8):
        o = np.array([c & 1, c >> 1 & 1, c >> 2 & 1])
        h = i + o
        n = (h[:, 0] * 374761393 + h[:, 1] * 668265263 + h[:, 2] * 2147483647) & 0xffffffff
        n = (n ^ (n >> 13)) * 1274126177 & 0xffffffff
        out = out + ((n ^ (n >> 16)) & 0xffff) / 65535 * np.prod(np.where(o, f, 1 - f), -1)
    return out


def shaded(things, states):
    """How open each corner lies, 0 shut to 1 open, seen by all things that are there at the same time. states: for each
    thing the words of `state`, none for what is always there; that one is seen as nothing else but its first state."""
    scene = bpy.context.scene
    scene.render.engine, scene.cycles.device, scene.cycles.samples = "CYCLES", "CPU", 24
    scene.world = scene.world or bpy.data.worlds.new("w")
    scene.world.light_settings.distance = .35
    scene.render.bake.target = "VERTEX_COLORS"
    out = {}
    first = next((does["states"].split()[0] for _, does in kit.nodes.values() if "states" in does), None)
    for thing, own in zip(things, states):
        for other, words in zip(things, states):
            other.hide_render = bool(words) and not set(words) & set(own or [first])
        thing.hide_render = False
        colours = thing.data.color_attributes.new("open", "FLOAT_COLOR", "CORNER")
        thing.data.color_attributes.active_color = colours
        for other in bpy.context.scene.objects:
            other.select_set(other is thing)
        bpy.context.view_layer.objects.active = thing
        bpy.ops.object.bake(type="AO")
        got = np.empty(len(colours.data) * 4, "f4")
        colours.data.foreach_get("color", got)
        out[thing] = got.reshape(-1, 4)[:, 0]
        thing.data.color_attributes.remove(colours)
    for thing in things:
        thing.hide_render = False
    return out


def masks(things, states, soot, ground=True):
    """Writes the four masks. soot: [(point, reach, strength)] in the model's directions. ground: z 0 is damp earth."""
    light = shaded(things, states)
    for thing in things:
        mesh = thing.data
        points = np.empty(len(mesh.vertices) * 3, "f4")
        mesh.vertices.foreach_get("co", points)
        turn = np.array(thing.matrix_world)
        points = points.reshape(-1, 3) @ turn[:3, :3].T + turn[:3, 3]
        corner = np.empty(len(mesh.loops), "i4")
        mesh.loops.foreach_get("vertex_index", corner)
        broken = noise(points, .05) * .6 + noise(points, .21, 1) * .4
        worn = convex(mesh) * np.clip((broken - .28) * 2.6, .12, 1)
        shut = np.zeros(len(points))
        np.add.at(shut, corner, 1 - light[thing])
        shut /= np.maximum(np.bincount(corner, minlength=len(points)), 1)
        black = np.zeros(len(points))
        for place, reach, strength in soot:
            far = np.linalg.norm(points - np.array(place), axis=-1) / reach
            black = np.maximum(black, np.clip(1 - far, 0, 1) ** .7 * strength * np.clip(.45 + noise(points, .33, 3) * 1.1, 0, 1))
        damp = ground * np.clip(1 - points[:, 2] / .7, 0, 1) * np.clip(noise(points, .4, 5) * 1.5 - .1, 0, 1)
        dirt = np.clip(damp * .8 + np.clip(shut - .45, 0, 1) * noise(points, .12, 7) * 1.2, 0, 1)
        out = np.stack([worn, np.clip(shut, 0, 1), black, dirt], -1)[corner].astype("f4")
        out[:, 0] *= narrow(mesh)
        wear = mesh.color_attributes.new("masks", "FLOAT_COLOR", "CORNER")
        wear.data.foreach_set("color", out.ravel())
        mesh.color_attributes.active_color = wear


def build(out, area):
    start = time.time()
    kit.clear(sum(map(ord, area)))
    module = importlib.import_module(area.replace("/", "."))
    module.make()
    bpy.context.view_layer.update()
    groups = {}
    for thing, name in kit.parts:
        groups.setdefault(name, []).append(thing)
    things = [joined(name, group) for name, group in groups.items()]
    for thing in list(bpy.data.objects):
        if thing not in things:
            bpy.data.objects.remove(thing)
    states = [str(kit.nodes[name][1].get("state", "")).split() if name else [] for name in groups]
    masks(things, states, getattr(module, "SOOT", []), getattr(module, "GROUND", True))
    for name, (place, does) in kit.nodes.items():
        thing = bpy.data.objects.get(name)
        if thing:
            for key, value in does.items():
                thing[key] = value
    for name, place, extras in kit.marks:
        empty = bpy.data.objects.new(name, None)
        bpy.context.scene.collection.objects.link(empty)
        empty.location = place
        for key, value in extras.items():
            empty[key] = value
    file = out / (area.replace("/", "-") + ".blend")
    file.parent.mkdir(parents=True, exist_ok=True)
    weight = {t.name: sum(len(p.vertices) - 2 for p in t.data.polygons) for t in things}
    bpy.ops.wm.save_as_mainfile(filepath=str(file), compress=True)
    low = [min((t.matrix_world @ Vector(c))[i] for t in things for c in t.bound_box) for i in range(3)]
    high = [max((t.matrix_world @ Vector(c))[i] for t in things for c in t.bound_box) for i in range(3)]
    print(f"{area}: {len(kit.parts)} parts, {sum(weight.values())} triangles {weight}, from {[round(v, 2) for v in low]} to {[round(v, 2) for v in high]}, {time.time() - start:.0f} s")


def even(thing):
    """Large flat faces stay flat, small round edges take up the turn."""
    thing.data.shade_smooth()
    thing.data.set_sharp_from_angle(angle=math.radians(48))
    weigh = thing.modifiers.new("even", "WEIGHTED_NORMAL")
    weigh.mode, weigh.weight, weigh.keep_sharp = "FACE_AREA", 100, True
    with bpy.context.temp_override(object=thing, active_object=thing, selected_objects=[thing]):
        bpy.ops.object.modifier_apply(modifier="even")


def light(things, error, smallest):
    """The same things with fewer triangles, see levels.py."""
    out = []
    for thing in things:
        if thing.type != "MESH":
            out.append(thing)
            continue
        new = levels.lighter(thing, error, smallest=smallest, keep=GLOW)
        name = thing.name
        bpy.data.objects.remove(thing)
        if new:
            bpy.context.scene.collection.objects.link(new)
            new.name = name
            even(new)
            out.append(new)
    print("lighter:", sum(len(t.data.polygons) for t in out if t.type == "MESH"), "triangles")
    return out


def fetch(out, areas):
    """An empty scene with these areas in it."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    found = []
    for area in areas:
        with bpy.data.libraries.load(str(out / (area.replace("/", "-") + ".blend"))) as (source, into):
            into.objects = source.objects
        for thing in into.objects:
            bpy.context.scene.collection.objects.link(thing)
            found.append(thing)
    bpy.context.view_layer.update()
    return found


# ------------------------------------------------------------------------------------------------ look

def picture(name, end):
    image = bpy.data.images.load(str(SURFACES / f"{name}_{end}.png"), check_existing=True)
    image.colorspace_settings.name = "sRGB" if end == "colour" else "Non-Color"
    return image


def surface(material, name, metres):
    """The same mixing as in Unreal: scan, piece, wear, shade, soot, damp."""
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()

    def node(kind, *inputs, **sets):
        new = tree.nodes.new("ShaderNode" + kind)
        for key, value in sets.items():
            setattr(new, key, value)
        for slot, value in enumerate(inputs):
            if value is None:
                continue
            if hasattr(value, "is_output"):
                tree.links.new(value, new.inputs[slot])
            else:
                new.inputs[slot].default_value = value
        return new

    def sum_(kind, a, b=0.0, tight=False):
        return node("Math", a, b, operation=kind, use_clamp=tight).outputs[0]

    def mix(share, a, b, kind="MIX"):
        new = tree.nodes.new("ShaderNodeMix")
        new.data_type, new.blend_type = "RGBA", kind
        for slot, value in ((0, share), (6, a), (7, b)):
            if hasattr(value, "is_output"):
                tree.links.new(value, new.inputs[slot])
            else:
                new.inputs[slot].default_value = value
        return new.outputs[2]

    bsdf = node("BsdfPrincipled")
    tree.links.new(bsdf.outputs[0], node("OutputMaterial").inputs[0])
    if name == "liquid":                # the game gives it its colour and lets it run: dark where it lies, bright where it falls
        up = sum_("ABSOLUTE", node("SeparateXYZ", node("NewGeometry").outputs["Normal"]).outputs[2])
        tree.links.new(mix(sum_("MULTIPLY", sum_("SUBTRACT", up, .35), 2.2, True), (.48, .62, .66, 1), (.05, .13, .17, 1)), bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = .12
        return
    if name.startswith("tint_"):        # concept models only: a plain colour, "tint_8a2b20"
        colour = [(int(name[i:i + 2], 16) / 255) ** 2.2 for i in (5, 7, 9)]
        bsdf.inputs["Base Color"].default_value, bsdf.inputs["Roughness"].default_value = (*colour, 1), .6
        return
    if name in GLOW:
        colour, power = GLOW[name]
        bsdf.inputs["Emission Color"].default_value = (*colour, 1)
        bsdf.inputs["Emission Strength"].default_value = power
        glowing = SURFACES / f"{MELT[name][0]}_glow.png"
        if glowing.exists():
            scan = node("TexImage", node("Mapping", node("UVMap", uv_map="UVMap").outputs[0], None, None, (2, 2, 2)).outputs[0], image=picture(MELT[name][0], "glow"))
            scan.image.colorspace_settings.name = "sRGB"
            tree.links.new(scan.outputs[0], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = MELT[name][1] * .35
        bsdf.inputs["Base Color"].default_value = (.02, .01, .01, 1)
        return
    scaled = node("Mapping", node("UVMap", uv_map="UVMap").outputs[0], vector_type="POINT")
    scaled.inputs["Scale"].default_value = (1 / metres, 1 / metres, 1)
    scan, normal, orm = (node("TexImage", scaled.outputs[0], image=picture(name, end)) for end in ("colour", "normal", "orm"))
    three = node("SeparateColor", orm.outputs[0])
    masks_ = node("Attribute", attribute_name="masks")
    mask = node("SeparateColor", masks_.outputs["Color"])
    damp = masks_.outputs["Alpha"]
    piece = node("SeparateXYZ", node("UVMap", uv_map="piece").outputs[0]).outputs[0]
    metal = name in ("iron_forged", "iron_cast", "steel", "bronze", "brass", "copper", "copper_old")
    differs = sum_("ADD", 1 - (.10 if metal else .19), sum_("MULTIPLY", piece, .20 if metal else .38))
    colour = node("HueSaturation", None, None, differs, None, scan.outputs[0]).outputs[0]
    bright = {"iron_forged": (.36, .35, .34, 1), "iron_cast": (.30, .30, .30, 1), "steel": (.62, .61, .60, 1), "bronze": (.86, .56, .25, 1), "brass": (.90, .68, .30, 1), "copper": (.90, .48, .30, 1), "copper_old": (.78, .40, .24, 1)}
    pale = bright.get(name) or mix(1.0, colour, (1.7, 1.65, 1.6, 1), "MULTIPLY")
    colour = mix(sum_("MULTIPLY", mask.outputs[0], .8), colour, pale)
    colour = mix(sum_("MULTIPLY", sum_("POWER", mask.outputs[1], 1.5), .75), colour, mix(1.0, colour, (.16, .13, .11, 1), "MULTIPLY"))
    colour = mix(sum_("MULTIPLY", damp, .55), colour, (.045, .036, .026, 1))
    colour = mix(sum_("MULTIPLY", mask.outputs[2], .88), colour, (.014, .012, .011, 1))
    rough = sum_("ADD", three.outputs[1], sum_("MULTIPLY", mask.outputs[0], -.18))
    rough = sum_("ADD", rough, sum_("MULTIPLY", sum_("MAXIMUM", mask.outputs[2], damp), .35), True)
    tree.links.new(colour, bsdf.inputs["Base Color"])
    tree.links.new(rough, bsdf.inputs["Roughness"])
    tree.links.new(sum_("MULTIPLY", three.outputs[2], sum_("SUBTRACT", 1.0, sum_("MULTIPLY", sum_("MAXIMUM", mask.outputs[2], damp), .7))), bsdf.inputs["Metallic"])
    tree.links.new(node("NormalMap", None, normal.outputs[0]).outputs[0], bsdf.inputs["Normal"])


def look(out, target, areas, eye, on, lens, size, grey, rays, evening, error, smallest, film=None):
    """film: (first, last, turns of the drive shaft for a picture), then `target` is a folder."""
    things = fetch(out, areas)
    if film:
        import moves
        running = moves.Moves(areas[0].split("/")[0], things)
    if error:
        things = light(things, error, smallest)
    known = json.loads((SURFACES / "materials.json").read_text("utf-8"))
    for material in bpy.data.materials:
        name = material.name.split(".")[0]
        if name in GLOW or not grey:
            surface(material, name, known.get(name, {}).get("metres", 1.0))
        else:
            material.use_nodes = True
            material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.34, .33, .32, 1)
            material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .55
    solid = [t for t in things if t.type == "MESH"]
    corners = [t.matrix_world @ Vector(c) for t in solid for c in t.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    middle, far = (low + high) / 2, max((high - low).length, .5)
    on = Vector(on) if on else middle
    eye = Vector(eye) if eye else middle + Vector((-.62, -.9, .32)) * far * 1.15
    scene = bpy.context.scene
    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-60, -60, 0), (60, -60, 0), (60, 60, 0), (-60, 60, 0)], [], [(0, 1, 2, 3)])
    plain = bpy.data.materials.new("ground")
    plain.use_nodes = True
    plain.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.10, .095, .09, 1)
    plain.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .9
    ground.materials.append(plain)
    floor = bpy.data.objects.new("ground", ground)
    floor.location.z = min(low.z, 0) - .001
    scene.collection.objects.link(floor)
    camera = bpy.data.cameras.new("eye")
    camera.lens, camera.clip_start = lens, .02
    holder = bpy.data.objects.new("eye", camera)
    holder.location, holder.rotation_euler = eye, (on - eye).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(holder)
    scene.camera = holder

    def lamp(kind, power, colour, turn=None, place=None, wide=.02):
        light = bpy.data.lights.new("lamp", kind)
        light.energy, light.color = power, colour
        if kind == "SUN":
            light.angle = wide
        else:
            light.shadow_soft_size = wide
        thing = bpy.data.objects.new("lamp", light)
        scene.collection.objects.link(thing)
        if turn:
            thing.rotation_euler = [math.radians(a) for a in turn]
        if place:
            thing.location = place
    lamp("SUN", 1.2 if evening else 3.6, (1, .72, .5) if evening else (1, .92, .82), (52, 0, -38), wide=.03)
    for thing in things:
        if thing.type == "EMPTY" and thing.name.startswith(("fire", "light")):
            lamp("POINT", 90 if thing.name.startswith("fire") else 25, (1, .45, .16), place=thing.matrix_world.translation, wide=.08)
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    scene.world = world
    # A soft sky, light above and dark below, so that metal has something to mirror.
    tree = world.node_tree
    run, step = tree.nodes.new("ShaderNodeValToRGB"), tree.nodes.new("ShaderNodeSeparateXYZ")
    half = tree.nodes.new("ShaderNodeMath")
    half.operation, half.inputs[1].default_value, half.inputs[2].default_value = "MULTIPLY_ADD", .5, .5
    tree.links.new(tree.nodes.new("ShaderNodeTexCoord").outputs["Generated"], step.inputs[0])
    tree.links.new(step.outputs[2], half.inputs[0])
    tree.links.new(half.outputs[0], run.inputs[0])
    points = run.color_ramp.elements
    points[0].position, points[0].color = .40, (.05, .045, .04, 1)
    points[1].position, points[1].color = .85, ((.10, .14, .24, 1) if evening else (.34, .45, .62, 1))
    edge = points.new(.50)
    edge.color = (.55, .34, .22, 1) if evening else (.80, .78, .74, 1)
    tree.links.new(run.outputs[0], tree.nodes["Background"].inputs[0])
    tree.nodes["Background"].inputs[1].default_value = .55 if evening else .8
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = rays, True, 5
    scene.cycles.use_adaptive_sampling, scene.cycles.adaptive_threshold, scene.cycles.sample_clamp_indirect = True, .04, 5
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.render.image_settings.file_format, scene.render.image_settings.quality = "JPEG", 92
    if film:
        scene.render.use_persistent_data = True         # what stands still is prepared only once
        for number in range(film[0], film[1]):
            running.show(number * film[2])
            scene.render.filepath = str(Path(target).resolve() / f"{number:04}.jpg")
            bpy.ops.render.render(write_still=True)
        return
    scene.render.filepath = str(Path(target).resolve())
    bpy.ops.render.render(write_still=True)


# ------------------------------------------------------------------------------------------------ Unreal

# Our glowing surfaces and what the Unreal set calls them, with how strongly they shine there.
MELT = {"hot": ("melt", 14), "hot_red": ("melt4", 3), "fire": ("coals", 5), "heart": ("melt3", 4.5)}


def job(out, folder, name, areas, error, smallest):
    """folder/name.glb as the Unreal project takes it. Colours of the corners: red worn edge, green how open the
    place lies, blue soot, alpha the number of the piece; Unreal makes damp itself, from the height."""
    things = fetch(out, areas)
    if error:
        things = light(things, error, smallest)
    folder.mkdir(parents=True, exist_ok=True)
    known, used = json.loads((SURFACES / "materials.json").read_text("utf-8")), set()
    one = {}
    for thing in things:
        if thing.type != "MESH":
            continue
        mesh = thing.data
        names = [m.name.split(".")[0] for m in mesh.materials]
        used |= set(names)
        for slot, surface_ in enumerate(names):
            final = MELT.get(surface_, (surface_,))[0]
            if final not in one:
                one[final] = bpy.data.materials.new("unreal " + final)
                one[final].use_nodes = True
            mesh.materials[slot] = one[final]
        metres = np.array([known.get(n, {}).get("metres", .5) for n in names])
        of, totals = np.empty(len(mesh.polygons), "i4"), np.empty(len(mesh.polygons), "i4")
        mesh.polygons.foreach_get("material_index", of)
        mesh.polygons.foreach_get("loop_total", totals)
        layer = mesh.uv_layers["UVMap"]
        places, piece, worn = np.empty(len(mesh.loops) * 2, "f4"), np.empty(len(mesh.loops) * 2, "f4"), np.empty(len(mesh.loops) * 4, "f4")
        layer.data.foreach_get("uv", places)
        layer.data.foreach_set("uv", (places.reshape(-1, 2) / np.repeat(metres[of], totals)[:, None]).astype("f4").ravel())
        mesh.color_attributes["masks"].data.foreach_get("color", worn)
        mesh.uv_layers["piece"].data.foreach_get("uv", piece)
        worn = worn.reshape(-1, 4)
        worn[:, 1], worn[:, 3] = 1 - worn[:, 1], piece[::2]
        mesh.color_attributes["masks"].data.foreach_set("color", worn.ravel())
        mesh.uv_layers.remove(mesh.uv_layers["piece"])
    for material in list(bpy.data.materials):
        if not material.name.startswith("unreal "):
            bpy.data.materials.remove(material)
    for final, material in one.items():
        material.name = final
    bpy.ops.export_scene.gltf(filepath=str(folder / f"{name}.glb"), export_format="GLB", export_yup=True, export_extras=True, export_tangents=True,
                              export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True, export_animations=False)
    for surface_ in one:
        for end in () if surface_ == "liquid" else ("colour", "normal", "orm") + (("glow",) if (SURFACES / f"{surface_}_glow.png").exists() else ()):
            shutil.copyfile(SURFACES / f"{surface_}_{end}.png", folder / f"{surface_}_{end}.png")
    print(name, "uses", sorted(used))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("what", choices=("build", "look", "job"))
    ask.add_argument("out", type=Path)
    ask.add_argument("names", nargs="+")
    ask.add_argument("--eye", type=float, nargs=3)
    ask.add_argument("--on", type=float, nargs=3)
    ask.add_argument("--lens", type=float, default=35)
    ask.add_argument("--size", type=int, nargs=2, default=(1280, 800))
    ask.add_argument("--rays", type=int, default=48)
    ask.add_argument("--error", type=float, default=0, help="metres a surface may move to save triangles")
    ask.add_argument("--smallest", type=float, default=0, help="leave out parts smaller than this")
    ask.add_argument("--film", type=float, nargs=3, metavar=("FIRST", "LAST", "TURNS"), help="pictures FIRST to LAST - 1 with so many turns of the drive shaft from one to the next")
    for flag in ("--grey", "--evening"):
        ask.add_argument(flag, action="store_true")
    a = ask.parse_args()
    if a.what == "build":
        for area in a.names:
            build(a.out, area)
    elif a.what == "look":
        look(a.out, a.names[0], a.names[1:], a.eye, a.on, a.lens, a.size, a.grey, a.rays, a.evening, a.error, a.smallest,
             a.film and (int(a.film[0]), int(a.film[1]), a.film[2]))
    else:
        job(a.out, Path(a.names[0]), a.names[1], a.names[2:], a.error, a.smallest)


if __name__ == "__main__":
    main()

"""What a good is put together from, for the making of it in the menus: a picture as large as the one of
`menu_pictures.py --large`, from the same side. Its red says which piece lies there (0: nothing, then from the first that
is put on to the last), its green the edges of the thing, which are drawn as thin lines until it is made.

    python menu_parts.py OUT ID...            such as item.barrel or machine.kiln
    python menu_parts.py OUT --all-goods      everything that has a large picture; goes on where it stopped
    python menu_parts.py OUT --part 0 4 ...   only every fourth of them, for several at once

FF_MENU, and FF_GAME for buildings, as for menu_pictures.py. Put what comes out into crates/menus/art/parts.
"""
import importlib
import math
import os
import sys
from pathlib import Path

import bpy
import bmesh
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

import menu_pictures as pictures
from menu_pictures import FIRST_WAY, FRONT_WAY, LARGE, WAY, kit

MOST = 24           # pieces; smaller ones go along with their neighbour


def joined():
    """All meshes of the scene as one, in the place where they stand."""
    deps = bpy.context.evaluated_depsgraph_get()
    whole = bmesh.new()
    for thing in [t for t in bpy.context.scene.objects if t.type in ("MESH", "CURVE") and not t.hide_render]:
        ready = thing.evaluated_get(deps)
        mesh = ready.to_mesh()
        copy = mesh.copy()
        copy.transform(thing.matrix_world)
        whole.from_mesh(copy)
        ready.to_mesh_clear()
    mesh = bpy.data.meshes.new("whole")
    whole.to_mesh(mesh)
    whole.free()
    return mesh


def loose(mesh):
    """For each vertex the number of the loose piece it belongs to."""
    to = np.arange(len(mesh.vertices))
    edges = np.empty(len(mesh.edges) * 2, "i4")
    mesh.edges.foreach_get("vertices", edges)
    edges = edges.reshape(-1, 2)
    while True:
        low = np.minimum(to[edges[:, 0]], to[edges[:, 1]])
        new = to.copy()
        np.minimum.at(new, edges[:, 0], low)
        np.minimum.at(new, edges[:, 1], low)
        new = new[new]
        if (new == to).all():
            return np.unique(to, return_inverse=True)[1]
        to = new


def grouped(mesh, back):
    """Each vertex's piece, 1 for the first that is put on: from the ground up, the inner ones before the outer."""
    points = np.empty(len(mesh.vertices) * 3, "f4")
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    part = loose(mesh)
    count = part.max() + 1
    seen = (np.array(back.to_matrix()) @ points.T).T[:, :2]
    low, high = np.full((count, 2), 1e9), np.full((count, 2), -1e9)
    np.minimum.at(low, part, seen)
    np.maximum.at(high, part, seen)
    size = (high - low).prod(axis=1) + 1e-9
    middle = np.stack([np.bincount(part, points[:, i], count) for i in range(3)], 1) / np.bincount(part, minlength=count)[:, None]
    # The largest pieces are the seeds, and each smaller one joins the seed whose box it lies in or nearest to.
    seeds = np.argsort(-size)[:MOST]
    if count > MOST:
        # Of many equal small ones, some that lie far from each other.
        big = [int(seeds[0])]
        far = np.linalg.norm(middle - middle[big[0]], axis=1)
        while len(big) < MOST:
            next_ = int(np.argmax(far * np.sqrt(size)))
            big.append(next_)
            far = np.minimum(far, np.linalg.norm(middle - middle[next_], axis=1))
        seeds = np.array(big)
    away = np.linalg.norm(middle[:, None] - middle[seeds][None], axis=2)
    home = np.argmin(away, axis=1)
    home[seeds] = np.arange(len(seeds))
    whole = (points.min(axis=0) + points.max(axis=0)) / 2
    of = middle[seeds]
    span = np.ptp(points, axis=0).max() + 1e-9
    order = np.argsort((of[:, 2] - whole[2]) / span + .8 * np.linalg.norm(of[:, :2] - whole[:2], axis=1) / span)
    place = np.empty(len(seeds), "i4")
    place[order] = np.arange(1, len(seeds) + 1)
    return place[home[part]]


def lines(ids, normal, depth):
    """Where one piece ends, where the surface breaks and where one stands before another."""
    def steps(field, axis):
        return np.abs(np.diff(field, axis=axis, append=np.take(field, [-1], axis=axis)))
    edge = np.zeros(ids.shape, "f4")
    solid = ids > 0
    span = np.ptp(depth[solid]) + 1e-9
    for axis in (0, 1):
        other = steps(ids.astype("f4"), axis) > 0
        bend = 1 - (normal * np.roll(normal, -1, axis=axis)).sum(axis=2)
        both = solid & np.roll(solid, -1, axis=axis)
        # A second difference: a slope alone is no edge.
        jump = np.abs(np.roll(depth, -1, axis=axis) + np.roll(depth, 1, axis=axis) - 2 * depth) / span
        edge = np.maximum(edge, np.where(other, 1, np.where(both, np.clip((bend - .12) / .3, 0, .8) + np.clip((jump - .012) / .03, 0, 1), 0)))
    # Soft, so that a thin line doesn't break into steps when it is shown smaller.
    soft = sum(np.roll(edge, (y, x), (0, 1)) * w for y, x, w in ((0, 0, .5), (1, 0, .2), (-1, 0, .2), (0, 1, .2), (0, -1, .2)))
    return np.clip(soft, 0, 1)


def lines_of_a_building(solid, normal, depth):
    """A building has a thousand bricks and shingles. Its outline is clear, large folds are there, and where there is much
    it all steps back, so that one still knows it when it is as small as a thumb."""
    half = LARGE // 2
    share = solid.reshape(half, 2, half, 2).sum((1, 3)).astype("f4")

    def halved(field):
        field = field.reshape(LARGE, LARGE, -1) * solid[..., None]
        return field.reshape(half, 2, half, 2, -1).sum((1, 3)) / np.maximum(share, 1)[..., None]

    def smooth(field, times):
        for _ in range(times):
            some, of = field * there[..., None], there.astype("f4")
            field, of = some.copy(), of.copy()
            for axis in (0, 1):
                for way in (-1, 1):
                    field += np.roll(some, way, axis)
                    of += np.roll(there, way, axis)
            field /= np.maximum(of, 1)[..., None]
        return field
    there = share > 2
    normal, depth = smooth(halved(normal), 6), smooth(halved(depth), 2)[..., 0]
    normal /= np.linalg.norm(normal, axis=2, keepdims=True) + 1e-6
    span = np.ptp(depth[there]) + 1e-9
    edge, rim = np.zeros(there.shape, "f4"), ~there
    for axis in (0, 1):
        beside = [np.roll(there, way, axis) for way in (-1, 1, -4)]
        bend = 1 - (normal * np.roll(normal, -4, axis)).sum(axis=2)
        jump = np.abs(np.roll(depth, -2, axis) + np.roll(depth, 2, axis) - 2 * depth) / span
        inside = np.clip((bend - .22) / .35, 0, .6) + np.clip((jump - .02) / .04, 0, .9)
        edge = np.maximum(edge, np.where(there != beside[0], 1, np.where(there & beside[0] & beside[1] & beside[2], inside, 0)))
        rim |= ~beside[0] | ~beside[1]
    edge = np.clip(edge, 0, 1)
    much = edge
    for axis in (0, 1):
        much = sum(np.roll(much, way, axis) for way in range(-8, 9)) / 17
    edge = np.where(rim, edge, edge * np.clip(1.3 - 2.4 * much, .16, 1))
    soft = sum(np.roll(edge, (y, x), (0, 1)) * w for y, x, w in ((0, 0, .55), (1, 0, .17), (-1, 0, .17), (0, 1, .17), (0, -1, .17)))
    return np.clip(soft, 0, 1).repeat(2, 0).repeat(2, 1)


def render(target, front, turn, way, frame=None):
    """frame: the corners (low, high) of what the picture shows, seen from the eye; else all that stands there."""
    scene = bpy.context.scene
    if turn:
        round_ = Matrix.Rotation(math.radians(turn), 4, FRONT_WAY if front else WAY)
        for thing in [t for t in scene.objects if t.parent is None]:
            thing.matrix_world = round_ @ thing.matrix_world
    bpy.context.view_layer.update()
    look = (-way).to_track_quat("-Z", "Y")
    back = look.inverted()
    mesh = joined()
    if not len(mesh.polygons):
        raise ValueError("nothing was built")
    for thing in list(scene.objects):
        bpy.data.objects.remove(thing)
    part = grouped(mesh, back)
    points = np.empty(len(mesh.vertices) * 3, "f4")
    mesh.vertices.foreach_get("co", points)
    seen = (np.array(back.to_matrix()) @ points.reshape(-1, 3).T).T
    low, high = frame or (seen.min(axis=0), seen.max(axis=0))
    wide = max(high[0] - low[0], high[1] - low[1])
    # Its number and how far it is away, as light.
    layer = mesh.attributes.new("told", "FLOAT_COLOR", "POINT")
    told = np.stack([part / 255, (seen[:, 2] - low[2]) / (high[2] - low[2] + 1e-9), np.zeros(len(part)), np.ones(len(part))], 1)
    layer.data.foreach_set("color", told.astype("f4").ravel())
    material = bpy.data.materials.new("told")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    end, light, told_, normal, packed = (tree.nodes.new(f"ShaderNode{n}") for n in ("OutputMaterial", "Emission", "Attribute", "NewGeometry", "VectorMath"))
    told_.attribute_name = "told"
    packed.operation, packed.inputs[1].default_value, packed.inputs[2].default_value = "MULTIPLY_ADD", (.5,) * 3, (.5,) * 3
    tree.links.new(normal.outputs["Normal"], packed.inputs[0])
    tree.links.new(light.outputs[0], end.inputs[0])
    mesh.materials.clear()
    mesh.materials.append(material)
    mesh.polygons.foreach_set("material_index", np.zeros(len(mesh.polygons), "i4"))
    scene.collection.objects.link(bpy.data.objects.new("whole", mesh))
    camera = bpy.data.cameras.new("eye")
    camera.type, camera.ortho_scale, camera.clip_start, camera.clip_end = "ORTHO", wide * 1.05, wide * .001, wide * 40 + 100
    holder = bpy.data.objects.new("eye", camera)
    holder.location = look @ Vector(((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, high[2] + wide))
    holder.rotation_euler = look.to_euler()
    scene.collection.objects.link(holder)
    scene.camera = holder
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = 1, False, 0
    scene.cycles.pixel_filter_type = "BOX"
    scene.cycles.filter_width = .01
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = LARGE
    scene.render.threads_mode, scene.render.threads = "FIXED", 1
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth, scene.render.image_settings.color_mode = "32", "RGBA"
    file = target.with_suffix(".exr")
    scene.render.filepath = str(file)
    fields = []
    for source in (told_.outputs["Color"], packed.outputs[0]):
        tree.links.new(source, light.inputs["Color"])
        bpy.ops.render.render(write_still=True)
        made = bpy.data.images.load(str(file))
        values = np.empty(LARGE * LARGE * 4, "f4")
        made.pixels.foreach_get(values)
        bpy.data.images.remove(made)
        fields.append(values.reshape(LARGE, LARGE, 4)[::-1])
    file.unlink()
    return fields[0], fields[1][..., :3] * 2 - 1


def main():
    out, *asked = sys.argv[1:]
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    part, of = 0, 1
    if "--part" in asked:
        at = asked.index("--part")
        part, of = int(asked[at + 1]), int(asked[at + 2])
        del asked[at:at + 3]
    builders, first_ones, bad = pictures.goods(), set(), []
    if "FF_MENU" in os.environ:
        first = importlib.import_module("goods.export").from_menu(Path(os.environ["FF_MENU"]))
        for one in (o.split(".", 1)[1] for o in pictures.content() if o.startswith("item.")):
            if one not in builders:
                builders[one] = (first(one), 0, False)
                first_ones.add(one)
    if asked == ["--all-goods"]:
        asked = [one for one in pictures.content() if (pictures.PICTURES.parent / "large" / f"{one}.webp").exists() and not (out / f"{one}.webp").exists()]
    for one in asked[part::of]:
        name = one.split(".", 1)[1]
        try:
            kit.clear(sum(map(ord, name)))
            build, turn, front = builders[name] if one.startswith("item.") else (lambda n=name: pictures.fetch(n), 0, False)
            if build() is False:
                raise ValueError("no game file")
            if name in first_ones:
                pictures.broken()
            colour, normal = render(out / f"{one}.png", front, turn, FIRST_WAY if name in first_ones else FRONT_WAY if front else WAY)
            ids = np.rint(colour[..., 0] * 255).astype("i4") * (colour[..., 3] > .5)
            # Eight strengths of the lines are enough, and a third of the size.
            drawn = lines(ids, normal, colour[..., 1]) if one.startswith("item.") else lines_of_a_building(ids > 0, normal, colour[..., 1])
            edges = np.rint(drawn * 7) * 36.4
            made = np.dstack([ids, edges, np.zeros_like(ids)]).astype("u1")
            Image.fromarray(made).save(out / f"{one}.webp", lossless=True, method=6, quality=100)
            print("done", one, ids.max(), flush=True)
        except Exception as why:
            bad.append(one)
            print("BAD", one, repr(why)[:300], flush=True)
    print("failed:", bad)


if __name__ == "__main__":
    main()

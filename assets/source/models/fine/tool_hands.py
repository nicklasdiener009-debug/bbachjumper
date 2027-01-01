"""The parts of tools as the game puts them into a hand, one .glb each, for the pack `people-1`. docs/plan/TOOLS.md

    blender -b -P tool_hands.py -- OUT [NAME...]        or with bpy: python tool_hands.py OUT [NAME...]

    tool_head_<head>.glb             tool_haft_<shape>_<kind>.glb            tool_wrap_<shape>_<kind>.glb

The hand holds a tool at 0. Its haft runs along x to the head, the blade looks to y. Axes and picks are held with both
hands, so their hafts are longer here than in the pictures, where the head would be small beside them. The materials
have the names that unreal/Make/people.py and FFTools.cpp know: tool_metal, tool_edge, tool_haft, tool_fitting, tool_wrap.
"""
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]

import bpy
import numpy as np

import kit
import tool_parts as parts

# How far the head is from the hand, and where the haft ends for two hands: as in the movements for chopping and mining.
REACH = {"axe": .44, "pick": .43, "spade": .30, "sickle": .092, "scythe": .39, "rod": .10}
ENDS = {"axe": -.83, "pick": -.82}
GRIP = .055
# Corners that a part may have at most, in triangles.
MOST = {"head": 9000, "haft": 2600, "wrap": 4600}
KINDS = {"haft": ("oak", "birch", "pine", "iron", "steel", "carved", "brass"), "wrap": ("rope", "leather", "linen", "wool", "silk", "silver", "sky")}
SHAPES = ("axe", "pick", "spade", "sickle", "scythe", "rod")
CALLED = {"metal": "tool_metal", "edge": "tool_edge", "wood": "tool_haft", "haft_metal": "tool_haft", "fitting": "tool_fitting"}


def lengthen():
    """Hafts for two hands. The grip stays as long as it is and moves to where the right hand is."""
    for shape, end in ENDS.items():
        line = parts.LINES[shape]
        last, first = line[-1][1], -.05
        more = (end - first) / (last - first)
        parts.LINES[shape] = [(x * (more if y < first else 1), first + (y - first) * more if y < first else y, a, b) for x, y, a, b in line]
        parts.GRIPS[shape] = (-REACH[shape] + GRIP * 1.25, -REACH[shape] - GRIP * 1.25)


def taken(reach, kind, most):
    """What is in the scene as it will be in the hand: for each material its corners and normals."""
    things = [t for t in bpy.context.scene.objects if t.type == "MESH"]
    for thing in things:
        for soft in (m for m in thing.modifiers if m.type == "SUBSURF"):
            soft.levels = soft.render_levels = min(soft.levels, 2)
        for soft in (m for m in thing.modifiers if m.type == "BEVEL"):
            soft.segments = 1
    bpy.context.view_layer.update()

    def count():
        deps = bpy.context.evaluated_depsgraph_get()
        out = []
        for thing in things:
            mesh = thing.evaluated_get(deps).to_mesh()
            mesh.calc_loop_triangles()
            out.append(len(mesh.loop_triangles))
        return out
    many = count()
    share = most / max(1, sum(many))
    if share < 1:
        for thing, own in zip(things, many):
            if own > 60:
                fewer = thing.modifiers.new("fewer", "DECIMATE")
                fewer.ratio = share
        bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    found = {}
    for thing in things:
        mesh = thing.evaluated_get(deps).to_mesh()
        mesh.calc_loop_triangles()
        turn = np.array(thing.matrix_world)
        points = np.empty(len(mesh.vertices) * 3, "f8")
        mesh.vertices.foreach_get("co", points)
        points = points.reshape(-1, 3) @ turn[:3, :3].T + turn[:3, 3]
        normals = np.empty(len(mesh.loops) * 3, "f8")
        mesh.corner_normals.foreach_get("vector", normals)
        normals = normals.reshape(-1, 3) @ np.linalg.inv(turn[:3, :3])
        corners = np.empty(len(mesh.loops), "i4")
        mesh.loops.foreach_get("vertex_index", corners)
        triangles = np.empty(len(mesh.loop_triangles) * 3, "i4")
        mesh.loop_triangles.foreach_get("loops", triangles)
        of = np.empty(len(mesh.loop_triangles), "i4")
        mesh.loop_triangles.foreach_get("material_index", of)
        names = [m.name.split(".")[0] for m in mesh.materials]
        for slot in set(of.tolist()):
            name = "tool_wrap" if kind == "wrap" else CALLED[names[slot]]
            loops = triangles.reshape(-1, 3)[of == slot].ravel()
            p, n = points[corners[loops]], normals[loops]
            # along y up to the head: along x in the hand; the blade from -x to y
            p, n = np.stack([p[:, 1] + reach, -p[:, 0], p[:, 2]], 1), np.stack([n[:, 1], -n[:, 0], n[:, 2]], 1)
            found.setdefault(name, []).append((p, n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)))
    return {name: tuple(np.concatenate(one) for one in zip(*all_)) for name, all_ in found.items()}


def write(file, found):
    blob, views, accessors, materials, primitives = bytearray(), [], [], [], []

    def add(array, component, kind, target, bounds=False):
        blob.extend(b"\0" * (-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": array.nbytes, "target": target})
        blob.extend(array.tobytes())
        entry = {"bufferView": len(views) - 1, "componentType": component, "count": len(array), "type": kind}
        if bounds:
            entry |= {"min": array.min(0).tolist(), "max": array.max(0).tolist()}
        accessors.append(entry)
        return len(accessors) - 1
    for name, (p, n) in sorted(found.items()):
        # Corners at the same place that look the same way are one.
        key = np.concatenate([np.round(p * 1e5), np.round(n * 60)], 1).astype("i4")
        _, first, which = np.unique(key, axis=0, return_index=True, return_inverse=True)
        p, n = p[first].astype("f4"), n[first].astype("f4")
        flat = np.stack([p[:, 0] + p[:, 2], p[:, 1]], 1).astype("f4")
        primitives.append({"attributes": {"POSITION": add(p, 5126, "VEC3", 34962, True), "NORMAL": add(n, 5126, "VEC3", 34962),
                                          "TEXCOORD_0": add(flat, 5126, "VEC2", 34962)},
                           "indices": add(which.astype("u4").ravel(), 5125, "SCALAR", 34963), "material": len(materials), "mode": 4})
        materials.append({"name": name})
    head = {"asset": {"version": "2.0", "generator": "tool_hands.py"}, "scene": 0, "scenes": [{"nodes": [0]}],
            "nodes": [{"name": file.stem, "mesh": 0}], "meshes": [{"name": file.stem, "primitives": primitives}], "materials": materials,
            "buffers": [{"byteLength": len(blob)}], "bufferViews": views, "accessors": accessors}
    text = json.dumps(head, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    blob.extend(b"\0" * (-len(blob) % 4))
    file.write_bytes(struct.pack("<4sIIII", b"glTF", 2, 28 + len(text) + len(blob), len(text), 0x4E4F534A) + text
                     + struct.pack("<II", len(blob), 0x004E4942) + blob)


def every():
    heads = {f"tool_head_{head}": ("head", parts.shape_of(tool, head), tool, head) for tool, all_ in parts.HEADS.items() for head in all_}
    rest = {f"tool_{kind}_{shape}_{of}": (kind, shape, of) for kind, all_ in KINDS.items() for shape in SHAPES for of in all_}
    return heads | rest


def main():
    asked = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    out = Path(asked[0])
    out.mkdir(parents=True, exist_ok=True)
    lengthen()
    all_ = every()
    for name in asked[1:] or all_:
        kind, shape, *of = all_[name]
        kit.clear(sum(map(ord, name)))
        if kind == "head":
            parts.HEADS[of[0]][of[1]]()
        elif kind == "haft":
            parts.haft(shape, of[0])
        else:
            parts.binding(shape, of[0])
        found = taken(REACH[shape], kind, MOST[kind])
        write(out / f"{name}.glb", found)
        print(name, {n: len(p) // 3 for n, (p, _) in found.items()}, flush=True)


main()

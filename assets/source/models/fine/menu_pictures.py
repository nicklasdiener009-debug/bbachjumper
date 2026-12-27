"""The pictures of goods and buildings in the menus: 256 x 256 with a clear ground, all from one side.

    python menu_pictures.py OUT ID...            such as item.fine_axe machine.still structure.bench transport.belt_4
    python menu_pictures.py OUT --missing        everything in the content that has no picture yet
    python menu_pictures.py OUT --part 0 4 ...   only every fourth of them, for several at once

FF_SURFACES as for make.py. FF_GAME is a folder with the finished game files (NAME.glb) for the buildings; goods are built
here from goods/stage*.py, arms/, armour.py and small_goods.py. `arms.NAME` is what a player has without making it. Put what comes out into
crates/menus/art/models.
"""
import importlib
import json
import math
import os
import re
import sys
from pathlib import Path

import bpy
import imagequant
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE), str(HERE.parent / "kit")]
import kit  # noqa: E402
import make  # noqa: E402

SIZE, RAYS = 256, 40
WAY = Vector((-.62, -.82, .56)).normalized()      # from the thing to the eye
FRONT_WAY = Vector((-.16, -1, .2)).normalized()   # arms and armour hang as on a wall
PICTURES = ROOT / "crates" / "menus" / "art" / "models"
FOLDERS = {"item": "items", "machine": "machines", "structure": "structures", "transport": "transports"}
# The horse, the boat and the like have no such file.
FILES = {"transport.shaft_1": "shaft_1"}


def content():
    """Every id with its kind, as the menus write it."""
    for kind, folder in FOLDERS.items():
        for file in sorted((ROOT / "content" / "data" / folder).glob("*.json")):
            rows = json.loads(file.read_text("utf-8"))
            for row in rows if isinstance(rows, list) else [rows]:
                yield f"{kind}.{row['id']}"


def goods():
    """id: (what builds it, turn in the picture in degrees, whether it is seen from the front)."""
    found = {}
    for stage in (3, 4, 5):
        module = importlib.import_module(f"goods.stage{stage}")
        for name, build in module.GOODS:
            found[re.sub(r"[^a-z]+", "_", name.lower().replace("'", ""))] = (lambda b=build: b(0.0, 0.0), 0, False)
    for name in ("small_goods", "armour"):
        module = importlib.import_module(name)
        for one, (build, turn, front) in module.GOODS.items():
            found[one] = (build, turn, front)
    return found


SHOWN = {"weathering_yard": "sun_linen"}        # the state that tells most, where it isn't the usual one


def fetch(name):
    """The nearest level of a finished game file, in one of its states."""
    file = Path(os.environ["FF_GAME"]) / f"{name}.glb"
    if not file.exists():
        return False
    bpy.ops.import_scene.gltf(filepath=str(file))
    states = next((o["states"].split() for o in bpy.context.scene.objects if "states" in o), [""])
    for thing in list(bpy.context.scene.objects):
        above, node = [], thing
        while node:
            above.append(node.name)
            node = node.parent
        # The ends of belts belong to whatever is joined, and would only make the machine small.
        away = "state" in thing and SHOWN.get(name, states[0]) not in thing["state"].split()
        if away or any(re.search(r"_lod[1-9]|^belt_(in|out)|^slot_", n) for n in above):
            bpy.data.objects.remove(thing)
    for mesh in {o.data for o in bpy.context.scene.objects if o.type == "MESH"}:
        # The game file has the masks as its colour, says light where the source says shade, and has no damp.
        if mesh.color_attributes:
            old = mesh.color_attributes[0]
            values = np.empty(len(old.data) * 4, "f4")
            old.data.foreach_get("color", values)
            values = values.reshape(-1, 4)
            values[:, 1], values[:, 3] = 1 - values[:, 1], 0
            new = mesh.color_attributes.new("masks", "FLOAT_COLOR", old.domain)
            new.data.foreach_set("color", values.ravel())
        if mesh.uv_layers:
            mesh.uv_layers[0].name = "UVMap"
    return True


def dressed():
    known = json.loads((make.SURFACES / "materials.json").read_text("utf-8"))
    for material in bpy.data.materials:
        name = material.name.split(".")[0]
        if name in ("coals", "melt", "melt3", "melt4") or name in make.GLOW or name.startswith("glass") and "clear" not in name:
            plain(material, name)
        elif name in ("glass_clear", "glass", "liquid"):
            plain(material, name)
        elif name.startswith("tint_") or (make.SURFACES / f"{name}_colour.png").exists():
            make.surface(material, name, known.get(name, {}).get("metres", 1.0))
        else:
            print("no surface", name, flush=True)


GLASS = {"glass_blue": (.05, .16, .5), "glass_red": (.5, .03, .04), "glass_green": (.05, .32, .12), "glass_gold": (.7, .42, .08)}


def plain(material, name):
    # A game file hangs its masks on the colour, so everything starts anew.
    material.use_nodes = True
    material.node_tree.nodes.clear()
    shade = material.node_tree.nodes.new("ShaderNodeBsdfPrincipled")
    end = material.node_tree.nodes.new("ShaderNodeOutputMaterial")
    material.node_tree.links.new(shade.outputs[0], end.inputs[0])
    put = shade.inputs
    if name.startswith("glass"):
        colour = GLASS.get(name, (.35, .5, .5))
        put["Base Color"].default_value, put["Roughness"].default_value, put["Alpha"].default_value = (*colour, 1), .08, .62
    elif name == "liquid":
        put["Base Color"].default_value, put["Roughness"].default_value = (.05, .13, .17, 1), .12
    else:
        colour, power = make.GLOW.get(name, ((1.0, .34, .06), 5))
        put["Emission Color"].default_value, put["Emission Strength"].default_value = (*colour, 1), min(power, 6)
        put["Base Color"].default_value = (.1, .02, .01, 1)


def picture(target, turn, front, bright):
    scene = bpy.context.scene
    solid = [t for t in scene.objects if t.type in ("MESH", "CURVE")]
    if not solid:
        raise ValueError("nothing was built")
    if turn:
        # Turned in the picture itself: round the way to the eye.
        round_ = Matrix.Rotation(math.radians(turn), 4, FRONT_WAY if front else WAY)
        for thing in [t for t in scene.objects if t.parent is None]:
            thing.matrix_world = round_ @ thing.matrix_world
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    way = FRONT_WAY if front else WAY
    look = (-way).to_track_quat("-Z", "Y")
    back = look.inverted()
    low, high = Vector((1e9,) * 3), Vector((-1e9,) * 3)
    for thing in solid:
        ready = thing.evaluated_get(deps)
        mesh = ready.to_mesh()
        here = thing.matrix_world
        for v in mesh.vertices:
            p = back @ (here @ v.co)
            low, high = Vector(map(min, low, p)), Vector(map(max, high, p))
        ready.to_mesh_clear()
    size = high - low
    wide = max(size.x, size.y)
    camera = bpy.data.cameras.new("eye")
    camera.type, camera.ortho_scale, camera.clip_end = "ORTHO", wide * 1.05, wide * 40 + 100
    camera.clip_start = wide * .001
    holder = bpy.data.objects.new("eye", camera)
    middle = (low + high) / 2
    holder.location = look @ Vector((middle.x, middle.y, high.z + wide))
    holder.rotation_euler = look.to_euler()
    scene.collection.objects.link(holder)
    scene.camera = holder

    def sun(power, colour, way_, soft):
        light = bpy.data.lights.new("sun", "SUN")
        light.energy, light.color, light.angle = power, colour, soft
        thing = bpy.data.objects.new("sun", light)
        thing.rotation_euler = (look @ Vector(way_).normalized()).to_track_quat("Z", "Y").to_euler()
        scene.collection.objects.link(thing)
    # From the upper left as the menus are lit, and a thin cool light from behind for the edge.
    sun(4.4, (1, .93, .84), (-.55, .75, .7), .12)
    sun(2.2, (.72, .84, 1), (.8, .5, -.45), .2)
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    scene.world = world
    tree = world.node_tree
    run, step, half = (tree.nodes.new(f"ShaderNode{n}") for n in ("ValToRGB", "SeparateXYZ", "Math"))
    half.operation, half.inputs[1].default_value, half.inputs[2].default_value = "MULTIPLY_ADD", .5, .5
    tree.links.new(tree.nodes.new("ShaderNodeTexCoord").outputs["Generated"], step.inputs[0])
    tree.links.new(step.outputs[2], half.inputs[0])
    tree.links.new(half.outputs[0], run.inputs[0])
    points = run.color_ramp.elements
    points[0].position, points[0].color = .3, (.16, .14, .12, 1)
    points[1].position, points[1].color = .9, (.62, .70, .82, 1)
    points.new(.52).color = (.95, .9, .82, 1)
    tree.links.new(run.outputs[0], tree.nodes["Background"].inputs[0])
    tree.nodes["Background"].inputs[1].default_value = 1.0
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = RAYS, True, 4
    scene.cycles.use_adaptive_sampling, scene.cycles.adaptive_threshold = True, .04
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE * 3 // 2
    scene.render.threads_mode, scene.render.threads = "FIXED", 1
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.view_settings.exposure = bright
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"
    scene.render.filepath = str(target)
    bpy.ops.render.render(write_still=True)
    # Smaller by a filter that keeps thin edges, with the colour of clear pixels left out.
    made = Image.open(target).convert("RGBa").resize((SIZE, SIZE), Image.Resampling.LANCZOS).convert("RGBA")
    # A table of 256 colours halves the file and shows no difference at this size.
    table = imagequant.quantize_pil_image(made, dithering_level=0.8, max_colors=256)
    table.save(target, optimize=True)


def main():
    out, *asked = sys.argv[1:]
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    part, of = 0, 1
    if "--part" in asked:
        at = asked.index("--part")
        part, of = int(asked[at + 1]), int(asked[at + 2])
        del asked[at:at + 3]
    builders, bad = goods(), []
    if asked == ["--missing"]:
        asked = [one for one in [*content(), *(name for name in builders if "." in name)] if not (PICTURES / f"{one}.png").exists()]
    for one in asked[part::of]:
        kind, name = one.split(".", 1)
        try:
            kit.clear(sum(map(ord, name)))
            turn = front = 0
            if kind in ("item", "arms"):
                build, turn, front = builders[one if kind == "arms" else name]
                build()
            elif not fetch(FILES.get(one, name)):
                raise ValueError("no game file")
            dressed()
            picture(out / f"{one}.png", turn, front, .35 if kind in ("item", "arms") else .8)
            print("done", one, flush=True)
        except Exception as why:
            bad.append(one)
            print("BAD", one, repr(why)[:200], flush=True)
    print("failed:", bad)


if __name__ == "__main__":
    main()

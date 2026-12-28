"""The pictures of goods and buildings in the menus: 256 x 256 with a clear ground, all from one side.

    python menu_pictures.py OUT ID...            such as item.fine_axe machine.still structure.bench transport.belt_4
    python menu_pictures.py OUT --missing        everything in the content that has no picture yet
    python menu_pictures.py OUT --large --all-goods     768 wide, for a thing shown alone; goes on where it stopped
    ... --of oak,brass                                  only what one of these surfaces is on
    python menu_pictures.py OUT --small          the large ones in OUT made smaller, for the slots
    python menu_pictures.py OUT --part 0 4 ...   only every fourth of them, for several at once

FF_SURFACES as for make.py. FF_GAME is a folder with the finished game files (NAME.glb) for the buildings; goods are built
here from goods/stage*.py, FF_MENU (a folder with items0.py and kit3.py, for the first two stages), arms/, armour.py and small_goods.py. `arms.NAME` is what a player has without making it. Put what comes out into
crates/menus/art/models, the large ones into art/large.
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
import paint  # noqa: E402

SIZE, LARGE, RAYS = 256, 768, 40
WAY = Vector((-.62, -.82, .56)).normalized()      # from the thing to the eye
FIRST_WAY = Vector((.424, -.734, .53)).normalized()     # the goods of the first two stages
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


PLAIN = {"dark_oak": "oak_dark", "pale_oak": "oak", "black_wood": "oak_dark", "clay_tile": "tile_clay", "green_shingle": "shingle_laid",
         "stone": "stone_cut", "brick": "brick_laid", "iron": "iron_forged", "white_cloth": "linen", "plaster": "lime", "liquid": "glass_blue"}


def plain_one(kind, name):
    """What the game draws for something without a finished model, see unreal/Make/factory_parts/standin.py."""
    sys.path.append(str(ROOT / "unreal" / "Make" / "factory_parts"))
    import standin
    rows = {one["id"]: one for one in standin.read(ROOT / "content" / "data", FOLDERS[kind])}
    one = rows[name]
    movers = {"rail": standin.wagon, "boat": standin.barge, "skiff": standin.skiff}
    if kind == "machine":
        made = standin.machine(one, 0)
    elif one["kind"] in ("lever", "sensor", "gate"):
        made = standin.signaller(one["kind"], 0)
    elif one["kind"] in movers:
        made = movers[one["kind"]](0)
    else:
        return False
    for material, m in made.out.items():
        flat, plain = m["index"], material.removeprefix("plain_")
        points = [(e, n, u) for n, u, e in m["at"]]
        faces = [tuple(flat[i:i + 3]) for i in range(0, len(flat), 3)]
        mesh = kit.raw(points, faces)
        sides = [Vector(m["normal"][f[0]]) for f in faces]
        for face, (n, u, e) in zip(list(mesh.polygons), sides):
            if face.normal.dot(Vector((e, n, u))) < 0:
                face.flip()
        kit.finish(mesh, PLAIN.get(plain, plain), edge=0, sharp=30)
    return True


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
    for material in list(bpy.data.materials):
        if not material.users:
            continue
        name = material.name.split(".")[0]
        name = {"iron": "iron_forged", "iron2": "steel"}.get(name, name)
        if name.startswith("own_"):
            continue
        if name in ("coals", "melt", "melt3", "melt4") or name in make.GLOW or name.startswith("glass") and "clear" not in name:
            plain(material, name)
        elif name in ("glass_clear", "glass", "liquid"):
            plain(material, name)
        elif name.startswith("tint_") or (make.SURFACES / f"{name}_colour.png").exists():
            make.surface(material, name, known.get(name, {}).get("metres", 1.0))
        elif name.startswith("m_"):
            scan = next((to for word, to in RELIEF if word in name), None)
            if scan:
                relief(material, scan, known.get(scan, {}).get("metres", 1.0))
        else:
            print("no surface", name, flush=True)


# The first goods have a plain colour with clouds in it. Seen large they need what a real surface has: grain, pits, scratches.
# None: smooth by nature.
RELIEF = (("glass", None), ("pane", None), ("glow", None), ("water", None), ("tar", None), ("foul", None), ("tannin", None), ("sludge", None),
          ("grease", None), ("leaf", None), ("green", None), ("poppy", None), ("gold", "brass"), ("iron_new", "steel"), ("steel", "steel"), ("tin_ore", "stone_cut"),
          ("lead_ore", "stone_cut"), ("tin", "steel"), ("lead", "iron_cast"), ("bronze", "bronze"), ("cu_bar", "copper"), ("foil", "copper"),
          ("pig", "iron_cast"), ("linen", "linen"), ("flax", "linen"), ("red", "linen"), ("blue", "linen"), ("wood", "oak"), ("bark", "bark"),
          ("hide", "leather"), ("clay", "earth"), ("sand", "earth"), ("saw", "earth"), ("ash", "earth"), ("chaff", "straw"), ("paper", None),
          ("brick", "brick_fire"), ("tile", "tile_clay"), ("quick", "lime"), ("mortar", "lime"), ("iron", "stone_cut"), ("copper", "stone_cut"),
          ("lime", "stone_cut"), ("coal", "stone_cut"), ("coke", "stone_cut"), ("slag", "stone_cut"))
METALS = ("steel", "brass", "bronze", "copper", "iron_cast")
ROCKS = ("m_iron", "m_copper", "m_lime", "m_coal", "m_coke", "m_slag", "m_tin_ore", "m_lead_ore")


def relief(material, scan, metres):
    """Lays the light and dark of a scan over the material's own colour, and its ups and downs over the shape."""
    tree = material.node_tree
    shade = tree.nodes["Principled BSDF"]

    def node(kind, **sets):
        new = tree.nodes.new("ShaderNode" + kind)
        for key, value in sets.items():
            setattr(new, key, value)
        return new
    where, larger = node("TexCoord"), node("VectorMath", operation="SCALE")
    # A good is about half a metre and the scan a metre or two: closer together, as a small piece shows finer grain.
    larger.inputs["Scale"].default_value = (3.2 if scan == "stone_cut" else 1.6) / metres
    tree.links.new(where.outputs["Object"], larger.inputs[0])
    picture_ = node("TexImage", image=bpy.data.images.load(str(make.SURFACES / f"{scan}_colour.png"), check_existing=True), projection="BOX",
                    projection_blend=.25)
    tree.links.new(larger.outputs[0], picture_.inputs[0])
    grey = node("RGBToBW")
    tree.links.new(picture_.outputs[0], grey.inputs[0])
    small = np.asarray(Image.open(make.SURFACES / f"{scan}_colour.png").convert("RGB").resize((256, 256)), "f4").reshape(-1, 3) / 255
    light = np.where(small <= .04045, small / 12.92, ((small + .055) / 1.055) ** 2.4) @ (.2126, .7152, .0722)
    # Its own mean becomes 1, so that the colour stays as it was.
    share = node("MapRange", clamp=True)
    mean, wide = float(light.mean()), float(light.std()) * 2.5 + 1e-4
    # Bare steel shows mostly the sky, and would be white under it.
    low, high = (.42, .58) if scan == "steel" else (.88, 1.1) if scan in METALS else (.45, 1.65)
    for slot, value in enumerate((mean - wide, mean + wide, low, high), 1):
        share.inputs[slot].default_value = value
    tree.links.new(grey.outputs[0], share.inputs[0])
    into = shade.inputs["Base Color"]
    if into.is_linked:
        own = into.links[0].from_socket
        times = node("VectorMath", operation="SCALE")
        tree.links.new(own, times.inputs[0])
        tree.links.new(share.outputs[0], times.inputs["Scale"])
        tree.links.new(times.outputs[0], into)
    bump = node("Bump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = (1, .02) if scan == "stone_cut" else (.15, .002) if scan in METALS else (.5, .006)
    tree.links.new(share.outputs[0], bump.inputs["Height"])
    if shade.inputs["Normal"].is_linked:
        tree.links.new(shade.inputs["Normal"].links[0].from_socket, bump.inputs["Normal"])
    tree.links.new(bump.outputs[0], shade.inputs["Normal"])


def broken():
    """Broken stone is cut by planes across a ball of small faces, which leaves saw teeth along its edges."""
    for thing in bpy.context.scene.objects:
        if thing.type != "MESH" or not thing.data.materials or not thing.data.materials[0] or thing.data.materials[0].name.split(".")[0] not in ROCKS:
            continue
        if sharp := thing.data.attributes.get("sharp_edge"):
            thing.data.attributes.remove(sharp)
        thing.data.shade_smooth()
        soft = thing.modifiers.new("soft", "SMOOTH")
        soft.factor, soft.iterations = .5, 1


def warm():
    """Fresh wood, as it comes from the saw: the scans are of wood that has stood in the weather."""
    for material in bpy.data.materials:
        if not material.users or not material.name.startswith("oak"):
            continue
        tree = material.node_tree
        into = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"]
        if into.is_linked:
            times = tree.nodes.new("ShaderNodeVectorMath")
            times.operation, times.inputs[1].default_value = "MULTIPLY", (1.4, 1.0, .68)
            tree.links.new(into.links[0].from_socket, times.inputs[0])
            tree.links.new(times.outputs[0], into)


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


# What a thing mirrors, seen from the camera: the way to each lamp, how wide it is, how soft its edge, its colour and its strength.
LAMPS = (((-.75, .62, .35), .30, .22, (1, .95, .88), 3.2),      # a large window at the upper left
         ((.95, .25, .10), .10, .10, (.80, .89, 1), 2.6),       # a tall cool strip at the right, for the edge
         ((.10, 1, -.15), .26, .30, (.96, .97, 1), 1.5),        # the light ceiling
         ((-.25, -.95, .35), .16, .30, (1, .82, .62), .55))     # what comes back from a warm table


def studio(scene, look):
    """A dark room with a few soft lamps: bare metal shows what stands around it, and under an even sky it looks like plaster."""
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    scene.world = world
    tree = world.node_tree
    where = tree.nodes.new("ShaderNodeTexCoord").outputs["Generated"]
    total = tree.nodes.new("ShaderNodeRGB")
    total.outputs[0].default_value = (.17, .165, .16, 1)
    total = total.outputs[0]
    for way, wide, soft, colour, power in LAMPS:
        dot = tree.nodes.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        dot.inputs[1].default_value = look @ Vector(way).normalized()
        tree.links.new(where, dot.inputs[0])
        edge = tree.nodes.new("ShaderNodeMapRange")
        edge.interpolation_type = "SMOOTHSTEP"
        edge.inputs[1].default_value, edge.inputs[2].default_value = 1 - wide - soft, 1 - wide
        edge.inputs[3].default_value, edge.inputs[4].default_value = 0, 1
        tree.links.new(dot.outputs["Value"], edge.inputs[0])
        add = tree.nodes.new("ShaderNodeMix")
        add.data_type, add.blend_type, add.clamp_result = "RGBA", "ADD", False
        tree.links.new(edge.outputs[0], add.inputs[0])
        tree.links.new(total, add.inputs[6])
        add.inputs[7].default_value = (*(c * power for c in colour), 1)
        total = add.outputs[2]
    tree.links.new(total, tree.nodes["Background"].inputs[0])
    tree.nodes["Background"].inputs[1].default_value = 1.0


def finer():
    """The scans were made for walls and machines. A good is small and lies close to the eye, so its metal comes from the
    forge and its wood from the plane."""
    for material in list(bpy.data.materials):
        name = material.name.split(".")[0]
        if not material.users:
            continue
        if name in FORGED:
            paint.metal(material, FORGED[name], False, WORN)
        elif name in PLANED:
            tint, contrast, rough = PLANED[name]
            paint.scanned(material, "oak", .55, tint, contrast=contrast, rough=rough, deep=.45)
        elif name in WOVEN:
            scan, metres, tint, how = WOVEN[name]
            paint.scanned(material, scan, metres, tint, **how)


WORN = .006
FORGED = {"iron_forged": "forged", "iron_cast": "cast", "steel": "steel", "brass": "brass", "bronze": "cast_bronze", "copper": "copper", "copper_old": "old_copper", "gold": "gold", "lead": "lead"}
PLANED = {"oak": ((1.18, .83, .54), 1.35, .44), "oak_dark": ((.50, .32, .20), 1.25, .42)}
WOVEN = {"rope": ("rope", .30, (1.5, 1.25, .92), {"contrast": .35, "rough": .85, "sheen": .3, "deep": .25}),
         "leather": ("leather", .35, (.95, .62, .42), {"rough": .48, "deep": .9})}


# Goods whose plain colour is that of a bare metal.
METAL_TINTS = {"d5d8dc", "c9ccd2", "c8ccd2", "8fa0c0", "7f93b8"}


def polished():
    """The scans are of large old sheets. A small good is smoother, and bare metal is metal whatever its colour."""
    for material in bpy.data.materials:
        if not material.users or not material.use_nodes:
            continue
        name = material.name.split(".")[0]
        shade = next((n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if not shade:
            continue
        rough = shade.inputs["Roughness"]
        if name.startswith("tint_") and name[5:11] in METAL_TINTS:
            shade.inputs["Metallic"].default_value, rough.default_value = 1, .22
        elif name in ("steel", "brass", "bronze", "copper", "iron_forged", "iron_cast"):
            tree = material.node_tree
            shade.inputs["Metallic"].default_value = 1
            for link in list(shade.inputs["Metallic"].links):
                tree.links.remove(link)
            if rough.is_linked:
                less = tree.nodes.new("ShaderNodeMath")
                less.operation, less.use_clamp = "MULTIPLY_ADD", True
                least = {"iron_forged": .20, "iron_cast": .26}.get(name, .08)
                less.inputs[1].default_value, less.inputs[2].default_value = .55, least
                tree.links.new(rough.links[0].from_socket, less.inputs[0])
                tree.links.new(less.outputs[0], rough)


def picture(target, turn, front, bright, way=None, frame=None):
    """frame: the corners (low, high) of what it shows, seen from the eye; else all that stands there."""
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
    way = way or (FRONT_WAY if front else WAY)
    look = (-way).to_track_quat("-Z", "Y")
    back = look.inverted()
    low, high = Vector((1e9,) * 3), Vector((-1e9,) * 3)
    if frame:
        low, high = map(Vector, frame)
    for thing in solid if not frame else ():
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
    studio(scene, look)
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = RAYS, True, 4
    scene.cycles.use_adaptive_sampling, scene.cycles.adaptive_threshold = True, .04
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE * 3 // 2 if SIZE < LARGE else SIZE
    scene.render.threads_mode, scene.render.threads = "FIXED", 1
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.view_settings.exposure = bright
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"
    scene.render.filepath = str(target)
    bpy.ops.render.render(write_still=True)
    # Smaller by a filter that keeps thin edges, with the colour of clear pixels left out.
    if SIZE == LARGE:
        Image.open(target).convert("RGBA").save(target.with_suffix(".webp"), quality=88, alpha_quality=90, method=6)
        target.unlink()
        return
    small(Image.open(target), target)


def small(made, target):
    made = made.convert("RGBa").resize((SIZE, SIZE), Image.Resampling.LANCZOS).convert("RGBA")
    # A table of 256 colours halves the file and shows no difference at this size.
    table = imagequant.quantize_pil_image(made, dithering_level=0.8, max_colors=256)
    table.save(target, optimize=True)


def main():
    global SIZE
    out, *asked = sys.argv[1:]
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    part, of = 0, 1
    if asked == ["--small"]:
        for one in sorted(out.glob("*.webp")):
            small(Image.open(one), one.with_suffix(".png"))
        return
    if "--large" in asked:
        SIZE = LARGE
        asked.remove("--large")
    only = set()
    if "--of" in asked:
        at = asked.index("--of")
        only = set(asked[at + 1].split(","))
        del asked[at:at + 2]
    if "--part" in asked:
        at = asked.index("--part")
        part, of = int(asked[at + 1]), int(asked[at + 2])
        del asked[at:at + 3]
    builders, bad, first_ones = goods(), [], set()
    if "FF_MENU" in os.environ:
        # The goods of the first two stages, as the game has them too.
        first = importlib.import_module("goods.export").from_menu(Path(os.environ["FF_MENU"]))
        for one in (o.split(".", 1)[1] for o in content() if o.startswith("item.")):
            if one not in builders:
                builders[one] = (first(one), 0, False)
                first_ones.add(one)
    if asked == ["--missing"]:
        asked = [one for one in [*content(), *(name for name in builders if "." in name)] if not (PICTURES / f"{one}.png").exists()]
    if asked == ["--all-goods"]:
        asked = [one for one in content() if one.startswith("item.") and (PICTURES / f"{one}.png").exists() and not (out / f"{one}.webp").exists()]
    for one in asked[part::of]:
        kind, name = one.split(".", 1)
        try:
            kit.clear(sum(map(ord, name)))
            turn = front = 0
            if kind in ("item", "arms"):
                build, turn, front = builders[one if kind == "arms" else name]
                build()
            elif name == "bedroll":
                importlib.import_module("bedroll.body").make()
            elif not fetch(FILES.get(one, name)) and not plain_one(kind, name):
                raise ValueError("no game file")
            dressed()
            if name in first_ones:
                broken()
                warm()
            if only and not any(m.users and m.name.split(".")[0] in only for m in bpy.data.materials):
                continue
            polished()
            if kind in ("item", "arms"):
                finer()
            used = {m.name.split(".")[0] for m in bpy.data.materials if m.users}
            more = 1.0 if kind not in ("item", "arms") and any(m.startswith("oak") for m in used) else .8 if used & set(ROCKS) else .25
            picture(out / f"{one}.png", turn, front, *((more, FIRST_WAY) if name in first_ones else (.35,) if kind in ("item", "arms") else (.8,)))
            print("done", one, flush=True)
        except Exception as why:
            bad.append(one)
            print("BAD", one, repr(why)[:200], flush=True)
    print("failed:", bad)


if __name__ == "__main__":
    main()

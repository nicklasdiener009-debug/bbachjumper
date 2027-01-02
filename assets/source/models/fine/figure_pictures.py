"""The figure of the weapons and looks pages, in layers: the worker, what is dyed of it, the cap, and each piece of armour.

    python figure_pictures.py OUT [layer...]

FF_PEOPLE is the pack of people (worker.glb, armour_*.glb). The menus lay the layers over each other: `whole` first, `skin` (the hands) and
`cloth` over it in the chosen colours, the chosen `face` with its `tone`, then hair and beard, `cap` or the armour. A layer leaves out what the body hides of it. Put what comes out
into crates/menus/art/figure. The Smith and the Millwright (guild_*.glb) have a face, hair, cap and armour of their own, in layers that begin
with their name; `_field` is what they wear under armour. With FF_BUST=1 it makes the larger one of the character page, without armour, for crates/menus/art/bust.
"""
import json
import math
import os
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector
from PIL import Image

PACK = Path(os.environ.get("FF_PEOPLE", "people"))
BUST = bool(os.environ.get("FF_BUST"))
WIDE, TALL = (480, 600) if BUST else (460, 860)
# As unreal/Make/people.py paints them: colour, metal, roughness.
PLAIN = {"linen": ((.36, .30, .21), 0, .9), "quilt": ((.30, .23, .14), 0, .9), "trouser": ((.10, .08, .06), 0, .9),
         "leather": ((.11, .055, .025), 0, .6), "hide": ((.16, .09, .045), 0, .7), "hide_dark": ((.07, .04, .022), 0, .7),
         "steel": ((.45, .45, .46), 1, .42), "mail": ((.22, .22, .23), 1, .55), "plate": ((.30, .30, .32), 1, .4),
         "black": ((.035, .035, .04), 1, .35), "brass": ((.65, .45, .17), 1, .35),
         "twill": ((.055, .052, .05), 0, .86), "oxblood": ((.195, .029, .012), 0, .63), "verdigris": ((.019, .117, .123), 0, .59),
         "binding": ((.54, .273, .058), .38, .52), "goldwork": ((.9, .6, .18), .82, .32), "coal": ((.025, .013, .01), 0, .68), "auburn": ((.16, .026, .008), 0, .64),
         "gunmetal": ((.0253, .0427, .0711), .35, .48), "ironblue": ((.0638, .1063, .1389), .42, .45), "pewter": ((.2272, .3026, .3324), .52, .41),
         "welt": ((.7445, .3839, .0839), .54, .4), "saddle": ((.1168, .0289, .0097), .05, .61), "bronze": ((.4046, .1548, .0382), .48, .42),
         "ink": ((.0143, .0200, .0303), .08, .6), "felt": ((.0400, .0346, .0266), 0, .63), "moss": ((.0090, .1304, .1142), .12, .58),
         "wine": ((.2538, .0266, .0104), .12, .58), "jade": ((.0071, .1275, .1219), .1, .59), "russet": ((.2591, .0446, .0127), .1, .59),
         "links": ((.22, .22, .23), 1, .55),
         "iron_cast": ((.07, .07, .075), 1, .6), "wood": ((.22, .12, .05), 0, .7), "void": ((.002, .002, .002), 0, 1)}
OF = {"skin": ("hand",), "cloth": ("cloth",)}
HEADS = ("head", "eye")
# In the order of ff_api::Look: whose body has the face, and which piece the hair and the beard are.
FACES = ("worker_bare", "player_woman", "player_old", "player_round", "player_matron")
HAIR = ("hair", "cropped", "bob", "bun", "braid")
BEARDS = ("moustache", "beard", "longbeard")
PALE = (.25, .25, .25)
# Then the choices of `figure`, and what is hair on them.
GUILD = {"smith": "coal", "wright": "auburn"}


def fetch(name):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(PACK / f"{name}.glb"))
    new = [t for t in bpy.data.objects if t not in before]
    for thing in [t for t in new if t.name.startswith("Icosphere")]:
        new.remove(thing)
        bpy.data.objects.remove(thing)
    for thing in new:
        if thing.type == "ARMATURE":
            stand(thing)
    return [t for t in new if t.type == "MESH"]


def stand(armature):
    """Arms down and a little weight on one leg; the files stand with the arms held out."""
    def turn(bone, axis, degrees):
        pose = armature.pose.bones[bone]
        middle = armature.matrix_world @ pose.head
        here = Matrix.Translation(middle) @ Matrix.Rotation(math.radians(degrees), 4, axis) @ Matrix.Translation(-middle)
        pose.matrix = armature.matrix_world.inverted() @ here @ armature.matrix_world @ pose.matrix
        bpy.context.view_layer.update()
    bpy.context.view_layer.objects.active = armature
    for side, way in (("l", 1), ("r", -1)):
        turn(f"upperarm_{side}", "Y", 27 * way)
        turn(f"lowerarm_{side}", "X", -12)
    turn("head", "Z", 9)


def painted(name):
    if name in PLAIN:
        shade = next(n for n in bpy.data.materials[name].node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        colour, metal, rough = PLAIN[name]
        shade.inputs["Base Color"].default_value = (*colour, 1)
        shade.inputs["Metallic"].default_value, shade.inputs["Roughness"].default_value = metal, rough


def pale(things):
    """Hair lighter than all its colours, as PALE in crates/menus/src/figure.rs: how light each lock is stands on the points."""
    for thing in things:
        for slot in thing.material_slots:
            if slot.material.name.startswith("folk_hair"):
                tree = slot.material.node_tree
                points, times = tree.nodes.new("ShaderNodeVertexColor"), tree.nodes.new("ShaderNodeVectorMath")
                points.layer_name, times.operation = thing.data.color_attributes[0].name, "MULTIPLY"
                times.inputs[1].default_value = PALE
                shade = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
                tree.links.new(points.outputs["Color"], times.inputs[0])
                tree.links.new(times.outputs[0], shade.inputs["Base Color"])
                shade.inputs["Roughness"].default_value = .6


def nothing():
    material = bpy.data.materials.new("nothing")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    tree.links.new(tree.nodes.new("ShaderNodeHoldout").outputs[0], tree.nodes.new("ShaderNodeOutputMaterial").inputs[0])
    return material


def split(things, above):
    """What is not of the head and is higher than this, as things of its own: the cap of a whole body."""
    caps = []
    for thing in things:
        names = [s.material.name.split(".")[0] for s in thing.material_slots]
        mesh = thing.data
        part = [(thing.matrix_world @ f.center).z > above and not names[f.material_index].startswith(HEADS) for f in mesh.polygons]
        if any(part):
            bpy.context.scene.tool_settings.mesh_select_mode = False, False, True
            mesh.vertices.foreach_set("select", [False] * len(mesh.vertices))
            mesh.edges.foreach_set("select", [False] * len(mesh.edges))
            mesh.polygons.foreach_set("select", part)
            bpy.ops.object.select_all(action="DESELECT")
            thing.select_set(True)
            bpy.context.view_layer.objects.active = thing
            before = set(bpy.data.objects)
            bpy.ops.object.mode_set(mode="EDIT")
            bpy.ops.mesh.separate(type="SELECTED")
            bpy.ops.object.mode_set(mode="OBJECT")
            caps += set(bpy.data.objects) - before
    return caps


def studio():
    scene = bpy.context.scene
    camera = bpy.data.cameras.new("eye")
    camera.lens, camera.sensor_fit = 85, "VERTICAL"
    eye = bpy.data.objects.new("eye", camera)
    eye.location = Vector((-1.35, -6.1, 1.25))
    eye.rotation_euler = (Vector((.0, 0, .925)) - eye.location).to_track_quat("-Z", "Y").to_euler()
    camera.lens = 24 * math.dist(eye.location, (0, 0, .925)) / 1.98
    if BUST:
        middle = Vector((.0, 0, 1.60))
        eye.location = Vector((-2.6, -3.6, 1.72))
        eye.rotation_euler = (middle - eye.location).to_track_quat("-Z", "Y").to_euler()
        camera.lens = 24 * math.dist(eye.location, middle) / .60
    scene.collection.objects.link(eye)
    scene.camera = eye

    def lamp(power, colour, place, size):
        light = bpy.data.lights.new("lamp", "AREA")
        light.energy, light.color, light.size = power, colour, size
        thing = bpy.data.objects.new("lamp", light)
        thing.location = place
        thing.rotation_euler = (Vector((0, 0, 1.05)) - Vector(place)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(thing)
    # From the upper left as the menus are lit, and a cool edge from behind.
    lamp(420, (1, .90, .78), (-2.6, -3.0, 3.1), 1.6)
    lamp(300, (.62, .78, 1), (2.6, 1.9, 2.2), 1.4)
    lamp(110, (1, .82, .6), (2.4, -3.2, 1.0), 2.5)
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (.30, .30, .34, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = .8
    scene.world = world
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = 64, True, 4
    scene.cycles.use_adaptive_sampling, scene.cycles.adaptive_threshold = True, .03
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = WIDE, TALL
    scene.render.threads_mode, scene.render.threads = "FIXED", 2
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.view_settings.exposure = .05
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"


def layer(out, name, things, seen):
    """A picture of the things whose material is seen; the others only hide."""
    scene = bpy.context.scene
    away = bpy.data.materials["nothing"]
    kept = []
    for thing in things:
        for slot in thing.material_slots:
            kept.append((slot, slot.material))
            if not seen(thing, slot.material.name.split(".")[0]):
                slot.material = away
    shown = {t: t.hide_render for t in bpy.data.objects if t.type == "MESH"}
    for thing in shown:
        thing.hide_render = thing not in things
    file = out / f"{name}.png"
    scene.render.filepath = str(file)
    bpy.ops.render.render(write_still=True)
    for thing, was in shown.items():
        thing.hide_render = was
    for slot, material in kept:
        slot.material = material
    picture = Image.open(file).convert("RGBA")
    tone = None
    if name in OF or name.startswith(("tone_", "hair_", "beard_")) or name.endswith(("_tone", "_cloth", "_skin")):
        # As light as it goes, so that a lighter colour than the painted one can be laid over it, too.
        bands, tone = list(picture.split()), []
        for i in range(3):
            count, seen = bands[i].histogram(bands[3].point(lambda a: 255 if a > 250 else 0)), 0
            for top in range(255, 0, -1):
                seen += count[top]
                if seen > sum(count) * .004:
                    break
            tone.append(round(top / 255, 3))
            bands[i] = bands[i].point([min(255, round(v * 255 / top)) for v in range(256)])
        picture = Image.merge("RGBA", bands)
    box = picture.getchannel("A").point(lambda a: 255 if a > 2 else 0).getbbox()
    picture.crop(box).save(file)
    print("done", name, box, flush=True)
    return {"at": [box[0], box[1]], "size": [box[2] - box[0], box[3] - box[1]], **({"tone": tone} if tone else {})}


def main():
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    wanted = sys.argv[2:]
    faces = [fetch(name) for name in FACES]
    bare, capped = faces[0], fetch("folk_workcap")
    grown = {**{f"hair_{i}": fetch(f"folk_{name}") for i, name in enumerate(HAIR)}, **{f"beard_{i + 1}": fetch(f"folk_{name}") for i, name in enumerate(BEARDS)}}
    for things in (capped, *grown.values()):
        pale(things)
    pieces = {f"{make}_{part}": fetch(f"armour_{make}_{part}") for make in (() if BUST else ("padded", "riveted", "plate")) for part in ("head", "body", "limbs")}
    guild = {}
    for who in GUILD:
        of = {"": fetch(f"guild_{who}_helm"), "_hair": fetch(f"guild_{who}"), "_cap": fetch(f"guild_{who}_cap")}
        cap = split(of["_cap"], 1.66)
        if not BUST:
            of["_field"] = fetch(f"guild_{who}_helm_field")
            for part in [f"{make}_{part}" for make in ("padded", "riveted", "plate") for part in ("head", "body", "limbs")] + ["liner_body", "liner_limbs"]:
                of[f"_{part}"] = fetch(f"guild_{who}_{part}")
        guild[who] = of, cap
    nothing()
    for name in [m.name for m in bpy.data.materials]:
        painted(name)
    # These have no pictures inside: skin, cloth and tools are those of the worker.
    own = {t for of, cap in guild.values() for t in [*cap, *(t for things in of.values() for t in things)]}
    for thing in [t for t in bpy.data.objects if t.type == "MESH"]:
        for slot in thing.material_slots:
            first = slot.material.name.split(".")[0]
            if first in PLAIN or thing in own:
                slot.material = bpy.data.materials[first]
    studio()
    def head(m):
        return m.startswith(HEADS)
    todo = {"whole": (bare, lambda t, m: not head(m))}
    for name, of in OF.items():
        todo[name] = (bare, lambda t, m, of=of: m in of)
    for i, body in enumerate(faces):
        todo[f"face_{i}"] = (body, lambda t, m: head(m))
        todo[f"tone_{i}"] = (body, lambda t, m: m.startswith("head"))
    for name, things in grown.items():
        todo[name] = (bare + things, lambda t, m, things=things: t in things)
    todo["hair_cap"] = (bare + capped, lambda t, m: t in capped and m == "folk_hair")
    todo["cap"] = (bare + capped, lambda t, m: t in capped and m != "folk_hair")
    for name, things in pieces.items():
        todo[name] = (bare + things, lambda t, m, things=things: t in things)
    for who, (of, cap) in guild.items():
        body, field = of[""], of.get("_field")
        todo[who] = (body, lambda t, m: not head(m) and m not in ("hand", "cloth"))
        todo[f"{who}_skin"] = (body, lambda t, m: m == "hand")
        todo[f"{who}_cloth"] = (body, lambda t, m: m == "cloth")
        todo[f"{who}_face"] = (body, lambda t, m: head(m))
        todo[f"{who}_tone"] = (body, lambda t, m: m.startswith("head"))
        todo[f"{who}_hair"] = (of["_hair"], lambda t, m, hair=GUILD[who]: m == hair)
        todo[f"{who}_cap"] = (of["_cap"] + cap, lambda t, m, cap=cap: t in cap)
        if field:
            todo[f"{who}_field"] = (field, lambda t, m: not head(m))
            for name in of:
                if name.endswith(("_head", "_body", "_limbs")):
                    todo[who + name] = (field + of[name], lambda t, m, things=of[name]: t in things)
    if BUST:
        todo = {name: what for name, what in todo.items() if not name.endswith("_skin")}
    places = {name: layer(out, name, *what) for name, what in todo.items() if not wanted or name in wanted}
    told = out / "figure.json"
    before = json.loads(told.read_text("utf-8"))["layers"] if wanted and told.exists() else {}
    told.write_text(json.dumps({"size": [WIDE, TALL], "layers": {**before, **places}}) + "\n", "utf-8")


if __name__ == "__main__":
    main()

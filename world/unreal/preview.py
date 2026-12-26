"""A picture of patch.py's piece from Blender, to judge it before it is built in Unreal.

    <python with bpy> world/unreal/preview.py <folder of patch.npz> <folder of trees> <view> <picture> [width] [samples]

It shows shapes, materials and places. Light and water will look different in Unreal.
"""
import math
import time
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

HERE = Path(__file__).resolve().parent
SCANS = HERE / "scans"
sys.path.insert(0, str(HERE))
import guild  # noqa: E402
import patch  # noqa: E402
from trees import write  # noqa: E402
from preview_views import VIEWS  # noqa: E402

where, trees, view, out = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4]
width = int(sys.argv[5]) if len(sys.argv) > 5 else 960
samples = int(sys.argv[6]) if len(sys.argv) > 6 else 48
data = np.load(where / "patch.npz")
MN, ME = patch.MIDDLE
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
to = lambda n, e, u: (e - ME, n - MN, u - 114)


# ---- materials

class Nodes:
    def __init__(self, name):
        self.m = bpy.data.materials.new(name)
        self.m.use_nodes = True
        self.t = self.m.node_tree
        self.b = next(n for n in self.t.nodes if n.type == "BSDF_PRINCIPLED")
        self.o = next(n for n in self.t.nodes if n.type == "OUTPUT_MATERIAL")

    def add(self, kind, **settings):
        n = self.t.nodes.new("ShaderNode" + kind)
        for k, v in settings.items():
            setattr(n, k, v)
        return n

    def join(self, a, b):
        self.t.links.new(a, b)

    def picture(self, path, numbers, at=None):
        n = self.add("TexImage", image=bpy.data.images.load(str(path), check_existing=True))
        if numbers:
            n.image.colorspace_settings.name = "Non-Color"
        if at:
            self.join(at, n.inputs[0])
        return n.outputs[0]

    def maths(self, how, a, b=0.0):
        n = self.add("Math", operation=how)
        for i, v in enumerate((a, b)):
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            else:
                self.join(v, n.inputs[i])
        return n.outputs[0]

    def mix(self, how, much, a, b):
        n = self.add("Mix", data_type="RGBA", blend_type=how)
        for i, v in ((0, much), (6, a), (7, b)):
            if isinstance(v, (int, float, tuple)):
                n.inputs[i].default_value = v
            else:
                self.join(v, n.inputs[i])
        return n.outputs[2]


# name, metres a picture covers, tint
LAYERS = [("forrest_ground_01", 2.0, (.55, .58, .38, 1)), ("forest_leaves_02", 3.0, (.50, .41, .30, 1)),
          ("brown_mud_dry", 2.3, (.80, .74, .68, 1)), ("ganges_river_pebbles", 2.2, (.40, .39, .36, 1))]


def ground_material():
    k = Nodes("Ground")
    place = k.add("NewGeometry").outputs["Position"]
    masks = k.add("VertexColor", layer_name="layers")
    split = k.add("SeparateColor")
    k.join(masks.outputs[0], split.inputs[0])
    big = k.add("TexNoise")
    big.inputs["Scale"].default_value = .35
    colour = normal = rough = height = last = None
    for i, (name, size, tint) in enumerate(LAYERS):
        turn = k.add("Mapping")
        turn.inputs["Scale"].default_value = (1 / size,) * 3
        turn.inputs["Rotation"].default_value = (0, 0, i * .7)
        k.join(place, turn.inputs[0])
        at = turn.outputs[0]
        c = k.mix("MULTIPLY", 1.0, k.picture(SCANS / name / "colour.jpg", False, at), tint)
        n = k.picture(SCANS / name / "normal.jpg", True, at)
        a = k.add("SeparateColor")
        k.join(k.picture(SCANS / name / "arm.jpg", True, at), a.inputs[0])
        h = k.picture(SCANS / name / "height.png", True, at)
        c = k.mix("MULTIPLY", .75, c, a.outputs[0])
        if colour is None:
            colour, normal, rough, height = c, n, a.outputs[1], h
            last = (rough, height)
            continue
        # The higher layer wins, so that stones stand out of mud instead of fading.
        mask = split.outputs[i - 1]
        sharp = k.maths("ADD", mask, k.maths("MULTIPLY", k.maths("SUBTRACT", h, height), .45))
        sharp = k.maths("MULTIPLY", k.maths("SUBTRACT", sharp, .38), 4.5)
        sharp = k.maths("MINIMUM", k.maths("MAXIMUM", k.maths("ADD", sharp, k.maths("MULTIPLY", k.maths("SUBTRACT", mask, .5), 1.0)), 0.0), 1.0)
        colour, normal = k.mix("MIX", sharp, colour, c), k.mix("MIX", sharp, normal, n)
        r_, h_ = k.add("Mix"), k.add("Mix")
        for node, old, new in ((r_, last[0], a.outputs[1]), (h_, last[1], h)):
            k.join(sharp, node.inputs[0]); k.join(old, node.inputs[2]); k.join(new, node.inputs[3])
        rough, height = r_.outputs[0], h_.outputs[0]
        last = (rough, height)
    # Damp near the water: darker and shinier.
    damp = k.add("VertexColor", layer_name="damp").outputs[0]
    colour = k.mix("MULTIPLY", damp, colour, (.42, .40, .38, 1))
    wave = k.mix("MULTIPLY", 1.0, colour, k.mix("MIX", big.outputs[0], (.72, .74, .70, 1), (1.2, 1.15, 1.05, 1)))
    k.join(wave, k.b.inputs["Base Color"])
    k.join(k.maths("SUBTRACT", rough, k.maths("MULTIPLY", damp, .42)), k.b.inputs["Roughness"])
    nm = k.add("NormalMap")
    flip = k.add("SeparateColor"); k.join(normal, flip.inputs[0])
    back = k.add("CombineColor")
    k.join(flip.outputs[0], back.inputs[0]); k.join(k.maths("SUBTRACT", 1.0, flip.outputs[1]), back.inputs[1]); k.join(flip.outputs[2], back.inputs[2])
    k.join(back.outputs[0], nm.inputs["Color"])
    nm.inputs["Strength"].default_value = 1.2
    bump = k.add("Bump")
    bump.inputs["Distance"].default_value = .035
    k.join(height, bump.inputs["Height"]); k.join(nm.outputs[0], bump.inputs["Normal"])
    k.join(bump.outputs[0], k.b.inputs["Normal"])
    return k.m


def tree_material(part, bark):
    k = Nodes(part)
    if part == "Bark":
        k.join(k.mix("MULTIPLY", 1.0, k.picture(SCANS / bark / "colour.jpg", False), (.85, .80, .74, 1)), k.b.inputs["Base Color"])
        k.b.inputs["Roughness"].default_value = .88
        bump = k.add("Bump"); bump.inputs["Distance"].default_value = .09
        k.join(k.picture(SCANS / bark / "height.png", True), bump.inputs["Height"]); k.join(bump.outputs[0], k.b.inputs["Normal"])
        return k.m
    c = k.add("VertexColor"); s = k.add("SeparateColor"); k.join(c.outputs[0], s.inputs[0])
    ramp = k.add("ValToRGB")
    tones = {"Leaf": [(0, (.075, .10, .022, 1)), (.72, (.16, .18, .035, 1)), (.93, (.36, .24, .04, 1)), (1, (.40, .16, .03, 1))],
             "Beard": [(0, (.07, .085, .06, 1)), (1, (.17, .19, .13, 1))], "Needle": [(0, (.012, .028, .014, 1)), (1, (.045, .075, .030, 1))]}[part]
    while len(ramp.color_ramp.elements) < len(tones):
        ramp.color_ramp.elements.new(.5)
    for e, (at, col) in zip(ramp.color_ramp.elements, tones):
        e.position, e.color = at, col
    k.join(s.outputs[0], ramp.inputs[0])
    col = ramp.outputs[0]
    if part == "Leaf":
        col = k.mix("MULTIPLY", 1.0, col, k.mix("ADD", 1.0, k.picture(trees / "leaf.png", False), (.35, .35, .35, 1)))
    glow = k.add("BsdfTranslucent"); k.join(k.mix("MULTIPLY", 1.0, col, (1.6, 1.7, .8, 1)), glow.inputs[0])
    both = k.add("MixShader"); both.inputs[0].default_value = .45 if part == "Leaf" else .2
    k.join(col, k.b.inputs["Base Color"]); k.b.inputs["Roughness"].default_value = .5
    k.join(k.b.outputs[0], both.inputs[1]); k.join(glow.outputs[0], both.inputs[2]); k.join(both.outputs[0], k.o.inputs[0])
    return k.m


def guild_material():
    k = Nodes("Guild")
    paint, s = k.add("VertexColor"), k.add("SeparateColor")
    k.join(paint.outputs[0], s.inputs[0])
    stone = k.mix("MULTIPLY", 1.0, k.picture(SCANS / "mossy_rock/colour.jpg", False), (.42, .42, .40, 1))
    high = k.picture(SCANS / "mossy_rock/height.png", True)
    moss = k.mix("MIX", high, (.018, .028, .008, 1), (.075, .095, .025, 1))
    much = k.maths("MINIMUM", k.maths("MAXIMUM", k.maths("MULTIPLY", k.maths("SUBTRACT", k.maths("ADD", s.outputs[0], k.maths("MULTIPLY", high, .5)), .62), 3.0), 0.0), 1.0)
    k.join(k.mix("MIX", much, stone, moss), k.b.inputs["Base Color"])
    k.b.inputs["Roughness"].default_value = .85
    bump = k.add("Bump"); bump.inputs["Distance"].default_value = .06
    k.join(high, bump.inputs["Height"]); k.join(bump.outputs[0], k.b.inputs["Normal"])
    return k.m


def water_material():
    k = Nodes("Water")
    k.b.inputs["Base Color"].default_value = (.30, .36, .27, 1)
    k.b.inputs["Roughness"].default_value = .03
    k.b.inputs["IOR"].default_value = 1.33
    k.b.inputs["Transmission Weight"].default_value = 1
    n = k.add("TexNoise"); n.inputs["Scale"].default_value = 3.2; n.inputs["Detail"].default_value = 5
    stretch = k.add("Mapping"); stretch.inputs["Scale"].default_value = (1.7, .7, 1)
    k.join(k.add("NewGeometry").outputs["Position"], stretch.inputs[0]); k.join(stretch.outputs[0], n.inputs[0])
    bump = k.add("Bump"); bump.inputs["Distance"].default_value = .03; bump.inputs["Strength"].default_value = .55
    k.join(n.outputs[0], bump.inputs["Height"]); k.join(bump.outputs[0], k.b.inputs["Normal"])
    # Light goes through, or the bed would be black without caustics.
    clear = k.add("BsdfTransparent"); clear.inputs[0].default_value = (.62, .68, .55, 1)
    both = k.add("MixShader"); k.join(k.add("LightPath").outputs["Is Shadow Ray"], both.inputs[0])
    k.join(k.b.outputs[0], both.inputs[1]); k.join(clear.outputs[0], both.inputs[2]); k.join(both.outputs[0], k.o.inputs[0])
    return k.m


# ---- shapes

def mesh(name, points, quads, material, colours={}):
    me = bpy.data.meshes.new(name)
    me.vertices.add(len(points)); me.vertices.foreach_set("co", points.astype("f4").ravel())
    me.loops.add(quads.size); me.loops.foreach_set("vertex_index", quads.astype("i4").ravel())
    me.polygons.add(len(quads)); me.polygons.foreach_set("loop_start", np.arange(0, quads.size, 4, dtype="i4"))
    for key, c in colours.items():
        a = me.color_attributes.new(key, "FLOAT_COLOR", "POINT")
        a.data.foreach_set("color", c.astype("f4").ravel())
    me.materials.append(material)
    me.update(); me.validate()
    me.polygons.foreach_set("use_smooth", np.ones(len(quads), bool))
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)
    return ob


def grid(rows, cols, keep=None):
    i, j = np.mgrid[0:rows - 1, 0:cols - 1]
    q = np.stack([i * cols + j, i * cols + j + 1, (i + 1) * cols + j + 1, (i + 1) * cols + j], -1)
    return q[keep] if keep is not None else q.reshape(-1, 4)


def flat(c, last=1.0):
    return np.concatenate([c.reshape(-1, 3), np.full((c.size // 3, 1), last)], 1)


def shapes_of(name):
    """The parts of a scan, by name, their own place in the file taken out."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(next((SCANS / name).glob("*.gltf"))))
    bpy.context.view_layer.update()
    out = {}
    for ob in set(bpy.data.objects) - before:
        if ob.type == "MESH":
            turn = ob.matrix_world.to_3x3().to_4x4()
            ob.data.transform(turn)
            z = min(v.co.z for v in ob.data.vertices)
            if name.startswith(("rock", "bark", "dead", "dry", "tree")):
                xy = sum((v.co for v in ob.data.vertices), Vector()) / len(ob.data.vertices)
                ob.data.transform(Matrix.Translation((-xy.x, -xy.y, -z)))
            out[ob.name.replace("_LOD0", "")] = ob.data
        for c in list(ob.users_collection):
            c.objects.unlink(ob)
    return out


def tree(path, bark):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    ob = next(o for o in set(bpy.data.objects) - before if o.type == "MESH")
    for i, m in enumerate(ob.data.materials):
        part = m.name.split(".")[0]
        key = f"{part} {bark}"
        ob.data.materials[i] = made.setdefault(key, None) or made.update({key: tree_material(part, bark)}) or made[key]
    ob.data.transform(ob.matrix_world.to_3x3().to_4x4())
    scene.collection.objects.unlink(ob)
    return ob.data


def many(name, me, rows):
    """Copies by geometry nodes would be neater; plain linked objects are quick enough."""
    for n, e, up, yaw, size, tx, ty in rows:
        count[0] += 1                     # equal names would be searched for one by one
        ob = bpy.data.objects.new(f"c{count[0]}", me)
        ob.matrix_world = Matrix.LocRotScale(Vector(to(n, e, up)), Euler((tx, ty, -yaw), "YXZ"), Vector((size,) * 3))
        holder.objects.link(ob)


made, count = {}, [0]
BEGUN = time.time()
holder = bpy.data.collections.new("strewn")
scene.collection.children.link(holder)
eye, look, lens = VIEWS[view]
# Copies far from the eye or behind it are left out, to save memory.
ahead = np.array(look[:2]) - eye[:2]
ahead = ahead / np.linalg.norm(ahead)


def seen(rows, far, side=.95):
    d = rows[:, :2] - np.array(eye[:2])
    along, off = d @ ahead, abs(d @ np.array([-ahead[1], ahead[0]]))
    return rows[(along > -1.5) & (along < far) & (off < along * side + 3)]


g = {k[2:]: data[k] for k in data.files if k.startswith("g_")}

up, layers = g["up"], g["layers"]
m = up.shape[0]
axis = np.linspace(-patch.SIDE / 2, patch.SIDE / 2, m)
E, N = np.meshgrid(axis, axis)
soil = ground_material()
damp = 1 - patch.smooth(g["shore"], .05, .75)
mesh("ground", np.stack([E, N, up - 114], -1).reshape(-1, 3), grid(m, m), soil,
     {"layers": flat(layers[..., 1:]), "damp": flat(np.repeat(damp[..., None], 3, -1))})
wet = np.pad(g["shore"] < .9, 0)[:-1, :-1]
mesh("water", np.stack([E, N, np.full_like(E, patch.WATER - 114)], -1).reshape(-1, 3), grid(m, m, wet), water_material())

# The land around, from the heights of the map.
h = patch.heights()
far = 280
a = np.arange(-far, far + 1, 1.0)
FE, FN = np.meshgrid(a, a)
fu = patch.height_at(h, FN + MN, FE + ME) - 114
hole = np.maximum(abs(FE + .5), abs(FN + .5))[:-1, :-1] > patch.SIDE / 2 - 1.5
cover = patch.Around().layers(FN + MN, FE + ME)
mesh("far", np.stack([FE, FN, fu - .02], -1).reshape(-1, 3), grid(len(a), len(a), hole), soil, {"layers": flat(cover), "damp": flat(np.zeros(FE.shape + (3,)))})

parts = {}
for scan in ("grass_medium_01", "grass_medium_02", "fern_02", "celandine_01", "nettle_plant", "rock_moss_set_02", "dry_branches_medium_01", "bark_debris_01",
             "dead_tree_trunk_02", "tree_stump_01"):
    parts.update(shapes_of(scan))
TINT = {"grass_medium_01": (.95, 1.0, .58, 1), "grass_medium_02": (.90, .88, .52, 1), "fern_02": (.75, .85, .50, 1), "rock_moss_set_02": (.62, .62, .60, 1),
        "dead_tree_trunk_02": (.60, .55, .5, 1), "tree_stump_01": (.6, .56, .5, 1), "nettle_plant": (.6, .66, .45, 1), "celandine_01": (.65, .7, .5, 1)}
for mat in bpy.data.materials:
    tint = next((v for k, v in TINT.items() if mat.name.startswith(k)), None)
    if tint and mat.use_nodes:
        b = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        came = b.inputs["Base Color"].links
        if came:
            x = mat.node_tree.nodes.new("ShaderNodeMix"); x.data_type = "RGBA"; x.blend_type = "MULTIPLY"; x.inputs[0].default_value = 1
            mat.node_tree.links.new(came[0].from_socket, x.inputs[6]); x.inputs[7].default_value = tint
            mat.node_tree.links.new(x.outputs[2], b.inputs["Base Color"])
        cut = SCANS / next((k for k in TINT if mat.name.startswith(k)), "") / "textures/alpha.png"
        if cut.is_file():
            hole = mat.node_tree.nodes.new("ShaderNodeTexImage"); hole.image = bpy.data.images.load(str(cut), check_existing=True)
            hole.image.colorspace_settings.name = "Non-Color"
            mat.node_tree.links.new(hole.outputs[0], b.inputs["Alpha"])
for name, make in guild.SHAPES.items():
    write({"Guild": make()}, where / f"{name}.glb")
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(where / f"{name}.glb"))
    ob = next(o for o in set(bpy.data.objects) - before if o.type == "MESH")
    # From x north, y up, z east to x east, y north, z up.
    ob.data.transform(Matrix(((0, 1, 0, 0), (1, 0, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1))) @ Matrix(((1, 0, 0, 0), (0, -1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1))) @ ob.matrix_world.to_3x3().to_4x4())
    ob.data.materials[0] = made.get("Guild") or made.setdefault("Guild", guild_material())
    scene.collection.objects.unlink(ob)
    parts[name] = ob.data
parts["fir_2"] = tree(trees / "fir_2.glb", "jolcham_oak_bark_01")
missing = []
for key in data.files:
    if key.startswith("s_"):
        name = key[2:]
        if name in parts:
            many(name, parts[name], seen(data[key], 115 if name.startswith(("grass_medium_02_e", "grass_medium_02_d", "fern", "tree", "dead")) else 170 if "rock" in name or "guild" in name or "fir" in name else 32 if "grass" in name else 45))
        elif name != "fallen_leaf":
            missing.append(name)
print("missing", missing, list(parts)[:60] if missing else "")

oaks = [tree(trees / f"oak_{k}.glb", "jolcham_oak_bark_01") for k in (1, 2, 3)]
firs = [tree(trees / f"fir_{k}.glb", "jolcham_oak_bark_01") for k in (1, 2, 3)]
for kind, shapes, size in (("oak", oaks, .62), ("birch", oaks[2:], .75), ("pine", firs, .8)):
    rows = data["t_" + kind]
    for i, r in enumerate(seen(np.concatenate([rows, np.zeros((len(rows), 2))], 1), 170, 1.0)):
        mine = np.hypot(r[0] - data["oak"][0], r[1] - data["oak"][1]) < .1
        r[3] = math.radians(r[3]) + (0 if not mine else 2.2)
        r[4] = 1.0 if mine else size * min(r[4], 1.6)
        many(kind, shapes[0] if mine else shapes[i % len(shapes)], [r])

# Fallen leaves are one mesh.
rows = data["s_fallen_leaf"]
me = bpy.data.meshes.new("leaf")
me.from_pydata([(-.26, 0, .04), (0, -.5, 0), (.26, 0, .05), (0, .5, .06)], [], [(0, 1, 2, 3)])
dead = Nodes("Dead"); info = dead.add("ObjectInfo"); ramp = dead.add("ValToRGB")
ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (.10, .045, .015, 1), (.34, .17, .05, 1)
dead.join(info.outputs["Random"], ramp.inputs[0]); dead.join(ramp.outputs[0], dead.b.inputs["Base Color"])
me.materials.append(dead.m)
many("leaf", me, seen(rows, 18))

# ---- light, eye, picture

world = bpy.data.worlds.new("sky"); scene.world = world
world.use_nodes = True
sky = world.node_tree.nodes.new("ShaderNodeTexSky")
sky.sun_elevation, sky.sun_rotation, sky.sun_disc = math.radians(20), math.radians(-68), False
back = world.node_tree.nodes["Background"]
world.node_tree.links.new(sky.outputs[0], back.inputs[0])
back.inputs[1].default_value = .115
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 4.2, .03, (1.0, .70, .42)
sun.rotation_euler = Euler((math.radians(90 - 20), 0, math.radians(180 + 68)))
scene.collection.objects.link(sun)
cam = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
scene.collection.objects.link(cam); scene.camera = cam
at, aim = Vector(to(eye[0], eye[1], 114 + eye[2])), Vector(to(look[0], look[1], 114 + look[2]))
cam.location, cam.rotation_euler = at, (aim - at).to_track_quat("-Z", "Y").to_euler()
cam.data.lens, cam.data.clip_end, cam.data.clip_start = lens, 2000, .05
r = scene.render
r.engine = "CYCLES"
c = scene.cycles
c.device, c.samples, c.use_denoising, c.max_bounces, c.transparent_max_bounces = "CPU", samples, True, 6, 24
c.use_adaptive_sampling, c.adaptive_threshold, c.caustics_reflective, c.caustics_refractive = True, .03, False, False
r.resolution_x, r.resolution_y, r.use_persistent_data = width, width * 9 // 16, False
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Medium High Contrast"
scene.view_settings.exposure = 1.05
r.filepath = out
START = time.time()
print('line ready', START - BEGUN, count)
bpy.ops.render.render(write_still=True)
print('line render', time.time() - START)

# Mist: a second quick picture of how far everything is, laid over the first.
k = Nodes("Mist")
away = k.add("CameraData").outputs["View Distance"]
glow = k.add("Emission")
k.join(k.maths("SUBTRACT", 1.0, k.maths("EXPONENT", k.maths("DIVIDE", k.maths("MULTIPLY", away, -1.0), 105.0))), glow.inputs["Strength"])
k.join(glow.outputs[0], k.o.inputs[0])
scene.view_layers[0].material_override = k.m
c.samples, c.use_denoising, back.inputs[1].default_value, sun.hide_render = 4, False, 0, True
back.inputs[0].links and world.node_tree.links.remove(back.inputs[0].links[0])
scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure = "Raw", "None", 0
r.filepath = out + ".mist.png"
bpy.ops.render.render(write_still=True)
from PIL import Image  # noqa: E402
picture = np.asarray(Image.open(out).convert("RGB")).astype("f4") / 255
mist = np.asarray(Image.open(r.filepath).convert("L")).astype("f4")[..., None] / 255
sky_ = mist < .004
mist = np.clip(mist * 1.1, 0, .86)
# Warmer towards the sun, on the left.
x = np.linspace(1, 0, picture.shape[1])[None, :, None] ** 1.5
fog = np.array([.40, .45, .47]) * (1 - x) + np.array([.80, .62, .42]) * x
y = np.linspace(0, 1, picture.shape[0])[:, None, None]
low = np.clip(1 - abs(y - .5) / .75, 0, 1) ** .8 * .72
mist = np.where(sky_, low, mist)
Image.fromarray((np.clip(picture * (1 - mist) + fog * mist, 0, 1) * 255).astype("u1")).save(out)
Path(r.filepath).unlink()

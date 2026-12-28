"""The parts of tools as the menus lay them on each other: haft, then binding, then head, all of one shape seen by one eye.

    python tool_pictures.py OUT [NAME...]        such as head.felling.iron haft.axe.oak bind.axe.rope line.head.felling
    python tool_pictures.py OUT --part 0 4       every fourth of all of them, for several at once
    python tool_pictures.py OUT --whole axe.felling.steel.oak.rope     one put together, to look at
    python tool_pictures.py OUT --goods          the plain tools as goods, for art/large and art/parts, then
                                                 menu_pictures.py --small
    python tool_pictures.py OUT --list           layers.json: where each lies in the square of its shape

FF_SURFACES as for make.py. A layer leaves out what the parts below it hide, and brings the shadow that it throws on them.
"""
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "kit")]
import kit  # noqa: E402
import make  # noqa: E402
import menu_parts  # noqa: E402
import menu_pictures as pictures  # noqa: E402
import tool_parts as parts  # noqa: E402

WIDE = 1024
WAY = Vector((-.26, .34, 1)).normalized()       # from the tool to the eye
ROLL = math.radians(40)                        # the head is at the upper right
METALS = ("iron", "copper", "bronze", "steel", "brass", "silver", "gold", "crucible", "damask", "sky", "lead")
HAFTS = ("oak", "birch", "pine", "iron", "steel", "carved", "brass")
BINDINGS = ("rope", "leather", "linen", "wool", "silk", "silver", "sky")
SHAPES = tuple(parts.LINES)
TOOL = {head: parts.shape_of(tool, head) for tool, heads in parts.HEADS.items() for head in heads}
BUILD = {head: build for heads in parts.HEADS.values() for head, build in heads.items()}


def eye():
    up = (Vector((0, 1, 0)) - WAY * WAY.y).normalized()
    look = Matrix((up.cross(WAY), up, WAY)).transposed().to_4x4()
    return look @ Matrix.Rotation(ROLL, 4, "Z")


# ------------------------------------------------------------------------------------------------ what it is of

class Paint:
    """Shorter words for the nodes of a material."""
    def __init__(self, material):
        material.use_nodes = True
        self.tree = material.node_tree
        self.tree.nodes.clear()
        self.shade = self.node("BsdfPrincipled")
        self.link(self.shade.outputs[0], self.node("OutputMaterial").inputs[0])

    def node(self, kind, **sets):
        new = self.tree.nodes.new("ShaderNode" + kind)
        for key, value in sets.items():
            setattr(new, key, value)
        return new

    def link(self, a, b):
        self.tree.links.new(a, b)

    def put(self, slot, value):
        if hasattr(value, "is_output"):
            self.link(value, slot)
        else:
            slot.default_value = value

    def math(self, kind, a, b=0.0, c=0.0, tight=False):
        new = self.node("Math", operation=kind, use_clamp=tight)
        for slot, value in zip(new.inputs, (a, b, c)):
            self.put(slot, value)
        return new.outputs[0]

    def span(self, value, low, high, a=0.0, b=1.0):
        new = self.node("MapRange", interpolation_type="SMOOTHSTEP")
        for slot, one in zip(new.inputs, (value, low, high, a, b)):
            self.put(slot, one)
        return new.outputs[0]

    def mix(self, share, a, b, kind="MIX"):
        new = self.node("Mix", data_type="RGBA", blend_type=kind)
        for slot, value in ((0, share), (6, a), (7, b)):
            self.put(new.inputs[slot], (*value, 1) if isinstance(value, tuple) and len(value) == 3 else value)
        return new.outputs[2]

    def where(self, stretch=(1, 1, 1), turn=(0, 0, 0)):
        map_ = self.node("Mapping")
        self.link(self.node("TexCoord").outputs["Object"], map_.inputs[0])
        map_.inputs["Scale"].default_value, map_.inputs["Rotation"].default_value = stretch, turn
        return map_.outputs[0]

    def noise(self, size, detail=3.0, where=None, off=0.0, rough=.55):
        new = self.node("TexNoise")
        self.link(where or self.where(), new.inputs["Vector"])
        new.inputs["Scale"].default_value, new.inputs["Detail"].default_value = size, detail
        new.inputs["Roughness"].default_value, new.inputs["Distortion"].default_value = rough, off
        return new.outputs[0]

    def cells(self, size, where=None):
        new = self.node("TexVoronoi", feature="SMOOTH_F1")
        self.link(where or self.where(), new.inputs["Vector"])
        new.inputs["Scale"].default_value, new.inputs["Smoothness"].default_value = size, .55
        return new.outputs["Distance"]

    def near(self):
        """How close to a ground edge, 1 at it."""
        return self.node("Attribute", attribute_name="near").outputs["Fac"]

    def hollow(self, far=.006):
        """1 where dirt stays, 0 on what sticks out."""
        new = self.node("AmbientOcclusion", samples=6)
        new.inputs["Distance"].default_value = far
        return self.math("SUBTRACT", 1.0, new.outputs["AO"], tight=True)

    def bump(self, *layers):
        """(height 0 to 1, metres)"""
        last = None
        for height, deep in layers:
            new = self.node("Bump")
            new.inputs["Strength"].default_value, new.inputs["Distance"].default_value = 1, deep
            self.link(height, new.inputs["Height"])
            if last:
                self.link(last, new.inputs["Normal"])
            last = new.outputs[0]
        self.link(last, self.shade.inputs["Normal"])

    def of(self, colour, rough, metal=1.0):
        self.put(self.shade.inputs["Base Color"], (*colour, 1) if isinstance(colour, tuple) else colour)
        self.put(self.shade.inputs["Roughness"], rough)
        self.shade.inputs["Metallic"].default_value = metal


# The metal as it comes from the fire, its ground edge, how rough each is, how deep the hammer went, what stays in hollows.
PLAIN = {
    "iron": ((.105, .100, .098), (.56, .55, .54), .40, .22, .00042, (.030, .024, .020)),
    "copper": ((.62, .235, .115), (.93, .50, .33), .27, .14, .00030, (.10, .035, .020)),
    "bronze": ((.42, .245, .085), (.86, .60, .29), .32, .16, .00010, (.045, .040, .022)),
    "steel": ((.34, .35, .365), (.74, .75, .77), .27, .13, .00006, (.05, .05, .055)),
    "brass": ((.74, .47, .135), (.95, .72, .33), .19, .10, .00005, (.16, .085, .020)),
    "silver": ((.80, .79, .76), (.95, .945, .93), .20, .10, .00022, (.09, .085, .085)),
    "gold": ((.93, .57, .155), (1.0, .74, .32), .18, .09, .00016, (.36, .15, .025)),
    "lead": ((.150, .158, .175), (.36, .37, .39), .52, .36, .00050, (.060, .062, .070)),
}


def metal(material, kind, ground):
    """`ground`: the bright edge that the stone has left."""
    p = Paint(material)
    near = p.near()
    scratch = p.noise(1, 2, p.where((900, 26, 900)))
    if kind in PLAIN:
        raw, bright, rough, smooth, deep, dirt = PLAIN[kind]
        cloud = p.noise(34, 4)
        colour = p.mix(p.span(cloud, .35, .70), tuple(c * .80 for c in raw), tuple(min(1, c * 1.22) for c in raw))
        if ground:
            colour = p.mix(p.span(scratch, .3, .75), tuple(c * .86 for c in bright), bright)
        else:
            colour = p.mix(p.math("MULTIPLY", p.span(near, .80, 1.0), .55), colour, bright)
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.5, tight=True), colour, dirt)
        p.of(colour, p.math("MULTIPLY_ADD", scratch if ground else cloud, .12, (smooth if ground else rough) - .06))
        if ground:
            p.bump((scratch, .000016))
        else:
            p.bump((p.cells(88), deep), (p.noise(420, 3), .000045), (scratch, .000012))
    elif kind == "crucible":
        # Tempered: straw at the edge, then purple, then blue, as the heat ran.
        run = p.math("ADD", near, p.math("MULTIPLY_ADD", p.noise(38, 2), .16, -.08))
        ramp = p.node("ValToRGB")
        ramp.color_ramp.interpolation = "B_SPLINE"
        for spot, colour in ((.0, (.075, .082, .100)), (.30, (.055, .085, .150)), (.50, (.050, .120, .330)), (.64, (.200, .070, .300)),
                             (.76, (.460, .170, .130)), (.88, (.720, .500, .210)), (1.0, (.78, .74, .62))):
            stop = ramp.color_ramp.elements.new(spot) if spot not in (0.0, 1.0) else ramp.color_ramp.elements[int(spot)]
            stop.color = (*colour, 1)
        p.link(run, ramp.inputs[0])
        p.of((.80, .79, .74) if ground else ramp.outputs[0], .10 if ground else p.math("MULTIPLY_ADD", scratch, .10, .12))
        p.bump((scratch, .000012))
    elif kind == "damask":
        # Hundreds of layers folded and twisted, etched so that they show.
        bend = p.node("VectorMath", operation="MULTIPLY_ADD")
        drift = p.node("TexNoise")
        p.link(p.where(), drift.inputs["Vector"])
        drift.inputs["Scale"].default_value, drift.inputs["Detail"].default_value = 44, 2.6
        p.link(drift.outputs[1], bend.inputs[0])
        bend.inputs[1].default_value = (.026,) * 3
        p.link(p.where(), bend.inputs[2])
        split = p.node("SeparateXYZ")
        p.link(bend.outputs[0], split.inputs[0])
        wave = p.math("SINE", p.math("MULTIPLY", p.math("ADD", split.outputs[1], p.math("MULTIPLY", split.outputs[0], .35)), 3100))
        fine = p.span(wave, -.95, .95)
        dark, light = ((.46, .47, .49), (.82, .83, .84)) if ground else ((.085, .088, .097), (.40, .41, .43))
        colour = p.mix(fine, dark, light)
        if not ground:
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.2, tight=True), colour, (.02, .02, .024))
        p.of(colour, p.math("MULTIPLY_ADD", fine, -.16, .34 if not ground else .26))
        p.bump((fine, .00006), (scratch, .000008))
    elif kind == "sky":
        # Iron from the sky cooled for a million years: long crystals cross in three ways.
        lines = None
        for way, off in ((8, 0), (68, 3), (128, 7)):
            map_ = p.where((1 / 16, 1 / 300, 1 / 90), (0, 0, math.radians(way)))
            map_.node.vector_type = "TEXTURE"
            map_.node.inputs["Location"].default_value = (off, off, off)
            band = p.noise(1, 0, map_, rough=.4)
            band = p.span(p.math("ABSOLUTE", p.math("SUBTRACT", band, .5)), .010, .030, 1.0, 0.0)
            lines = p.math("MAXIMUM", lines, p.math("MULTIPLY", band, .55 + off * .05)) if lines else band
        field = p.span(p.noise(70, 2), .35, .65)
        dark = p.mix(field, (.055, .075, .110), (.105, .130, .175))
        colour = p.mix(lines, dark, (.42, .50, .62))
        if ground:
            colour = p.mix(.72, colour, (.80, .86, .93))
        else:
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.2, tight=True), colour, (.012, .016, .026))
        p.of(colour, p.math("MULTIPLY_ADD", lines, -.14, .30 if not ground else .20))
        p.bump((lines, .00005), (scratch, .000010))


def scanned(material, name, metres, tint=(1, 1, 1), flat=0.0, contrast=1.0, rough=None, sheen=0.0, deep=.6, bare=None, soot=.7):
    """A scan along the piece, with its own colour bent to another."""
    p = Paint(material)
    map_ = p.node("Mapping")
    p.link(p.node("UVMap", uv_map="UVMap").outputs[0], map_.inputs[0])
    map_.inputs["Scale"].default_value = (1 / metres, 1 / metres, 1)
    scan, normal, orm = (p.node("TexImage", image=make.picture(name, end)) for end in ("colour", "normal", "orm"))
    for one in (scan, normal, orm):
        p.link(map_.outputs[0], one.inputs[0])
    small = np.asarray(Image.open(make.SURFACES / f"{name}_colour.png").convert("RGB").resize((64, 64)), "f4").reshape(-1, 3) / 255
    mean = (np.where(small <= .04045, small / 12.92, ((small + .055) / 1.055) ** 2.4)).mean(0)
    own = p.node("Mix", data_type="RGBA", clamp_factor=False)
    own.inputs[0].default_value = contrast
    own.inputs[6].default_value = (*map(float, mean), 1)
    p.link(scan.outputs[0], own.inputs[7])
    colour = p.mix(1.0, own.outputs[2], tint, "MULTIPLY")
    if bare:
        colour = p.mix(flat, colour, bare)
    colour = p.mix(p.math("MULTIPLY", p.hollow(.004), soot, tight=True), colour, p.mix(1.0, colour, (.18, .13, .10), "MULTIPLY"))
    p.of(colour, rough if rough is not None else p.node("SeparateColor").outputs[1], 0.0)
    if rough is None:
        p.link(orm.outputs[0], next(n for n in p.tree.nodes if n.type == "SEPARATE_COLOR").inputs[0])
    lift = p.node("NormalMap")
    lift.inputs["Strength"].default_value = deep
    p.link(normal.outputs[0], lift.inputs["Color"])
    p.link(lift.outputs[0], p.shade.inputs["Normal"])
    p.shade.inputs["Sheen Weight"].default_value = sheen
    p.shade.inputs["Sheen Roughness"].default_value = .4


WOODS = {"oak": ((1.30, .92, .60), 1.35, .42), "birch": ((2.55, 2.15, 1.62), .62, .40), "pine": ((2.30, 1.52, .72), 1.0, .46),
         "carved": ((.62, .36, .21), 1.2, .30)}
HAFT_METALS = {"iron": "iron", "steel": "steel", "brass": "brass"}


def dress(of, haft_kind=None):
    """of: what the head is forged from."""
    for material in list(bpy.data.materials):
        name = material.name.split(".")[0]
        if name in ("metal", "edge"):
            metal(material, of or "iron", name == "edge")
        elif name == "wood":
            tint, contrast, rough = WOODS.get(haft_kind, WOODS["oak"])
            scanned(material, "oak", .55, tint, contrast=contrast, rough=rough, deep=.45)
        elif name == "fitting":
            metal(material, "brass" if haft_kind == "carved" else "iron", False)
        elif name == "haft_metal":
            metal(material, HAFT_METALS.get(haft_kind, "iron"), False)
        elif name == "rope":
            scanned(material, "rope", .30, (1.5, 1.25, .92), contrast=.35, rough=.85, sheen=.3, deep=.25)
        elif name == "leather":
            scanned(material, "leather", .35, (.95, .62, .42), rough=.48, deep=.9)
        elif name == "linen":
            scanned(material, "linen", .16, (1.5, 1.38, 1.15), rough=.88, sheen=.4, deep=1)
        elif name == "wool":
            scanned(material, "wool", .16, (1.25, 1.16, 1.02), rough=.95, sheen=.8, deep=1)
        elif name in ("silk", "silk_under"):
            scanned(material, "linen", .05, (1, 1, 1), flat=.9, rough=.34 if name == "silk" else .7, sheen=.5, deep=.35,
                    bare=(.62, .50, .30) if name == "silk" else (.030, .018, .016), soot=1)
        elif name in ("silver", "sky"):
            metal(material, name, name == "sky")


def nearness():
    """Tells every point of a head how far it is from the ground edge."""
    for thing in [t for t in bpy.context.scene.objects if t.type == "MESH"]:
        mesh = thing.data
        edge = [i for i, m in enumerate(mesh.materials) if m and m.name.split(".")[0] == "edge"]
        points = np.empty(len(mesh.vertices) * 3, "f4")
        mesh.vertices.foreach_get("co", points)
        points = points.reshape(-1, 3)
        at = sorted({v for f in mesh.polygons if f.material_index in edge for v in f.vertices}) if edge and len(mesh.materials) > 1 else []
        near = np.zeros(len(points), "f4")
        if at:
            far = np.linalg.norm(points[:, None] - points[at][None], axis=2).min(1)
            near = np.clip(1 - far / .085, 0, 1)
        mesh.attributes.new("near", "FLOAT", "POINT").data.foreach_set("value", near)


# ------------------------------------------------------------------------------------------------ the eye

def frame_of(shape):
    """The square, seen from the eye, that holds everything that this shape of haft can carry."""
    known = frame_of.known
    if shape not in known:
        back = eye().inverted()
        low, high = np.full(2, 1e9), np.full(2, -1e9)
        kit.clear()
        parts.haft(shape, "oak")
        for head in (h for h, s in TOOL.items() if s == shape):
            BUILD[head]()
        bpy.context.view_layer.update()
        deps = bpy.context.evaluated_depsgraph_get()
        turn = np.array(back)
        for thing in bpy.context.scene.objects:
            ready = thing.evaluated_get(deps).to_mesh()
            points = np.empty(len(ready.vertices) * 3, "f4")
            ready.vertices.foreach_get("co", points)
            seen = (turn[:3, :3] @ np.array(thing.matrix_world)[:3, :3] @ points.reshape(-1, 3).T).T + (turn @ np.array(thing.matrix_world))[:3, 3]
            low, high = np.minimum(low, seen[:, :2].min(0)), np.maximum(high, seen[:, :2].max(0))
        middle, half = (low + high) / 2, (high - low).max() / 2 * 1.04
        known[shape] = (float(middle[0]), float(middle[1]), float(half))
    return known[shape]


frame_of.known = {}


def ready(shape, wide, rays=48, frame=None):
    scene = bpy.context.scene
    x, y, half = frame or frame_of_kept(shape)
    camera = bpy.data.cameras.new("eye")
    camera.type, camera.ortho_scale, camera.clip_start, camera.clip_end = "ORTHO", half * 2, .01, 10
    holder = bpy.data.objects.new("eye", camera)
    holder.matrix_world = eye() @ Matrix.Translation((x, y, 3))
    scene.collection.objects.link(holder)
    scene.camera = holder
    look = holder.matrix_world.to_quaternion()

    def sun(power, colour, way, soft):
        light = bpy.data.lights.new("sun", "SUN")
        light.energy, light.color, light.angle = power, colour, soft
        thing = bpy.data.objects.new("sun", light)
        thing.rotation_euler = (look @ Vector(way).normalized()).to_track_quat("Z", "Y").to_euler()
        scene.collection.objects.link(thing)
    sun(4.2, (1, .93, .84), (-.55, .75, .7), .10)
    sun(2.4, (.72, .84, 1), (.8, .5, -.35), .2)
    pictures.studio(scene, look)
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.max_bounces = rays, True, 4
    scene.cycles.use_adaptive_sampling, scene.cycles.adaptive_threshold = True, .03
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = wide
    scene.render.threads_mode, scene.render.threads = "FIXED", 1
    scene.view_settings.view_transform, scene.view_settings.look = "AgX", "AgX - Medium High Contrast"
    scene.view_settings.exposure = .25
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"
    return scene


KEPT = None


def frame_of_kept(shape):
    global KEPT
    if KEPT is None:
        file = HERE / "tool_frames.json"
        KEPT = json.loads(file.read_text("utf-8")) if file.exists() else {}
    if shape not in KEPT:
        raise SystemExit(f"no frame for {shape}: run --frames first")
    return KEPT[shape]


def shoot(scene, file, only=None):
    """only: the corner and size of the part of the square that is wanted, in shares."""
    if only:
        scene.render.use_border, scene.render.use_crop_to_border = True, False
        scene.render.border_min_x, scene.render.border_min_y, scene.render.border_max_x, scene.render.border_max_y = only
    scene.render.filepath = str(file)
    bpy.ops.render.render(write_still=True)
    return np.asarray(Image.open(file).convert("RGBA"))


def covered(things, shape, more=.05):
    """The part of the square that these things cover with a little around them: left, low, right, high in shares."""
    x, y, half = frame_of_kept(shape)
    turn = np.array(eye().inverted())
    bpy.context.view_layer.update()
    deps = bpy.context.evaluated_depsgraph_get()
    low, high = np.full(2, 1e9), np.full(2, -1e9)
    for thing in things:
        ready_ = thing.evaluated_get(deps).to_mesh()
        points = np.empty(len(ready_.vertices) * 3, "f4")
        ready_.vertices.foreach_get("co", points)
        whole_ = turn @ np.array(thing.matrix_world)
        seen = (whole_[:3, :3] @ points.reshape(-1, 3).T).T[:, :2] + whole_[:2, 3]
        low, high = np.minimum(low, seen.min(0)), np.maximum(high, seen.max(0))
    low, high = ((low - (x, y)) / half + 1) / 2 - more, ((high - (x, y)) / half + 1) / 2 + more
    return tuple(float(v) for v in (*low.clip(0, 1), *high.clip(0, 1)))


def built(kind, *names):
    """Builds what a layer is, and says what of the scene it is."""
    before = set(bpy.data.objects)
    if kind == "head":
        BUILD[names[0]]()
    elif kind == "haft":
        parts.haft(names[0], names[1])
    else:
        parts.binding(names[0], names[1])
    return [t for t in bpy.data.objects if t not in before]


def layer(out, name, wide=WIDE):
    kind, a, b = name.split(".")
    kit.clear(sum(map(ord, name)))
    shape = TOOL[a] if kind == "head" else a
    mine = built(kind, a, b)
    nearness()
    dress(b if kind == "head" else None, b if kind == "haft" else None)
    below = [] if kind == "haft" else built("haft", shape, "oak")
    only = covered(mine, shape)
    scene = ready(shape, wide)
    for thing in below:
        thing.is_holdout = True
    file = out / f"{name}.png"
    seen = shoot(scene, file, only)
    if below:
        seen = with_shadow(scene, out / f"{name}.shade.png", seen, mine, below, wide)
    file.unlink()
    keep(out, name, seen, wide)


def with_shadow(scene, file, seen, mine, below, wide):
    """What the part keeps from the ones under it: these are white once with it and once without."""
    white = bpy.data.materials.new("white")
    white.use_nodes = True
    shade = next(n for n in white.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    shade.inputs["Base Color"].default_value, shade.inputs["Roughness"].default_value = (.5, .5, .5, 1), 1
    for thing in below:
        thing.is_holdout = False
        thing.data.materials.clear()
        thing.data.materials.append(white)
    scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure = "Standard", "None", -1
    scene.render.resolution_x = scene.render.resolution_y = wide // 2
    for thing in mine:
        thing.visible_camera = False
    dark = shoot(scene, file).astype("f4")
    for thing in mine:
        thing.hide_render = True
    light = shoot(scene, file).astype("f4")
    file.unlink()
    share = ((dark[..., :3].mean(2) + 2) / (light[..., :3].mean(2) + 2)).clip(0, 1) ** 1.6
    share = np.where(light[..., 3] > 250, share, 1)
    share = np.asarray(Image.fromarray(((1 - share) * 255).astype("u1")).resize((wide, wide), Image.Resampling.BICUBIC), "f4") / 255
    share = np.where(share < .06, 0, share * .85)
    over = seen[..., 3].astype("f4") / 255
    alpha = over + (1 - over) * share
    rgb = seen[..., :3] * (over / np.maximum(alpha, 1e-4))[..., None]
    return np.dstack([rgb, alpha * 255]).round().astype("u1")


def outlined(out, name):
    """What is missing is a thin line of light: white here, the menu gives it its colour."""
    _, kind, *rest = name.split(".")
    kit.clear(sum(map(ord, name)))
    shape = TOOL[rest[0]] if kind == "head" else rest[0]
    built(kind, *rest)
    ids, normal, depth = pieces(out / f"{name}.png", frame_of_kept(shape), WIDE)
    drawn = np.rint(menu_parts.lines(ids, normal, depth) * 15) * 17
    keep(out, name, np.dstack([np.full((WIDE, WIDE, 3), 255), drawn]).astype("u1"), WIDE)


def keep(out, name, seen, wide):
    solid = seen[..., 3] > 3
    ys, xs = np.where(solid.any(1))[0], np.where(solid.any(0))[0]
    # On eighths, so that all layers still lie right on each other when they are drawn at an eighth of their size.
    x, y, x2, y2 = (int(v) for v in ((xs[0] - 2) // 8 * 8, (ys[0] - 2) // 8 * 8, -(-(xs[-1] + 3) // 8) * 8, -(-(ys[-1] + 3) // 8) * 8))
    x, y, x2, y2 = max(x, 0), max(y, 0), min(x2, wide), min(y2, wide)
    Image.fromarray(seen[y:y2, x:x2]).save(out / f"{name}.webp", quality=86, alpha_quality=88, method=6)
    (out / f"{name}.at").write_text(f"{x} {y} {x2 - x} {y2 - y} {wide}", "utf-8")
    print("done", name, x2 - x, y2 - y, (out / f"{name}.webp").stat().st_size, flush=True)


def assembled(name):
    """Everything of one tool in one scene. Says the shape of its haft."""
    head, of, haft, bind = name.split(".")
    kit.clear(sum(map(ord, name)))
    shape = TOOL[head]
    built("head", head)
    nearness()
    dress(of)
    for material in list(bpy.data.materials):
        material.name = "done_" + material.name
    built("haft", shape, haft)
    dress(of, haft)
    for material in list(bpy.data.materials):
        material.name = material.name if material.name.startswith("done_") else "done_" + material.name
    if bind != "bare":
        built("bind", shape, bind)
        dress(of, haft)
    return shape


def whole(out, name, wide=WIDE):
    """One tool, to judge the shapes by."""
    shoot(ready(assembled(name), wide, 24), out / f"whole.{name}.png")
    print("done", name, flush=True)


GOODS = {"felling_hatchet": "felling", "miners_pick": "mining", "field_sickle": "reaping_head", "digging_spade": "digging_head", "tuned_rod": "forked"}


def good(out, item):
    """The tool of the first parts as the good that comes from the bench: what `menu_pictures.py --large` and
    `menu_parts.py` make of all others, in the light of this page."""
    wide = pictures.LARGE
    shape = assembled(f"{GOODS[item]}.iron.oak.bare")
    x, y, half = frame_of_kept(shape)
    left, low, right, high = covered([t for t in bpy.context.scene.objects if t.type == "MESH"], shape, 0)
    frame = (x + (left + right - 1) * half, y + (low + high - 1) * half, max(right - left, high - low) * half * 1.05)
    (out / "large").mkdir(exist_ok=True)
    (out / "parts").mkdir(exist_ok=True)
    seen = shoot(ready(shape, wide, 48, frame), out / f"{item}.png")
    Image.fromarray(seen).save(out / "large" / f"item.{item}.webp", quality=88, alpha_quality=90, method=6)
    assembled(f"{GOODS[item]}.iron.oak.bare")
    ids, normal, depth = pieces(out / f"{item}.png", frame, wide)
    edges = np.rint(menu_parts.lines(ids, normal, depth) * 7) * 36.4
    Image.fromarray(np.dstack([ids, edges, np.zeros_like(ids)]).astype("u1")).save(out / "parts" / f"item.{item}.webp", lossless=True, method=6, quality=100)
    print("done", item, ids.max(), flush=True)


def pieces(file, frame, wide):
    """Which piece lies at each point of the square, which way it looks and how far it is."""
    x, y, half = frame
    menu_parts.LARGE = wide
    turn = (-WAY).to_track_quat("-Z", "Y").to_matrix().to_4x4() @ eye().inverted()
    for thing in bpy.context.scene.objects:
        thing.matrix_world = turn @ thing.matrix_world
    half /= 1.05
    colour, normal = menu_parts.render(file, False, 0, WAY, ((x - half, y - half, -.3), (x + half, y + half, .3)))
    return np.rint(colour[..., 0] * 255).astype("i4") * (colour[..., 3] > .5), normal, colour[..., 1]


def every():
    # only rods have heads of lead
    names = [f"head.{h}.{m}" for h in TOOL for m in METALS if m != "lead" or TOOL[h] == "rod"] + [f"haft.{s}.{k}" for s in SHAPES for k in HAFTS]
    names += [f"bind.{s}.{k}" for s in SHAPES for k in BINDINGS]
    return names + [f"line.head.{h}" for h in TOOL] + [f"line.haft.{s}.oak" for s in SHAPES] + [f"line.bind.{s}.{k}" for s in SHAPES for k in BINDINGS]


def main():
    out, *asked = sys.argv[1:]
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if asked[:1] == ["--frames"]:
        (HERE / "tool_frames.json").write_text(json.dumps({s: [round(v, 5) for v in frame_of(s)] for s in SHAPES}, indent=1) + "\n", "utf-8")
        return
    if asked[:1] == ["--list"]:
        at = {f.stem: [int(v) for v in f.read_text("utf-8").split()[:4]] for f in sorted(out.glob("*.at"))}
        lines = ",\n".join(f' "{name}": {json.dumps(place)}' for name, place in at.items())
        (out / "layers.json").write_text("{\n" + lines + "\n}\n", "utf-8")
        print(len(at), "places; missing:", [n for n in every() if n not in at][:20])
        return
    if asked[:1] == ["--goods"]:
        for one in asked[1:] or GOODS:
            good(out, one)
        return
    if asked[:1] == ["--whole"]:
        for one in asked[2:]:
            whole(out, one, int(asked[1]))
        return
    part, of = 0, 1
    if "--part" in asked:
        at = asked.index("--part")
        part, of = int(asked[at + 1]), int(asked[at + 2])
        del asked[at:at + 3]
    for name in (asked or [n for n in every() if not (out / f"{n}.webp").exists()])[part::of]:
        (outlined if name.startswith("line.") else layer)(out, name)


if __name__ == "__main__":
    main()

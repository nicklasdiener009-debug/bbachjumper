"""Everybody who isn't fighting, in Unreal: bodies on their skeleton, the own arms, what hands hold, and their materials.

Runs in the editor. The files come from people_files.py; the module FFPeople draws with the result.
"""
import json
import os
import struct

import unreal

from common import ASSETS, MODELS, bring, fail, fresh, picture, save
from graph import Graph
import tool_look

FOLDER = "/Game/Made/People"
FROM = os.path.join(MODELS, "people")
# Bodies, clothes and animals with a list of simpler ones made by Unreal, see `farther`.
FARTHER = ("beast_", "folk_", "villager", "player_", "armour_", "guild_")
# Of one colour each: (colour, roughness, metal). The names are those of the clothes models and the weapons.
PLAIN = {"linen": ((0.36, 0.30, 0.21), 0.9, 0.0), "quilt": ((0.30, 0.23, 0.14), 0.9, 0.0), "trouser": ((0.10, 0.08, 0.06), 0.9, 0.0),
         "leather": ((0.11, 0.055, 0.025), 0.6, 0.0), "hide": ((0.16, 0.09, 0.045), 0.7, 0.0), "hide_dark": ((0.07, 0.04, 0.022), 0.7, 0.0),
         "wood": ((0.22, 0.12, 0.05), 0.7, 0.0), "ash": ((0.40, 0.27, 0.14), 0.62, 0.0), "steel": ((0.45, 0.45, 0.46), 0.42, 1.0), "mail": ((0.22, 0.22, 0.23), 0.55, 1.0),
         "plate": ((0.30, 0.30, 0.32), 0.4, 1.0), "black": ((0.035, 0.035, 0.04), 0.35, 1.0), "iron_cast": ((0.07, 0.07, 0.075), 0.6, 1.0),
         "brass": ((0.65, 0.45, 0.17), 0.35, 1.0), "stone_rough": ((0.17, 0.16, 0.14), 0.85, 0.0), "void": ((0.002, 0.002, 0.002), 1.0, 0.0),
         "stone_gale": ((0.55, 0.75, 0.78), 0.15, 0.0), "stone_frost": ((0.30, 0.58, 0.90), 0.12, 0.0), "stone_ember": ((0.75, 0.16, 0.02), 0.5, 0.0),
         # The Smith and the Millwright; in assets/source/models/fine/figure_pictures.py, too.
         "oxblood": ((0.195, 0.029, 0.012), 0.63, 0.0),
         "verdigris": ((0.019, 0.117, 0.123), 0.59, 0.0),
         "binding": ((0.54, 0.273, 0.058), 0.52, 0.38),
         "goldwork": ((0.9, 0.6, 0.18), 0.32, 0.82),
         "coal": ((0.025, 0.013, 0.01), 0.68, 0.0),
         "auburn": ((0.16, 0.026, 0.008), 0.64, 0.0),
         "twill": ((0.055, 0.052, 0.05), 0.86, 0.0),
         "links": ((0.22, 0.22, 0.23), 0.55, 1.0),
         "gunmetal": ((0.0254, 0.0399, 0.06), 0.48, 0.35),
         "ironblue": ((0.0638, 0.1062, 0.139), 0.45, 0.42),
         "pewter": ((0.2271, 0.3021, 0.3345), 0.41, 0.52),
         "welt": ((0.7445, 0.3838, 0.0846), 0.4, 0.54),
         "saddle": ((0.1166, 0.029, 0.0104), 0.61, 0.05),
         "bronze": ((0.4045, 0.1573, 0.0385), 0.42, 0.48),
         "ink": ((0.0143, 0.0199, 0.0303), 0.6, 0.08),
         "felt": ((0.0399, 0.0342, 0.0265), 0.63, 0.0),
         "moss": ((0.009, 0.1304, 0.1139), 0.58, 0.12),
         "wine": ((0.2508, 0.0265, 0.0104), 0.58, 0.12),
         "jade": ((0.0072, 0.1304, 0.1247), 0.59, 0.1),
         "russet": ((0.259, 0.0446, 0.0127), 0.59, 0.1)}
# The stones of the staves shine a little by themselves.
SHINES = {"stone_gale": (0.25, 0.5, 0.55), "stone_frost": (0.1, 0.5, 1.3), "stone_ember": (3.0, 0.55, 0.04)}
SHINE = {"beast_eye": (0.06, 0.0), "beast_horn": (0.45, 0.0), "beast_brass": (0.34, 1.0), "beast_iron": (0.5, 1.0), "beast_leather": (0.62, 0.0)}  # how rough and how much of a metal, the colours are on the points
SAMPLES = {"colour": "COLOR", "normal": "NORMAL", "orm": "MASKS"}


def pictures():
    """{(material, colour, normal or orm): texture}"""
    found = {}
    for file in sorted(os.listdir(FROM)):
        name, _, kind = os.path.splitext(file)[0].rpartition("_")
        if file.endswith(".png") and kind in SAMPLES:
            found[name, kind] = picture(os.path.join(FROM, file), FOLDER + "/Pictures", "data" if kind == "orm" else kind)
    return found


class Look:
    """One material with its pictures, as far as the pack has them."""

    def __init__(self, name, tex, borrowed=None):
        self.g, self.name, self.tex, self.borrowed = Graph("M_" + name, FOLDER), name, tex, borrowed
        self.g.owner.set_editor_property("used_with_skeletal_mesh", True)

    def set(self, **settings):
        for key, value in settings.items():
            self.g.owner.set_editor_property(key, value)

    def scan(self, kind):
        texture = self.tex.get((self.name, kind)) or self.tex.get((self.borrowed, kind))
        return texture and self.g.node("TextureSample", texture=texture, sampler_type=getattr(unreal.MaterialSamplerType, "SAMPLERTYPE_" + SAMPLES[kind]))

    def number(self, value, *ends):
        for end in ends:
            self.g.end(self.g.node("Constant", r=value), end)

    def surface(self, colour=(0.2, 0.2, 0.2), rough=0.6, toned=False):
        """Colour, relief, shade, roughness and metal; plain where a picture is missing. Gives the colour's node."""
        seen, relief, orm = (self.scan(kind) for kind in SAMPLES)
        base = (seen, "RGB") if seen else self.g.node("Constant3Vector", constant=unreal.LinearColor(*colour, 0.0))
        if toned:  # the game sets "Tone" to how somebody chose to look; white leaves it as painted
            base = self.g.of("Multiply", base, self.g.vector("Tone", (1.0, 1.0, 1.0)))
        self.g.end(base, "BASE_COLOR")
        if relief:
            self.g.end((relief, "RGB"), "NORMAL")
        if orm:
            for pin, end in (("R", "AMBIENT_OCCLUSION"), ("G", "ROUGHNESS"), ("B", "METALLIC")):
                self.g.end((orm, pin), end)
        else:
            self.number(rough, "ROUGHNESS")
        return seen


def skin(name, tex):
    """Light goes a little way through it. Without a profile of our own Unreal takes the one it has, which is skin."""
    look = Look(name, tex, "head" if name.startswith("head_") else None)
    look.set(shading_model=unreal.MaterialShadingModel.MSM_SUBSURFACE_PROFILE)
    look.surface((0.45, 0.28, 0.20), 0.5, toned=True)
    look.number(0.38, "SPECULAR")
    look.number(1.0, "OPACITY")  # how much of it
    return look.g.done()


def eye(name, tex):
    look = Look(name, tex)
    look.surface((0.5, 0.45, 0.4), 0.08)
    return look.g.done()


def hair(name, tex):
    """Flat strips with strands in their alpha. Unreal takes the normal of hair as the way the strands go: along v of the strip."""
    look = Look(name, tex, "hair")
    look.set(shading_model=unreal.MaterialShadingModel.MSM_HAIR, blend_mode=unreal.BlendMode.BLEND_MASKED, two_sided=True, dithered_lod_transition=True)
    seen = look.scan("colour")
    if seen:
        look.g.end((seen, "RGB"), "BASE_COLOR")
        look.g.end((seen, "A"), "OPACITY_MASK")
    look.g.end(look.g.node("Constant3Vector", constant=unreal.LinearColor(0.0, 1.0, 0.0, 0.0)), "NORMAL")
    look.number(0.45, "ROUGHNESS")
    look.number(0.35, "SPECULAR")
    return look.g.done()


def glass(name, tex):
    look = Look(name, tex)
    look.set(blend_mode=unreal.BlendMode.BLEND_TRANSLUCENT, two_sided=True, translucency_lighting_mode=unreal.TranslucencyLightingMode.TLM_SURFACE_PER_PIXEL_LIGHTING)
    look.surface((0.02, 0.025, 0.02), 0.06)
    look.number(0.22, "OPACITY")
    return look.g.done()


def cloth(name, tex):
    look = Look(name, tex)
    look.set(two_sided=True)
    look.surface(rough=0.85, toned=True)
    look.number(0.3, "SPECULAR")
    return look.g.done()


def kit(name, tex):
    """Metal, leather and tools, and whatever the farther bodies put together in one."""
    look = Look(name, tex)
    look.surface()
    return look.g.done()


def plain(name, tex):
    colour, rough, metal = PLAIN[name]
    look = Look(name, tex)
    look.set(two_sided=True)
    look.g.end(look.g.node("Constant3Vector", constant=unreal.LinearColor(*colour, 0.0)), "BASE_COLOR")
    look.number(rough, "ROUGHNESS")
    look.number(metal, "METALLIC")
    if name in SHINES:
        look.g.end(look.g.node("Constant3Vector", constant=unreal.LinearColor(*SHINES[name], 0.0)), "EMISSIVE_COLOR")
    return look.g.done()


def steel(name, tex):
    """Armour and weapons. The game sets what else a weapon is made of: "Metal", "Rough" and "Shine"."""
    colour, rough, metal = PLAIN[name]
    look = Look(name, tex)
    look.set(two_sided=True)
    look.g.end(look.g.vector("Metal", colour), "BASE_COLOR")
    look.g.end(look.g.scalar("Rough", rough), "ROUGHNESS")
    look.g.end(look.g.scalar("Shine", metal), "METALLIC")
    return look.g.done()


def tool(name, tex):
    """The parts of tools. The game sets "Metal", "Rough" and "Shine" as in `steel`, and "Grain"."""
    look = Look(name, tex)
    look.set(two_sided=True, tangent_space_normal=False)
    g, nodes = look.g, tool_look.nodes(name == "tool_edge")
    place = g.of("VertexInterpolator", g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS, local_origin=unreal.LocalPositionOrigin.INSTANCE))
    ins = {"P": place, "Grain": g.scalar("Grain", 0.0), "C": g.vector("Metal", (0.16, 0.155, 0.155)), "R": g.scalar("Rough", 0.52),
           "V": g.node("VertexNormalWS"), "W": g.node("WorldPosition")}
    seen, skin = (g.code(node["code"], {pin: ins[pin] for pin in node["in"]}, outs=tuple(node["out"]), name=which) for which, node in nodes.items())
    g.end(seen, "BASE_COLOR")
    g.end((seen, "rough"), "ROUGHNESS")
    g.end(g.scalar("Shine", 1.0), "METALLIC")
    g.end(skin, "NORMAL")
    return g.done()


# Scratches in three directions and broad dents, all more of them the more "Worn" is: `cut`, `high` and `dirt` from 0 to 1.
DAMAGE = """float3 a = abs(N);
float2 q = a.z > max(a.x, a.y) ? P.xy : a.x > a.y ? P.yz : P.xz;
float cut = 0, high = 0, wide = max(length(fwidth(q)), .012);
for (int i = 0; i < 3; i++)
{
    float2 way; sincos(.5 + i * 1.9, way.y, way.x);
    float2 r = float2(dot(q, way), dot(q, float2(-way.y, way.x))) / float2(5.5, 1.5), c = floor(r), f = r - c - .5;
    float h = frac(sin(dot(c, float2(127.1, 311.7)) + i * 17) * 43758.5);
    float off = abs(f.y - (frac(h * 57) - .5) * .5 + f.x * (frac(h * 91) - .5) * .5) * 1.5;
    cut = max(cut, step(1 - .45 * M, h) * saturate(1.5 - off / wide) * saturate(3 - 6 * abs(f.x)) * saturate(.05 / wide));
}
for (int j = 0; j < 2; j++)
{
    float2 r = q / 6.5 + j * .5, c = floor(r), f = r - c - .5;
    float h = frac(sin(dot(c, float2(269.5, 183.3)) + j * 31) * 43758.5);
    float d = saturate(1 - length(f - (frac(h * float2(37, 71)) - .5) * .4) * (2.8 + 2 * frac(h * 13)));
    high -= step(1 - .6 * M, h) * d * d * (3 - 2 * d) * .45;
}
float dirt = M * saturate(.45 + .4 * sin(q.x * .7 + 2 * sin(q.y * .31)) * sin(q.y * .9 + 1.6 * sin(q.x * .43)) - high);
"""


def worn():
    """Armour that has been struck. The game sets "Metal", "Rough" and "Shine" as in `steel`, and "Worn" from 0 to 1."""
    colour, rough, metal = PLAIN["plate"]
    look = Look("worn", {})
    look.set(two_sided=True, tangent_space_normal=False)
    g = look.g
    ins = {"M": g.scalar("Worn", 1.0), "P": g.of("VertexInterpolator", g.node("PreSkinnedPosition")), "N": g.of("VertexInterpolator", g.node("PreSkinnedNormal"))}
    painted = g.code(DAMAGE + """rough = lerp(lerp(R, .78, dirt * .8), .3, cut);
return lerp(C * lerp(1, float3(.62, .52, .44), dirt), max(C, .34), cut * .8);""", ins | {"C": g.vector("Metal", colour), "R": g.scalar("Rough", rough)}, outs=("rough",), name="scratched")
    g.end(painted, "BASE_COLOR")
    g.end((painted, "rough"), "ROUGHNESS")
    g.end(g.scalar("Shine", metal), "METALLIC")
    normal = g.node("VertexNormalWS")
    g.end(g.code(DAMAGE + """high -= cut * .02;
float3 x = ddx(W), y = ddy(W), u = cross(y, V), v = cross(V, x);
float much = dot(x, u);
return normalize(abs(much) * V - sign(much) * (ddx(high) * u + ddy(high) * v));""", ins | {"V": normal, "W": g.node("WorldPosition")}, name="dented"), "NORMAL")
    look.g.done()


def team(name, tex):
    """The team's cloth: the game sets "Colour" for each team."""
    look = Look(name, tex)
    look.set(two_sided=True)
    look.g.end(look.g.node("VectorParameter", parameter_name="Colour", default_value=unreal.LinearColor(0.55, 0.09, 0.06, 1.0)), "BASE_COLOR")
    look.number(0.85, "ROUGHNESS")
    return look.g.done()


# How high the threads or the hairs stand at `P`, from 0 to 1, and how the colour changes over a hand's width. Worked out from
# where a point lies on the body at rest (centimetres), so it needs no picture and moves with the skin.
WEAVE = """float3 a = abs(N);
float2 q = a.z > max(a.x, a.y) ? P.xy : a.x > a.y ? P.yz : P.xz;
float2 t = q / .32 + .12 * sin(q.yx * 1.7 + float2(0, 1)) + .1 * sin(q.yx * .53 + float2(2, 0));
float2 f = frac(t) - .5, r = 1 - 4 * f * f;
float over = frac(dot(floor(t), .5)) * 2;
float high = over > .5 ? r.x * (.6 + .4 * r.y) : r.y * (.6 + .4 * r.x);
float wide = .5 + .25 * sin(q.x * .9 + 2 * sin(q.y * .21)) + .25 * sin(q.y * 1.1 + 2 * sin(q.x * .17));
float fine = .32;"""
HAIRS = """float3 q = P.{0};
float w = 1.6 * sin(q.x * .35 + q.y * .22) + 1.1 * sin(q.x * .8 - q.z * .5 + 1.3);
float a = sin(q.y * 9 + q.z * 2.3 + w * 1.7 + 1.1 * sin(q.x * 2.1)) * sin(q.z * 8 - q.y * 3.1 + w * 1.3 + 1.2 * sin(q.x * 1.7 + 2));
float b = sin(q.y * 21 + w * 3.1 + 1.6 * sin(q.x * 3.3)) * sin(q.z * 19 + w * 2.3);
float high = .5 + .32 * a + .18 * b;
float wide = .5 + .5 * sin(q.x * 1.1 + q.y * 1.9 + 1.4 * sin(q.y * .7)) * sin(q.x * .6 - q.y * 1.3 + q.z);
float fine = .45;"""


STROKES = """float3 q = P.yxz;
float w = 1.4 * sin(q.x * .11 + q.y * .13) + .9 * sin(q.x * .23 - q.z * .17 + 1.3);
float a = sin(q.y * 1.3 + q.z * .5 + w * 1.4) * sin(q.z * 1.1 - q.y * .6 + w + 1.1 * sin(q.x * .3 + 2));
float b = sin(q.y * 2.9 + w * 2.1) * sin(q.z * 2.5 + w * 1.7 + 1);
float high = .5 + .32 * a + .18 * b;
float wide = .5 + .5 * sin(q.x * .16 + q.y * .21 + 1.4 * sin(q.y * .11)) * sin(q.x * .09 - q.y * .17 + q.z * .13);
float fine = 2.2;"""


def grained(name, tex, colour, pattern, dark, deep):
    """`colour` with threads or hairs in it that catch the light, and fade before they get finer than a pixel."""
    look = Look(name, tex)
    look.set(tangent_space_normal=False)
    g = look.g
    rest = g.of("VertexInterpolator", g.node("PreSkinnedPosition"))
    out = g.of("VertexInterpolator", g.node("PreSkinnedNormal"))
    normal = g.node("VertexNormalWS")
    seen = "float seen = saturate(1.6 - 2.2 * length(fwidth(P)) / fine);\n"
    g.end(g.code(pattern + seen + f"return C * lerp(1, {1 - dark} + {dark * 1.4} * high, seen) * (.88 + .24 * wide);",
                 {"C": colour(g), "P": rest, "N": out}, name="colour"), "BASE_COLOR")
    g.end(g.code(pattern + seen + f"""high *= {deep} * seen;
float3 x = ddx(W), y = ddy(W), u = cross(y, V), v = cross(V, x);
float much = dot(x, u);
return normalize(abs(much) * V - sign(much) * (ddx(high) * u + ddy(high) * v));""",
                 {"P": rest, "N": out, "V": normal, "W": g.node("WorldPosition")}, name="relief"), "NORMAL")
    look.number(0.88, "ROUGHNESS")
    look.number(0.25, "SPECULAR")
    return g.done()


def coat(name, tex):
    """Animals: the colours are on the points, in broad strokes of a brush along the body. Long hair is sculpted."""
    return grained(name, tex, lambda g: g.node("VertexColor"), STROKES, 0.16, 0.0)


def shine(name, tex):
    look = Look(name, tex)
    look.g.end(look.g.node("VertexColor"), "BASE_COLOR")
    rough, metal = SHINE[name]
    look.number(rough, "ROUGHNESS")
    look.number(metal, "METALLIC")
    return look.g.done()


def lamp(name, tex):
    """The eyes of a clockwork: the game sets "Glow" to 0 when its spring has run down."""
    look = Look(name, tex)
    look.g.end(look.g.node("Constant3Vector", constant=unreal.LinearColor(0.35, 0.16, 0.04, 0.0)), "BASE_COLOR")
    look.number(0.2, "ROUGHNESS")
    look.g.end(look.g.of("Multiply", look.g.node("Constant3Vector", constant=unreal.LinearColor(3.2, 1.05, 0.14, 0.0)), look.g.scalar("Glow", 1.0)), "EMISSIVE_COLOR")
    return look.g.done()


def folk(name, tex):
    """What villagers wear: folds and seams are on the points, the game sets "Colour" to the dye."""
    dyed = lambda g: g.of("Multiply", g.node("VertexColor"), g.vector("Colour", (0.3, 0.28, 0.25)))  # noqa: E731
    return grained(name, tex, dyed, HAIRS.replace("{0}", "zxy") if name == "folk_hair" else WEAVE, 0.28, 0.045)


def feather():
    """Birds, drawn as copies (FFBirds): the game sets "Colour". The engine's own shapes have no material for copies."""
    look = Look("feather", {})
    look.g.owner.set_editor_property("used_with_instanced_static_meshes", True)
    look.g.end(look.g.vector("Colour", (0.02, 0.02, 0.02)), "BASE_COLOR")
    look.number(0.9, "ROUGHNESS")
    return look.g.done()


KINDS = {**{name: plain for name in PLAIN}, **{name: shine for name in SHINE}, "steel": steel, **{f"tool_{part}": tool for part in ("metal", "edge", "haft", "fitting", "wrap")}, "team": team, "coat": coat, "beast_lamp": lamp, "folk": folk, "folk_hair": folk, "head": skin, "head_soft": skin, "head_old": skin, "head_round": skin, "head_matron": skin, "hand": skin, "eye": eye, "hair": hair, "lash": hair, "cloth": cloth, "glass": glass}


def farther(name, mesh):
    """Animals and clothes have up to 50,000 triangles close by; from afar Unreal takes one of these, made of the same skin."""
    if not unreal.get_editor_subsystem(unreal.SkeletalMeshEditorSubsystem).regenerate_lod(mesh, 4, True, False):
        unreal.log_warning(f"People: {name} is drawn whole from afar")


def on_bones(name):
    """Whether a file has a skin. The file says it, not a list here: a pack may be newer than this script."""
    with open(os.path.join(FROM, name + ".glb"), "rb") as file:
        size, = struct.unpack("<12xI4x", file.read(20))
        return bool(json.loads(file.read(size)).get("skins"))


def imported(name, kind):
    """The mesh of a file, under its own name, whatever the import calls it. Nothing else of the file is kept."""
    inside = f"{FOLDER}/_{name}"
    to = f"{FOLDER}/SK_{name}" if kind is unreal.SkeletalMesh else f"{FOLDER}/{name}"
    bring(os.path.join(FROM, name + ".glb"), inside)
    for path in ASSETS.list_assets(inside, recursive=True):
        thing = ASSETS.load_asset(path)
        if isinstance(thing, kind):
            if not ASSETS.rename_asset(thing.get_path_name(), to):
                fail(f"{path} can't be moved")
            return ASSETS.load_asset(to)
    return fail(f"nothing in {name}.glb")


def make():
    if not os.path.isdir(FROM):
        unreal.log_warning(f"no people: nothing in {FROM}")
        return
    fresh(FOLDER)
    tex, looks = pictures(), {}
    feather()
    worn()

    def look(slot):
        # What comes off armour has slots of its own, see FFShed.h.
        name = str(slot.get_editor_property("material_slot_name")).split(".")[0].split("_loose")[0]
        if name not in looks:
            looks[name] = KINDS.get(name, kit)(name, tex)
        return looks[name]

    things = sorted(os.path.splitext(f)[0] for f in os.listdir(FROM) if f.endswith(".glb"))
    moving = [n for n in things if on_bones(n)]
    for name in moving:
        mesh = imported(name, unreal.SkeletalMesh)
        fine = mesh.get_editor_property("nanite_settings")
        fine.set_editor_property("enabled", False)
        mesh.set_editor_property("nanite_settings", fine)
        slots = list(mesh.get_editor_property("materials"))
        for slot in slots:
            slot.set_editor_property("material_interface", look(slot))
        mesh.set_editor_property("materials", slots)
        if name.startswith(FARTHER):
            farther(name, mesh)
        unreal.log(f"People: {name}, {len(slots)} materials")
    for name in (n for n in things if n not in moving):
        mesh = imported(name, unreal.StaticMesh)
        fine = mesh.get_editor_property("nanite_settings")
        fine.set_editor_property("enabled", False)  # small, and drawn before the own eyes too
        mesh.set_editor_property("nanite_settings", fine)
        for i, slot in enumerate(mesh.get_editor_property("static_materials")):
            mesh.set_material(i, look(slot))
    save()

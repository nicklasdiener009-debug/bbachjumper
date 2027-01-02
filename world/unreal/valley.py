"""A picture from Blender of any place in the land, as the running game puts it together: its ground,
its water, its trees by distance, and what grows by FFGrowth.h. The files are those Unreal gets.

    <python with bpy> world/unreal/valley.py <view> <picture> [width] [samples] [version]

A version is one of the brook's sets in unreal/Data/costs.json, such as lighter: what it leaves away.
After make_files.py and brook_files.py. Buildings are drawn when the map has them. Shapes, materials and places can be judged by it; light, air
and water are drawn by other means in Unreal.
"""
import json
import math
import sys
import time
from pathlib import Path

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector
from scipy.ndimage import uniform_filter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import blocks  # noqa: E402
import plants  # noqa: E402
from land import Land  # noqa: E402
from preview_views import LANDS  # noqa: E402

MADE = HERE.parents[1] / "unreal/Data/Made/brook"
sys.path.insert(0, str(HERE.parents[1] / "unreal/Make"))
import land_numbers as looks  # noqa: E402  the numbers that Unreal's materials have too

BEGUN = time.time()
view, out = sys.argv[1], sys.argv[2]
width = int(sys.argv[3]) if len(sys.argv) > 3 else 960
samples = int(sys.argv[4]) if len(sys.argv) > 4 else 48
about = json.loads((MADE / "brook.json").read_text("utf-8"))
costs = json.loads((HERE.parents[1] / "unreal/Data/costs.json").read_text("utf-8"))
version = next(one["set"] for one in costs["places"]["brook"]["whole"] if one["name"] == (sys.argv[5] if len(sys.argv) > 5 else "as it is"))
land = Land()
(n0, e0, high), (n1, e1, high1), lens = LANDS[view]
ground0 = float(land.height(n0, e0))
eye = np.array([n0, e0, max(ground0, float(land.levels[int((n0 + land.points) // 8), int((e0 + land.points) // 8)])) + high])
aim = np.array([n1, e1, float(land.height(n1, e1)) + high1])
to = lambda n, e, u: (e - e0, n - n0, u - ground0)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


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

    def give(self, socket, v):
        if isinstance(v, (int, float, tuple)):
            socket.default_value = v
        else:
            self.join(v, socket)

    def picture(self, name, numbers=False, at=None):
        n = self.add("TexImage", image=bpy.data.images.load(str(MADE / "pictures" / name), check_existing=True))
        if numbers:
            n.image.colorspace_settings.name = "Non-Color"
        if at:
            self.join(at, n.inputs[0])
        return n

    def maths(self, how, a, b=0.0):
        n = self.add("Math", operation=how)
        self.give(n.inputs[0], a), self.give(n.inputs[1], b)
        return n.outputs[0]

    def held(self, a):
        return self.maths("MINIMUM", self.maths("MAXIMUM", a, 0.0), 1.0)

    def mix(self, how, much, a, b):
        n = self.add("Mix", data_type="RGBA", blend_type=how)
        self.give(n.inputs[0], much), self.give(n.inputs[6], a), self.give(n.inputs[7], b)
        return n.outputs[2]

    def blend(self, much, a, b):
        n = self.add("Mix")
        self.give(n.inputs[0], much), self.give(n.inputs[2], a), self.give(n.inputs[3], b)
        return n.outputs[0]

    def split(self, a):
        n = self.add("SeparateColor")
        self.join(a, n.inputs[0])
        return n.outputs

    def apart(self, a):
        n = self.add("SeparateXYZ")
        self.join(a, n.inputs[0])
        return n.outputs

    def paint(self):
        return self.split(self.add("VertexColor").outputs[0])

    def own(self):
        """The tint of a copy, kept in its object's colour."""
        return self.add("ObjectInfo").outputs["Color"]


def rock(k, name, size, tint):
    """The picture from the side that the rock faces, and its bands, as brook.soil has them. x is east here, y north."""
    at = k.add("NewGeometry")
    x, y, z = k.apart(at.outputs["Position"])
    nx, ny, _ = k.apart(at.outputs["Normal"])
    ax, ay = (k.maths("POWER", k.maths("ADD", k.maths("ABSOLUTE", n), .001), 4.0) for n in (nx, ny))
    north = k.maths("DIVIDE", ay, k.maths("ADD", ax, ay))
    begin, whole = looks.ROCK_FAR
    away = k.held(k.maths("DIVIDE", k.maths("SUBTRACT", k.add("CameraData").outputs["View Z Depth"], float(begin)), float(whole - begin)))

    sine = lambda a: k.maths("SINE", a)
    times = lambda a, much: k.maths("MULTIPLY", a, much)
    plus = lambda *a: a[0] if len(a) == 1 else k.maths("ADD", a[0], plus(*a[1:]))

    def sides(one, wider=1):
        long = size * wider
        seen = []
        for along in (x, y):
            flat = k.add("CombineXYZ")
            a, up = k.maths("ADD", along, n0 if along is y else e0), k.maths("ADD", z, ground0)
            bend, turns = looks.ROCK_BEND, (.41, .23, .37, .19)
            if wider > 1:
                slow, quick = (6.2832 / one for one in looks.ROCK_WAVE)
                bend, turns = looks.ROCK_SWAY, (quick, slow, slow, quick)
            wave = lambda one, f, other, g, much: times(sine(plus(times(one, f), times(sine(times(other, g)), much))), bend)
            k.join(plus(k.maths("DIVIDE", a, long), wave(up, turns[0], a, turns[1], 1.7)), flat.inputs[0])
            k.join(plus(k.maths("DIVIDE", up, long), wave(a, turns[2], up, turns[3], 1.3)), flat.inputs[1])
            seen.append(k.picture(f"soil_{name}_{one}.jpg", one == "b", flat.outputs[0]).outputs[0])
        return k.mix("MIX", north, seen[1], seen[0])

    wide = k.split(sides("b", looks.ROCK_WIDE))
    n, e = k.maths("ADD", y, n0), k.maths("ADD", x, e0)
    tier = plus(z, ground0, times(sine(plus(times(n, .013), times(sine(times(e, .017)), 1.3))), 4.0), times(sine(plus(times(e, .051), times(n, .023))), 1.5), times(plus(wide[2], -.5), 9.0))
    down = times(times(sine(plus(times(n, .19), times(sine(times(e, .083)), 2.1))), sine(plus(times(e, .23), times(sine(times(n, .061)), 1.7)))), .10)
    band = plus(1.0, down, *(times(sine(plus(times(tier, 6.2832 / long), times(sine(times(tier, .11)), float(j)))), much) for j, (long, much) in enumerate(looks.BANDS)))
    far = k.mix("MULTIPLY", 1.0, (*looks.ROCK_MEAN, 1), grey(k, plus(looks.ROCK_DEPTH[0], times(wide[2], looks.ROCK_DEPTH[1]))))
    b = k.split(sides("b"))
    cracks = plus(looks.ROCK_CRACKS[0], times(b[2], looks.ROCK_CRACKS[1]))
    far = k.mix("MULTIPLY", 1.0, far, grey(k, plus(1 - looks.ROCK_CRISP, times(cracks, looks.ROCK_CRISP))))
    near = k.mix("MULTIPLY", 1.0, sides("a"), grey(k, cracks))
    c = k.mix("MULTIPLY", 1.0, k.mix("MIX", away, near, far), (*tint, 1))
    # The one bump at the end is ten centimetres deep; stone that many times larger is that much deeper.
    turn = plus(.5, times(sine(plus(times(tier, 6.2832 / looks.STONE_TURN), times(sine(times(tier, .043)), 1.6))), .5))
    c = k.mix("MULTIPLY", 1.0, c, k.mix("MIX", turn, (*looks.STONE_COLD, 1), (*looks.STONE_WARM, 1)))
    return k.mix("MULTIPLY", 1.0, c, grey(k, band)), [b[0], b[1], k.blend(away, b[2], plus(wide[2], times(plus(b[2], -.5), looks.ROCK_CRISP / 2)))], times(times(wide[2], away), float(looks.ROCK_WIDE))


def soil():
    k = Nodes("Soil")
    place = k.add("NewGeometry").outputs["Position"]
    lies = [*k.split(k.add("VertexColor", layer_name="low").outputs[0])[:3], *k.split(k.add("VertexColor", layer_name="top").outputs[0])[:2]]
    damp = k.split(k.add("VertexColor", layer_name="top").outputs[0])[2]
    colour = north = east = high = rough = None
    green, layers = 1.0, []
    for i, name in enumerate(about["soil"]):
        size, tint, turn, dull = looks.SOIL[i]
        # x east and y north here are Unreal's Y and X.
        turned = k.add("Mapping")
        turned.inputs["Scale"].default_value, turned.inputs["Rotation"].default_value = (1 / size,) * 3, (0, 0, turn)
        k.join(place, turned.inputs[0])
        if i == looks.ROCK:
            c, b, deep = rock(k, name, size, tint)
            # On level ground it is worn down to gravel and earth, as brook.py says it.
            low, full = looks.ROCK_WORN
            worn = k.held(k.maths("DIVIDE", k.maths("SUBTRACT", k.apart(k.add("NewGeometry").outputs["Normal"])[2], low), full - low))
            earth, gravel = layers[2], layers[3]
            rubble = k.held(k.maths("DIVIDE", k.maths("SUBTRACT", gravel[1][2], .35), .3))
            c = k.mix("MIX", worn, c, k.mix("MIX", rubble, earth[0], gravel[0]))
            b = [k.blend(worn, one, k.blend(rubble, e, g)) for one, e, g in zip(b, earth[1], gravel[1])]
            deep = k.maths("MULTIPLY", deep, k.maths("SUBTRACT", 1.0, worn))
        else:
            c = k.mix("MULTIPLY", 1.0, k.picture(f"soil_{name}_a.jpg", False, turned.outputs[0]).outputs[0], (*tint, 1))
            b = k.split(k.picture(f"soil_{name}_b.jpg", True, turned.outputs[0]).outputs[0])
        layers.append((c, b))
        if colour is None:
            colour, east, north, high, rough = c, b[0], b[1], b[2], dull
            continue
        s = k.held(k.maths("ADD", k.maths("MULTIPLY", k.maths("SUBTRACT", k.maths("ADD", lies[i - 1], k.maths("MULTIPLY", k.maths("SUBTRACT", b[2], high), .45)), .38), 4.5),
                           k.maths("SUBTRACT", lies[i - 1], .5)))
        colour, east, north, high, rough = k.mix("MIX", s, colour, c), k.blend(s, east, b[0]), k.blend(s, north, b[1]), k.blend(s, high, b[2]), k.blend(s, rough, dull)
        green = k.maths("MULTIPLY", green, k.maths("SUBTRACT", 1.0, s))
        if i == looks.ROCK:
            deep = k.maths("MULTIPLY", deep, s)
    colour = k.mix("MULTIPLY", 1.0, colour, k.add("VertexColor", layer_name="tint").outputs[0])
    far = k.held(k.maths("DIVIDE", k.maths("SUBTRACT", k.add("CameraData").outputs["View Z Depth"], 30.0), 80.0))
    colour = k.mix("MULTIPLY", k.maths("MULTIPLY", green, far), colour, (*looks.MEADOW, 1))
    colour = k.mix("MULTIPLY", damp, colour, (*looks.DAMP, 1))
    # The snow of the high mountains, as brook.py lays it.
    x, y, z = k.apart(place)
    level = k.apart(k.add("NewGeometry").outputs["Normal"])[2]
    q, e = k.maths("ADD", y, n0), k.maths("ADD", x, e0)
    sine, times = lambda a: k.maths("SINE", a), lambda a, much: k.maths("MULTIPLY", a, much)
    wide = k.maths("ADD", times(sine(k.maths("ADD", times(q, .37), times(sine(times(e, .23)), 2.0))), .25), times(sine(k.maths("ADD", times(e, .41), times(sine(times(q, .19)), 1.7))), .25))
    rise = k.maths("SUBTRACT", k.maths("DIVIDE", deep, float(looks.ROCK_WIDE)), .5)
    soft = lambda a: k.maths("MULTIPLY", k.maths("MULTIPLY", k.held(a), k.held(a)), k.maths("SUBTRACT", 3.0, times(k.held(a), 2.0)))
    low, high_ = looks.SNOWHOLDS
    up = soft(k.maths("DIVIDE", k.maths("ADD", k.maths("ADD", z, ground0 - looks.SNOWLINE), k.maths("ADD", times(wide, 34.0), times(rise, 30.0))), float(looks.SNOWFULL)))
    cap = k.maths("MULTIPLY", up, soft(k.maths("DIVIDE", k.maths("SUBTRACT", k.maths("ADD", level, times(rise, .22)), low), high_ - low)))
    colour = k.mix("MIX", cap, colour, (*looks.SNOW, 1))
    k.join(colour, k.b.inputs["Base Color"])
    k.join(k.maths("SUBTRACT", rough, k.maths("MULTIPLY", damp, .18)), k.b.inputs["Roughness"])
    bump = k.add("Bump")
    bump.inputs["Distance"].default_value = .10
    k.b.inputs["Specular IOR Level"].default_value = .3
    k.join(k.maths("ADD", high, deep), bump.inputs["Height"]), k.join(bump.outputs[0], k.b.inputs["Normal"])
    return k.m


def scanned(name):
    k = Nodes(f"scan {name}")
    end = "png" if (MADE / f"pictures/{name}_colour.png").exists() else "jpg"
    colour = k.picture(f"{name}_colour.{end}")
    c = k.mix("MULTIPLY", 1.0, k.mix("MULTIPLY", 1.0, colour.outputs[0], (*looks.TINT.get(name, (1, 1, 1)), 1)), k.own())
    k.join(c, k.b.inputs["Base Color"])
    k.join(k.split(k.picture(f"{name}_arm.jpg", True).outputs[0])[1], k.b.inputs["Roughness"])
    relief = k.add("NormalMap")
    k.join(k.picture(f"{name}_normal.jpg", True).outputs[0], relief.inputs["Color"]), k.join(relief.outputs[0], k.b.inputs["Normal"])
    return k.m


def leafy(k, colour, much):
    glow, both = k.add("BsdfTranslucent"), k.add("MixShader")
    k.join(k.mix("MULTIPLY", 1.0, colour, (*looks.THROUGH, 1)), glow.inputs[0])
    both.inputs[0].default_value = much
    k.join(k.b.outputs[0], both.inputs[1]), k.join(glow.outputs[0], both.inputs[2])
    cut = k.b.inputs["Alpha"].links
    if cut:
        # What is cut out lets everything pass, also the light that shines through leaves.
        whole = k.add("MixShader")
        k.join(cut[0].from_socket, whole.inputs[0]), k.join(k.add("BsdfTransparent").outputs[0], whole.inputs[1]), k.join(both.outputs[0], whole.inputs[2])
        both = whole
    k.join(both.outputs[0], k.o.inputs[0])


def bark(part):
    k = Nodes(part)
    name = about["bark"][part]
    k.join(k.mix("MULTIPLY", 1.0, k.picture(f"{name}_colour.jpg").outputs[0], (*looks.BARK[part], 1)), k.b.inputs["Base Color"])
    k.b.inputs["Roughness"].default_value = .88
    bump = k.add("Bump")
    bump.inputs["Distance"].default_value = .09
    k.join(k.picture(f"{name}_height.png", True).outputs[0], bump.inputs["Height"]), k.join(bump.outputs[0], k.b.inputs["Normal"])
    return k.m


def still(name, numbers):
    k = Nodes(name)
    colour, k.b.inputs["Roughness"].default_value, k.b.inputs["Specular IOR Level"].default_value = numbers
    k.b.inputs["Base Color"].default_value = (*colour, 1)
    return k.m


def grass():
    """As brook.grass: by how high a point is above the root, and what its corner says."""
    k = Nodes("Grass")
    root, tip, high, much = looks.GRASS
    paint, z = k.paint(), k.apart(k.add("NewGeometry").outputs["Position"])[2]
    ground = k.apart(k.add("ObjectInfo").outputs["Location"])[2]
    up = k.held(k.maths("DIVIDE", k.maths("SUBTRACT", z, ground), high / 100))
    dry = tuple(looks.HERBS[2])
    c = k.mix("MIX", paint[1], k.mix("MIX", up, (*root, 1), (*tip, 1)), (*dry, 1))
    light = k.maths("ADD", 1 - much, k.maths("MULTIPLY", paint[0], much * 1.25))
    c = k.mix("MULTIPLY", 1.0, k.mix("MULTIPLY", 1.0, c, k.own()), light)
    k.join(c, k.b.inputs["Base Color"])
    k.b.inputs["Roughness"].default_value, k.b.inputs["Specular IOR Level"].default_value = .8, .03
    leafy(k, c, .30)
    return k.m


def ore():
    """Grey rock, with the colour of the copy where the corners say so."""
    k = Nodes("Ore")
    name = about["stone"]
    scan, much = k.picture(f"{name}_colour.jpg").outputs[0], k.paint()[0]
    rock, vein = k.mix("MULTIPLY", 1.0, scan, (*looks.ORE[0], 1)), k.mix("MULTIPLY", 1.0, k.own(), k.mix("ADD", 1.0, scan, (.45, .45, .45, 1)))
    k.join(k.mix("MIX", much, rock, vein), k.b.inputs["Base Color"])
    k.join(k.blend(much, .85, looks.ORE[1]), k.b.inputs["Roughness"])
    relief = k.add("NormalMap")
    k.join(k.picture(f"{name}_normal.jpg", True).outputs[0], relief.inputs["Color"]), k.join(relief.outputs[0], k.b.inputs["Normal"])
    return k.m


def tones(name):
    base, spray = looks.SPRAYS.get(name, (name, None))
    stops, leaf, much = looks.TONES[base]
    k = Nodes(name)
    ramp = k.add("ValToRGB")
    while len(ramp.color_ramp.elements) < len(stops):
        ramp.color_ramp.elements.new(.5)
    for e, (at, colour) in zip(ramp.color_ramp.elements, stops):
        e.position, e.color = at, (*colour, 1)
    paint = k.paint()
    k.join(paint[0], ramp.inputs[0])
    c = ramp.outputs[0]
    if spray:
        shown = k.picture(f"spray_{spray}.png")
        c = k.mix("MULTIPLY", 1.0, c, k.mix("MULTIPLY", 1.0, shown.outputs[0], (looks.SPRAY_LIGHT,) * 3 + (1,)))
        k.join(k.maths("GREATER_THAN", shown.outputs[1], .4), k.b.inputs["Alpha"])
    elif leaf:
        c = k.mix("MULTIPLY", 1.0, c, k.mix("ADD", 1.0, k.picture("leaf.png").outputs[0], (.35, .35, .35, 1)))
    c = k.mix("MULTIPLY", 1.0, c, k.own())
    low = looks.SPRAY_LOW if spray else looks.LOW.get(base, .75)
    light = k.maths("ADD", low, k.maths("MULTIPLY", paint[1], 1 - low))
    c = k.mix("MULTIPLY", 1.0, c, grey(k, light))
    k.join(c, k.b.inputs["Base Color"])
    k.b.inputs["Roughness"].default_value = looks.DULL.get(base, looks.LEAF_DULL)
    k.b.inputs["Specular IOR Level"].default_value = looks.SHINE.get(base, looks.LEAF_SHINE)
    leafy(k, c, much * .9)
    return k.m


def grey(k, a):
    n = k.add("CombineColor")
    for i in range(3):
        k.join(a, n.inputs[i])
    return n.outputs[0]


def water():
    """As brook.py has it: ripples that the brook carries and the wind drives, foam where it falls, no line at the
    shore. How deep it is and how fast it runs come with the corners."""
    k = Nodes("Water")
    says = k.split(k.add("VertexColor", layer_name="deep").outputs[0])
    deep, speed = says[0], says[1]
    place = k.add("NewGeometry").outputs["Position"]
    times, plus = lambda a, b: k.maths("MULTIPLY", a, b), lambda a, b: k.maths("ADD", a, b)

    def waves(wide, turn=0.0):
        at = k.add("Mapping")
        at.inputs["Scale"].default_value, at.inputs["Rotation"].default_value = (1 / wide,) * 3, (0, 0, turn)
        k.join(place, at.inputs[0])
        return k.split(k.picture("ripples.png", True, at.outputs[0]).outputs[0])

    run, (c, d) = waves(looks.WAVE), (waves(wide, turn) for turn, _, wide in looks.WAVES.values())
    shallow = k.held(k.maths("DIVIDE", deep, .6))
    carried = times(k.held(speed), k.blend(shallow, .62, .26))
    # A light breeze, half way between a gust and a lull.
    blown = times(.05 + math.hypot(*looks.BLOW[:2]) * .45, k.blend(k.held(k.maths("DIVIDE", deep, .9)), .25, 1.0))
    edge = k.held(k.maths("DIVIDE", deep, .10))
    lean = []
    for i in range(2):
        own = [k.maths("SUBTRACT", one[i], .5) for one in (run, c, d)]
        lean.append(times(times(plus(times(own[0], carried), times(plus(times(own[1], .75), times(own[2], .55)), blown)), k.blend(edge, .35, 1.0)), -1.0))
    up, turned = k.add("CombineXYZ"), k.add("VectorMath", operation="NORMALIZE")
    k.join(lean[1], up.inputs[0]), k.join(lean[0], up.inputs[1])
    up.inputs[2].default_value = 1
    k.join(up.outputs[0], turned.inputs[0]), k.join(turned.outputs[0], k.b.inputs["Normal"])
    step = lambda a, low, high: k.held(k.maths("DIVIDE", k.maths("SUBTRACT", a, low), high - low))
    rush = plus(step(speed, 1.15, 2.1), times(times(step(speed, .35, .9), k.maths("SUBTRACT", 1.0, step(deep, .04, .22))), .32))
    white = times(times(k.held(times(plus(plus(k.blend(.5, run[2], d[2]), -1.0), times(rush, .52)), 2.2)), edge), .8)
    # Light goes down and comes back up: what is left of it, and the colour that the water itself throws back.
    through, thrown = k.add("CombineColor"), []
    for i, (takes, throws) in enumerate(zip(looks.ABSORBS, looks.SCATTERS)):
        k.join(k.maths("EXPONENT", times(deep, -220 * (takes + throws))), through.inputs[i])
        thrown.append(throws / (takes + throws))
    left = k.maths("EXPONENT", times(deep, -220 * (looks.ABSORBS[1] + looks.SCATTERS[1])))
    clear, own, foam, first, second = k.add("BsdfTransparent"), k.add("BsdfDiffuse"), k.add("BsdfDiffuse"), k.add("AddShader"), k.add("MixShader")
    k.join(through.outputs[0], clear.inputs[0])
    k.join(k.mix("MULTIPLY", 1.0, (*(.6 * one for one in thrown), 1), grey(k, k.maths("SUBTRACT", 1.0, left))), own.inputs[0])
    k.join(clear.outputs[0], first.inputs[0]), k.join(own.outputs[0], first.inputs[1])
    foam.inputs[0].default_value = (*looks.FOAM, 1)
    k.join(white, second.inputs[0]), k.join(first.outputs[0], second.inputs[1]), k.join(foam.outputs[0], second.inputs[2])
    # The sky in it.
    shine, bent, mirror = k.add("BsdfGlossy"), k.add("Fresnel"), k.add("MixShader")
    shine.inputs["Roughness"].default_value, bent.inputs["IOR"].default_value = .05, 1.33
    k.join(turned.outputs[0], shine.inputs["Normal"]), k.join(turned.outputs[0], bent.inputs["Normal"])
    k.join(times(times(bent.outputs[0], edge), k.maths("SUBTRACT", 1.0, white)), mirror.inputs[0])
    k.join(second.outputs[0], mirror.inputs[1]), k.join(shine.outputs[0], mirror.inputs[2]), k.join(mirror.outputs[0], k.o.inputs[0])
    return k.m


def mesh(name, points, corners, sides, material, colours={}):
    me = bpy.data.meshes.new(name)
    me.vertices.add(len(points)), me.vertices.foreach_set("co", points.astype("f4").ravel())
    me.loops.add(corners.size), me.loops.foreach_set("vertex_index", corners.astype("i4").ravel())
    me.polygons.add(corners.size // sides), me.polygons.foreach_set("loop_start", np.arange(0, corners.size, sides, dtype="i4"))
    for key, c in colours.items():
        a = me.color_attributes.new(key, "FLOAT_COLOR", "POINT")
        a.data.foreach_set("color", np.concatenate([c.reshape(-1, 3), np.ones((c.size // 3, 1))], 1).astype("f4").ravel())
    me.materials.append(material)
    me.update(), me.validate()
    me.polygons.foreach_set("use_smooth", np.ones(corners.size // sides, bool))
    ob = bpy.data.objects.new(name, me)
    scene.collection.objects.link(ob)


def sheet(name, half, every, hole, material, down=0.0):
    """The ground within `half` metres, a point every `every` points; `hole` metres around the middle are left out."""
    n, e, up, cover = land.cover(n0, e0, half)
    if every > 1:
        # As FFTileShape.h does it: a point far off stands for all around it.
        cover = uniform_filter(cover[..., :9], (every + 1, every + 1, 1), mode="nearest")
    up, cover = up[::every, ::every], cover[::every, ::every]
    rows, cols = up.shape
    N, E = np.meshgrid(n + np.arange(rows) * 2 * every, e + np.arange(cols) * 2 * every, indexing="ij")
    q = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1))
    if hole:
        # Only squares that lie wholly in the finer sheet are left out.
        inside = lambda a, b, at: (a > at - hole) & (b < at + hole)
        q = q[~(inside(N[:-1, :-1], N[1:, 1:], n0 - 2) & inside(E[:-1, :-1], E[1:, 1:], e0 - 2))]
    q = q.reshape(-1)
    tri = np.concatenate([np.stack([q, q + 1, q + cols + 1], 1), np.stack([q, q + cols + 1, q + cols], 1)])
    p = np.stack([E - e0, N - n0, up - ground0 - down], -1).reshape(-1, 3)
    mesh(name, p, tri, 3, material, {"low": cover[..., :3], "top": cover[..., [4, 5, 3]], "tint": cover[..., 6:9]})


made = {}
# In the game trees stand to the end of the map. More than so many metres of them are slow here.
TREES, TREES_KNOWN = 2600, 900


def card(name):
    """The flat picture of a far tree, in summer."""
    k = Nodes(f"card {name}")
    colour = k.picture(f"card_{name}_colour.png")
    c = k.mix("MULTIPLY", 1.0, colour.outputs[0], k.own())
    # Only the quad that faces the eye, as brook.far_tree has it.
    face, flat, turn, along = k.add("NewGeometry"), k.add("VectorMath"), k.add("VectorMath"), k.add("VectorMath")
    flat.operation, turn.operation, along.operation = "MULTIPLY", "NORMALIZE", "DOT_PRODUCT"
    flat.inputs[1].default_value = (1, 1, 0)
    k.join(face.outputs["Incoming"], flat.inputs[0]), k.join(flat.outputs[0], turn.inputs[0])
    # Leaning or not, only the compass direction of the quad counts.
    level, upright = k.add("VectorMath"), k.add("VectorMath")
    level.operation, upright.operation = "MULTIPLY", "NORMALIZE"
    level.inputs[1].default_value = (1, 1, 0)
    k.join(face.outputs["True Normal"], level.inputs[0]), k.join(level.outputs[0], upright.inputs[0])
    k.join(turn.outputs[0], along.inputs[0]), k.join(upright.outputs[0], along.inputs[1])
    faces = k.maths("GREATER_THAN", k.maths("ABSOLUTE", along.outputs["Value"]), .9236)
    # Quads of their own throw the shadow.
    seen_, shade = k.paint()[1], k.add("LightPath").outputs["Is Shadow Ray"]
    turns = k.maths("ABSOLUTE", k.maths("SUBTRACT", seen_, shade))
    # And each point faces as its picture says. x is east here, y north.
    ox, oy, _ = k.apart(face.outputs["True Normal"])
    away = k.maths("SIGN", along.outputs["Value"])
    long, side = k.maths("SQRT", k.maths("ADD", k.maths("MULTIPLY", ox, ox), k.maths("MULTIPLY", oy, oy))), k.maths("SUBTRACT", k.maths("MULTIPLY", k.paint()[0], 2.0), 1.0)
    ox, oy = (k.maths("MULTIPLY", k.maths("DIVIDE", one, long), away) for one in (ox, oy))
    ax, ay = k.maths("MULTIPLY", k.maths("MULTIPLY", oy, side), -1.0), k.maths("MULTIPLY", ox, side)
    f = [k.maths("SUBTRACT", k.maths("MULTIPLY", one, 2.0), 1.0) for one in k.split(k.picture(f"card_{name}_facing.png", True).outputs[0])[:3]]
    lit = k.add("CombineXYZ")
    for i, (a, o) in enumerate(((ax, ox), (ay, oy))):
        k.join(k.maths("ADD", k.maths("MULTIPLY", a, f[0]), k.maths("MULTIPLY", o, f[2])), lit.inputs[i])
    k.join(f[1], lit.inputs[2]), k.join(lit.outputs[0], k.b.inputs["Normal"])
    k.join(c, k.b.inputs["Base Color"]), k.join(k.maths("MULTIPLY", k.maths("MULTIPLY", faces, turns), k.maths("GREATER_THAN", colour.outputs[1], .4)), k.b.inputs["Alpha"])
    # As brook.far_tree has them.
    k.b.inputs["Roughness"].default_value, k.b.inputs["Specular IOR Level"].default_value = looks.LEAF_DULL, looks.LEAF_SHINE
    leafy(k, c, .30)
    return k.m


def look(part, shape):
    name = part.split(".")[0]
    tree = shape.rsplit("_far", 1)[0]
    if name == "Card":
        if f"card {tree}" not in made:
            made[f"card {tree}"] = card(tree)
        return made[f"card {tree}"]
    if name.startswith("Scan_"):
        if name not in made:
            made[name] = scanned(name[5:])
        return made[name]
    key = name
    if key not in made:
        made[key] = grass() if name == "Grass" else bark(name) if name in about["bark"] else still(name, looks.TAR) if name == "Tar" else still(name, looks.WELL) if name == "Well" else ore() if name == "Ore" else tones(name)
    return made[key]


def shape(name):
    if name not in shape.known:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(MADE / f"shapes/{name}.glb"))
        new = set(bpy.data.objects) - before
        ob = next(o for o in new if o.type == "MESH")
        for i, m in enumerate(ob.data.materials):
            ob.data.materials[i] = look(m.name, name)
        ob.data.transform(ob.matrix_world.to_3x3().to_4x4())
        shape.known[name] = ob.data
        for o in new:
            bpy.data.objects.remove(o)
    return shape.known[name]


shape.known = {}
holder = bpy.data.collections.new("copies")
scene.collection.children.link(holder)
count = 0


def put(name, at, turn, size, tint=(1, 1, 1)):
    """As FTransform does it: yaw, pitch, roll in degrees; X north, Y east, Z up."""
    global count
    count += 1
    (cy, sy), (cp, sp), (cr, sr) = ((math.cos(math.radians(a)), math.sin(math.radians(a))) for a in turn)
    x = (cp * cy, cp * sy, sp)
    y = (sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, -sr * cp)
    z = (-(cr * sp * cy + sr * sy), cy * sr - cr * sp * sy, cr * cp)
    where = to(*at)
    # What the file calls x, y, z came in as x, -z, y.
    rows = [[x[k] * size, -y[k] * size, z[k] * size, where[i]] for i, k in enumerate((1, 0, 2))]
    ob = bpy.data.objects.new(f"c{count}", shape(name))
    ob.matrix_world = Matrix([*rows, [0, 0, 0, 1]])
    ob.color = (*tint, 1)
    holder.objects.link(ob)


ahead = (aim - eye)[:2] / np.linalg.norm((aim - eye)[:2])
wide = 18 / lens * 1.12


def seen(n, e, more=3.0, behind=1.5):
    d = np.stack([n - n0, e - e0], 1)
    along, off = d @ ahead, abs(d @ [-ahead[1], ahead[0]])
    return (along > -behind) & (off < np.maximum(along, 0) * wide + more), np.hypot(*d.T)


dirt = soil()
sheet("near", 320, 1, 0, dirt)
sheet("far", 2400, 8, 320, dirt, .8)


def horizon(half, down):
    """The land beyond `half` metres to the end of the map, a point every 16 m, as FFLand has it."""
    tiles, side = (land.heights.shape[0] - 1) // 64, np.arange(9)
    p, tri, low, top, tint = [], [], [], [], []
    q = (np.arange(8)[:, None] * 9 + np.arange(8)).reshape(-1)
    faces = np.concatenate([np.stack([q, q + 1, q + 10], 1), np.stack([q, q + 10, q + 9], 1)])
    for r, c in np.ndindex(tiles, tiles):
        n, e = land.corner + r * 128, land.corner + c * 128
        if max(abs(n + 64 - n0), abs(e + 64 - e0)) < half - 64 or not seen(np.array([n + 64]), np.array([e + 64]), 200)[0][0]:
            continue
        cover = uniform_filter(land.tile(r, c)[1][..., :9], (9, 9, 1), mode="nearest")[::8, ::8].reshape(-1, 9)
        N, E = np.meshgrid(n + side * 16, e + side * 16, indexing="ij")
        up = land.heights[r * 64:r * 64 + 65:8, c * 64:c * 64 + 65:8]
        tri.append(faces + 81 * len(p)), p.append(np.stack([E - e0, N - n0, up - ground0 - down], -1).reshape(-1, 3))
        low.append(cover[:, :3]), top.append(cover[:, [4, 5, 3]]), tint.append(cover[:, 6:9])
    if p:
        mesh("horizon", np.concatenate(p), np.concatenate(tri), 3, dirt, {"low": np.concatenate(low), "top": np.concatenate(top), "tint": np.concatenate(tint)})


horizon(2400, 2.0)


def ponds(wet, fine, hole=0):
    """The water within `wet` metres, with the ground's own points where `fine`, as FFTileShape.h does it."""
    r0, c0 = (int((v - wet - land.corner) // 8) for v in (n0, e0))
    many = wet // 4 + 1
    levels, step = land._cut(land.levels, r0, c0, many).astype(float), 4 if fine else 1
    ok = np.minimum.reduce([levels[:-1, :-1], levels[1:, :-1], levels[:-1, 1:], levels[1:, 1:]]) > -9e4
    if not ok.any():
        return
    # Dry points only lend their square a number; it isn't drawn.
    levels = np.where(levels > -9e4, levels, np.median(levels[levels > -9e4]))
    fall = np.gradient(levels, 8)
    speed = np.minimum(2, np.sqrt(np.hypot(*fall) / .02))
    side = (many - 1) * step + 1
    at = np.arange(side) / step
    i = np.minimum(at.astype(int), many - 2)
    v, u = (at - i)[:, None], (at - i)[None, :]
    a = lambda t: t[np.ix_(i, i)] * (1 - v) * (1 - u) + t[np.ix_(i, i + 1)] * (1 - v) * u + t[np.ix_(i + 1, i)] * v * (1 - u) + t[np.ix_(i + 1, i + 1)] * v * u
    up, speed = a(levels), a(speed)
    deep = up - land._cut(land.heights, r0 * 4, c0 * 4, (many - 1) * 4 + 1)[::4 // step, ::4 // step]
    ok = np.kron(ok, np.ones((step, step), bool)) & (np.maximum.reduce([deep[:-1, :-1], deep[1:, :-1], deep[:-1, 1:], deep[1:, 1:]]) > -.5)
    N, E = (land.corner + (one + at) * 8.0 for one in (r0, c0))
    if hole:
        ok &= ~((np.abs(N[:-1] + 4 - n0) < hole)[:, None] & (np.abs(E[:-1] + 4 - e0) < hole)[None, :])
    q = (np.arange(side - 1)[:, None] * side + np.arange(side - 1))[ok]
    N, E = np.meshgrid(N, E, indexing="ij")
    p = np.stack([E - e0, N - n0, up - ground0], -1).reshape(-1, 3)
    mesh("water", p, np.concatenate([np.stack([q, q + 1, q + side + 1], 1), np.stack([q, q + side + 1, q + side], 1)]), 3, water(),
         {"deep": np.stack([np.maximum(deep, 0), speed, speed * 0], -1)})


ponds(200, True)
ponds(1600, False, 192)

grown = land.sprouts(n0, e0, version["ff.Land.Reach"])
near, far = seen(grown["at"][:, 0], grown["at"][:, 1])
# As FFFSpare does it: only so many, and those a little larger.
near &= np.random.default_rng(5).random(len(grown)) < version["ff.Land.Plants"]
grown["size"] *= max(version["ff.Land.Plants"], .1) ** -.25
# Nothing grows on a floor of what stands on the land, the rock floor of a cave among it (as AFFLand does).
standing = MADE.parent / "world/buildings.ffblocks"
if standing.exists():
    for kind, low, high in blocks.read(standing.read_bytes())[0]:
        if kind in ("floor", "stairs"):
            near &= ~((grown["at"][:, 0] > low[2] - .12) & (grown["at"][:, 0] < high[2] + .12)
                      & (grown["at"][:, 1] > low[0] - .12) & (grown["at"][:, 1] < high[0] + .12)
                      & (grown["at"][:, 2] + 1.5 > low[1]))
near &= (far > 2.2) | np.isin(np.array(land.names)[grown["plant"]], ["turf", "turf_high"])      # the game parts leaves before the eye
near &= ~np.isin(np.array(land.names)[grown["plant"]], list(looks.FLIES))      # without the engine's clock they lie on the ground
for one in grown[near]:
    names = plants.FULL.get(land.names[one["plant"]] + "_full" * bool(land.bushes), plants.SHAPES[land.names[one["plant"]]])
    name, away = names[int(one["pick"]) % len(names)], math.hypot(one["at"][0] - n0, one["at"][1] - e0)
    if name in about["steps"]:
        k = sum(away > start * version["foliage.LODDistanceScale"] for start in about["from"][1:len(about["steps"][name])])
        name += f"_far{k}" if k else ""
    put(name, one["at"], one["turn"], float(one["size"]), one["tint"])
print("grown", near.sum(), "of", len(grown))

n, e, up, cover = land.cover(n0, e0, 1000)
for at, turn, own, pick, tint in land.ledges(n0, e0, 300):
    names, size, sunk, _ = looks.LAND["ore"]
    if seen(np.array([at[0]]), np.array([at[1]]), 4)[0][0]:
        put(names[pick % len(names)], (*at[:2], at[2] - sunk * size * own / 100), turn, size * own, tint)
for kind, (names, size, sunk, follows) in looks.LAND.items():
    if kind == "ore":
        continue
    a = land.things[kind]
    ok, far = seen(a[:, 0], a[:, 1], 14, 12)
    ok &= far < TREES
    for row, away in zip(a[ok], far[ok]):
        name = names[int(row[0] * 7 + row[1] * 13) % len(names)]
        own = size * min(float(row[4]), 1.7)
        steps = about["steps"].get(name)
        k = sum(away > start * version["foliage.LODDistanceScale"] for start in about["from"][1:]) if steps else 0
        if away < TREES_KNOWN:
            where = cover[int((row[0] - n) / 2), int((row[1] - e) / 2)][-5:]
        else:
            where = land.tile(int((row[0] - land.corner) // 128), int((row[1] - land.corner) // 128))[1][32, 32][-5:]
        tint = sum(w * land.looks[r][follows] for r, w in enumerate(where)) if follows else np.ones(3)
        put(name + (f"_far{k}" if k else ""), (row[0], row[1], float(land.height(row[0], row[1])) - sunk * own / 100), (row[3], 0, 0), own, tint * (.88 + .24 * ((row[0] * 3.7) % 1)))

# Eyes get used to the dark under leaves, as FFLand::LeavesOver and FFSky have it.
trees_ = [(land.things[kind], dark) for kind, dark in (("oak", .8), ("birch", .8), ("pine", 1.0))]
under = min(1.0, sum(float(np.maximum(0, 1 - np.hypot(a[:, 0] - n0, a[:, 1] - e0) / 14).sum()) * dark for a, dark in trees_) / 2.4)
under *= json.loads((HERE.parents[1] / "unreal/Data/light.json").read_text("utf-8"))["under_leaves"]
print("under leaves", round(under, 2))

buildings = MADE.parent / "world/buildings.ffblocks"
if buildings.exists():
    def box_look(name, metres):
        k = Nodes(f"box {name}")
        along = k.add("Mapping")
        along.inputs["Scale"].default_value = (1 / metres,) * 3
        k.join(k.add("NewGeometry").outputs["Position"], along.inputs[0])
        colour = k.picture(f"{name}_colour.jpg", False, along.outputs[0])
        colour.projection = "BOX"
        k.join(k.mix("MULTIPLY", 1.0, colour.outputs[0], k.own()), k.b.inputs["Base Color"])
        k.b.inputs["Roughness"].default_value = .85
        return k.m

    boxes = {}
    for timber, look_ in ((False, box_look(about["stone"], 2.4)), (True, box_look(about["bark"]["Bark"], 1.6))):
        bpy.ops.mesh.primitive_cube_add(size=1)
        cube = bpy.context.object
        boxes[timber] = cube.data
        cube.data.materials.append(look_)
        bpy.data.objects.remove(cube)
    def rock_into(name, low, high):
        data = shape(name)
        if "box" not in data:
            points = np.array([v.co for v in data.vertices])
            data["box"] = [float(v) for v in (*points.min(0), *points.max(0))]
        least, most = np.array(data["box"][:3]), np.array(data["box"][3:])
        want = np.array([high[0] - low[0], high[2] - low[2], high[1] - low[1]]) * (1.15, 1.15, 1.08)
        scale = want / np.maximum(most - least, .1)
        ob = bpy.data.objects.new("crag", data)
        middle = to((low[2] + high[2]) / 2, (low[0] + high[0]) / 2, (low[1] + high[1]) / 2)
        ob.location = [m - (a + b) / 2 * s for m, a, b, s in zip(middle, least, most, scale)]
        ob.scale, ob.color = tuple(scale), (.72, .70, .66, 1)
        holder.objects.link(ob)

    found, spots = blocks.read(buildings.read_bytes())
    for kind, low, high in found:
        if kind == "crag":
            # As FFBlocks draws it: one of the land's rocks fills the box, a little larger.
            names = plants.SHAPES["crag"]
            rock_into(names[int(low[0] * 7 + low[2] * 13 + low[1] * 3) % len(names)], low, high)
            continue
        timber, tint = looks.BOXES[kind]
        ob = bpy.data.objects.new(kind, boxes[timber])
        ob.location = to((low[2] + high[2]) / 2, (low[0] + high[0]) / 2, (low[1] + high[1]) / 2)
        ob.scale, ob.color = (high[0] - low[0], high[2] - low[2], high[1] - low[1]), (*tint, 1)
        holder.objects.link(ob)
    for kind, (x, y, z) in spots:
        if kind == "lamp" and math.hypot(z - n0, x - e0) < 120:
            lamp = bpy.data.objects.new("lamp", bpy.data.lights.new("lamp", "POINT"))
            lamp.location, lamp.data.energy, lamp.data.color = to(z, x, y), 60, (1.0, .62, .30)
            scene.collection.objects.link(lamp)

world = bpy.data.worlds.new("sky")
scene.world = world
world.use_nodes = True
sky = world.node_tree.nodes.new("ShaderNodeTexSky")
sky.sun_elevation, sky.sun_rotation, sky.sun_disc = math.radians(34), math.radians(-68), False
back = world.node_tree.nodes["Background"]
world.node_tree.links.new(sky.outputs[0], back.inputs[0])
back.inputs[1].default_value = .36
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle, sun.data.color = 4.2, .03, (1.0, .80, .58)
sun.rotation_euler = Euler((math.radians(56), 0, math.radians(248)))
scene.collection.objects.link(sun)
cam = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
scene.collection.objects.link(cam)
scene.camera = cam
a, b = Vector(to(*eye)), Vector(to(*aim))
cam.location, cam.rotation_euler = a, (b - a).to_track_quat("-Z", "Y").to_euler()
cam.data.lens, cam.data.clip_end, cam.data.clip_start = lens, 12000, .05
r, c = scene.render, scene.cycles
r.engine = "CYCLES"
c.device, c.samples, c.use_denoising, c.max_bounces, c.transparent_max_bounces = "CPU", samples, True, 8, 400
c.use_adaptive_sampling, c.adaptive_threshold, c.caustics_reflective, c.caustics_refractive = True, .04, False, False
r.resolution_x, r.resolution_y = width, width * 9 // 16
scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure = "AgX", "AgX - Medium High Contrast", .95 + under
# How far everything is comes with the same picture, for the haze.
scene.view_layers[0].use_pass_z = True
r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGB"
scene.use_nodes = True
r.filepath = out
print("ready", round(time.time() - BEGUN), "s,", count, "copies")

START = time.time()
bpy.ops.render.render(write_still=True)
print("drawn", round(time.time() - START), "s")
for m in bpy.data.materials:
    # The haze keeps every cut, or far trees would be boxes in it.
    t = m.node_tree
    if not t:
        continue
    end = next((n for n in t.nodes if n.type == "OUTPUT_MATERIAL"), None)
    b = next((n for n in t.nodes if n.type == "BSDF_PRINCIPLED"), None)
    holes = b and b.inputs["Alpha"].links and b.inputs["Alpha"].links[0].from_socket
    link, add = t.links.new, t.nodes.new
    far_, over, power, less, shine = add("ShaderNodeCameraData"), add("ShaderNodeMath"), add("ShaderNodeMath"), add("ShaderNodeMath"), add("ShaderNodeEmission")
    over.operation, power.operation, less.operation = "DIVIDE", "EXPONENT", "SUBTRACT"
    over.inputs[1].default_value, less.inputs[0].default_value = -looks.HAZE, 1
    link(far_.outputs["View Distance"], over.inputs[0]), link(over.outputs[0], power.inputs[0]), link(power.outputs[0], less.inputs[1]), link(less.outputs[0], shine.inputs["Strength"])
    if holes:
        clear, both = add("ShaderNodeBsdfTransparent"), add("ShaderNodeMixShader")
        link(holes, both.inputs[0]), link(clear.outputs[0], both.inputs[1]), link(shine.outputs[0], both.inputs[2])
    link((both if holes else shine).outputs[0], end.inputs[0])
c.samples, c.use_denoising, back.inputs[1].default_value, sun.hide_render = 16, False, 1, True
world.node_tree.links.remove(back.inputs[0].links[0])
back.inputs[0].default_value = (.42, .42, .42, 1)          # as much haze as stands before the sky
scene.view_settings.view_transform, scene.view_settings.look, scene.view_settings.exposure = "Raw", "None", 0
r.filepath = out + ".mist.png"
bpy.ops.render.render(write_still=True)
from PIL import Image  # noqa: E402
picture = np.asarray(Image.open(out).convert("RGB")).astype("f4") / 255
mist = np.asarray(Image.open(r.filepath).convert("L")).astype("f4")[..., None] / 255
side = float(np.dot([-ahead[1], ahead[0]], [math.cos(math.radians(292)), math.sin(math.radians(292))]))
front = float(np.dot(ahead, [math.cos(math.radians(292)), math.sin(math.radians(292))]))
x = np.clip(.45 + .55 * front + side * (np.linspace(-1, 1, picture.shape[1])) * .5, 0, 1)[None, :, None] ** 1.5
fog = np.array([.40, .45, .47]) * (1 - x) + np.array([.80, .62, .42]) * x
mist = np.clip(mist, 0, .88)
Image.fromarray((np.clip(picture * (1 - mist) + fog * mist, 0, 1) * 255).astype("u1")).save(out)
Path(r.filepath).unlink()

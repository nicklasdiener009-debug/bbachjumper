"""Fire, smoke, steam, dust, sparks, rain and leaves, in /Game/Made/Effects. Runs inside Unreal's editor.

What they look like is in effects_parts: numbers in looks.py, shader code in the .hlsl files, which preview.py shows
without Unreal. AFFFactory hangs `fire`, `smoke`, `steam`, `dust` and `sparks` on machines; AFFEffects lets `rain` and
`leaves` go with the eye, and keeps the numbers in `Air` up to date. AFFPeople lays a `ripple` where somebody swims.

Every piece is a square that the material puts in its place, from the clock alone: nothing here has to be reckoned
while the game runs, however many machines there are.
"""
import os
import sys

import unreal

import common
import graph
from common import ASSETS as files
from common import MODELS, create, fail, fresh, save

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "effects_parts"))
import codes  # noqa: E402
import looks  # noqa: E402

TO = "/Game/Made/Effects"
PICTURES = os.path.join(HERE, "../../assets/effects")
# How much of the picture's height an effect fills when the next level takes over.
SCREEN_SIZES = [1.0, 0.30, 0.12]
# What everything in the air shares. Time: the clock of the machines, in seconds, as ff_draw gives it. Now: the clock
# of the weather. Rain, Leaves, Wet: 0 to 1. Snow: how much of what falls is snow. Turned: how far the leaves are. Lengths in centimetres. Roofs: south-west corner of the map of heights
# (north, east), and its side. Sun, Sky: light as it arrives.
NUMBERS = {"Time": 0.0, "Now": 0.0, "Rain": 0.0, "Leaves": 0.0, "Wet": 0.0, "Snow": 0.0, "Turned": 0.0}
VECTORS = {"Wind": (90.0, 40.0, 0.0), "ToSun": (0.5, 0.5, 0.7), "Sun": (18.0, 14.4, 10.4), "Sky": (4.0, 4.4, 5.4),
           "Eye": (0.0, 0.0, 0.0), "Roofs": (0.0, 0.0, 3200.0)}

meshes = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)


def make_air():
    air = create("Air", TO, unreal.MaterialParameterCollection, unreal.MaterialParameterCollectionFactoryNew())
    for kind, values, key in ((unreal.CollectionScalarParameter, NUMBERS, "scalar_parameters"),
                              (unreal.CollectionVectorParameter, VECTORS, "vector_parameters")):
        made = []
        for name, value in values.items():
            one = kind()
            one.set_editor_property("parameter_name", name)
            one.set_editor_property("default_value", unreal.LinearColor(*value, 0.0) if isinstance(value, tuple) else value)
            made.append(one)
        air.set_editor_property(key, made)
    return air


class Effect(graph.Graph):
    """The material of one kind of effect: see-through, lit by its own code, and without a place of its own."""

    def __init__(self, name, air, blend, copies=True):
        super().__init__(name, TO)
        self.air = air
        for key, value in {"blend_mode": getattr(unreal.BlendMode, "BLEND_" + blend), "two_sided": True,
                           "shading_model": unreal.MaterialShadingModel.MSM_UNLIT,
                           "used_with_instanced_static_meshes": copies}.items():
            self.owner.set_editor_property(key, value)
        self.corner = self.coordinate(0)
        self.own, self.more = (self.mask(self.coordinate(1), part) for part in "rg")

    def shared(self, name):
        made = self.node("CollectionParameter", collection=self.air, parameter_name=name)
        if name in NUMBERS:
            return made
        return self.mask(made, "rg" if name == "Wind" else "rgb")

    def eye(self, *names):
        """Which way the eye looks, and what is right and up for it."""
        return {name: self.code(f"return ResolvedView.View{'Forward' if name == 'Ahead' else name};", {}, name=name) for name in names}

    def copy(self):
        """The four numbers of a copy, as in ff_draw.h."""
        four = [self.node("PerInstanceCustomData", data_index=i, const_default_value=-1.0 if i == 3 else 0.0) for i in range(4)]
        both = four[0]
        for one in four[1:]:
            both = self.of("AppendVector", both, one)
        return both

    def custom(self, name, **sources):
        """A node with our own code, see effects_parts/codes.py."""
        plan = codes.NODES[name]
        if set(sources) != set(plan["in"]):
            fail(f"{name} needs {sorted(plan['in'])}")
        return self.code(codes.code(name), sources, plan["out"], name)

    def numbers(self, values, names):
        """`names`: {the pin of the code: the key in looks.py}."""
        return {pin: self.vector(pin, values[key]) if isinstance(values[key], tuple) else self.scalar(pin, values[key])
                for pin, key in names.items()}

    def between(self, source):
        """Worked out per corner, and handed on to the pixels."""
        return self.of("VertexInterpolator", source)

    def put(self, made):
        """`made` says where a corner is, in centimetres from the place of the copy."""
        place = self.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS,
                          local_origin=unreal.LocalPositionOrigin.INSTANCE)
        # The copies are never turned, but some are larger.
        moved = self.of("Transform", self.of("Subtract", made, place),
                        transform_source_type=unreal.MaterialVectorCoordTransformSource.TRANSFORMSOURCE_INSTANCE,
                        transform_type=unreal.MaterialVectorCoordTransform.TRANSFORM_WORLD)
        self.end(moved, "WORLD_POSITION_OFFSET")

    def film(self, picture, place):
        """The moment that a piece shows, out of a picture with 8 by 8 of them: two that follow, mixed."""
        sampler = unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR
        first = self.of("TextureSample", self.mask(place, "rg"), texture=picture, sampler_type=sampler)
        second = self.of("TextureSample", self.of("AppendVector", (place, "NextX"), (place, "NextY")), texture=picture, sampler_type=sampler)
        return self.of("LinearInterpolate", (first, "RGBA"), (second, "RGBA"), (place, "Between"))

    def finer(self):
        return common.finer(self.owner, -1200, -400)

    def nearly_inside(self):
        """Less of it when the eye is almost in it."""
        return self.mask(self.code("return saturate((Depth * Finer - 90.0) / 250.0);",
                                   {"Depth": self.node("PixelDepth"), "Finer": self.finer()}, name="near"), "r")


def make_puffs(name, p, air, picture):
    g = Effect("M_" + name, air, "TRANSLUCENT")
    puff = g.custom("puff", Corner=g.corner, Own=g.own, Wide=g.more, I=g.copy(), Time=g.shared("Time"), Wind=g.shared("Wind"),
                    **g.eye("Right", "Up"), **g.numbers({**p, "lives": looks.lives(p["seconds"])}, {
                        "Lives": "lives", "Mouth": "mouth", "Rise": "rise", "Small": "small", "Large": "large"}))
    return puffed(g, puff, p, picture)


def make_clouds(name, p, air, picture):
    g = Effect("M_" + name, air, "TRANSLUCENT")
    cloud = g.custom("cloud", Corner=g.corner, Own=g.own, Wide=g.more, I=g.copy(), Time=g.shared("Now"), Wind=g.shared("Wind"),
                     **g.eye("Right", "Up"), **g.numbers({**p, "lives": looks.lives(p["seconds"])}, {
                         "Lives": "lives", "Mouth": "mouth", "Rise": "rise", "Small": "small", "Large": "large",
                         "Once": "once"}))
    return puffed(g, cloud, p, picture)


def puffed(g, puff, p, picture):
    """The rest of a material of puffs, once it is known where they are."""
    g.put(puff)
    old, fade, side = (g.between((puff, pin)) for pin in ("Old", "Fade", "Side"))
    place = g.custom("puff_place", Corner=g.corner, Old=old, Side=side)
    light = g.custom("puff_light", Picture=g.film(picture, place), Old=old, Fade=fade, Side=side, Near=g.nearly_inside(),
                     **g.eye("Right", "Up", "Ahead"), **{pin: g.shared(pin) for pin in ("ToSun", "Sun", "Sky")},
                     **g.numbers(p, {"Tint": "tint", "Fire": "fire", "Dense": "dense"}))
    g.end(light, "EMISSIVE_COLOR")
    # No hard line where it goes through a wall.
    within = g.node("Divide", const_a=60.0)
    g.link(g.finer(), within, 1)
    g.end(g.of("DepthFade", (light, "Cover"), within), "OPACITY")
    return g.done()


def make_blazes(name, p, air, picture):
    g = Effect("M_" + name, air, "ALPHA_COMPOSITE")
    flame = g.custom("blaze", Corner=g.corner, Own=g.own, Ember=g.more, I=g.copy(), Time=g.shared("Now"), Wind=g.shared("Wind"),
                     **g.eye("Right", "Up"), **g.numbers(p, {"Wide": "wide", "High": "high", "Mouth": "mouth"}))
    return flaming(g, flame, p, picture)


def make_flames(name, p, air, picture):
    g = Effect("M_" + name, air, "ALPHA_COMPOSITE")
    flame = g.custom("flame", Corner=g.corner, Own=g.own, Ember=g.more, I=g.copy(), Time=g.shared("Time"), Wind=g.shared("Wind"),
                     **g.eye("Right", "Up"), **g.numbers(p, {"Wide": "wide", "High": "high"}))
    return flaming(g, flame, p, picture)


def flaming(g, flame, p, picture):
    g.put(flame)
    moment, shine, side = (g.between((flame, pin)) for pin in ("Moment", "Shine", "Side"))
    heat = g.mask(g.film(picture, g.custom("flame_place", Corner=g.corner, Moment=moment, Side=side)), "r")
    light = g.custom("flame_light", Heat=heat, Corner=g.corner, Ember=g.between(g.more), Shine=shine, Near=g.nearly_inside(),
                     **g.numbers(p, {"Rim": "rim", "Core": "core"}))
    g.end(light, "EMISSIVE_COLOR")
    g.end((light, "Cover"), "OPACITY")
    return g.done()


def make_sparks(name, p, air):
    g = Effect("M_" + name, air, "ADDITIVE")
    spark = g.custom("spark", Corner=g.corner, Own=g.own, I=g.copy(), Time=g.shared("Time"), **g.eye("Ahead"),
                     **g.numbers(p, {"Fast": "fast", "Spread": "spread"}))
    g.put(spark)
    g.end(g.custom("spark_light", Corner=g.corner, Heat=g.between((spark, "Heat")), **g.numbers(p, {"Rim": "rim", "Core": "core"})),
          "EMISSIVE_COLOR")
    return g.done()


def make_falling(name, p, air, black):
    """Rain or leaves. The mesh hangs on the eye, the drops hang in the world."""
    g = Effect("M_" + name, air, "TRANSLUCENT", copies=False)
    kind = "Ring" if name == "rain" else "Kind"
    here = {"Time": g.shared("Now"), "Eye": g.shared("Eye"), "Box": g.scalar("Box", p["box"])}
    falls = {"Snow": g.shared("Snow")} if name == "rain" else {}
    spot = g.custom(f"{'rain' if name == 'rain' else 'leaf'}_spot", Own=g.own, Wind=g.shared("Wind"), **{kind: g.more}, **falls, **here)
    # How high the land or a roof is there.
    at = g.mask(g.code("return float3((Spot.y - Roofs.y) / Roofs.z, (Spot.x - Roofs.x) / Roofs.z, 0.0);",
                       {"Spot": spot, "Roofs": g.shared("Roofs")}, name="in the map of heights"), "rg")
    top = g.of("TextureSampleParameter2D", at, parameter_name="Heights", texture=black, const_mip_value=0,
               sampler_type=unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR,
               mip_value_mode=unreal.TextureMipValueMode.TMVM_MIP_LEVEL)
    common_ = {"Corner": g.corner, "Own": g.own, kind: g.more, "Spot": spot, "Top": (top, "R"), **here}
    if name == "rain":
        made = g.custom("rain", Wind=g.shared("Wind"), Much=g.shared("Rain"), **falls, **g.eye("Right", "Up"), **common_)
        light = g.custom("rain_light", Corner=g.corner, Ring=g.between(g.more), Seen=g.between((made, "Seen")),
                         Flake=g.between((made, "Flake")), Sun=g.shared("Sun"), Sky=g.shared("Sky"))
    else:
        made = g.custom("leaf", Much=g.shared("Leaves"), **g.eye("Right", "Up"), **common_)
        light = g.custom("leaf_light", Corner=g.corner, Kind=g.between(g.more), Seen=g.between((made, "Seen")),
                         Shade=g.between((made, "Shade")), Turned=g.shared("Turned"), Sun=g.shared("Sun"), Sky=g.shared("Sky"))
    g.put(made)
    g.end(light, "EMISSIVE_COLOR")
    g.end((light, "Cover"), "OPACITY")
    return g.done()


def make_ripples(name, p, air):
    g = Effect("M_" + name, air, "TRANSLUCENT")
    ring = g.custom("ripple", Corner=g.corner, I=g.copy(), Time=g.shared("Now"), **g.numbers(p, {"Lasts": "seconds"}))
    g.put(ring)
    light = g.custom("ripple_light", Corner=g.corner, **{pin: g.between((ring, pin)) for pin in ("Old", "Strong", "Own")},
                     **{pin: g.shared(pin) for pin in ("Sun", "Sky")})
    g.end(light, "EMISSIVE_COLOR")
    g.end((light, "Cover"), "OPACITY")
    return g.done()


def make_mesh(name, material):
    parts = []
    while os.path.exists(file := os.path.join(MODELS, "effects", f"{name}_level{len(parts)}.glb")):
        found = common.models(file, TO + "/Parts")
        if len(found) != 1:
            fail(f"{file} gave {len(found)} meshes instead of 1")
        parts += found.values()
    if not parts:
        fail(f"{name}: no mesh; effects() in Make/prepare.py makes them")
    mesh = files.duplicate_asset(f"{TO}/Parts/{parts[0].get_name()}", f"{TO}/{name}") or fail(f"{name}: no copy")
    # Nanite can't draw what is see-through.
    settings = meshes.get_nanite_settings(mesh)
    settings.set_editor_property("enabled", False)
    meshes.set_nanite_settings(mesh, settings, True)
    for n in range(1, len(parts)):
        if meshes.set_lod_from_static_mesh(mesh, n, parts[n], 0, True) != n:
            fail(f"{name}: level {n} did not go in")
    for n in range(len(parts)):
        settings = meshes.get_lod_build_settings(mesh, n)
        for key, value in dict(recompute_normals=False, recompute_tangents=False, use_mikk_t_space=False, remove_degenerates=False,
                               generate_lightmap_u_vs=False, use_full_precision_u_vs=True).items():
            settings.set_editor_property(key, value)
        meshes.set_lod_build_settings(mesh, n, settings)
        if meshes.get_num_uv_channels(mesh, n) != 2:
            fail(f"{name}: level {n} lost the numbers of its pieces")
    if len(parts) > 1 and not meshes.set_lod_screen_sizes(mesh, SCREEN_SIZES[:len(parts)]):
        fail(f"{name}: the screen sizes were refused")
    for slot in range(len(mesh.get_editor_property("static_materials"))):
        mesh.set_material(slot, material)
    return mesh


def bring_picture(file):
    """Numbers rather than colours, all four of them."""
    made = common.picture(file, TO, "data")
    made.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_BC7)
    return made


def make():
    fresh(TO)
    air = make_air()
    smoke, fire = (bring_picture(os.path.join(PICTURES, name)) for name in ("smoke.png", "fire.png"))
    black = bring_picture(os.path.join(MODELS, "effects/black.png"))
    materials = {name: make_puffs(name, p, air, smoke) for name, p in looks.PUFFS.items()}
    materials |= {name: make_flames(name, p, air, fire) for name, p in looks.FLAMES.items()}
    materials |= {name: make_clouds(name, p, air, smoke) for name, p in looks.CLOUDS.items()}
    materials |= {name: make_blazes(name, p, air, fire) for name, p in looks.BLAZES.items()}
    materials |= {name: make_sparks(name, p, air) for name, p in looks.SPARKS.items()}
    materials |= {name: make_falling(name, p, air, black) for name, p in looks.AIR.items()}
    materials |= {name: make_ripples(name, p, air) for name, p in looks.WATER.items()}
    for name, material in materials.items():
        make_mesh(name, material)
    files.delete_directory(TO + "/Parts")
    save()

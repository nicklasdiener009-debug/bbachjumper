"""Everything the factory is drawn with, in /Game/Made/Factory. Runs inside Unreal's editor.

Meshes with four levels of detail, one material that also moves them, and `Models`, the
list that AFFFactory works with. `prepare.py` has put the models into Data/Made/models/factory.
Ran in Unreal 5.9 on a Mac on 2026-12-22.

What hasn't changed since the last import stays as it is, see factory_parts/kept.py. FF_ONLY=hearth,belt_*,item_*
makes only those new, for a quick film; what is missing then is not drawn, and is named in the log.
"""
import fnmatch
import json
import os
import sys
import time
from pathlib import Path

import unreal

import common
from common import ASSETS as files
from common import MATERIALS as lib
from common import MODELS, create, fail, fresh, link, picture, save, variant, vary

HERE = os.path.dirname(os.path.abspath(__file__))
STYLE = os.path.join(HERE, "../../assets/style")
sys.path[:0] = [os.path.join(HERE, "factory_parts"), STYLE]
import bake  # noqa: E402
import layers  # noqa: E402
import kept  # noqa: E402
import nodes  # noqa: E402
import unreal_style  # noqa: E402

TO = "/Game/Made/Factory"
FROM = os.path.join(MODELS, "factory")
# How much of the picture's height a thing fills when the next level takes over. A belt has to reach its
# last level within 260 m, because from there on it is drawn in longer pieces made of that level.
SCREEN_SIZES = {"machine": [1.0, 0.28, 0.10, 0.03], "mover": [1.0, 0.20, 0.07, 0.025], "belt": [1.0, 0.06, 0.02, 0.008], "good": [1.0, 0.09, 0.03, 0.01]}
WHAT = {"machine": 0.0, "belt": 1.0, "good": 2.0, "mover": 3.0}

meshes = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)


# ---- materials


class Graph:
    """Puts the nodes of one material together, and stops at the first one that doesn't fit."""

    def __init__(self, name):
        self.owner = common.material(name, TO, keep=True)
        self.owner.set_editor_property("used_with_instanced_static_meshes", True)
        self.row = 0

    def node(self, kind, **values):
        self.row += 1
        made = lib.create_material_expression(
            self.owner, getattr(unreal, "MaterialExpression" + kind), -300 * (self.row % 6 + 1), 120 * self.row)
        for key, value in values.items():
            made.set_editor_property(key, value)
        return made

    def link(self, source, to, pin):
        """`source` is a node or a node and the name of its output; `pin` a name or a number."""
        made, out = source if isinstance(source, tuple) else (source, "")
        if isinstance(pin, int):
            pin = str(lib.get_material_expression_input_names(to)[pin])
        link(made, out, to, pin)

    def end(self, source, at):
        made, out = source if isinstance(source, tuple) else (source, "")
        common.ends(made, out, at)

    def custom(self, name, **sources):
        """A node with our own code, see nodes.py."""
        plan = nodes.NODES[name]
        if set(sources) != set(plan["in"]):
            fail(f"{name} needs {sorted(plan['in'])}")
        return self.code(nodes.code(plan), sources, plan["out"], name)

    def code(self, text, sources, outs=(), name=""):
        types = unreal.CustomMaterialOutputType
        sizes = {"float": types.CMOT_FLOAT1, "float2": types.CMOT_FLOAT2, "float3": types.CMOT_FLOAT3,
                 "float4": types.CMOT_FLOAT4}
        ins, more = [], []
        for pin in sources:
            one = unreal.CustomInput()
            one.set_editor_property("input_name", pin)
            ins.append(one)
        for pin in outs:
            one = unreal.CustomOutput()
            one.set_editor_property("output_name", pin)
            one.set_editor_property("output_type", sizes[outs[pin]])
            more.append(one)
        made = self.node("Custom", description=name, code=text, output_type=types.CMOT_FLOAT3, inputs=ins,
                         additional_outputs=more)
        for pin, source in sources.items():
            self.link(source, made, pin)
        return made

    def between(self, source):
        """Worked out per corner, and handed on to the pixels."""
        made = self.node("VertexInterpolator")
        self.link(source, made, 0)
        return made

    def both(self, one, other):
        made = self.node("AppendVector")
        self.link(one, made, 0)
        self.link(other, made, 1)
        return made

    def numbers(self):
        """The four numbers that every copy has."""
        n = [self.node("PerInstanceCustomData", data_index=i, const_default_value=-1.0 if i == 3 else 0.0)
             for i in range(4)]
        return self.both(self.both(self.both(n[0], n[1]), n[2]), n[3])

    def time(self, clock):
        """The factory's clock. For the picture before this one it is the clock of that one, or
        everything that moves would leave a smear."""
        now, before = (self.node("CollectionParameter", collection=clock, parameter_name=n) for n in ("Time", "Before"))
        made = self.node("PreviousFrameSwitch")
        self.link(now, made, 0)
        self.link(before, made, 1)
        return made

    def coordinate(self, number):
        return self.node("TextureCoordinate", coordinate_index=number)

    def scalar(self, name, value):
        return self.node("ScalarParameter", parameter_name=name, default_value=value)

    def picture(self, name, start, kind, at):
        made = self.node("TextureSampleParameter2D", parameter_name=name, texture=start,
                         sampler_type=getattr(unreal.MaterialSamplerType, "SAMPLERTYPE_" + kind))
        self.link(at, made, 0)
        return made

    def turn(self, vector, source, to):
        made = self.node("Transform",
                         transform_source_type=getattr(unreal.MaterialVectorCoordTransformSource, "TRANSFORMSOURCE_" + source),
                         transform_type=getattr(unreal.MaterialVectorCoordTransform, "TRANSFORM_" + to))
        self.link(vector, made, 0)
        return made

    def foot(self):
        """Where the copy stands in the world."""
        made = self.node("TransformPosition",
                         transform_source_type=unreal.MaterialPositionTransformSource.TRANSFORMPOSSOURCE_INSTANCE,
                         transform_type=unreal.MaterialPositionTransformSource.TRANSFORMPOSSOURCE_WORLD)
        self.link(self.node("Constant3Vector", constant=unreal.LinearColor(0, 0, 0, 0)), made, 0)
        return made

    def in_own_size(self, place, foot):
        """A place in the world for patterns: they are as fine as the copy is small."""
        return self.code("return Finer > 1.0 ? Foot + (WP - Foot) * Finer : WP;",
                         {"WP": place, "Foot": foot, "Finer": common.finer(self.owner, -900, -300)}, name="own size")

    def minus(self, one, other):
        made = self.node("Subtract")
        self.link(one, made, 0)
        self.link(other, made, 1)
        return made

    def done(self):
        lib.recompile_material(self.owner)
        return self.owner


def make_clock():
    clock = create("Clock", TO, unreal.MaterialParameterCollection, unreal.MaterialParameterCollectionFactoryNew())
    values = []
    for name in ("Time", "Before"):
        one = unreal.CollectionScalarParameter()
        one.set_editor_property("parameter_name", name)
        values.append(one)
    clock.set_editor_property("scalar_parameters", values)
    return clock


def make_weather():
    """How much snow lies, for what is built. Of its own and not the land's, which is made anew with the land. Made once,
    so that the materials go on finding it. AFFFactory sets it as the game goes."""
    path = TO + "/Weather"
    if files.does_asset_exist(path):
        return files.load_asset(path)
    made = create("Weather", TO, unreal.MaterialParameterCollection, unreal.MaterialParameterCollectionFactoryNew())
    snow = unreal.CollectionScalarParameter()
    snow.set_editor_property("parameter_name", "Snow")
    snow.set_editor_property("default_value", 0.0)
    made.set_editor_property("scalar_parameters", [snow])
    if not files.save_loaded_asset(made, False):
        fail(f"{path} could not be saved")
    return made


def make_surface(clock, pictures, layered):
    """One material for machines, belts and goods: how they look, and movement. `layered`: a scanned
    surface with traces of use, as in layers.py. Without: the painted look, for plain pieces."""
    g = Graph("M_Factory_layers" if layered else "M_Factory")
    what, numbers, time = g.scalar("What", 0.0), g.numbers(), g.time(clock)

    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS,
                   local_origin=unreal.LocalPositionOrigin.INSTANCE)
    moves = g.node("TextureObject", texture=pictures["moves"], sampler_type=unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR)
    motion = g.custom("motion", P=place, A=g.coordinate(3), B=g.coordinate(4), C=g.coordinate(5), D=g.coordinate(6),
                      E=g.coordinate(7), I=numbers, Time=time, What=what, Moves=moves)
    g.end(g.turn(g.minus(motion, place), "INSTANCE", "WORLD"), "WORLD_POSITION_OFFSET")

    slide = g.node("AppendVector")
    slides = g.between((motion, "Slide"))
    g.link(slides, slide, 0)
    g.link(g.node("Constant", r=0.0), slide, 1)
    at = g.node("Add")
    g.link(g.coordinate(0), at, 0)
    g.link(slide, at, 1)
    tone = g.picture("Tone", pictures["wood_a"], "COLOR", at)
    bump = g.picture("Bump", pictures["wood_n"], "NORMAL", at)
    orm = g.picture("ORM", pictures["wood_o"], "MASKS", at)
    glow = g.picture("Glow", pictures["none"], "COLOR", at)

    g.owner.set_editor_property("tangent_space_normal", False)
    normal = g.custom("turned", N=g.turn((bump, "RGB"), "TANGENT", "INSTANCE"), Q=g.between((motion, "Turn")))
    normal = g.turn(normal, "INSTANCE", "WORLD")
    g.end(normal, "NORMAL")

    def ends(colour, light):
        """The arm of a machine has the colour of what it says. Snow lies on what of a machine or belt looks up."""
        colour = g.code("return lerp(C, float3(0.72, 0.76, 0.82), Snow * smoothstep(0.7, 0.93, N.z) * step(What, 1.5));",
                        {"C": colour, "N": normal, "What": what,
                         "Snow": g.node("CollectionParameter", collection=make_weather(), parameter_name="Snow")}, name="snow")
        painted = g.custom("painted", C=colour, Slide=slides, Time=time, What=what)
        g.end(painted, "BASE_COLOR")
        both = g.node("Add")
        g.link(light, both, 0)
        g.link((painted, "Shine"), both, 1)
        g.end(both, "EMISSIVE_COLOR")

    if layered:
        traces_of_use(g, tone, orm, glow, g.between(place), numbers, time, what, ends)
        return g.done()
    look = unreal_style.LOOKS["surface"]
    # Where the noise of the paint comes from must not move with the parts.
    still = g.node("WorldPosition", world_position_shader_offset=unreal.WorldPositionIncludedOffsets.WPT_EXCLUDE_ALL_SHADER_OFFSETS)
    foot = g.foot()
    still = g.in_own_size(still, foot)
    tint = g.node("VectorParameter", parameter_name="Tint", default_value=unreal.LinearColor(1, 1, 1, 1))
    painted = g.code(unreal_style.PAINT, {
        "T": (tone, "RGB"), "C": g.node("VertexColor"), "Tint": tint, "WP": still, "N": normal, "Foot": foot,
        "E1": g.coordinate(1), "E2": g.coordinate(2), "Edges": g.scalar("Edges", 0.0), "Edge": g.scalar("Edge", look["edge"]),
        "EdgeWidth": g.scalar("EdgeWidth", look["edge_width"]), "Shade": g.scalar("Shade", look["shade"]),
        "Damp": g.scalar("Damp", look["damp"])}, name="paint")

    rough = g.node("Multiply")
    g.link((orm, "G"), rough, 0)
    g.link(g.scalar("Rough", 1.0), rough, 1)
    g.end(rough, "ROUGHNESS")
    metal = g.node("Multiply")
    g.link((orm, "B"), metal, 0)
    g.link(g.scalar("Metal", 0.0), metal, 1)
    g.end(metal, "METALLIC")
    g.end((orm, "R"), "AMBIENT_OCCLUSION")
    ends(painted, g.custom("glow", Sheet=(glow, "RGB"), I=numbers, Time=time, What=what, P=g.between(place),
                           Edge=g.node("Constant", r=0.0)))
    return g.done()


def traces_of_use(g, tone, orm, glow, place, numbers, time, what, ends):
    """The colour of layers.py. The place is the one before the part moved, so nothing swims."""
    marks = g.node("VertexColor")
    numbered = {}
    for key, value in layers.LAYERS.items():
        numbered[key] = (g.node("VectorParameter", parameter_name=key, default_value=unreal.LinearColor(*value, 0.0))
                         if isinstance(value, tuple) else g.scalar(key, value))
    heat = {key: numbered.pop(key) for key in ("Glow", "Cool")}
    numbered.pop("Relief")
    made = g.code(layers.CODE, {"C": (tone, "RGB"), "ORM": (orm, "RGB"), "V": marks, "Piece": (marks, "A"), "P": place, **numbered},
                  {"Rough": "float", "Metal": "float", "Shade": "float"}, "traces of use")
    for pin, end in (("Rough", "ROUGHNESS"), ("Metal", "METALLIC"), ("Shade", "AMBIENT_OCCLUSION")):
        g.end((made, pin), end)
    # The part of `glow` below that knows whether the fire is fed multiplies by 3.
    sheet = g.code("return S * Glow / 3.0 * (1.0 - Cool * saturate(V.r * 0.8 + (1.0 - V.g) * 0.5));",
                   {"S": (glow, "RGB"), "V": marks, **heat}, name="heat")
    ends(made, g.custom("glow", Sheet=sheet, I=numbers, Time=time, What=what, P=place, Edge=(marks, "R")))


def make_water(clock):
    """The water of basins, troughs and wells. Its models are told no colour, unlike pipes and the glass of a tank."""
    g = Graph("M_Water")
    place, up = g.in_own_size(g.node("WorldPosition"), g.foot()), g.node("VertexNormalWS")
    time = g.time(clock)
    g.end(g.custom("water", P=place, N=up, Time=time), "BASE_COLOR")
    g.end(g.node("Constant", r=0.06), "ROUGHNESS")
    g.end(g.custom("ripples", P=place, N=up, Time=time), "NORMAL")
    # Its code gives which way it faces in the world.
    g.owner.set_editor_property("tangent_space_normal", False)
    return g.done()


def make_liquid(clock):
    """What runs in pipes and stands in the glass of tanks."""
    g = Graph("M_Liquid")
    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS,
                   local_origin=unreal.LocalPositionOrigin.INSTANCE)
    seen = g.custom("liquid", P=g.between(place), I=g.numbers(), Time=g.time(clock))
    g.end(seen, "BASE_COLOR")
    g.end(g.node("Constant", r=0.12), "ROUGHNESS")
    # A little light of its own, or nobody could see it in the shade of a pipe.
    faint = g.node("Multiply")
    g.link(seen, faint, 0)
    g.link(g.node("Constant", r=0.12), faint, 1)
    g.end(faint, "EMISSIVE_COLOR")
    return g.done()


def make_glass(clock, pictures):
    """Glass one looks through, the surface `glass_clear`. It costs as much as smoke, so only the nearest level of a model
    may have it."""
    g = Graph("M_Glass")
    g.owner.set_editor_property("blend_mode", unreal.BlendMode.BLEND_TRANSLUCENT)
    g.owner.set_editor_property("translucency_lighting_mode", unreal.TranslucencyLightingMode.TLM_SURFACE)
    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS,
                   local_origin=unreal.LocalPositionOrigin.INSTANCE)
    moves = g.node("TextureObject", texture=pictures["moves"], sampler_type=unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR)
    motion = g.custom("motion", P=place, A=g.coordinate(3), B=g.coordinate(4), C=g.coordinate(5), D=g.coordinate(6),
                      E=g.coordinate(7), I=g.numbers(), Time=g.time(clock), What=g.node("Constant", r=0.0), Moves=moves)
    g.end(g.turn(g.minus(motion, place), "INSTANCE", "WORLD"), "WORLD_POSITION_OFFSET")
    # Old glass: a little green, and thicker to the eye at its edges.
    g.end(g.node("Constant3Vector", constant=unreal.LinearColor(0.10, 0.16, 0.12, 0.0)), "BASE_COLOR")
    g.end(g.node("Constant", r=0.08), "ROUGHNESS")
    rim = g.node("Fresnel", exponent=2.5, base_reflect_fraction=0.16)
    g.end(rim, "OPACITY")
    return g.done()


class Assets:
    """Loads what is still good, and makes the rest."""

    def __init__(self):
        self.kept = kept.Kept(os.path.join(os.path.dirname(MODELS), "factory-kept.json"))
        engine = str(unreal.SystemLibrary.get_engine_version())
        self.new = self.old = 0
        # In a file from before the parts below had marks of their own, meshes and pictures were made by the same script.
        before = "code" in self.kept.marks
        self.kept.forget("code")
        if not before and not self.kept.has("engine", engine):
            self.kept.forget()
            fresh(TO)
        self.kept.done("engine", engine)
        # A mesh takes 15 seconds and there are hundreds, so they stay while what makes meshes is the same. A new material
        # is made inside the old one: what uses it goes on using it.
        looks = [Path(__file__), Path(common.__file__), Path(layers.__file__), Path(unreal_style.__file__), Path(nodes.__file__)]
        self.made_by("Surfaces/", kept.mark(*looks, *sorted(Path(HERE, "factory_parts").glob("*.hlsl"))), before)
        self.made_by("Models/", kept.mark(SCREEN_SIZES, kept.code(__file__, "bring_in", "without_nanite", "settle", "make_mesh"),
                                          kept.code(common.__file__, "models", "bring")))
        self.made_by("Pictures/", kept.mark(kept.code(common.__file__, "picture", "bring")))

    def made_by(self, folder, code, anew=False):
        """What is in this folder is made again with another script. The materials beside it go with `Surfaces/`."""
        if anew or self.kept.marks.get(f"code {folder}", code) != code:
            for path in list(self.kept.marks):
                if path.startswith(folder) or folder == "Surfaces/" and path.startswith("M_"):
                    self.kept.forget(path)
        self.kept.done(f"code {folder}", code)

    def get(self, path, mark, make):
        """`path` below TO. `make` gives the asset, and gets the old one if there is one."""
        old = files.load_asset(f"{TO}/{path}") if files.does_asset_exist(f"{TO}/{path}") else None
        if old and self.kept.has(path, mark):
            self.old += 1
            return old
        self.kept.forget(path)
        made = make(old)
        if not files.save_loaded_asset(made, False):
            fail(f"{path} could not be saved")
        self.kept.done(path, mark)
        self.new += 1
        return made


def make_pictures(assets):
    """The painted surfaces of the whole world, and what the finished models brought along."""
    kinds = {"a": "colour", "n": "normal", "o": "data", "colour": "colour", "normal": "normal", "orm": "data", "glow": "colour"}
    out = {"none": files.load_asset("/Engine/EngineResources/Black"), "flat": files.load_asset("/Engine/EngineMaterials/DefaultNormal")}

    def bring(file, kind):
        name = os.path.splitext(os.path.basename(file))[0]
        # An import over the old picture leaves everything that uses it as it is.
        return assets.get(f"Pictures/T_{name}", kept.mark(Path(file), kind), lambda _: picture(file, TO + "/Pictures", kind))

    for folder in (os.path.join(STYLE, "tex"), FROM):
        for file in sorted(os.listdir(folder)):
            name, end = os.path.splitext(file)
            kind = kinds.get(name.rsplit("_", 1)[-1])
            if end == ".png" and kind:
                out[name] = bring(os.path.join(folder, file), kind)
    out["moves"] = bring(os.path.join(FROM, "moves.png"), "table")
    return out


class Surfaces:
    """A variant of the material for every surface and use, made when it is first needed."""

    def __init__(self, assets, painted, layered, liquid, water, glass, pictures, used):
        """`used`: the numbers of the scanned surfaces, for layers.py."""
        self.assets, self.liquid, self.water, self.glass = assets, liquid, water, glass
        self.painted, self.layered, self.pictures, self.used, self.made = painted, layered, pictures, used, {}
        self.style = {plan["name"].removeprefix("MI_"): plan for plan in unreal_style.plan()}

    @staticmethod
    def own(surface, name):
        """The name of its material, for a surface that has one of its own."""
        if surface.removeprefix("plain_") == "liquid":
            return "M_Liquid" if name.startswith(("pipe_", "gauge")) else "M_Water"
        return "M_Glass" if surface == "glass_clear" else None

    def get(self, surface, what, name):
        """`name`: the model it is for."""
        own = self.own(surface, name)
        if own:
            return {"M_Liquid": self.liquid, "M_Water": self.water, "M_Glass": self.glass}[own]
        name = f"MI_{surface}_{what}"
        if name not in self.made:
            parent, numbers, colours = self.painted, {"What": WHAT[what]}, {}
            painted = surface.removeprefix("plain_")
            if surface != "kit" and surface + "_colour" in self.pictures:
                parent = self.layered
                more, colours = layers.values(self.used.get(surface, {}))
                shines = surface + "_glow" in self.pictures
                numbers.update({"Glow": 3.0 if shines else 0.0, **more})
                pictures = {"Tone": surface + "_colour", "Bump": surface + "_normal" if surface + "_normal" in self.pictures else "flat",
                            "ORM": surface + "_orm", "Glow": surface + "_glow" if shines else "none"}
            elif painted in self.style:
                plan = self.style[painted]
                pictures = dict(zip(("Tone", "Bump", "ORM"), plan["pictures"]))
                colours["Tint"] = (*plan["tint"], 1.0)
                numbers.update(Metal=plan["metal"], Rough=plan["rough"])
            elif surface == "kit" and "kit_colour" in self.pictures:
                pictures = {"Tone": "kit_colour", "Bump": "kit_normal", "ORM": "kit_orm", "Glow": "kit_glow"}
                numbers["Metal"] = 1.0
            else:
                fail(f"nothing is known about the surface {surface}")
            values = (parent, numbers, colours, {slot: self.pictures[p] for slot, p in pictures.items()})
            mark = kept.mark(parent is self.layered, numbers, colours, pictures)
            self.made[name] = self.assets.get(f"Surfaces/{name}", mark, lambda old: vary(old, *values) if old else
                                              variant(name, TO + "/Surfaces", *values))
        return self.made[name]


# ---- meshes


def bring_in(file):
    """A .glb with one mesh, and nothing else that came with it."""
    found = common.models(os.path.join(FROM, file), TO + "/Parts")
    if len(found) != 1:
        fail(f"{file} gave {len(found)} meshes instead of 1")
    return next(iter(found.values()))


def without_nanite(mesh):
    """The import turns it on by itself. It is still beta on Macs, can't draw see-through materials,
    and would leave out our own four levels."""
    settings = meshes.get_nanite_settings(mesh)
    settings.set_editor_property("enabled", False)
    meshes.set_nanite_settings(mesh, settings, True)


def settle(mesh, level):
    settings = meshes.get_lod_build_settings(mesh, level)
    wanted = dict(recompute_normals=False, recompute_tangents=False, use_mikk_t_space=False,
                  # Places and axes in there need more than the usual half numbers.
                  use_full_precision_u_vs=True, generate_lightmap_u_vs=False, remove_degenerates=False)
    # Setting them builds the mesh again, also when nothing is new.
    if all(settings.get_editor_property(key) == value for key, value in wanted.items()):
        return
    for key, value in wanted.items():
        settings.set_editor_property(key, value)
    meshes.set_lod_build_settings(mesh, level, settings)


def lets_light_out(surface):
    """Glass, and what glows: a lamp stands inside its glass, a fire inside its coals. With a shadow they would be dark."""
    return surface.removeprefix("plain_").startswith(("coals", "glass", "melt"))


def open_to_light(mesh, levels):
    for n in range(levels):
        for section in range(mesh.get_num_sections(n)):
            slot = meshes.get_lod_material_slot(mesh, n, section)
            surface = mesh.get_material(slot).get_name().removeprefix("MI_")
            if surface == "M_Glass" or lets_light_out(surface):
                meshes.enable_section_cast_shadow(mesh, False, n, section)


def make_mesh(name, levels, surfaces, what):
    """All levels as one mesh. The first becomes the mesh, the others are put into it."""
    parts = [bring_in(levels[str(n)]["file"]) for n in range(len(levels))]
    # Before they are joined, because the far levels of a roof have other surfaces than the near one:
    # so each level brings its own materials along, however Unreal arranges the slots of the whole.
    for part in parts:
        for number, slot in enumerate(part.get_editor_property("static_materials")):
            part.set_material(number, surfaces.get(str(slot.get_editor_property("material_slot_name")), what, name))
    mesh = files.duplicate_asset(f"{TO}/Parts/{parts[0].get_name()}", f"{TO}/Models/{name}") or fail(f"{name}: no copy")
    without_nanite(mesh)
    for n in range(1, len(parts)):
        if meshes.set_lod_from_static_mesh(mesh, n, parts[n], 0, True) != n:
            fail(f"{name}: level {n} did not go in")
    for n in range(len(parts)):
        settle(mesh, n)
        if meshes.get_num_uv_channels(mesh, n) != (8 if what in ("machine", "mover") else 7):
            fail(f"{name}: level {n} lost the coordinates that hold its movement")
    if not meshes.set_lod_screen_sizes(mesh, SCREEN_SIZES[what][:len(parts)]):
        fail(f"{name}: the screen sizes were refused")
    if any(lets_light_out(m) for level in levels.values() for m in level["materials"]):
        open_to_light(mesh, len(parts))
    # Parts move out of the box around the mesh: hammers rise, belts are cut slanted.
    reach = {"machine": 60.0, "mover": 60.0, "belt": 20.0, "good": 5.0}[what]
    # In one step, because each one builds the mesh again.
    reach = unreal.Vector(reach, reach, reach)
    mesh.set_editor_properties({"positive_bounds_extension": reach, "negative_bounds_extension": reach})
    return mesh


def make_meshes(assets, listed, surfaces, same):
    """Those that FF_ONLY names, or all. Of the others it takes what is there."""
    only = [name.strip() for name in os.environ.get("FF_ONLY", "").split(",") if name.strip()]
    # Every name for a mesh: its own, and those of what is drawn like it. A good is called with or without item_.
    names = {name: name for name in listed} | same["models"] | {f"item_{n}": drawn for n, drawn in same["goods"].items()}
    names |= {name.removeprefix("item_"): drawn for name, drawn in names.items() if name.startswith("item_")}
    wanted = {names[found] for name in only for found in fnmatch.filter(names, name)}
    if only and not wanted:
        fail(f"FF_ONLY={','.join(only)} names nothing that there is")
    made = {}
    for name, levels in listed.items():
        path = f"Models/{name}"
        if only and name not in wanted:
            if files.does_asset_exist(f"{TO}/{path}"):
                made[name] = files.load_asset(f"{TO}/{path}")
            continue
        what = "mover" if name in same["movers"] else bake.what_is(name)
        # The surfaces first: a mesh that stays may have one whose numbers are new.
        used = {m for level in levels.values() for m in level["materials"]}
        for material in used:
            surfaces.get(material, what, name)
        # A mesh keeps the materials it was made with, so another choice of them is another mesh. For glass there was never
        # another one, so the marks don't speak of it.
        own = sorted({surfaces.own(material, name) for material in used} - {None, "M_Glass"})

        if any(map(lets_light_out, used)):
            own.append("lets light out")

        def new(old):
            if old:
                files.delete_asset(f"{TO}/{path}")
            start = time.monotonic()
            mesh = make_mesh(name, levels, surfaces, what)
            unreal.log(f"Factory: {name} in {time.monotonic() - start:.1f} s")
            return mesh
        made[name] = assets.get(path, kept.mark(what, *(Path(FROM, level["file"]) for level in levels.values()), *([own] if own else [])), new)
    # What was made for models that are gone now.
    for path in [p for p in assets.kept.marks if p.startswith("Models/")]:
        if path.removeprefix("Models/") not in listed:
            files.delete_asset(f"{TO}/{path}")
            assets.kept.forget(path)
    missing = sorted(set(listed) - set(made))
    if missing:
        unreal.log_warning(f"Factory: not made and not drawn: {', '.join(missing)}")
    return made


def make():
    if not os.path.exists(os.path.join(FROM, "models.json")):
        fresh(TO)
        unreal.log_warning("Factory: no models, see factory() in Make/prepare.py. Nothing will be drawn.")
        return
    with open(os.path.join(FROM, "models.json"), encoding="utf-8") as file:
        listed = json.load(file)
    with open(os.path.join(FROM, "marks.txt"), encoding="utf-8") as file:
        marks = file.read()
    with open(os.path.join(FROM, "same.json"), encoding="utf-8") as file:
        same = json.load(file)
    with open(os.path.join(FROM, "layers.json"), encoding="utf-8") as file:
        used = json.load(file)
    assets = Assets()
    # Left behind when an import was stopped half way, and in the way of the next one.
    files.delete_directory(TO + "/Parts")
    # Always new. It goes first, because it holds on to all meshes.
    if files.does_asset_exist(TO + "/Models"):
        files.delete_asset(TO + "/Models")
    clock, pictures = assets.get("Clock", kept.mark(kept.code(__file__, "make_clock")), lambda _: make_clock()), make_pictures(assets)
    painted, layered = (assets.get(name, "", lambda _, on=on: make_surface(clock, pictures, on))
                        for name, on in (("M_Factory", False), ("M_Factory_layers", True)))
    liquid = assets.get("M_Liquid", "", lambda _: make_liquid(clock))
    water = assets.get("M_Water", "", lambda _: make_water(clock))
    glass = assets.get("M_Glass", "", lambda _: make_glass(clock, pictures))
    made = make_meshes(assets, listed, Surfaces(assets, painted, layered, liquid, water, glass, pictures, used), same)

    factory = unreal.DataAssetFactory()
    factory.set_editor_property("data_asset_class", unreal.FFFactoryModels)
    models = create("Models", TO, unreal.FFFactoryModels, factory)
    made.update({name: made[drawn] for name, drawn in same["models"].items() if drawn in made})
    goods = {name.removeprefix("item_"): mesh for name, mesh in made.items() if name.startswith("item_")}
    goods.update({name: made[drawn] for name, drawn in same["goods"].items() if drawn in made})
    # In the order of the marks. What is missing leaves a gap, so that the numbers stay right.
    order = [line.split()[1] for line in marks.splitlines() if line.startswith("model ")]
    for key, value in {
            "marks": marks, "models": [made.get(name) for name in order], "clock": clock, "goods": goods}.items():
        models.set_editor_property(key, value)
    files.delete_directory(TO + "/Parts")
    save()
    unreal.log(f"Factory: {assets.new} assets made, {assets.old} were still good")

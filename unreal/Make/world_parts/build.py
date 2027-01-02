"""The half of unreal/Make/world.py that only runs inside Unreal."""
import unreal

from common import ASSETS, MATERIALS, bring, create, ends, fail, fresh, link, material, node, save, variant

from . import plan, shaders

DATA = unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR


def build(files, land):
    """Makes everything new and saves it."""
    levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    if ASSETS.does_asset_exist(plan.LEVEL):
        # An open level can't be deleted.
        levels.load_level("/Engine/Maps/Entry")
    fresh(plan.TO)
    order = land["regions"]
    pictures = {name: picture(files, name, exact) for name, exact in plan.PICTURES.items()}
    looks = {"M_Leaf": leaf(order, pictures), "M_Solid": solid(order, pictures)}
    dressed = {}
    meshes = {}
    for name in plan.shapes(land):
        meshes[name] = shape(files / "shapes" / f"{name}.glb", name, True)
        dress(name, meshes[name], looks, dressed)
    wet = water(order, pictures)
    waters = {}
    for name, place in land["water"].items():
        waters[name] = shape(files / "water" / f"{name}.glb", name, False)
        same_place(name, waters[name], place)
        waters[name].set_material(0, wet)
    plants = [strewn(meshes[name], name, many, size, reach) for name, many, size, reach in plan.PLANTS]
    look = ground(order, pictures, plants)
    save()
    level(levels, files, land, look, meshes, waters)
    save()
    unreal.log(f"World: {len(meshes)} shapes, {len(waters)} waters, {land['points']} by {land['points']} heights")


# ---- pictures and shapes

def picture(files, name, exact):
    folder = plan.TO + "/Pictures"
    bring(str(files / f"{name}.png"), folder, "T_" + name)
    made = ASSETS.load_asset(f"{folder}/T_{name}") or fail(f"{name}.png gave no picture")
    made.set_editor_property("srgb", False)
    if exact:
        # Kinds of ground are numbers: every point must stay as it is.
        made.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_VECTOR_DISPLACEMENTMAP)
        made.set_editor_property("mip_gen_settings", unreal.TextureMipGenSettings.TMGS_NO_MIPMAPS)
        made.set_editor_property("filter", unreal.TextureFilter.TF_NEAREST)
        made.set_editor_property("never_stream", True)
    else:
        made.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_BC7)
    return made


def shape(file, name, fine):
    """Reads a glTF file with one mesh in it. `fine` ones are drawn by Nanite."""
    folder = f"{plan.TO}/Shapes/{name}"
    bring(str(file), folder)
    found = [ASSETS.load_asset(path) for path in ASSETS.list_assets(folder, recursive=True)]
    meshes = [one for one in found if isinstance(one, unreal.StaticMesh)]
    if len(meshes) != 1:
        fail(f"{file.name}: {len(meshes)} meshes, wanted one")
    settings = meshes[0].get_editor_property("nanite_settings")
    settings.set_editor_property("enabled", fine)
    meshes[0].set_editor_property("nanite_settings", settings)
    return meshes[0]


def same_place(name, mesh, wanted):
    """The file counts x north, y up, z east, in metres. Unreal must read it as X, Z, Y in cm."""
    box = mesh.get_bounding_box()
    found = [[v.x, v.y, v.z] for v in (box.min, box.max)]
    off = max(abs(a - b) for one, other in zip(found, wanted) for a, b in zip(one, other))
    if off > 5:
        fail(f"{name} lies {off:.0f} cm from its place: {found}, wanted {wanted}. Did the reading of glTF turn the axes?")


def dress(name, mesh, looks, dressed):
    """Puts our materials on the parts of a shape, which glTF names Bark, Leaf, Stone or Ore."""
    for i, slot in enumerate(mesh.get_editor_property("static_materials")):
        called = f"{slot.get_editor_property('material_slot_name')} {slot.get_editor_property('imported_material_slot_name')}"
        part = next((p for p in ("Bark", "Leaf", "Stone", "Ore") if p in called), None) or fail(f"{name}: unknown part {called}")
        base, sort = plan.material_of(name, part)
        if (base, sort) not in dressed:
            dressed[base, sort] = variant(f"MI_{base[2:]}_{sort}", plan.TO, looks[base], {"Sort": float(sort)})
        mesh.set_material(i, dressed[base, sort])


def strewn(mesh, name, many, size, reach):
    """One plant for Unreal's own strewing over a landscape."""
    made = create("LG_" + name, plan.TO + "/Plants", unreal.LandscapeGrassType, unreal.LandscapeGrassTypeFactory())
    one = unreal.GrassVariety()
    for key, value in dict(grass_mesh=mesh, use_grid=True, placement_jitter=1.0, random_rotation=True, align_to_surface=name != "bush",
                           receives_decals=False, scaling=unreal.GrassScaling.UNIFORM, scale_x=unreal.FloatInterval(*size),
                           cast_dynamic_shadow=name in ("bush", "fern"), weight_attenuates_max_scale=True, max_scale_weight_attenuation=.4,
                           instance_world_position_offset_disable_distance=3500).items():
        one.set_editor_property(key, value)
    for key, value in dict(grass_density=float(many), start_cull_distance=reach[0] * 100, end_cull_distance=reach[1] * 100).items():
        # A number for each kind of machine; `default` counts everywhere.
        holder = one.get_editor_property(key)
        holder.set_editor_property("default", value)
        one.set_editor_property(key, holder)
    made.set_editor_property("grass_varieties", [one])
    return made


# ---- materials

def text(owner, name, order, pictures, sources, y=0):
    """A Custom node with a text of unreal/Shaders/World. Pictures join themselves."""
    code, inputs, outputs = shaders.read(name, order)
    kinds = {"float": unreal.CustomMaterialOutputType.CMOT_FLOAT1, "float3": unreal.CustomMaterialOutputType.CMOT_FLOAT3}
    made = node(owner, "Custom", -300, y, code=code, description=name, output_type=kinds[shaders.result(name)])
    pins, extra = [], []
    for _, one in inputs:
        pin = unreal.CustomInput()
        pin.set_editor_property("input_name", one)
        pins.append(pin)
    for kind, one in outputs:
        out = unreal.CustomOutput()
        out.set_editor_property("output_name", one)
        out.set_editor_property("output_type", kinds[kind])
        extra.append(out)
    made.set_editor_property("inputs", pins)
    made.set_editor_property("additional_outputs", extra)
    for i, (kind, one) in enumerate(inputs):
        if kind == "Texture2D":
            source = node(owner, "TextureObject", -800, y + i * 90, texture=pictures[plan.PICTURE_OF[one]], sampler_type=DATA)
            link(source, "", made, one)
        else:
            link(*sources[one], made, one)
    return made


def number(owner, value, y):
    return node(owner, "Constant", -800, y, r=float(value))


def common_inputs(m):
    return {"P": (node(m, "WorldPosition", -800, -500), ""), "N": (node(m, "VertexNormalWS", -800, -400), ""),
            "Far": (node(m, "PixelDepth", -800, -300), "")}


def ready(m):
    trouble = MATERIALS.recompile_material(m)
    if trouble:
        fail(f"{m.get_name()}: {trouble}")
    return m


def ground(order, pictures, plants):
    m = material("M_Land", plan.TO)
    m.set_editor_property("tangent_space_normal", False)
    m.set_editor_property("used_with_nanite", True)
    from_ = common_inputs(m)
    look = text(m, "ground", order, pictures, from_)
    for out, what in (("return", "BASE_COLOR"), ("Normal", "NORMAL"), ("Rough", "ROUGHNESS"), ("Open", "AMBIENT_OCCLUSION")):
        ends(look, out, what)
    ends(number(m, .3, 500), "", "SPECULAR")
    entries = []
    for (name, *_), plant in zip(plan.PLANTS, plants):
        entry = unreal.GrassInput()
        entry.set_editor_property("name", name)
        entry.set_editor_property("grass_type", plant)
        entries.append(entry)
    grass = node(m, "LandscapeGrassOutput", 200, 700, grass_types=entries)
    for i, (name, *_) in enumerate(plan.PLANTS):
        y = 700 + i * 250
        link(text(m, "growth", order, pictures, {**from_, "What": (number(m, i, y), "")}, y), "", grass, name)
    return ready(m)


def for_shapes(name, order, pictures):
    """What leaves and solid parts share: many at once, a tint for each, and the wind."""
    m = material(name, plan.TO)
    m.set_editor_property("used_with_instanced_static_meshes", True)
    m.set_editor_property("used_with_nanite", True)
    paint = node(m, "VertexColor", -800, 200)
    push = text(m, "sway", order, pictures, {
        "P": (node(m, "WorldPosition", -800, 900, world_position_shader_offset=unreal.WorldPositionIncludedOffsets.WPT_EXCLUDE_ALL_SHADER_OFFSETS), ""),
        "Root": (node(m, "ObjectPositionWS", -800, 1000), ""), "Much": (paint, "A"), "Time": (node(m, "Time", -800, 1200), "")}, 900)
    ends(push, "", "WORLD_POSITION_OFFSET")
    tint = node(m, "PerInstanceCustomData3Vector", -800, 500, data_index=0, const_default_value=unreal.LinearColor(.8, .8, .8, 1))
    whole = node(m, "AppendVector", -600, 200)   # the node has no output with all four
    link(paint, "", whole, "A")
    link(paint, "A", whole, "B")
    return m, {**common_inputs(m), "Paint": (whole, ""), "Tint": (tint, ""),
               "Sort": (node(m, "ScalarParameter", -800, 300, parameter_name="Sort", default_value=0.0), "")}


def leaf(order, pictures):
    m, from_ = for_shapes("M_Leaf", order, pictures)
    m.set_editor_property("two_sided", True)
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_TWO_SIDED_FOLIAGE)
    colour = text(m, "leaf", order, pictures, {**from_, "Front": (node(m, "TwoSidedSign", -800, 400), "")})
    ends(colour, "", "BASE_COLOR")
    # A little light comes through.
    through = node(m, "Multiply", 0, 200)
    link(colour, "", through, "A")
    link(node(m, "Constant3Vector", -300, 400, constant=unreal.LinearColor(.34, .38, .22, 1)), "", through, "B")
    ends(through, "", "SUBSURFACE_COLOR")
    ends(number(m, .92, 600), "", "ROUGHNESS")
    ends(number(m, .2, 650), "", "SPECULAR")
    return ready(m)


def solid(order, pictures):
    m, from_ = for_shapes("M_Solid", order, pictures)
    colour = text(m, "solid", order, pictures, from_)
    for out, what in (("return", "BASE_COLOR"), ("Rough", "ROUGHNESS"), ("Metal", "METALLIC")):
        ends(colour, out, what)
    ends(number(m, .3, 650), "", "SPECULAR")
    return ready(m)


def water(order, pictures):
    m = material("M_Water", plan.TO)
    m.set_editor_property("tangent_space_normal", False)
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_SINGLE_LAYER_WATER)
    look = text(m, "water", order, pictures, {**common_inputs(m), "Time": (node(m, "Time", -800, 100), "")})
    for out, what in (("return", "BASE_COLOR"), ("Normal", "NORMAL"), ("Rough", "ROUGHNESS")):
        ends(look, out, what)
    ends(number(m, .25, 500), "", "SPECULAR")
    inside = node(m, "SingleLayerWaterMaterialOutput", 200, 500)
    names = [str(n) for n in MATERIALS.get_material_expression_input_names(inside)]
    for out, want in (("Scatter", "scatter"), ("Absorb", "absor")):
        link(look, out, inside, next((n for n in names if want in n.lower()), None) or fail(f"water has only {names}"))
    return ready(m)


# ---- the level

def level(levels, files, land, look, meshes, waters):
    actors = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    levels.new_level(plan.LEVEL) or fail(f"{plan.LEVEL} can't be made")
    made = unreal.FFLandBuilder.build_landscape(str(files / "heights.r16"), land["points"], land["component"],
                                                unreal.Vector(*land["location"]), unreal.Vector(*land["scale"]), look)
    if made is None:
        fail("the landscape was not made; the lines of LogFFLand say why")
    for name, mesh in waters.items():
        one = actors.spawn_actor_from_object(mesh, unreal.Vector(0, 0, 0))
        one.set_actor_label(name)
        part = one.static_mesh_component
        part.set_collision_enabled(unreal.CollisionEnabled.NO_COLLISION)
        part.set_cast_shadow(False)
    # Puts up trees, rocks and ore from things.bin when the game starts.
    things = actors.spawn_actor_from_class(unreal.FFThings, unreal.Vector(0, 0, 0))
    things.set_actor_label("Things")
    things.set_editor_property("shapes", {name: meshes[plan.shape_of(name)] for name in land["things"]})
    things.set_editor_property("reach", {name: plan.BUSH_REACH * 100.0 for name in land["things"] if name in plan.BUSHES})
    levels.save_current_level() or fail(f"{plan.LEVEL} can't be saved")

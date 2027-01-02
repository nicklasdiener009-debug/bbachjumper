"""Helpers for the scripts that run inside Unreal's editor. Everything made goes to /Game/Made."""
import os

import unreal

PROJECT = unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir())
MODELS = os.path.join(PROJECT, "Data/Made/models")
ASSETS = unreal.EditorAssetLibrary
TOOLS = unreal.AssetToolsHelpers.get_asset_tools()
MATERIALS = unreal.MaterialEditingLibrary


def fail(text):
    """Stops the script, and the build with it."""
    raise RuntimeError(text)


def bring(file, folder, name=None):
    """Imports one file and gives the paths of what came out of it."""
    task = unreal.AssetImportTask()
    task.filename = file
    task.destination_path = folder
    if name:
        task.destination_name = name
    task.automated = True
    task.replace_existing = True
    task.save = False
    TOOLS.import_asset_tasks([task])
    found = [str(path) for path in task.get_editor_property("imported_object_paths")]
    return found or fail(f"nothing came out of {file}")


def fresh(folder):
    """Empties a folder of made things, so that nothing old stays behind."""
    if not folder.startswith("/Game/Made/"):
        fail(f"{folder} is not a folder of made things")
    if ASSETS.does_directory_exist(folder):
        ASSETS.delete_directory(folder)
    ASSETS.make_directory(folder)


def models(file, folder, keep=False):
    """Imports a model file that Make/turn.py has turned. Gives {name: static mesh}, all in `folder`.
    `keep` leaves the materials and pictures that came with it."""
    inside = folder + "/_in" + (os.path.splitext(os.path.basename(file))[0] if keep else "")
    bring(file, inside)
    found = {}
    for path in ASSETS.list_assets(inside, recursive=True):
        thing = ASSETS.load_asset(path)
        if isinstance(thing, unreal.StaticMesh):
            name = thing.get_name()
            if not ASSETS.rename_asset(path, f"{folder}/{name}"):
                fail(f"{path} can't be moved")
            found[name] = ASSETS.load_asset(f"{folder}/{name}")
    if not keep:
        ASSETS.delete_directory(inside)
    return found or fail(f"no models in {file}")


def picture(file, folder, kind="colour"):
    """`kind` is colour, normal (green up, as in glTF), data, or table: numbers that must stay as they are."""
    name = "T_" + os.path.splitext(os.path.basename(file))[0]
    bring(file, folder, name)
    texture = ASSETS.load_asset(f"{folder}/{name}") or fail(f"{file} gave no picture")
    texture.set_editor_property("srgb", kind == "colour")
    if kind == "normal":
        texture.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_NORMALMAP)
        texture.set_editor_property("flip_green_channel", True)
    elif kind == "data":
        texture.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_MASKS)
    elif kind == "table":
        for key, value in {"compression_settings": unreal.TextureCompressionSettings.TC_VECTOR_DISPLACEMENTMAP,
                           "mip_gen_settings": unreal.TextureMipGenSettings.TMGS_NO_MIPMAPS,
                           "filter": unreal.TextureFilter.TF_NEAREST, "never_stream": True,
                           "virtual_texture_streaming": False}.items():
            texture.set_editor_property(key, value)
    return texture


def create(name, folder, kind, factory):
    path = f"{folder}/{name}"
    if ASSETS.does_asset_exist(path):
        ASSETS.delete_asset(path)
    return TOOLS.create_asset(name, folder, kind, factory) or fail(f"{path} can't be made")


def material(name, folder, keep=False):
    """An empty one. With `keep` an old one is emptied, so that what uses it goes on using it."""
    old = ASSETS.load_asset(f"{folder}/{name}") if keep and ASSETS.does_asset_exist(f"{folder}/{name}") else None
    if old:
        MATERIALS.delete_all_material_expressions(old)
        # Those that a script may set.
        for key, value in {"blend_mode": unreal.BlendMode.BLEND_OPAQUE, "tangent_space_normal": True, "two_sided": False}.items():
            if old.get_editor_property(key) != value:
                old.set_editor_property(key, value)
        return old
    return create(name, folder, unreal.Material, unreal.MaterialFactoryNew())


def node(of, kind, x, y, **settings):
    """Adds a node such as "Multiply" to a material."""
    made = MATERIALS.create_material_expression(of, getattr(unreal, "MaterialExpression" + kind), x, y)
    for key, value in settings.items():
        made.set_editor_property(key, value)
    return made


def finer(of, x, y):
    """How many of a copy's own centimetres are one in the world: more than 1 for what small players built. FFFactory writes it
    into the first number of what it draws; whoever draws the same material otherwise leaves 0 there, which means 1."""
    said = node(of, "ScalarParameter", x - 200, y, parameter_name="Finer", default_value=1.0, use_custom_primitive_data=True,
                primitive_data_index=0)
    made = node(of, "Max", x, y, const_b=1.0)
    link(said, "", made, "A")
    return made


def link(a, out, b, into):
    if not MATERIALS.connect_material_expressions(a, out, b, into):
        fail(f"{a.get_name()}.{out} does not fit {b.get_name()}.{into}")


def ends(a, out, what):
    if not MATERIALS.connect_material_property(a, out, getattr(unreal.MaterialProperty, "MP_" + what)):
        fail(f"{a.get_name()}.{out} does not fit {what}")


def variant(name, folder, parent, numbers=None, colours=None, pictures=None):
    """A material that differs from `parent` only in its values."""
    made = create(name, folder, unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
    return vary(made, parent, numbers, colours, pictures)


def vary(made, parent, numbers=None, colours=None, pictures=None):
    """Gives a variant these values and no others. What uses it goes on using it."""
    MATERIALS.clear_all_material_instance_parameters(made)
    MATERIALS.set_material_instance_parent(made, parent)
    for key, value in (numbers or {}).items():
        MATERIALS.set_material_instance_scalar_parameter_value(made, key, value)
    for key, value in (colours or {}).items():
        MATERIALS.set_material_instance_vector_parameter_value(made, key, unreal.LinearColor(*value))
    for key, value in (pictures or {}).items():
        MATERIALS.set_material_instance_texture_parameter_value(made, key, value)
    return made


def save():
    if not ASSETS.save_directory("/Game/Made", only_if_is_dirty=True, recursive=True):
        fail("not everything could be saved")

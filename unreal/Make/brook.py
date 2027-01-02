"""The piece of land by the brook, across from the forge yard: the first one at the level of a
finished game. Its files come from world/unreal/brook_files.py. The level is /Game/Made/Brook/L_Brook.

Only this piece, without the landscape of the whole map, so it is quick to build and to look at:
FF_AREAS=brook unreal/make.py assets, then unreal/make.py land --out=FOLDER for the pictures.
"""
import json
import os
import sys

import unreal

import breeze
import land_numbers as numbers
from common import ASSETS, PROJECT, bring, create, fail, fresh, picture, save, variant
from graph import Graph

TO = "/Game/Made/Brook"
FROM = os.path.join(PROJECT, "Data/Made/brook")
LEVEL = TO + "/L_Brook"
KINDS = unreal.MaterialSamplerType
SHARED = unreal.SamplerSourceMode.SSM_WRAP_WORLD_GROUP_SETTINGS
# Up to how many metres small growth is drawn.
REACH = {"turf_high": 110, "turf": 60, "fern": 90, "celandine": 30, "nettle": 40, "fallen_leaf": 25, "bark": 40}
SHADOWLESS = ("turf", "celandine", "fallen_leaf", "bark")
# The same for the plants of FFGrowth.h.
UNSHADED = ("turf", "turf_high", "turf_small", "turf_high_small", "celandine", "blossom", "pebble", "wool", "spring", "seep", "tuft", "grit", "straw", "chips", "mushroom", "daisy", "clover", "twigs", "moss", "molehill", "feathers", "nest", "roots", "rope", "scrap", "hoofprints", "litter", "weed", "rut", *numbers.FLIES)
# Which layer shows: the higher one wins, so that stones stand out of mud instead of fading.
BLEND = """
float4 far = lerp(float4(0, 0, 1, 1), float4(More, Warm), Full);
float mask[5] = {Mask.r, Mask.g, Mask.b, far.x, far.y};
float3 colour[6] = {C0, C1, C2, C3, C4, C5}, relief[6] = {B0, B1, B2, B3, B4, B5};
float dull[6] = {ROUGH};
// Rock has its picture from the side, which on level ground would be drawn out into stripes. There it is worn down to
// earth and gravel, laid from above like the rest.
float worn = smoothstep(WORNLOW, WORNHIGH, Level.z);
float4 rise = float4(Rise.xyz * (1 - worn), 0);
// Bands in the rock, which rise and fall a little along the slope.
float2 r = P.xy / 100;
float tier = P.z / 100 + 4 * sin(r.x * .013 + 1.3 * sin(r.y * .017)) + 1.5 * sin(r.y * .051 + r.x * .023) + 9 * rise.y;
// And streaks down it, where water runs.
float band = 1 + BANDS + .10 * sin(r.x * .19 + 2.1 * sin(r.y * .083)) * sin(r.y * .23 + 1.7 * sin(r.x * .061));
colour[ROCKY] *= band * lerp(float3(STONE_COLD), float3(STONE_WARM), .5 + .5 * sin(tier * STONE_TURN + 1.6 * sin(tier * .043)));
float rubble = smoothstep(.35, .65, relief[3].z + .25 * sin(r.x * .9 + 2 * sin(r.y * .7)) * sin(r.y * .8));
colour[ROCKY] = lerp(colour[ROCKY], lerp(colour[2], colour[3], rubble), worn);
relief[ROCKY] = lerp(relief[ROCKY], lerp(relief[2], relief[3], rubble), worn);
// Beside machines and walls the ground is trodden: bare earth with gravel in it, dark right at their feet, and a ragged edge.
float feet = Trodden * Feet.r * (1 - smoothstep(FEETNEAR, FEETFAR, distance(P.xy, Eye.xy)));
float ragged = .5 + .25 * sin(r.x * 2.3 + 1.9 * sin(r.y * 1.7)) + .25 * sin(r.y * 3.1 + 1.6 * sin(r.x * 2.7));
float bare = smoothstep(.22, .62, feet + (ragged - .5) * .45 + (relief[2].z - .5) * .3) * saturate(feet * 8);
mask[0] *= 1 - bare;
mask[1] = max(mask[1], .95 * bare);
mask[2] = max(mask[2], bare * (.30 + .38 * smoothstep(.45, .9, ragged)));
float3 c = colour[0], now = relief[0];
Rough = dull[0];
float green = 1;
float tall = 0;
for (int i = 0; i < 5; i++)
{
	float s = saturate((mask[i] + (relief[i + 1].z - now.z) * .45 - .38) * 4.5 + (mask[i] - .5));
	c = lerp(c, colour[i + 1], s);
	now = lerp(now, relief[i + 1], s);
	Rough = lerp(Rough, dull[i + 1], s);
	tall = lerp(tall, i + 1 == ROCKY ? rise.x : 0, s);
	green *= 1 - s;
}
Tall = tall;
float damp = Mask.a;
c *= 1 - .38 * smoothstep(.91, 1, feet);
Rough = saturate(Rough - damp * .30);
// Dry earth hardly mirrors: with more, a low sun turns the whole plain white. Only mud and wet stones shine.
Gloss = lerp(.03, .30, damp);
Side = now.x;
Up = now.y;
c *= float3(far.zw, lerp(1, Blue.x, Full));
// Broad patches, so that the pictures don't repeat before the eye. The land's own tint does that by itself.
float2 q = P.xy / 100;
float wide = .5 + .25 * sin(q.x * .37 + 2 * sin(q.y * .23)) + .25 * sin(q.y * .41 + 1.7 * sin(q.x * .19));
c *= lerp(lerp(float3(.74, .76, .72), float3(1.18, 1.13, 1.04), wide), float3(1, 1, 1), Full * .6);
// Where the blades end, the ground takes over the colour that they gave the meadow.
c *= lerp(float3(1, 1, 1), float3(MEADOW), Full * green * smoothstep(3000, 11000, Far));
// Gusts roll over it as light and shade, as far as one sees (breeze.py).
GUSTc *= 1 + SHEEN * Full * green * blows * (gust - .4);
// The seasons: the meadow dries and turns, then snow lies where it is flat enough, patchy while it comes and goes.
float grey = dot(c, float3(.3, .6, .1));
c = lerp(c, grey * float3(DRY), Dry * green * (.55 + .45 * wide));
c = lerp(c, grey * float3(TURNED), Turned * green * .55);
// Where the grass has burnt: soot with a ragged edge, and light ash in patches on it. Stones show through.
float burnt = Scorched * Burnt.r;
float soot = smoothstep(.28, .62, burnt + (ragged - .5) * .34) * saturate(burnt * 6);
c = lerp(c, lerp(float3(.020, .018, .016), float3(.13, .125, .118), smoothstep(.62, .95, 1 - ragged) * smoothstep(.4, .7, relief[2].z) * .8), soot * (.68 + .30 * green));
Rough = lerp(Rough, .95, soot);
// The snow of the high mountains, which never melts: on ledges and in gullies, not on the walls.
float cap = Full * smoothstep(0, 1, (P.z / 100 - SNOWLINE + 34 * (wide - .5) + 30 * rise.y) / SNOWFULL) * smoothstep(SNOWLOW, SNOWHIGH, Level.z + .22 * rise.y);
c = lerp(c, float3(SNOW), cap);
Rough = lerp(Rough, .62, cap);
float lying = saturate(Snow * 1.6 - (1 - wide) * .6) * smoothstep(.55, .85, Level.z) * (1 - damp * .7);
c = lerp(c, float3(SNOW), lying);
now = lerp(now, float3(.5, .5, 1), lying * .6);
Rough = lerp(Rough, .7, lying);
// Rain: the ground darkens and shines, and after a while water stands in the flat hollows.
float soaked = Wet * (1 - lying);
float pool = saturate(soaked * 2 - 1) * smoothstep(.97, .995, Level.z) * smoothstep(.55, .9, sin(q.x * 1.9 + 2 * sin(q.y * 1.3)) * sin(q.y * 2.3 + sin(q.x * .8)));
c *= 1 - .38 * soaked - .2 * pool;
Rough = lerp(Rough * (1 - .45 * soaked), .08, pool);
now = lerp(now, float3(.5, .5, 1), pool);
Side = now.x;
Up = now.y;
return c * lerp(float3(1, 1, 1), float3(DAMP), damp * (1 - lying));
"""

# Where the picture of the ripples is looked up. The brook carries it along: two of it start anew by turns, and each is
# faded out before it has been drawn too long. The wind drives two others over it, on still water the only ones.
DRIFT = """float2 q = P.xy / 100;
float2 run = Mask.r > .5 ? float2(0, 0) : float2(Way.y, East.x);
float t = frac(Time / 3 + PART);
return float3((q - run * (t - .5) * 3 * 1.1) / LONG + PART * float2(.37, .71), 0);"""
DRIVEN = """float2 q = P.xy / 100;
float s, c;
sincos(TURN, s, c);
return float3((float2(c * q.x - s * q.y, s * q.x + c * q.y) - float2(PACE, .31 * PACE) * Time) / WIDE, 0);"""

# The skin of the water: gives which way it faces. Deep: metres down to the ground. White: foam. Shine: 0 where the
# shore begins, so that no hard line stands there.
WATER = """GUSTfloat deep = Mask.r > .5 ? .5 : Way.x;
float speed = Mask.r > .5 ? 0 : length(float2(Way.y, East.x));
float still = Far / 100;
float t = frac(Time / 3);
float turn = abs(2 * t - 1);
float3 run = lerp(A, B, turn);
// Ripples of running water stand higher where it is shallow and stones lie close beneath.
float2 slope = (run.xy - .5) * saturate(speed) * lerp(.62, .26, saturate(deep / .6));
// The wind roughens open water in patches; between them it lies like glass.
float open = smoothstep(.05, .9, deep);
float blown = (.05 + blows * (.10 + .75 * gust)) * lerp(.25, 1, open);
slope += ((C.xy - .5) * .75 + (D.xy - .5) * .55) * blown;
// Rain: each drop leaves a ring that widens and dies.
if (Rain > .02 && still < 40)
{
	for (int i = 0; i < 3; i++)
	{
		float2 cell = P.xy / 22 + i * float2(3.7, 1.9);
		float2 home = floor(cell);
		float3 luck = frac(sin(float3(dot(home, float2(127.1, 311.7)), dot(home, float2(269.5, 183.3)), dot(home, float2(419.2, 371.9))) + i * 17.0) * 43758.5);
		float age = frac(Time * 1.3 + luck.z);
		float2 off = cell - home - .25 - .5 * luck.xy;
		float far = length(off);
		float ring = far - age * .42;
		slope += off / max(far, .01) * sin(ring * 60) * exp(-ring * ring * 500) * (1 - age) * .55 * Rain * step(luck.x, .35 + .65 * Rain) * (1 - still / 40);
	}
}
float edge = smoothstep(0, .10, deep + (C.z - .5) * .05);
// White water where it falls, and a little that gathers in lines along the bank of a quick brook.
float rush = smoothstep(1.15, 2.1, speed) + .32 * smoothstep(.35, .9, speed) * (1 - smoothstep(.04, .22, deep));
White = saturate((run.z * .5 + D.z * .5 - 1 + rush * .52) * 2.2) * edge * .8;
Shine = edge * (1 - White);
Rough = lerp(lerp(.035, .16, smoothstep(12, 160, still)) + .05 * blown, .7, White);
Deep = deep;
slope *= lerp(1, .45, smoothstep(25, 220, still)) * lerp(.35, 1, edge);
return normalize(float3(-slope, 1));
"""


SCALARS = ("Dry", "Turned", "Snow", "Wet", "Night", "Rain")


def year(g, *names):
    """The season, the weather and the night on the land, 0 to 1, and the wind and
    where something is about to be built (Blow and Site, see breeze.py). FFLand sets them as the
    game goes. Without names: the season and how wet the ground is."""
    path = TO + "/Year"
    made = ASSETS.load_asset(path) if ASSETS.does_asset_exist(path) else None
    if not made:
        made = create("Year", TO, unreal.MaterialParameterCollection, unreal.MaterialParameterCollectionFactoryNew())
        every = []
        for name in SCALARS:
            one = unreal.CollectionScalarParameter()
            one.set_editor_property("parameter_name", name)
            one.set_editor_property("default_value", 0.0)
            every.append(one)
        made.set_editor_property("scalar_parameters", every)
        every = []
        for name, value in (("Blow", numbers.BLOW), ("Site", numbers.NO_SITE)):
            one = unreal.CollectionVectorParameter()
            one.set_editor_property("parameter_name", name)
            one.set_editor_property("default_value", unreal.LinearColor(*value))
            every.append(one)
        made.set_editor_property("vector_parameters", every)
    return {name: g.node("CollectionParameter", collection=made, parameter_name=name) for name in names or SCALARS[:4]}


def moved(g, text, most, **sources):
    """Lets the wind or its own wings move what the material is on: `text` of breeze.py. `most`: cm it can get away."""
    g.owner.set_editor_property("max_world_position_offset_displacement", float(most))
    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS, local_origin=unreal.LocalPositionOrigin.INSTANCE)
    return g.code(text, {"L": place, "Time": g.node("Time"), **sources}, name="moved")


def windy(g, text, most):
    g.end(moved(g, text, most + breeze.PART, P=g.node("WorldPosition"), Eye=g.node("CameraPositionWS"), **year(g, "Blow", "Site")), "WORLD_POSITION_OFFSET")


def turning(g, colour, kind):
    """`colour` as the dry summer and the turned autumn leave it."""
    dry, turned, _ = numbers.YEAR[kind]
    if not (dry or turned):
        return colour
    on = year(g)
    return g.code(f"""float grey = dot(C, float3(.3, .6, .1));
float3 c = lerp(C, grey * float3{numbers.DRY}, Dry * {dry});
return lerp(c, grey * float3{numbers.TURNED}, Turned * {turned});""",
                  {"C": colour, "Dry": on["Dry"], "Turned": on["Turned"]}, name="turning")


def snowed(g, colour, kind, low=.45, high=.85):
    """`colour` with snow on what faces up. `low` and `high`: from how upright a face it lies."""
    return g.code(f"return lerp(C, float3{numbers.SNOW}, Snow * {numbers.YEAR[kind][2]} * smoothstep({low}, {high}, N.z));",
                  {"C": colour, "Snow": year(g)["Snow"], "N": g.node("VertexNormalWS")}, name="snow")


def kept(picture_):
    """Keeps thin leaves from vanishing at a distance."""
    picture_.set_editor_property("do_scale_mips_for_alpha_coverage", True)
    picture_.set_editor_property("alpha_coverage_thresholds", unreal.Vector4(0, 0, 0, .4))
    return picture_


def pictures(name):
    at, to = os.path.join(FROM, "pictures"), TO + "/Pictures"
    colour = next(os.path.join(at, f"{name}_colour.{end}") for end in ("png", "jpg") if os.path.exists(os.path.join(at, f"{name}_colour.{end}")))
    return {"colour": picture(colour, to), "normal": picture(os.path.join(at, f"{name}_normal.jpg"), to, "normal"),
            "arm": picture(os.path.join(at, f"{name}_arm.jpg"), to, "data")}


def sample(g, name, texture, kind, at=None):
    made = g.node("TextureSampleParameter2D", parameter_name=name, texture=texture, sampler_type=kind, sampler_source=SHARED)
    if at:
        g.link(at, made, "UVs")
    return made


def paint(g):
    """The four numbers at a corner of a shape. Unreal's node gives three together and the fourth apart."""
    corner = g.node("VertexColor")
    return g.of("AppendVector", corner, (corner, "A"))


def scan(name, start):
    """Everything that wears a picture, like stone, bark and boards: its pictures and a tint."""
    g = Graph(name, TO)
    m = g.owner
    m.set_editor_property("used_with_instanced_static_meshes", True)
    m.set_editor_property("used_with_nanite", True)
    colour = sample(g, "colour", start["colour"], KINDS.SAMPLERTYPE_COLOR)
    arm = sample(g, "arm", start["arm"], KINDS.SAMPLERTYPE_MASKS)
    own = g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    c = g.of("Multiply", g.of("Multiply", (colour, "RGB"), g.vector("Tint", (1, 1, 1))), own)
    g.end(snowed(g, turning(g, c, "solid"), "solid"), "BASE_COLOR")
    g.end((sample(g, "normal", start["normal"], KINDS.SAMPLERTYPE_NORMAL), "RGB"), "NORMAL")
    g.end((arm, "G"), "ROUGHNESS")
    g.end((arm, "R"), "AMBIENT_OCCLUSION")
    g.end(g.node("Constant", r=.3), "SPECULAR")
    return g.done()


def grass():
    """Blades that belong to the ground they stand on: at the root its colour, lighter at the tip, and lit as the meadow
    is and not each blade by itself, so that a meadow is one soft thing and doesn't glitter. No picture: a corner says how light
    its blade is and how far it has gone to straw."""
    g = Graph("M_Grass", TO)
    m = g.owner
    m.set_editor_property("used_with_instanced_static_meshes", True)
    m.set_editor_property("used_with_nanite", True)
    m.set_editor_property("tangent_space_normal", False)
    own = g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS, local_origin=unreal.LocalPositionOrigin.INSTANCE)
    root, tip, high, much = numbers.GRASS
    c = g.code(f"""float up = smoothstep(0, {high}, L.z);
float3 c = lerp(lerp(float3{root}, float3{tip}, up), float3{numbers.HERBS[2]} * (.6 + .5 * up), Paint.g);
{breeze.GUST}// Where a gust lays it down, a meadow shows the pale side of its blades.
return c * lerp(1, Paint.r * 1.25, {much}) * Own * (1 + {breeze.SHEEN} * (.3 + .7 * up) * blows * (gust - .4));""",
               {"P": g.node("WorldPosition"), **year(g, "Blow"), "Paint": paint(g), "L": place, "Own": own}, name="grass")
    c = turning(g, c, "turf")
    g.end(snowed(g, c, "turf", -.5, .8), "BASE_COLOR")
    g.end(g.code("return normalize(N * .35 + float3(0, 0, 1));", {"N": g.node("VertexNormalWS")}, name="as the meadow"), "NORMAL")
    g.end(g.node("Constant", r=.8), "ROUGHNESS")
    g.end(g.node("Constant", r=.03), "SPECULAR")
    leafy(g, c, .4)
    windy(g, breeze.bend(numbers.STIFF["M_Grass"]), 40)
    return g.done()


def leafy(g, colour, much):
    g.owner.set_editor_property("two_sided", True)
    g.owner.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_TWO_SIDED_FOLIAGE)
    g.end(g.of("Multiply", colour, g.node("Constant3Vector", constant=unreal.LinearColor(*(much * one for one in numbers.THROUGH), 1))), "SUBSURFACE_COLOR")


def tones(name, part, leaf, cut=False):
    """Leaves of our own: each corner has a tone between the colours of `part`, each copy a tint. Those of trees tremble,
    herbs bend; how far away that ends says land_numbers.SWAY. `cut`: `leaf` is a picture of leafy branches
    (sprays.py), its colour how light they are."""
    stops, pictured, much = numbers.TONES[part]
    g = Graph(name, TO)
    g.owner.set_editor_property("used_with_instanced_static_meshes", True)
    g.owner.set_editor_property("used_with_nanite", True)
    text = f"float3 c = float3{stops[0][1]};\n"
    for (a, _), (b, colour) in zip(stops, stops[1:]):
        text += f"c = lerp(c, float3{colour}, smoothstep({a}, {b}, Paint.r));\n"
    sources = {"Paint": paint(g), "Own": g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))}
    if cut:
        g.owner.set_editor_property("blend_mode", unreal.BlendMode.BLEND_MASKED)
        g.owner.set_editor_property("opacity_mask_clip_value", .4)
        shown = sample(g, "leaf", leaf, KINDS.SAMPLERTYPE_COLOR)
        g.end((shown, "A"), "OPACITY_MASK")
        sources["Leaf"] = (shown, "RGB")
        text += f"c *= Leaf * {numbers.SPRAY_LIGHT};\n"
    elif pictured:
        sources["Leaf"] = (sample(g, "leaf", leaf, KINDS.SAMPLERTYPE_COLOR), "RGB")
        text += "c *= Leaf + .35;\n"
    low = numbers.SPRAY_LOW if cut else numbers.LOW.get(part, .75)
    c = g.code(text + f"return c * Own * lerp({low}, 1, Paint.g);", sources, name=name)
    c = turning(g, c, part)
    g.end(snowed(g, c, part, -.5, .8), "BASE_COLOR")
    g.end(g.node("Constant", r=numbers.DULL.get(part, numbers.LEAF_DULL)), "ROUGHNESS")
    g.end(g.node("Constant", r=numbers.SHINE.get(part, numbers.LEAF_SHINE)), "SPECULAR")
    if part == "Hazel":
        g.owner.set_editor_property("blend_mode", unreal.BlendMode.BLEND_MASKED)
        unmoved = g.node("WorldPosition", world_position_shader_offset=unreal.WorldPositionIncludedOffsets.WPT_EXCLUDE_ALL_SHADER_OFFSETS)
        g.end(g.mask(g.code(breeze.NEAREST, {"P": unmoved, "Eye": g.node("CameraPositionWS"), "Paint": paint(g)}, name="nearest"), "r"), "OPACITY_MASK")
    if part in numbers.SOLID:
        g.owner.set_editor_property("two_sided", True)
    else:
        leafy(g, c, much)
    if cut:
        # A strip is lit as the round crown it is part of, from both its sides; the engine would turn its back the other way.
        g.end(g.code("return float3(0, 0, Side);", {"Side": g.node("TwoSidedSign")}, name="both sides"), "NORMAL")
    if part != "Dead":
        windy(g, breeze.bend(numbers.STIFF[name]) if part == "Herb" else breeze.LEAF, 40 if part == "Herb" else 9)
    return g.done()


def flyer(kind):
    """A small animal in the air. Its way, its wings and when it is out are in breeze.py; its colours are those of the herbs."""
    g = Graph("M_" + kind, TO)
    g.owner.set_editor_property("used_with_instanced_static_meshes", True)
    g.owner.set_editor_property("two_sided", True)
    corner, own = paint(g), g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    more = {"P": g.node("WorldPosition"), "Eye": g.node("CameraPositionWS")} if kind == "Firefly" else {}
    offset = moved(g, breeze.fly(kind), 300, Paint=corner, Own=own, **year(g, "Night", "Rain", "Snow"), **more)
    g.end(g.of("Transform", offset, transform_source_type=unreal.MaterialVectorCoordTransformSource.TRANSFORMSOURCE_INSTANCE,
               transform_type=unreal.MaterialVectorCoordTransform.TRANSFORM_WORLD), "WORLD_POSITION_OFFSET")
    if kind == "Firefly":
        g.owner.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
        g.end(g.node("Constant3Vector", constant=unreal.LinearColor(*breeze.GLOW, 1)), "EMISSIVE_COLOR")
        return g.done()
    text = f"float3 c = float3{numbers.HERBS[0]};\n" + "".join(
        f"c = lerp(c, float3{colour}, smoothstep({k / 11}, {(k + 1) / 11}, Paint.r));\n" for k, colour in enumerate(numbers.HERBS[1:]))
    c = g.code(text + "return c * Paint.g * 1.5;", {"Paint": corner}, name=kind)
    g.end(c, "BASE_COLOR")
    g.end(g.node("Constant", r=.6), "ROUGHNESS")
    leafy(g, c, .5)
    return g.done()


# A little under the cosine of 22.5 degrees, half the angle between two of brook_files.card's four views.
FACING = .9236


def far_tree(got):
    """The flat picture of a far tree (brook_files.card), the same material for all of them with their own pictures.
    It turns with the seasons and takes each copy's tint as the leaves and bark do close by."""
    g = Graph("M_Card", TO)
    m = g.owner
    m.set_editor_property("used_with_instanced_static_meshes", True)
    m.set_editor_property("blend_mode", unreal.BlendMode.BLEND_MASKED)
    m.set_editor_property("opacity_mask_clip_value", .4)
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_TWO_SIDED_FOLIAGE)
    m.set_editor_property("tangent_space_normal", False)
    colour = sample(g, "colour", got["colour"], KINDS.SAMPLERTYPE_COLOR)
    season = sample(g, "season", got["season"], KINDS.SAMPLERTYPE_LINEAR_COLOR)
    own = g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    on = year(g)
    turned = g.code(f"""float3 c = C * Own;
float grey = dot(c, float3(.3, .6, .1));
c = lerp(c, grey * float3{numbers.DRY}, Dry * S.r);
return lerp(c, grey * float3{numbers.TURNED}, Turned * S.g);""",
                    {"C": (colour, "RGB"), "Own": own, "S": (season, "RGB"), "Dry": on["Dry"], "Turned": on["Turned"]}, name="turning")
    g.end(g.code(f"return lerp(C, float3{numbers.SNOW}, Snow * S.b);", {"C": turned, "S": (season, "RGB"), "Snow": on["Snow"]}, name="snow"), "BASE_COLOR")
    g.end(g.code(f"return C * A * float3{numbers.THROUGH};", {"C": turned, "A": (season, "A")}, name="through"), "SUBSURFACE_COLOR")
    # Of the crossed quads only the one that faces the eye, seen from above: two at once would show the trunk twice.
    # The quads stand an eighth of a half turn apart, so the best one is never more than half of that off.
    facing = g.code(f"""float2 n = normalize(cross(ddx(P), ddy(P)).xy + 1e-6);
return Cut * step({FACING}, abs(dot(n, normalize(V.xy + 1e-6))));""",
                    {"Cut": (colour, "A"), "P": g.node("WorldPosition"), "V": g.node("CameraVectorWS")}, name="facing")
    corner = g.node("VertexColor")
    # Quads of their own throw the shadow, see brook_files.card.
    turns = g.node("ShadowReplace")
    g.link((corner, "G"), turns, "Default")
    g.link(g.of("OneMinus", (corner, "G")), turns, "Shadow")
    g.end(g.of("Multiply", g.mask(facing, "r"), turns), "OPACITY_MASK")
    # The picture says how each point of the crown faces: along the quad, up and out of it. The corners say which of its
    # two sides this is.
    round_ = g.code("""float2 o = normalize(cross(ddx(P), ddy(P)).xy + 1e-6);
o *= dot(o, V.xy) < 0 ? -1 : 1;
float2 a = float2(o.y, -o.x) * (Side > .5 ? 1 : -1);
float3 n = F * 2 - 1;
return normalize(float3(a * n.x + o * n.z, n.y));""",
                    {"F": (sample(g, "facing", got["facing"], KINDS.SAMPLERTYPE_LINEAR_COLOR), "RGB"), "P": g.node("WorldPosition"),
                     "V": g.node("CameraVectorWS"), "Side": (corner, "R")}, name="round")
    g.end(round_, "NORMAL")
    g.end(g.node("Constant", r=numbers.LEAF_DULL), "ROUGHNESS")
    g.end(g.node("Constant", r=numbers.LEAF_SHINE), "SPECULAR")
    return g.done()


def card_pictures(name):
    at, to = os.path.join(FROM, f"pictures/card_{name}"), TO + "/Pictures"
    got = {"colour": picture(at + "_colour.png", to), "season": picture(at + "_season.png", to, "data"),
           "facing": picture(at + "_facing.png", to, "data")}
    # As for leaves: keeps the crown from thinning out in the smaller copies of the picture.
    got["colour"].set_editor_property("do_scale_mips_for_alpha_coverage", True)
    got["colour"].set_editor_property("alpha_coverage_thresholds", unreal.Vector4(0, 0, 0, .4))
    # Its alpha holds a number too.
    for one in ("season", "facing"):
        got[one].set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_BC7)
    return got


def stone(got, high):
    """The guild's stones: the scan where they are bare, moss where the corners say so."""
    g = Graph("M_Guild", TO)
    for use in ("used_with_instanced_static_meshes", "used_with_nanite"):
        g.owner.set_editor_property(use, True)
    colour, arm = sample(g, "colour", got["colour"], KINDS.SAMPLERTYPE_COLOR), sample(g, "arm", got["arm"], KINDS.SAMPLERTYPE_MASKS)
    look = g.code("""float much = saturate((Paint.r + High * .5 - .62) * 3);
Rough = lerp(Arm.g, .95, much);
float3 grey = lerp(dot(Scan, float3(.3, .6, .1)), Scan, .5);
return lerp(grey * float3(.38, .39, .39), lerp(float3(.016, .025, .008), float3(.055, .075, .022), High), much) * lerp(1, Arm.r, .8);""",
                  {"Paint": paint(g), "Scan": (colour, "RGB"), "Arm": (arm, "RGB"),
                   "High": (sample(g, "height", high, KINDS.SAMPLERTYPE_MASKS), "R")}, outs=("Rough",), name="guild stone")
    g.end(snowed(g, look, "solid"), "BASE_COLOR")
    g.end((look, "Rough"), "ROUGHNESS")
    g.end((sample(g, "normal", got["normal"], KINDS.SAMPLERTYPE_NORMAL), "RGB"), "NORMAL")
    g.end(g.node("Constant", r=.3), "SPECULAR")
    return g.done()


def box_look(name, got, metres, tint=None, folder=TO):
    """For the plain boxes that stand in for buildings: a scan laid along the world, so that a box of any size
    has stones of the same size. Each copy brings its tint. `tint` is one more, of the material itself."""
    g = Graph(name, folder)
    for use in ("used_with_instanced_static_meshes", "used_with_nanite"):
        g.owner.set_editor_property(use, True)
    g.owner.set_editor_property("tangent_space_normal", False)
    facing = g.node("VertexNormalWS")
    # Which way a face looks: the picture's two directions in the world, always level and upright on walls.
    at = g.mask(g.code(f"float3 a = abs(N); float3 q = P / {metres * 100}; return float3(a.z > .7 ? q.xy : a.x > .7 ? float2(q.y, -q.z) : float2(q.x, -q.z), 0);",
                       {"P": g.node("WorldPosition"), "N": facing}, name="along the world"), "rg")
    arm = sample(g, "arm", got["arm"], KINDS.SAMPLERTYPE_MASKS, at)
    own = g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    if tint:
        own = g.of("Multiply", own, g.node("Constant3Vector", constant=unreal.LinearColor(*tint, 1)))
    colour = g.of("Multiply", (sample(g, "colour", got["colour"], KINDS.SAMPLERTYPE_COLOR, at), "RGB"), own)
    # Roofs of the brook's land get snow; other places that borrow this look have no seasons.
    g.end(snowed(g, colour, "solid") if folder == TO else colour, "BASE_COLOR")
    g.end((arm, "G"), "ROUGHNESS")
    g.end((arm, "R"), "AMBIENT_OCCLUSION")
    g.end(g.node("Constant", r=.3), "SPECULAR")
    g.end(g.code("float3 a = abs(N); float3 u = a.x > .7 && a.z <= .7 ? float3(0, 1, 0) : float3(1, 0, 0), v = a.z > .7 ? float3(0, 1, 0) : float3(0, 0, -1); return normalize(N * T.z + u * T.x + v * T.y);",
                 {"N": facing, "T": (sample(g, "normal", got["normal"], KINDS.SAMPLERTYPE_NORMAL, at), "RGB")}, name="relief along the world"), "NORMAL")
    return g.done()


def soil(names):
    """The ground everywhere: six layers of two pictures. `Full` is 0 for shapes whose corners say
    nothing of cliff, snow and tint."""
    g = Graph("M_Soil", TO)
    g.owner.set_editor_property("used_with_nanite", True)
    place = g.node("WorldPosition")
    sources = {"P": place, "Mask": paint(g), "More": g.coordinate(1), "Warm": g.coordinate(2), "Blue": g.coordinate(3), "Full": g.scalar("Full", 1.0),
               "Far": g.node("PixelDepth"), "Level": g.node("VertexNormalWS"), "Eye": g.node("CameraPositionWS"), "Trodden": g.scalar("Trodden", 0.0), "Scorched": g.scalar("Scorched", 0.0), **year(g), **year(g, "Blow")}
    for k, (name, (size, tint, turn, _)) in enumerate(zip(names, numbers.SOIL)):
        at = os.path.join(FROM, f"pictures/soil_{name}")
        colour, relief = picture(at + "_a.jpg", TO + "/Pictures"), picture(at + "_b.jpg", TO + "/Pictures", "data")
        relief.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_BC7)
        # The ground is made while playing, so the engine can't tell how fine they must be and would leave them blurred.
        for one in (colour, relief):
            one.set_editor_property("never_stream", True)
        # Laid flat from above, each layer turned another way. The relief turns back with it.
        if k == numbers.ROCK:
            # From above, a picture on a steep face is drawn out into long stripes. Rock takes it from the side it faces.
            tint = g.node("Constant3Vector", constant=unreal.LinearColor(*tint, 1))
            faces = g.code("float2 a = pow(abs(N.xy) + .001, 4); return float3(a.x / (a.x + a.y), 0, 0);", {"N": g.node("VertexNormalWS")}, name="faces")
            sides = [g.mask(g.code(f"float a = P.{axis} / 100, z = P.z / 100; return float3((a / {size} + {numbers.ROCK_BEND} * sin(z * .41 + 1.7 * sin(a * .23))), -(z / {size} + {numbers.ROCK_BEND} * sin(a * .37 + 1.3 * sin(z * .19))), 0);", {"P": place}, name="side"), "rg") for axis in "yx"]
            long, short = (round(6.2832 / one, 4) for one in numbers.ROCK_WAVE)
            afar = [g.mask(g.code(f"float a = P.{axis} / 100, z = P.z / 100; return float3(a / {size * numbers.ROCK_WIDE} + {numbers.ROCK_SWAY} * sin(z * {short} + 1.7 * sin(a * {long})), -(z / {size * numbers.ROCK_WIDE} + {numbers.ROCK_SWAY} * sin(a * {long} + 1.3 * sin(z * {short}))), 0);", {"P": place}, name="side from afar"), "rg") for axis in "yx"]
            seen = [(sample(g, f"colour{k}", colour, KINDS.SAMPLERTYPE_COLOR, side), "RGB") for side in sides]
            bumps = [(sample(g, f"relief{k}", relief, KINDS.SAMPLERTYPE_LINEAR_COLOR, side), "RGB") for side in sides]
            wide = [(sample(g, f"relief{k}", relief, KINDS.SAMPLERTYPE_LINEAR_COLOR, side), "RGB") for side in afar]
            far = "float far = smoothstep({}, {}, Far); ".format(*(100 * one for one in numbers.ROCK_FAR))
            felt = {"A": bumps[0], "B": bumps[1], "G": wide[0], "H": wide[1], "W": faces, "Far": sources["Far"]}
            sources[f"C{k}"] = g.code(far + f"return lerp(lerp(B, A, W.x) * ({numbers.ROCK_CRACKS[0]} + {numbers.ROCK_CRACKS[1]} * lerp(J.z, I.z, W.x)), float3{numbers.ROCK_MEAN} * ({numbers.ROCK_DEPTH[0]} + {numbers.ROCK_DEPTH[1]} * lerp(H.z, G.z, W.x)) * lerp(1, {numbers.ROCK_CRACKS[0]} + {numbers.ROCK_CRACKS[1]} * lerp(J.z, I.z, W.x), {numbers.ROCK_CRISP}), far) * T;",
                                      {"A": seen[0], "B": seen[1], "I": bumps[0], "J": bumps[1], "G": wide[0], "H": wide[1], "W": faces, "T": tint, "Far": sources["Far"]}, name="rock")
            both = far + f"float3 a = lerp(A, G + (A - .5) * {numbers.ROCK_CRISP / 2}, far), b = lerp(B, H + (B - .5) * {numbers.ROCK_CRISP / 2}, far); float much = 2 + 2 * far; "
            sources[f"B{k}"] = g.code(both + "return float3((b.x - .5) * much * (1 - W.x), (a.x - .5) * much * W.x, lerp(b.z, a.z, W.x));", felt, name="relief")
            sources["Rise"] = g.code(both + "return float3((.5 - lerp(b.y, a.y, W.x)) * much, lerp(H.z, G.z, W.x) - .5, 0);", felt, name="rise")
            continue
        at = g.code(f"float2 q = P.xy / {size * 100}; float s, c; sincos({turn}, s, c); return float3(c * q.x - s * q.y, s * q.x + c * q.y, 0);", {"P": place}, name="place")
        at = g.mask(at, "rg")
        sources[f"C{k}"] = g.of("Multiply", (sample(g, f"colour{k}", colour, KINDS.SAMPLERTYPE_COLOR, at), "RGB"), g.node("Constant3Vector", constant=unreal.LinearColor(*tint, 1)))
        sources[f"B{k}"] = g.code(f"float s, c; sincos({turn}, s, c); float2 n = N.xy * 2 - 1; return float3(c * n.x + s * n.y, -s * n.x + c * n.y, N.z);",
                                  {"N": (sample(g, f"relief{k}", relief, KINDS.SAMPLERTYPE_LINEAR_COLOR, at), "RGB")}, name="relief")
    # FFLand puts its own picture in; any other does until then, for Trodden is 0.
    where = g.mask(g.code(f"return float3(P.yx / {numbers.FEET}, 0);", {"P": place}, name="feet"), "rg")
    sources["Feet"] = (sample(g, "Feet", relief, KINDS.SAMPLERTYPE_LINEAR_COLOR, where), "RGB")
    # The same with what FFFire puts in.
    where = g.mask(g.code(f"return float3(P.yx / {numbers.BURNT}, 0);", {"P": place}, name="burnt"), "rg")
    sources["Burnt"] = (sample(g, "Burnt", relief, KINDS.SAMPLERTYPE_LINEAR_COLOR, where), "RGB")
    text = BLEND.replace("ROUGH", ", ".join(str(one[3]) for one in numbers.SOIL)).replace("DAMP", ", ".join(map(str, numbers.DAMP))).replace("MEADOW", ", ".join(map(str, numbers.MEADOW)))
    text = text.replace("GUST", breeze.GUST).replace("SHEEN", str(breeze.SHEEN))
    bands = " + ".join(f"{much} * sin(tier * {round(6.2832 / long, 4)} + {k} * sin(tier * .11))" for k, (long, much) in enumerate(numbers.BANDS))
    for word, value in (("BANDS", bands), ("ROCKY", numbers.ROCK)):
        text = text.replace(word, str(value))
    low, high = numbers.SNOWHOLDS
    for word, value in (("FEETNEAR", numbers.FEET_FAR[0]), ("FEETFAR", numbers.FEET_FAR[1]), ("WORNLOW", numbers.ROCK_WORN[0]), ("WORNHIGH", numbers.ROCK_WORN[1]), ("STONE_TURN", round(6.2832 / numbers.STONE_TURN, 4)), ("SNOWLINE", numbers.SNOWLINE), ("SNOWFULL", numbers.SNOWFULL), ("SNOWLOW", low), ("SNOWHIGH", high)):
        text = text.replace(word, str(value))
    for word, value in (("STONE_COLD", numbers.STONE_COLD), ("STONE_WARM", numbers.STONE_WARM), ("TURNED", numbers.TURNED), ("SNOW", numbers.SNOW), ("DRY", numbers.DRY)):
        text = text.replace(f"float3({word})", f"float3{value}")
    look = g.code(text, sources, outs=("Rough", "Side", "Up", "Tall", "Gloss"), name="soil")
    g.end(look, "BASE_COLOR")
    g.end((look, "Rough"), "ROUGHNESS")
    g.end((look, "Gloss"), "SPECULAR")
    g.owner.set_editor_property("tangent_space_normal", False)
    g.end(g.code("return normalize(N + float3(S, U, T) * .8);", {"N": g.node("VertexNormalWS"), "S": (look, "Side"), "U": (look, "Up"), "T": (look, "Tall")}, name="relief on the slope"), "NORMAL")
    return g.done()


def still(name, look):
    """The skin of tar or of still water, which mirrors the sky."""
    g = Graph(name, TO)
    for use in ("used_with_instanced_static_meshes", "used_with_nanite"):
        g.owner.set_editor_property(use, True)
    colour, rough, mirrors = look
    g.end(g.node("Constant3Vector", constant=unreal.LinearColor(*colour, 1)), "BASE_COLOR")
    g.end(g.node("Constant", r=rough), "ROUGHNESS")
    g.end(g.node("Constant", r=mirrors), "SPECULAR")
    return g.done()


def ore(got):
    """Rock with ore in its cracks: the corners say where, each copy brings the colour."""
    g = Graph("M_Ore", TO)
    for use in ("used_with_instanced_static_meshes", "used_with_nanite"):
        g.owner.set_editor_property(use, True)
    bare, smooth = numbers.ORE
    own = g.node("PerInstanceCustomData3Vector", data_index=0, const_default_value=unreal.LinearColor(1, 1, 1, 1))
    look = g.code(f"""Rough = lerp(Arm.g, {smooth}, Paint.r);
return lerp(Scan * float3{bare}, Own * (Scan + .45), Paint.r);""",
                  {"Paint": paint(g), "Own": own, "Scan": (sample(g, "colour", got["colour"], KINDS.SAMPLERTYPE_COLOR), "RGB"),
                   "Arm": (sample(g, "arm", got["arm"], KINDS.SAMPLERTYPE_MASKS), "RGB")}, outs=("Rough",), name="ore")
    g.end(snowed(g, look, "solid"), "BASE_COLOR")
    g.end((look, "Rough"), "ROUGHNESS")
    g.end((sample(g, "normal", got["normal"], KINDS.SAMPLERTYPE_NORMAL), "RGB"), "NORMAL")
    g.end(g.node("Constant", r=.4), "SPECULAR")
    return g.done()


def skin(g):
    """The moving skin of water, near and far alike: WATER above with all it looks at."""
    g.owner.set_editor_property("tangent_space_normal", False)
    waves = picture(FROM + "/pictures/ripples.png", TO + "/Pictures", "data")
    waves.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_BC7)
    waves.set_editor_property("never_stream", True)
    place, time = g.node("WorldPosition"), g.node("Time")
    says = {"Mask": paint(g), "Way": g.coordinate(2), "East": g.coordinate(3)}
    drift = DRIFT.replace("LONG", str(numbers.WAVE))
    ways = {"A": (drift.replace("PART", "0.0"), says), "B": (drift.replace("PART", "0.5"), says)}
    for pin, (turn, pace, wide) in numbers.WAVES.items():
        ways[pin] = (DRIVEN.replace("TURN", str(turn)).replace("PACE", str(pace)).replace("WIDE", str(wide)), {})
    seen = {pin: (sample(g, "ripples" + pin, waves, KINDS.SAMPLERTYPE_LINEAR_COLOR, g.mask(g.code(text, {"P": place, "Time": time, **more}, name="drift"), "rg")), "RGB")
            for pin, (text, more) in ways.items()}
    look = g.code(WATER.replace("GUST", breeze.GUST, 1), {"P": place, "Time": time, "Far": g.node("PixelDepth"), **says, **seen, **year(g, "Blow", "Rain")},
                  outs=("White", "Shine", "Rough", "Deep"), name="water")
    g.end(look, "NORMAL")
    g.end((look, "Rough"), "ROUGHNESS")
    g.end(g.of("Multiply", (look, "Shine"), g.node("Constant", r=.255)), "SPECULAR")
    return look


def water():
    g = Graph("M_BrookWater", TO)
    m = g.owner
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_SINGLE_LAYER_WATER)
    look = skin(g)
    g.end(g.node("Constant3Vector", constant=unreal.LinearColor(*numbers.FOAM, 1)), "BASE_COLOR")
    # Only foam is a skin of its own. Left out, it is 1: light never gets into the water, and it is black.
    g.end((look, "White"), "OPACITY")
    inside = g.node("SingleLayerWaterMaterialOutput")
    pins = [str(n) for n in unreal.MaterialEditingLibrary.get_material_expression_input_names(inside)]
    for want, value in (("scatter", numbers.SCATTERS), ("absor", numbers.ABSORBS)):
        pin = next((n for n in pins if want in n.lower()), None) or fail(f"water has only {pins}")
        g.link(g.node("Constant3Vector", constant=unreal.LinearColor(*value, 1)), inside, pin)
    return g.done()


def plain_water(depth):
    """For slower computers and far away: the same skin over a colour that darkens as the water gets deeper."""
    g = Graph("M_BrookPlain", TO)
    look = skin(g)
    g.end(g.code(f"return lerp(lerp(float3{numbers.SHALLOW}, float3{tuple(depth)}, 1 - exp(-1.6 * max(Deep, 0))), float3{numbers.FOAM}, White);",
                 {"Deep": (look, "Deep"), "White": (look, "White")}, name="depth"), "BASE_COLOR")
    return g.done()


# On Windows Nanite draws the trees too, and turns their leaves into tiny blocks where they get smaller than a point of
# the picture. Macs keep the steps and flat pictures of `steps`, which were faster there.
VOXELS = sys.platform == "win32"


def shape(name, fine, use="Shapes", voxels=False):
    folder = f"{TO}/{use}/{name}"
    bring(os.path.join(FROM, f"shapes/{name}.glb"), folder)
    meshes = [m for m in (ASSETS.load_asset(p) for p in ASSETS.list_assets(folder, recursive=True)) if isinstance(m, unreal.StaticMesh)]
    if len(meshes) != 1:
        fail(f"{name}.glb gave {len(meshes)} meshes")
    edit = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)
    build = edit.get_lod_build_settings(meshes[0], 0)
    build.set_editor_property("generate_lightmap_u_vs", False)
    build.set_editor_property("recompute_normals", False)
    edit.set_lod_build_settings(meshes[0], 0, build)
    nanite = meshes[0].get_editor_property("nanite_settings")
    nanite.set_editor_property("enabled", fine)
    if name.startswith(("oak", "great_oak", "fir", "grass", "turf", "heather", "reed")):
        # Leaves far away grow a little instead of thinning out.
        nanite.set_editor_property("shape_preservation", unreal.NaniteShapePreservation.PRESERVE_AREA)
    if voxels:
        nanite.set_editor_property("shape_preservation", unreal.NaniteShapePreservation.VOXELIZE)
    edit.set_nanite_settings(meshes[0], nanite, True)
    return meshes[0]


def steps(mesh, lighter, start, card=False, fruit=False):
    """One mesh with lighter versions of itself that stand in from `start` metres on. With `card` the last one is
    a flat picture: it brings a material of its own, is one thing to draw and throws no shadow. `fruit` has one too."""
    edit = unreal.get_editor_subsystem(unreal.StaticMeshEditorSubsystem)
    for k, other in enumerate(lighter, 1):
        if edit.set_lod_from_static_mesh(mesh, k, other, 0, True) != k:
            fail(f"{mesh.get_name()} takes no step {k}")
    if not unreal.FFLandBuilder.set_steps(mesh, [100.0 * far for far in start]):
        fail(f"{mesh.get_name()} keeps its own distances")
    if len(mesh.get_editor_property("static_materials")) > 2 + card + fruit:
        fail(f"{mesh.get_name()} has a material for each step")
    if card:
        last = len(lighter)
        if mesh.get_num_sections(last) != 1:
            fail(f"{mesh.get_name()}: the flat picture has {mesh.get_num_sections(last)} materials")
        edit.enable_section_cast_shadow(mesh, False, last, 0)


def land_looks(shapes, growth, ground, water_, plain, shades, stone_, timber):
    """What FFWorld's land takes its shapes and materials from: /Game/Made/Brook/Looks."""
    def filled(kind, **values):
        one = kind()
        for key, value in values.items():
            one.set_editor_property(key, value)
        return one

    factory = unreal.DataAssetFactory()
    factory.set_editor_property("data_asset_class", unreal.FFLandLooks)
    looks = create("Looks", TO, unreal.FFLandLooks, factory)
    follows = [None, "leaf", "needle", "rock"]
    things = {sort: filled(unreal.FFLandLook, shapes=[shapes[name] for name in names], size=size, sunk=sunk, follows=follows.index(what), sway=numbers.SWAY.get(sort, 0))
              for sort, (names, size, sunk, what) in numbers.LAND.items()}
    plants = {plant: filled(unreal.FFGrowthLook, shapes=[shapes[name] for name in names], shadow=plant not in UNSHADED, sway=numbers.SWAY.get(plant, 0), flies=plant in numbers.FLIES)
              for plant, names in growth.items()}
    for key, value in {"ground": ground, "water": water_, "plain_water": plain, "shades": shades, "stone": stone_, "timber": timber, "things": things, "growth": plants}.items():
        looks.set_editor_property(key, value)


def make():
    if not os.path.exists(FROM + "/brook.json"):
        print("no brook: world/unreal/brook_files.py makes its files")
        return
    with open(FROM + "/brook.json", encoding="utf-8") as file:
        about = json.load(file)
    levels = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    actors = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    if ASSETS.does_asset_exist(LEVEL):
        levels.load_level("/Engine/Maps/Entry")          # an open level can't be deleted
    fresh(TO)

    parents, looks, taken = {}, {}, {}
    # What world/unreal/gear.py and wild.py wear: one part of a shape for each, called Scan_<material>.
    wears = sorted({one for many in about["wears"].values() for one in many})
    for name in wears:
        got = taken[name] = pictures(name)
        if not parents:
            parents["M_Scan"] = scan("M_Scan", got)
        looks[name] = variant("MI_" + name, TO, parents["M_Scan"], colours={"Tint": (*numbers.TINT.get(name, (1, 1, 1)), 1)}, pictures=got)
    for part, name in about["bark"].items():
        looks[part] = variant("MI_" + part, TO, parents["M_Scan"], colours={"Tint": (*numbers.BARK[part], 1)}, pictures=taken.setdefault(name, pictures(name)))
    looks["Tar"], looks["Well"], looks["Ore"] = still("M_Tar", numbers.TAR), still("M_Well", numbers.WELL), ore(taken[about["stone"]])
    looks["Grass"] = grass()
    leaf = picture(FROM + "/pictures/leaf.png", TO + "/Pictures")
    for part, name in {"Leaf": "M_OakLeaf", "Hazel": "M_BushLeaf", "Gold": "M_BirchLeaf", "Needle": "M_Needle", "Beard": "M_Beard", "Dead": "M_DeadLeaf", "Herb": "M_Herb", "Fruit": "M_Fruit"}.items():
        looks[part] = tones(name, part, leaf)
    for part, (base, kind) in numbers.SPRAYS.items():
        looks[part] = tones("M_" + part, base, kept(picture(f"{FROM}/pictures/spray_{kind}.png", TO + "/Pictures")), True)
    for kind in numbers.FLIES.values():
        looks[kind] = flyer(kind)
    looks["Guild"] = stone(taken.setdefault(about["stone"], pictures(about["stone"])), picture(f"{FROM}/pictures/{about['stone']}_height.png", TO + "/Pictures", "data"))
    cards, parent = {}, None
    for name in about["cards"]:
        got = card_pictures(name)
        parent = parent or far_tree(got)
        cards[name] = variant("MI_Card_" + name, TO, parent, pictures=got)
    ground, looks["Water"] = soil(about["soil"]), water()
    looks["Soil"] = variant("MI_BrookSoil", TO, ground, numbers={"Full": 0.0})

    def dressed(name, mesh):
        for i, slot in enumerate(mesh.get_editor_property("static_materials")):
            called = f"{slot.get_editor_property('material_slot_name')} {slot.get_editor_property('imported_material_slot_name')}"
            part = next((p for p in ("Card", "Scan", "Grass", *numbers.SPRAYS, "Bark", "Pine", "Birch", "Gold", "Tar", "Well", "Ore", "Hazel", "Leaf", "Needle", "Beard", "Herb", "Fruit", "Guild", "Dead", "Soil", "Water", *numbers.FLIES.values()) if p in called), None) or fail(f"{name}: unknown part {called}")
            tree = name.rsplit("_far", 1)[0]
            mesh.set_material(i, cards[tree] if part == "Card" else looks[max((one for one in wears if f"Scan_{one}" in called), key=len) if part == "Scan" else part])
        return mesh

    shapes = {}
    stepped = {} if VOXELS else about["steps"]
    lighter = [f"{name}_far{k}" for name, many in stepped.items() for k in range(1, len(many))]
    for name in [*about["shapes"], *lighter, "ground", "far", "water"]:
        # Nanite leaves out what it thinks is out of sight, and an insect is far from the foot of its shape.
        # Loose leaves are what Nanite simplifies worst, so trees with steps of their own go without it.
        mesh = shapes[name] = dressed(name, shape(name, name not in ("water", *(one for kind in numbers.FLIES for one in about["growth"][kind]), *stepped, *lighter), voxels=VOXELS and name in about["steps"]))
        unreal.log(f"Brook: {name}, {mesh.get_num_triangles(0)} triangles")
    # What the map itself sets down is found by its path.
    for name in about["stands"]:
        ASSETS.duplicate_asset(shapes[name].get_path_name().split(".")[0], f"{TO}/Stand/{name}") or fail(f"{name}: no copy")
    for name, many in stepped.items():
        steps(shapes[name], [shapes[f"{name}_far{k}"] for k in range(1, len(many))], about["from"][:len(many)], name in about["cards"], "_full_" in name)
    # Nobody sees how a shadow is simplified, and shadows of shapes without Nanite are the dearest.
    shades = {shapes[name]: dressed(name, shape(f"{name}_shade", True, "Shades")) for name in about["steps"]}
    plain = plain_water(numbers.POOL)
    land_looks(shapes, about["growth"], ground, looks["Water"], plain, shades,
               box_look("M_BoxStone", taken[about["stone"]], 2.4), box_look("M_BoxTimber", taken[about["bark"]["Bark"]], 1.6))
    save()

    levels.new_level(LEVEL) or fail(f"{LEVEL} can't be made")
    placed = {}
    for name in ("ground", "far", "water"):
        one = placed[name] = actors.spawn_actor_from_object(shapes[name], unreal.Vector(0, 0, 0))
        one.set_actor_label(name)
        one.static_mesh_component.set_collision_enabled(unreal.CollisionEnabled.NO_COLLISION)
        if name == "water":
            one.static_mesh_component.set_cast_shadow(False)
        else:
            low = shapes[name].get_bounding_box().min
            if not (150000 < low.x < 210000 and 140000 < low.y < 180000 and 5000 < low.z < 13000):
                fail(f"{name} starts at {low}. Did the reading of glTF turn the axes?")
    things = actors.spawn_actor_from_class(unreal.FFThings, unreal.Vector(0, 0, 0))
    things.set_actor_label("Things")
    things.set_editor_property("places", "brook/things.bin")
    things.set_editor_property("water", placed["water"])
    things.set_editor_property("plain_water", plain)
    things.set_editor_property("shades", shades)
    things.set_editor_property("shapes", {name: shapes[name] for name in about["things"]})
    things.set_editor_property("reach", {name: 100.0 * REACH[start] for name in about["things"] if (start := next((s for s in REACH if name.startswith(s)), None))})
    things.set_editor_property("shadowless", [name for name in about["things"] if name.startswith(SHADOWLESS)])
    levels.save_current_level() or fail(f"{LEVEL} can't be saved")
    save()

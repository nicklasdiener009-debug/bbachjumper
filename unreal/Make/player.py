"""What the building tool draws with: thin glowing lines, one instance for each, in the colour it is told, and the
outline of light that a thing is while it isn't there yet."""
import unreal

import common
from graph import Graph

FOLDER = "/Game/Made/Player"

# Brighter where the look only grazes a rod, so that it reads as a line of light and not as a stick.
LINE = """
float Rim = 1.0 - saturate(abs(dot(normalize(N), normalize(View))));
return Colour * lerp(1.0, 1.8, Rim * Rim);
"""

# What isn't there yet is a thin line of light. The things themselves are drawn into the custom depth only, and this finds
# their edges in it: where the depth jumps, and fainter where a face bends. Nothing is drawn where the real thing stands
# already, so the line goes as a machine builds itself. Depths are in centimetres; the numbers for `Mark` are FFHands' EMark.
OUTLINE = """
if (C > 1000000.0)
{
    return Picture;
}
float4 Near = max(float4(L, R, U, D), 1.0);
float Jump = max(max(Near.x, Near.y), max(Near.z, Near.w)) - C;
float Fore = C - min(min(Near.x, Near.y), min(Near.z, Near.w));
float4 Flat = 1.0 / Near;
float Bend = max(abs(Flat.x + Flat.y - 2.0 / C), abs(Flat.z + Flat.w - 2.0 / C)) * C;
float Line = max(saturate((Jump - 12.0) / 12.0), Fore < 12.0 ? 0.45 * saturate((Bend - 0.0016) / 0.0016) : 0.0);
int Is = (int)round(Mark);
float Room = 6.0 + C * 0.003;
// Something stands before it, or is it itself.
if (Is != 3 && Is != 6 && Scene < C + Room)
{
    Line *= Is == 5 || abs(Scene - C) < Room ? 0.0 : 0.25;
}
float3 Colour = Is == 2 ? float3(1.9, 0.20, 0.10) : Is == 3 ? float3(1.9, 0.42, 0.10) : float3(1.7, 1.45, 1.10);
return lerp(Picture, Colour / max(Exposure, 0.0001), Line * (Is == 4 ? 0.4 : 0.95));
"""

# Models hold every look of a thing at once, such as an open and a shut flap. Only the first one shows, as in
# factory_parts/motion.hlsl, which also says what B and A are: here everything else shrinks to a point. Pieces of a
# belt are cut slanted where it bends.
FIRST_LOOK = """
if (S0 != 0.0 || S1 != 0.0)
{
    return float3(P.y * lerp(S0, S1, saturate(P.x * 0.01)), 0.0, 0.0);
}
int Among = ((int)floor(B.y + 0.0005) >> 5) & 255;
return Among != 0 && (Among & 1) == 0 ? float3(A.x, A.y, B.x) * 100.0 - P : float3(0, 0, 0);
"""


def make():
    make_line()
    make_ghost()
    make_outline()
    common.save()


def make_ghost():
    """What draws a thing into the custom depth, where M_Outline finds it."""
    g = Graph("M_Ghost", FOLDER)
    g.owner.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
    g.owner.set_editor_property("used_with_instanced_static_meshes", True)
    place = g.node("LocalPosition", included_offsets=unreal.PositionIncludedOffsets.EXCLUDE_OFFSETS,
                   local_origin=unreal.LocalPositionOrigin.INSTANCE)
    only = g.code(FIRST_LOOK, {"P": place, "A": g.coordinate(3), "B": g.coordinate(4),
                               **{f"S{i}": g.node("PerInstanceCustomData", data_index=i) for i in range(2)}}, (), "first look")
    g.end(g.of("Transform", only, transform_source_type=unreal.MaterialVectorCoordTransformSource.TRANSFORMSOURCE_INSTANCE,
               transform_type=unreal.MaterialVectorCoordTransform.TRANSFORM_WORLD), "WORLD_POSITION_OFFSET")
    g.done()


def make_outline():
    g = Graph("M_Outline", FOLDER)
    g.owner.set_editor_property("material_domain", unreal.MaterialDomain.MD_POST_PROCESS)
    # Before the picture is made larger and smoother, so that the lines are smoothed too.
    g.owner.set_editor_property("blendable_location", unreal.BlendableLocation.BL_SCENE_COLOR_BEFORE_DOF)

    def picture(which, at=None):
        made = g.node("SceneTexture", scene_texture_id=getattr(unreal.SceneTextureId, "PPI_" + which))
        if at:
            g.link(at, made, 0)
        return made

    middle, screen = picture("CUSTOM_DEPTH"), g.node("ScreenPosition")

    def beside(x, y):
        step = g.of("Multiply", (middle, "InvSize"), g.node("Constant2Vector", r=x, g=y))
        return g.mask(picture("CUSTOM_DEPTH", g.of("Add", (screen, "ViewportUV"), step)), "r")

    found = g.code(OUTLINE, {
        "Picture": g.mask(picture("POST_PROCESS_INPUT0"), "rgb"), "C": g.mask(middle, "r"),
        "L": beside(-1.0, 0.0), "R": beside(1.0, 0.0), "U": beside(0.0, -1.0), "D": beside(0.0, 1.0),
        "Scene": g.mask(picture("SCENE_DEPTH"), "r"), "Mark": g.mask(picture("CUSTOM_STENCIL"), "r"),
        "Exposure": g.node("EyeAdaptation")}, (), "outline")
    g.end(found, "EMISSIVE_COLOR")
    g.done()


def make_line():
    g = Graph("M_Line", FOLDER)
    g.owner.set_editor_property("blend_mode", unreal.BlendMode.BLEND_TRANSLUCENT)
    g.owner.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
    g.owner.set_editor_property("used_with_instanced_static_meshes", True)
    # Red, green, blue and how much it covers.
    own = [g.of("VertexInterpolator", g.node("PerInstanceCustomData", data_index=i, const_default_value=1.0)) for i in range(4)]
    colour = g.of("AppendVector", g.of("AppendVector", own[0], own[1]), own[2])
    g.end(g.code(LINE, {"Colour": colour, "N": g.node("PixelNormalWS"), "View": g.node("CameraVectorWS")}, (), "line"),
          "EMISSIVE_COLOR")
    g.end(own[3], "OPACITY")
    g.done()

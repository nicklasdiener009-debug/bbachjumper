"""One material for everything that is built: a scanned surface with the traces of use on top.

The model says where, in its vertex colours, each from 0 to 1:
    red     an edge that hands and tools reach: worn
    green   how open the place is: corners and gaps are dark and gather dirt
    blue    soot from a fire close by
    alpha   a number that differs from piece to piece, so that no two beams or bricks are equal
`Light` makes the scan lighter, `Shine` says how much of its metal is bare.
Damp climbs up from where the model stands. The numbers of a surface come from `layers` of a job, see LAYERS.
`Cool` lets the glow fade at the edges and in the corners, which lose their heat first.
Everything sits still on a piece that moves, because it counts from the model and not from the world.
"""
# Colours are linear. A surface names only what differs.
LAYERS = {
    "Light": 1.0, "Shine": 1.0,
    "Glow": 0.0, "Cool": 0.0, "Vary": 0.25, "Dirt": 0.7, "Soot": 1.0, "Damp": 0.0, "DampHeight": 0.5,
    "Wear": 0.6, "WearRough": 0.5, "WearMetal": 0.0, "WearWidth": 0.5, "Relief": 1.0,
    "WearColour": (0.30, 0.22, 0.14), "DirtColour": (0.045, 0.043, 0.042),
}
# What our style asks of a surface, over what its models brought along: each is told from the next at a glance. Iron is
# blackened with oil, so it is half dull and never a black hole; oak is warm, stone light, brass clean.
HOUSE = {
    "iron_forged": {"Light": 0.62, "Shine": 0.55, "Wear": 0.30, "WearColour": [0.15, 0.135, 0.12], "Vary": 0.12, "Dirt": 0.5},
    "iron_cast": {"Light": 0.62, "Shine": 0.55, "Wear": 0.25, "WearColour": [0.14, 0.13, 0.12], "Vary": 0.12, "Dirt": 0.5},
    "oak": {"Light": 0.82, "Vary": 0.28, "Wear": 0.35, "WearColour": [0.24, 0.155, 0.085], "Dirt": 0.6},
    "oak_dark": {"Light": 0.95, "Vary": 0.22, "Wear": 0.45, "Dirt": 0.6},
    "stone_cut": {"Light": 1.05, "Vary": 0.20, "Dirt": 0.6},
    "slate": {"Light": 1.05, "Vary": 0.35},
    "brick_fire": {"Light": 1.0, "Vary": 0.40, "Dirt": 0.5},
    "brass": {"Light": 0.95, "Dirt": 0.5, "Wear": 0.5},
    "bronze": {"Light": 0.95, "Dirt": 0.5, "Wear": 0.5},
    "copper_old": {"Light": 0.95, "Dirt": 0.5, "Wear": 0.5},
}
# The far levels of a model have one picture of all its surfaces: the middle of the above, so that nothing jumps on the way.
FAR = {"Light": 0.90, "Shine": 0.6}


def house(name):
    """What our style asks of the surface `name`."""
    return FAR if name.endswith("_far") else HOUSE.get(name, {})


# C, ORM: the scan. V, Piece: the vertex colours. P: place in the model in centimetres.
CODE = """
// Two noises from the place in the model: one of about half a metre in two steps, one of a few centimetres. No finer ones:
// they would only look dirty.
float2 noise = 0.0;
for (int k = 0; k < 3; k++) {
    float3 x = (k < 2 ? (P / 55.0 + Piece * 9.0) * (k == 0 ? 1.0 : 2.3) : P / 5.0) + k * 5.0;
    float3 p = floor(x), f = frac(x); f = f * f * (3.0 - 2.0 * f);
    float sum = 0.0;
    for (int i = 0; i < 8; i++) {
        float3 o = float3(i & 1, (i >> 1) & 1, (i >> 2) & 1), w = lerp(1.0 - f, f, o);
        float3 q = frac((p + o) * 0.3183099 + 0.1) * 17.0;
        sum += frac(q.x * q.y * q.z * (q.x + q.y + q.z)) * w.x * w.y * w.z;
    }
    noise += k == 0 ? float2(sum * 0.66, 0.0) : k == 1 ? float2(sum * 0.34, 0.0) : float2(0.0, sum);
}
float big = noise.x, small = noise.y;
float3 c = C * Light * lerp(1.0 - Vary, 1.0 + 0.45 * Vary, Piece);
c *= lerp(float3(1.0, 1.0, 1.0), lerp(float3(1.07, 1.0, 0.90), float3(0.90, 0.99, 1.09), frac(Piece * 7.31)), saturate(Vary * 2.0));
c *= lerp(0.90, 1.08, big);
float r = ORM.g * lerp(0.92, 1.10, big), m = ORM.b * Shine;
float open = saturate(V.g);
// Bare edges: a clean line that shows the shape, a little wider here than there.
float w = smoothstep(0.45, 0.95, V.r * (0.75 + 0.5 * WearWidth) * lerp(0.70, 1.25, small * 0.5 + big * 0.5)) * Wear;
c = lerp(c, WearColour * lerp(0.75, 1.15, small), w); r = lerp(r, WearRough, w); m = lerp(m, WearMetal, w);
// Dirt lies only in corners and gaps, as a soft shade. Open faces are clean.
float d = smoothstep(0.25, 1.0, (1.0 - open) * 1.35 + (big - 0.5) * 0.30) * Dirt;
c = lerp(c, DirtColour, d * 0.6); r = lerp(r, 0.88, d * 0.6); m *= 1.0 - d * 0.7;
float wet = Damp * smoothstep(DampHeight * 100.0 * (0.45 + big), 0.0, P.z);
c *= lerp(1.0, 0.62, wet); r = lerp(r, r * 0.7, wet);
float s = saturate(V.b * 1.35 - (big - 0.35) * 0.7 * step(0.01, V.b)) * Soot;
c = lerp(c, float3(0.022, 0.022, 0.025), s * 0.85); r = lerp(r, 0.90, s * 0.85); m *= 1.0 - s * 0.9;
Rough = saturate(r); Metal = saturate(m); Shade = lerp(1.0, ORM.r, 0.7) * lerp(0.55, 1.0, open);
return c;
"""


def build(name, folder, start):
    """`start` holds any picture for colour, normal, orm and glow: each surface sets its own."""
    import unreal
    from graph import Graph
    g = Graph(name, folder)
    for use in ("used_with_nanite", "used_with_instanced_static_meshes", "used_with_skeletal_mesh"):
        g.owner.set_editor_property(use, True)
    kinds = unreal.MaterialSamplerType

    def scan(slot, kind):
        return g.node("TextureSampleParameter2D", parameter_name=slot, texture=start[slot], sampler_type=kind)
    colour, orm = scan("colour", kinds.SAMPLERTYPE_COLOR), scan("orm", kinds.SAMPLERTYPE_MASKS)
    relief, shine = scan("normal", kinds.SAMPLERTYPE_NORMAL), scan("glow", kinds.SAMPLERTYPE_COLOR)
    marks, spaces = g.node("VertexColor"), unreal.MaterialPositionTransformSource
    place = g.of("TransformPosition", g.node("WorldPosition"), transform_source_type=spaces.TRANSFORMPOSSOURCE_WORLD,
                 transform_type=spaces.TRANSFORMPOSSOURCE_INSTANCE)
    sources = {"C": (colour, "RGB"), "ORM": (orm, "RGB"), "V": marks, "Piece": (marks, "A"), "P": place}
    for key, value in LAYERS.items():
        if key not in ("Glow", "Cool", "Relief"):
            sources[key] = g.vector(key, value) if isinstance(value, tuple) else g.scalar(key, value)
    made = g.code(CODE, sources, ("Rough", "Metal", "Shade"), "Traces of use")
    g.end(made, "BASE_COLOR")
    for pin, end in (("Rough", "ROUGHNESS"), ("Metal", "METALLIC"), ("Shade", "AMBIENT_OCCLUSION")):
        g.end((made, pin), end)
    flat = g.node("Constant3Vector", constant=unreal.LinearColor(0.0, 0.0, 1.0, 0.0))
    g.end(g.of("LinearInterpolate", flat, (relief, "RGB"), g.scalar("Relief", 1.0)), "NORMAL")
    heat = g.code("return S * Glow * (1.0 - Cool * saturate(V.r * 0.8 + (1.0 - V.g) * 0.5));",
                  {"S": (shine, "RGB"), "Glow": g.scalar("Glow", 0.0), "Cool": g.scalar("Cool", 0.0), "V": marks}, name="Heat")
    g.end(heat, "EMISSIVE_COLOR")
    return g.done()


def values(asked):
    """Numbers and colours for one surface, checked against LAYERS."""
    unknown = asked.keys() - LAYERS.keys()
    if unknown:
        raise ValueError(f"layers: what is {sorted(unknown)}?")
    for key, value in asked.items():
        if isinstance(LAYERS[key], tuple) != isinstance(value, (list, tuple)):
            raise ValueError(f"layers: {key} has the wrong kind of value")
    return ({k: float(v) for k, v in asked.items() if not isinstance(LAYERS[k], tuple)},
            {k: (*v, 0.0) for k, v in asked.items() if isinstance(LAYERS[k], tuple)})

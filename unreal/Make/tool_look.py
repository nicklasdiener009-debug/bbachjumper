"""How the parts of tools look close to the eyes: forged, folded, grown or spun. Shader code for `tool` in people.py; what
each part is of is in Source/FFPeople/Private/FFToolParts.h, and `Grain` counts as `Stuff::Grain` does there.

A place `p` is in metres in the space of the tool: x along the haft, y to the blade. The code gives `tone`, which the
colour is multiplied with, `high`, how far the skin stands out in cm, and `bright`, how much smoother it is there. All of
it fades before it gets finer than a pixel.
"""
GROWN = """float3 p = P * .01, w = p * 60;
float drift = sin(w.x * 1.3 + 2 * sin(w.y * .9 + w.z)) * .5 + sin(w.y * 2.1 + 1.7 * sin(w.x * .7 - w.z)) * .5;
float tone = 1, high = 0, bright = 0, px = max(length(fwidth(p)), 1e-6);
if (Grain < .5)
{
    // the marks of a hammer
    float blow = 0, seen = saturate(1.6 - px * 260);
    for (int i = 0; i < 2; i++)
    {
        float2 q = (float2(p.x + .3 * p.z, p.y - .3 * p.z) + .0016 * drift) * (i ? 58 : 41) + i * .37;
        float2 c = floor(q), f = q - c - .5;
        float chance = frac(sin(dot(c, float2(127.1, 311.7)) + i * 17) * 43758.5);
        // no wider than its square, or the border shows
        float far = length(f - (frac(chance * float2(37, 71)) - .5) * .34) * 3, dent = saturate(1 - far * far);
        blow -= dent * dent * (.4 + .6 * chance);
    }
    tone = 1 + .12 * drift + .10 * blow * seen;
    high = blow * .020 * seen;
    bright = -.05 * blow * seen;
}
else if (Grain < 1.5)
{
    // folded a hundred times and etched
    float lie = p.y * .8 + p.x * .45 + .0048 * drift + .0021 * sin(w.x * 4 + 3 * sin(w.y * 3.1)) + .0007 * sin(w.y * 13 + 2 * sin(w.x * 9));
    float seen = saturate(1.7 - px * 900), fine = saturate(1.7 - px * 2300);
    float fold = smoothstep(-.8, .8, sin(lie * 1500) + .45 * fine * sin(lie * 4300 + drift * 2));
    tone = lerp(1, lerp(.40, 1.90, fold), seen);
    high = fold * .006 * seen;
    bright = fold * .10 * seen;
}
else if (Grain < 2.5)
{
    // crystals that cross in three ways
    float lines = 0;
    for (int i = 0; i < 9; i++)
    {
        int j = i / 3;
        float2 way; sincos(.14 + (i - j * 3) * 1.12 + j * .02, way.y, way.x);
        float size = 90 + 130 * j, seen = saturate(1.8 - px * size * 2.6);
        float across = dot(p.xy, float2(-way.y, way.x)) * size + p.z * size * .4 + i * .31, run = dot(p.xy, way) * (11 + 13 * j);
        float band = floor(across), chance = frac(sin(band * 127.1 + floor(run + band * .37) * 311.7 + i * 17) * 43758.5);
        float other = frac(chance * 57), thick = .06 + .34 * other * other, soft = max(px * size, .03);
        float off = abs(frac(across) - .5 + (frac(chance * 91) - .5) * .5);
        float ends = saturate((.5 - abs(frac(run + band * .37) - .5)) * 14);
        lines = max(lines, step(.45, chance) * saturate((thick * ends - off) / soft) * (.35 + .65 * frac(chance * 23)) * seen);
    }
    tone = 1.1 + .12 * drift + 2.6 * lines;
    high = lines * .006;
    bright = .06 * lines;
}
else if (Grain < 3.5)
{
    // the colours of the second fire, from the back to the edge
    bright = .02 * drift;
}
else if (Grain < 4.5)
{
    // wood, along the haft
    float2 q = float2(length(p.yz + float2(.021, .034)), p.x);
    float ring = sin(q.x * 1700 + 2.5 * sin(q.y * 9 + 1) + 1.2 * sin(q.y * 23)), hair = sin(p.y * 2900 + 5 * sin(p.x * 17)) * sin(p.z * 2700 + 4 * sin(p.x * 13 + 1));
    float seen = saturate(1.8 - px * 900);
    ring = ring > 0 ? 1 - pow(1 - ring, 2) : ring * .6;
    tone = 1 + (.22 * ring - .20 * step(.55, hair) * saturate(sin(p.x * 210 + 9 * hair) + .6)) * seen + .10 * drift;
    high = (.003 * ring - .004 * step(.55, hair)) * seen;
}
else if (Grain < 5.5)
{
    // threads
    float seen = saturate(1.7 - px * 1700);
    float thread = sin(p.x * 3100 + 3 * drift) * sin((p.y + p.z) * 3300);
    tone = 1 + .30 * thread * seen;
    high = thread * .008 * seen;
}
else
{
    // drawn, turned or tanned: only what use does to it
    tone = 1 + .10 * drift;
    bright = -.04 * drift;
}
"""
# A stone takes the marks of the hammer away.
GROUND = "if (Grain < .5) { tone = 1; high = 0; }\n"
# Steel that was hardened twice has the colours of the second fire, from the back to the edge.
SEEN = """float3 c = C * tone;
if (Grain > 2.5 && Grain < 3.5)
{
    float t = saturate(p.y * 9 + .25 + .05 * drift);
    c = t < .35 ? lerp(float3(.09, .10, .13), float3(.06, .10, .26), t / .35) : t < .6 ? lerp(float3(.06, .10, .26), float3(.27, .10, .30), (t - .35) / .25) : lerp(float3(.27, .10, .30), float3(.66, .44, .17), (t - .6) / .4);
}
"""
# An edge is ground bright, whatever it is of.
BRIGHT = {True: "c = lerp(c, max(c, .62), .55);\nrough = min(R, .26) + .06 * abs(tone - 1);\n", False: "rough = saturate(R + .10 * (1 - tone) - bright);\n"}
SKIN = """float3 x = ddx(W), y = ddy(W), u = cross(y, V), v = cross(V, x);
float much = dot(x, u);
return normalize(abs(much) * V - sign(much) * (ddx(high) * u + ddy(high) * v));"""


def nodes(edge):
    """The two Custom nodes of the material: their code, what goes in and what comes out beside the float3."""
    grown = GROWN + (GROUND if edge else "")
    return {"seen": {"code": grown + SEEN + BRIGHT[edge] + "return c;", "in": {"P": "float3", "Grain": "float", "C": "float3", "R": "float"}, "out": {"rough": "float"}},
            "skin": {"code": grown + SKIN, "in": {"P": "float3", "Grain": "float", "V": "float3", "W": "float3"}, "out": {}}}

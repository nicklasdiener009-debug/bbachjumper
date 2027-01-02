"""The pieces of shader code of the factory's materials, with what goes into and comes out of each."""
from pathlib import Path

HERE = Path(__file__).resolve().parent

NODES = {
    "motion": {"file": "motion.hlsl",
               "in": {"P": "float3", "A": "float2", "B": "float2", "C": "float2", "D": "float2", "E": "float2", "I": "float4",
                      "Time": "float", "What": "float", "Moves": "Texture2D"},
               "out": {"Turn": "float4", "Slide": "float"}},
    # The normal of a part that turned, still in the axes of the model.
    "turned": {"text": "return N + 2.0 * cross(Q.xyz, cross(Q.xyz, N) + Q.w * N);",
               "in": {"N": "float3", "Q": "float4"}, "out": {}},
    # What is seen in the slit of a pipe or the glass of a tank. The colour is one number, 0xrrggbb; 0 is empty. Its
    # streaks run with the liquid, 4 m in a cycle as on belts, so they meet from piece to piece.
    "liquid": {"text": """
float n = I.w + 0.5;
float3 c = float3(floor(n / 65536.0), fmod(floor(n / 256.0), 256.0), floor(fmod(n, 256.0))) / 255.0;
c *= c;
float u = 6.2831853 * (P.x / 400.0 - frac(I.x + I.y * Time));
float streaks = sin(u * 9.0 + P.z * 0.6 + 1.4 * sin(u * 4.0)) * 0.5 + sin(u * 23.0 - P.z * 1.1 + 2.0 * sin(u * 7.0)) * 0.3;
return I.w > 0.5 ? c * (1.0 + 0.45 * streaks) + 0.02 * saturate(streaks) : float3(0.012, 0.011, 0.010);
""", "in": {"P": "float3", "I": "float4", "Time": "float"}, "out": {}},
    # Water that lies is dark and mirrors the sky; where it falls it is full of air, so it is bright, with streaks that
    # fall with it. P: centimetres in the world, N: the way it faces.
    "water": {"text": """
float falls = 1.0 - smoothstep(0.35, 0.8, abs(N.z));
float side = dot(P.xy, float2(0.71, 0.70));
float down = P.z * 0.055 + Time * 7.0;
float streaks = 0.5 + 0.3 * sin(down + side * 0.9 + 1.3 * sin(down * 0.37)) + 0.2 * sin(down * 2.3 - side * 1.7);
return lerp(float3(0.030, 0.075, 0.085), lerp(float3(0.22, 0.38, 0.43), float3(0.74, 0.84, 0.87), streaks), falls);
""", "in": {"P": "float3", "N": "float3", "Time": "float"}, "out": {}},
    "ripples": {"text": """
float2 p = P.xy * 0.09;
float2 lean = float2(cos(p.x * 1.7 + p.y * 0.6 + Time * 1.9) + 0.6 * cos(p.x * 3.1 - p.y * 2.3 - Time * 2.7),
                     cos(p.y * 1.9 - p.x * 0.8 - Time * 1.6) + 0.6 * cos(p.y * 2.9 + p.x * 2.1 + Time * 2.4));
return normalize(N + float3(lean * 0.03 * smoothstep(0.35, 0.8, abs(N.z)), 0.0));
""", "in": {"P": "float3", "N": "float3", "Time": "float"}, "out": {}},
    # A fire that is not fed only smoulders. A good from the fire is orange, then dark red. Its edges and a crust of
    # scale lose their heat first, and it is no brighter than the picture can show, or it would be one flat yellow.
    # P: centimetres from the middle of the good. Edge: 1 where its surface has an edge.
    "glow": {"text": """
if (What > 2.5)
{
    return float3(0.0, 0.0, 0.0);
}
if (What > 1.5)
{
    float crust = 0.0;
    for (int k = 0; k < 2; k++)
    {
        float3 x = P * (k == 0 ? 0.16 : 0.45) + 60.0;
        float3 p = floor(x), f = frac(x);
        f = f * f * (3.0 - 2.0 * f);
        for (int i = 0; i < 8; i++)
        {
            float3 o = float3(i & 1, (i >> 1) & 1, (i >> 2) & 1), w = lerp(1.0 - f, f, o);
            float3 q = frac((p + o) * 0.3183099 + 0.1) * 17.0;
            crust += frac(q.x * q.y * q.z * (q.x + q.y + q.z)) * w.x * w.y * w.z * (k == 0 ? 0.62 : 0.38);
        }
    }
    crust = smoothstep(0.42, 0.72, crust);
    float heat = saturate(I.x * (1.0 - 0.42 * crust - 0.30 * saturate(Edge)) - 0.10 * (1.0 - I.x) * crust);
    return lerp(float3(0.55, 0.015, 0.0), float3(1.10, 0.22, 0.015), heat) * heat * heat * 1.9;
}
return Sheet * (What > 0.5 ? 0.0 : 3.0) * (fmod(I.z, 16.0) > 0.5 && fmod(I.z, 16.0) < 3.5 ? 0.12 : 1.0) * (0.85 + 0.15 * sin(Time * 9.0 + I.x * 50.0));
""", "in": {"Sheet": "float3", "I": "float4", "Time": "float", "What": "float", "P": "float3", "Edge": "float"}, "out": {}},
    # The paint of the arm on a machine, by what it says: see `Sign` in crates/drawing. Everything else keeps its
    # colour. In the dark the arm shines a little, and blinks when something is broken or somebody must choose.
    "painted": {"text": """
int Says = What < 0.5 && Slide > 7.5 ? (int)round(Slide) - 8 : 0;
Shine = float3(0.0, 0.0, 0.0);
if (Says < 1 || Says == 6)
{
    return C;
}
float3 Paint = Says == 1 ? float3(0.07, 0.34, 0.06)
             : Says == 2 ? float3(0.62, 0.60, 0.54)
             : Says == 3 || Says == 8 ? float3(0.72, 0.43, 0.03)
             : Says == 4 ? float3(0.72, 0.17, 0.02)
             : float3(0.48, 0.02, 0.015);
float Blinks = Says == 7 || Says == 8 ? step(0.5, frac(Time)) : 0.5;
Shine = Paint * (0.1 + 0.5 * Blinks);
return lerp(C, Paint, 0.85);
""", "in": {"C": "float3", "Slide": "float", "Time": "float", "What": "float"}, "out": {"Shine": "float3"}},
}


def code(node):
    return node["text"].strip() if "text" in node else (HERE / node["file"]).read_text("utf-8")

"""Our own sky, into /Game/Made/Sky: Unreal's air and sun with clouds from one picture, and the night of the guild.

Unreal's clouds with volume cost more than half of the time that a picture may take. These are flat: the first
layer looks a little way towards the sun to see how much cloud lies between, so it has a bright and a dark side.
Heaped banks stand along the horizon. At night there are stars, and round the moon the dial that the old guild left
there: a pale ring with twelve strokes. Sky and land meet in the same haze.
Sun and colours come from the light in the level, the numbers below from Data/light.json, see FFSky.cpp.
The palette of the whole picture (grade.py) is brought in here too.
"""
import os

FOLDER = "/Game/Made/Sky"
# Cover, High: share of the sky under low and high clouds. Wind: how fast they drift. Night: 0 by day, 1 at night.
# Moon: how much of it is there; above 0 the light in the level is the moon and not the sun.
NUMBERS = {"Cover": 0.5, "High": 0.4, "Wind": 1.0, "Night": 0.0, "Moon": 0.0, "Shut": 0.0}
# Shut: how much of the light is that of a closed sky, 0 to 1. Then the sun is weak, and with it all of Unreal's air
# would turn as dark and blue as at dusk; in truth the lid of cloud itself is what gives the light.
# Haze: what lies in the air far off. Glow: what is added to it towards ToGlow, where the sun is or has just set.
COLOURS = {"SunLux": (18.0, 14.4, 10.4), "Haze": (0.84, 0.81, 0.80), "Glow": (0.0, 0.0, 0.0), "ToGlow": (-0.67, -0.67, 0.31)}

# View: from the eye outwards. Tex: red large clouds, green their edges, blue high streaks.
# Air: the sky behind. Disk: the sun itself. ToSun, SunLux: direction and light of the sun, at night of the moon.
# Around: light from the whole sky.
CODE = """
float3 e = normalize(View);
float facing = max(dot(e, ToSun), 0.0);
float warm = max(dot(e, ToGlow), 0.0);
float up = max(e.z, 0.0), near = pow(facing, 5.0);
float3 lid = Haze * (1.0 + 0.7 * up), around = lerp(Around, lid, Shut);
float3 sky = lerp(Air, lid, Shut) + Disk * (Moon > 0.0 ? 0.0 : 1.0);
if (Night > 0.01)
{
	// Stars: one in some of the cells of a net round the eye. It turns slowly, as if something still drove it.
	float turn = Time * 0.0009, c0 = cos(turn), s0 = sin(turn);
	float3 q = float3(e.x * 0.6 + e.z * 0.8, e.y, e.z * 0.6 - e.x * 0.8);
	q = float3(q.x, q.y * c0 - q.z * s0, q.y * s0 + q.z * c0) * 38.0;
	float3 cell = floor(q);
	float3 h = frac(sin(float3(dot(cell, float3(12.99, 78.23, 37.72)), dot(cell, float3(39.35, 11.14, 83.16)), dot(cell, float3(73.16, 52.24, 9.15)))) * 4375.85);
	float away = length(q - cell - 0.25 - 0.5 * h);
	float large = 0.045 + 0.05 * h.x * h.x * h.x;
	float star = step(0.70, h.y) * smoothstep(large, large * 0.35, away) * (0.25 + 1.6 * h.x * h.x);
	float band = smoothstep(0.35, 0.0, abs(dot(e, float3(0.48, -0.60, 0.64)))) * Texture2DSampleBias(Tex, TexSampler, e.xy * 0.9 + e.z * 0.4, 2.0).r;
	sky += Night * (star * lerp(float3(1.0, 0.80, 0.58), float3(0.70, 0.86, 1.0), h.z) * 0.9 + band * float3(0.030, 0.042, 0.062)) * smoothstep(0.0, 0.12, e.z);
	// The moon, and round it the dial.
	float3 side = normalize(cross(float3(0.0, 0.0, 1.0), ToSun)), over = cross(ToSun, side);
	float2 m = float2(dot(e, side), dot(e, over)) * step(0.0, dot(e, ToSun));
	float r = dot(e, ToSun) > 0.0 ? length(m) : 9.0;
	float face = smoothstep(0.0265, 0.0250, r);
	float seas = Texture2DSampleBias(Tex, TexSampler, m * 5.0 + 0.37, 1.0).r;
	float3 pale = float3(0.80, 0.92, 1.0);
	float hour = atan2(m.x, m.y) * 1.9098593;
	float off = abs(frac(hour + 0.5) - 0.5) * r * 0.5235988;
	float fine = abs(frac(hour * 5.0 + 0.5) - 0.5) * r * 0.1047198;
	float ring = smoothstep(0.0022, 0.0006, abs(r - 0.150)) + 0.6 * smoothstep(0.0018, 0.0005, abs(r - 0.171));
	ring += smoothstep(0.0032, 0.0014, off) * smoothstep(0.0015, 0.0, max(abs(r - 0.1455) - 0.0190, 0.0));
	ring += 0.5 * smoothstep(0.0014, 0.0005, fine) * smoothstep(0.0010, 0.0, max(abs(r - 0.1605) - 0.0060, 0.0));
	sky = lerp(sky, pale * lerp(0.9, 1.9, smoothstep(0.25, 0.60, seas)), face * Moon);
	sky += Moon * pale * (0.16 * saturate(ring) + 0.10 * exp(-r * 16.0) + 0.030 * smoothstep(0.171, 0.10, r));
}
float2 at = e.xy / (up + 0.16) * 0.16;
float2 low = at + Time * Wind * float2(0.00042, 0.00016), high = at * 0.6 + 0.7 + Time * Wind * float2(0.00012, 0.00009);
float edge = Texture2DSample(Tex, TexSampler, low * 4.3 + 0.3).g * 0.18;
float thin = 1.0 - Cover;
float here = Texture2DSample(Tex, TexSampler, low).r * 0.82 + edge;
float body = smoothstep(thin, thin + 0.18, here);
float2 way = ToSun.xy / max(length(ToSun.xy), 0.01) * 0.022;
// How much cloud lies towards the sun, read from a coarser picture: its small puffs would leave dark spots.
float between = 0.0;
between += 0.5 * max(Texture2DSampleBias(Tex, TexSampler, low + way, 3.0).r * 0.82 + 0.09 - thin, 0.0);
between += 0.3 * max(Texture2DSampleBias(Tex, TexSampler, low + way * 2.2, 3.0).r * 0.82 + 0.09 - thin, 0.0);
between += 0.2 * max(Texture2DSampleBias(Tex, TexSampler, low + way * 4.0, 3.0).r * 0.82 + 0.09 - thin, 0.0);
float thick = max(here - thin, 0.0);
float bright = exp(-7.0 * between) * (0.55 + 0.45 * smoothstep(0.0, 0.45, thin + 0.45 - here));
// Near the sun a cloud glows through where it is thin, and its edge is gold.
float3 sun = SunLux * 0.16, cloud = around * (0.80 + 0.40 * (1.0 - body) - 0.24 * smoothstep(0.1, 0.5, thick))
	+ sun * (bright * (0.55 + 0.5 * near) + near * (0.22 + 1.5 * exp(-9.0 * thick)));
// High ice clouds: two readings that cross each other, so that neither one's edge nor its steps can be seen.
float streaks = Texture2DSampleBias(Tex, TexSampler, high * 1.7, 1.0).b * 0.6 + Texture2DSampleBias(Tex, TexSampler, high.yx * 0.55 + 0.21, 2.0).b * 0.4;
float veil = smoothstep(1.0 - High, 1.55 - 0.5 * High, streaks) * (0.35 + 0.65 * Texture2DSampleBias(Tex, TexSampler, high * 5.3 + 0.4, 1.0).g) * 0.8;
float clear = smoothstep(0.02, 0.20, e.z);
float3 c = lerp(sky, around * 1.15 + sun * (0.16 + 0.55 * near), veil * clear);
c = lerp(c, cloud, body * clear);
// Banks along the horizon: heaps on a level foot, higher in some directions than in others, lit from the sun's side.
if (e.z < 0.34)
{
	float round_ = atan2(e.y, e.x), drift = Time * Wind * 0.00005;
	// Whole numbers of waves and of pictures, so that both ends of the circle meet.
	float top = 0.045 + min(Cover, 0.6) * (0.10 + 0.06 * sin(round_ * 3.0 + 1.0) + 0.05 * sin(round_ * 5.0 + 4.0) + 0.035 * sin(round_ * 11.0));
	float2 on = float2(round_ * 0.3183099 + drift, 0.37 - e.z * 0.40);
	float puffs = Texture2DSampleLevel(Tex, TexSampler, on, 1.0).r * 0.65 + Texture2DSampleLevel(Tex, TexSampler, on * 4.0, 0.0).g * 0.35;
	float2 lit = float2(clamp((e.x * ToSun.y - e.y * ToSun.x) / max(length(e.xy) * length(ToSun.xy), 0.01), -1.0, 1.0) * 0.012, -0.010);
	float next = Texture2DSampleLevel(Tex, TexSampler, on + lit, 2.0).r * 0.65 + 0.16;
	float inside = top * (0.45 + 1.0 * puffs) - e.z;
	float bank = smoothstep(0.0, 0.014, inside);
	float face = saturate(0.42 + 2.4 * (puffs - next) + 0.7 * (e.z / max(top, 0.02) - 0.4));
	float3 heaped = around * (0.50 + 0.36 * face) + sun * (0.75 * face * (0.55 + 0.45 * near) + near * 1.4 * exp(-60.0 * max(inside, 0.0)));
	c = lerp(c, heaped, bank * 0.90);
}
// The land ends in this haze, and so does the sky: there is no line between them.
float3 haze = Haze + Glow * pow(warm, 6.0);
c += Glow * pow(warm, 4.0) * exp(-up * 5.0) * 0.30;
return lerp(c, haze, e.z < 0.0 ? 1.0 : exp(-e.z * 17.0) * 0.96);
"""


def make():
    import unreal
    from common import PROJECT, fresh, picture, save
    from graph import Graph
    import grade
    fresh(FOLDER)
    file = os.path.join(PROJECT, "Data/Made/palette.png")
    os.makedirs(os.path.dirname(file), exist_ok=True)
    grade.write(file)
    colours = picture(file, FOLDER, "table")
    colours.set_editor_property("filter", unreal.TextureFilter.TF_BILINEAR)
    colours.set_editor_property("lod_group", unreal.TextureGroup.TEXTUREGROUP_COLOR_LOOKUP_TABLE)
    clouds = picture(os.path.join(PROJECT, "../assets/sky/clouds.png"), FOLDER, "data")
    g = Graph("M_Sky", FOLDER)
    g.owner.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
    g.owner.set_editor_property("two_sided", True)
    g.owner.set_editor_property("is_sky", True)
    away = g.of("Multiply", g.node("CameraVectorWS"), g.node("Constant", r=-1.0))
    sources = {"View": away, "Tex": g.node("TextureObject", texture=clouds, sampler_type=unreal.MaterialSamplerType.SAMPLERTYPE_MASKS),
               "Air": g.node("SkyAtmosphereViewLuminance"), "Disk": g.node("SkyAtmosphereLightDiskLuminance"), "ToSun": g.node("SkyAtmosphereLightDirection"),
               "Around": g.node("SkyAtmosphereDistantLightScatteredLuminance"),
               "Time": g.node("Time"), **{key: g.scalar(key, value) for key, value in NUMBERS.items()},
               **{key: g.vector(key, value) for key, value in COLOURS.items()}}
    g.end(g.code(CODE, sources, name="Clouds"), "EMISSIVE_COLOR")
    g.done()
    save()

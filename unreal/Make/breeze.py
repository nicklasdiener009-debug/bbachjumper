"""What moves on the land: shader code for wind in grass, crops and leaves, and for small animals in the air.

Needs no Unreal. brook.py puts these texts into its materials. Everything is worked out on the graphics chip from the
clock and from what FFLand says once a picture (the collection Year), so it costs the game's own time nothing.

    Blow    x, y: where the wind blows to (north, east), as long as it is strong, 0 to 1. z, w: how far the gusts have
            come, in metres; begins anew at ROUND, where the pattern fits onto itself.
    Site    where something is about to be built: from north and east, to north and east, cm. Grass lies flat there.
    P       a place in the world, cm. L: a corner in its own shape, cm, z up.
"""
# Metres after which the pattern of the gusts repeats; FFLand.cpp has the same.
ROUND = 512
# How much lighter a meadow gets where a gust lays the blades down.
SHEEN = .55

# How strong the wind is at a place, 0 to 1: broad fronts about 40 m apart with smaller ones in them. All steps are
# whole numbers of waves in ROUND metres.
GUST = f"""float2 gp = (P.xy / 100 - Blow.zw) * {6.2831853 / ROUND:.7f};
float gust = smoothstep(-.45, 1.0, .64 * sin(dot(gp, float2(11, 4)) + 1.4 * sin(dot(gp, float2(-5, 9)))) + .36 * sin(dot(gp, float2(-17, 26)) + 1.1 * sin(dot(gp, float2(23, 14)) + 2.0)));
float blows = length(Blow.xy);
"""

# Nobody is stopped by a bush, so its leaves part before the eye instead of filling the picture. cm: from where on, how far.
REACH, PART = 100, 60
ASIDE = f"""float3 off = P - Eye;
float3 aside = off / max(length(off), 1.0) * saturate(1.0 - length(off) / {REACH}.0) * {PART}.0;
"""

# What is pushed straight away from the eye looks no smaller. So single leaves closer than this aren't drawn at all,
# each from a distance of its own, by its tone Paint.r. Of the place before anything moved it.
NEAREST = "return step(lerp(45.0, 85.0, Paint.r), length(P - Eye));"

# Around a site the grass lies down within so many cm of its edge. The largest copies are half as high again as their
# shape, so all goes down by more than its height: what is under the ground isn't seen.
SITE_EDGE, SITE_FLAT = 70, 1.6

# How far a corner is pushed. STIFF: how much a stalk gives way. No stalk gets longer: what is pushed aside comes down.
BEND = GUST + ASIDE + """float high = max(L.z, 0.0);
float push = min((.22 + gust) * blows * STIFF * high * high / (high + 30.0), high * .42);
float shake = sin(Time * 4.3 + dot(P.xy, float2(.041, .057))) * .16 * push;
float2 way = Blow.xy / max(blows, .001);
float3 bent = float3(way * push + float2(-way.y, way.x) * shake, -.5 * (push * push + shake * shake) / max(high, 1.0)) + aside;
float laid = 1 - smoothstep(0.0, EDGE, length(max(max(Site.xy - P.xy, P.xy - Site.zw), 0)));
return lerp(bent, float3(0, 0, -FLAT * high), laid);
""".replace("EDGE", f"{SITE_EDGE}.0").replace("FLAT", str(SITE_FLAT))

# The crown of a tree sways a little, and every leaf trembles. The wood stands still, so that it must stay small.
LEAF = GUST + ASIDE + """float high = max(L.z, 0.0);
float push = (.2 + gust) * blows * min(high * .009, 5.0);
float3 beat = sin(Time * float3(5.1, 6.3, 4.4) + P * float3(.061, .053, .071) + P.yzx * float3(.027, .031, .019));
return float3(Blow.xy / max(blows, .001) * push, 0) + beat * (.35 + 1.3 * blows * gust) + aside;
"""

# Small animals. Each is drawn around the foot of its shape: Paint.b tells those of one shape apart, Paint.a is 0 on
# the left wing, 1 on the right one and a half on the body; a quarter marks the corners that only make the shape
# wide enough not to be left out too early. Own differs from copy to copy.
FLY = """float me = Paint.b * 6.2831853 * 3.0 + Own.x * 97.0;
float3 at[2];
for (int i = 0; i < 2; i++)
{
	float t = Time * PACE + me * 5.0 + i * .08;
	PATH
}
float2 ahead = at[1].xy - at[0].xy;
ahead = ahead / max(length(ahead), .001);
float wing = Paint.a < .2 ? -1.0 : Paint.a > .8 ? 1.0 : 0.0;
float open = FLAP;
float3 c = float3(L.x, wing == 0.0 ? L.y : wing * abs(L.y) * cos(open), L.z + abs(wing * L.y) * sin(open));
c = float3(ahead.x * c.x - ahead.y * c.y, ahead.y * c.x + ahead.x * c.y, c.z) * AWAKE;
if (abs(Paint.a - .25) < .1) return float3(0, 0, 0);
return at[0] + c - L;
"""
# Pace; the way it takes; how its wings stand; when it is out, 0 to 1.
DAY = "saturate(1.0 - 2.0 * Night) * saturate(1.0 - 3.0 * Rain) * saturate(1.0 - 4.0 * Snow)"
FLYERS = {
    # Tumbles from flower to flower, and now and then holds its wings still.
    "Butterfly": (".55", "at[i] = float3(130 * sin(t + me) + 55 * sin(2.7 * t), 130 * cos(.83 * t + 2 * me) + 45 * sin(3.1 * t + 1.0), 62 + 30 * sin(1.3 * t + me) + 11 * sin(7.0 * t));",
                  ".35 + 1.0 * sin(Time * 21.0 + me) * smoothstep(-.7, -.2, sin(Time * .9 + me))", DAY),
    # Stands in the air, then is somewhere else at once.
    "Dragonfly": (".7", "float leg = floor(t), go = leg + smoothstep(0.0, .22, frac(t));\n\tat[i] = float3(170 * sin(2.4 * go + me) + 3 * sin(9 * t), 170 * cos(3.7 * go + me) + 3 * t - 3 * leg, 70 + 28 * sin(1.9 * go) + 2 * sin(11 * t));",
                  ".12 + .3 * sin(Time * 90.0 + me)", DAY),
    # Rises slowly out of the grass and glows now and then. Further off it is drawn larger, or it would be smaller than a pixel.
    "Firefly": (".22", "at[i] = float3(150 * sin(t + me) + 40 * sin(2.3 * t), 150 * cos(.7 * t + 2 * me), 55 + 42 * sin(1.1 * t + me));",
                "0.0", "saturate(3.0 * Night - 1.6) * saturate(1.0 - 3.0 * Rain) * saturate(1.0 - 4.0 * Snow) * smoothstep(.1, .8, sin(Time * 1.1 + me * 3.0)) * max(1.0, length(P - Eye) / 700.0)"),
}
# The light of a firefly.
GLOW = (2.6, 4.2, .7)


def bend(stiff):
    return BEND.replace("STIFF", str(stiff))


def fly(kind):
    pace, path, flap, awake = FLYERS[kind]
    return FLY.replace("PACE", pace).replace("PATH", path).replace("FLAP", flap).replace("AWAKE", awake)

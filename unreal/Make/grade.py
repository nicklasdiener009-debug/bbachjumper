"""The colours of the finished picture: the house palette, and the same sums that Unreal does with a grade.

The palette is one small table (16 steps of red, green and blue) that Unreal folds into the table it uses anyway, so
it costs nothing. It keeps fire, brass, brick and the pale green of the Unwound, calms the loud yellow-greens of the
land without turning them blue-green, and lets black end in a soft warm grey instead of in nothing: leaves
warm, shade clear, as in the picture of the Greatwood that this look is measured against. sky.py brings it into Unreal, FFSky.cpp puts it on.
What an hour or the weather adds stands in Data/light.json. Needs nothing but Python; look_preview.py shows both.
"""
import colorsys
import math
import struct
import zlib

SIZE = 16
# Hue in degrees: how much of the strength of a colour stays, how far it turns, how light it gets. In between it goes smoothly.
HUES = [(0, 1.02, 0, 1.0), (28, 1.0, 1, 1.0), (42, .96, 0, 1.0), (56, .76, -1, 1.0), (85, .74, -5, 1.0), (115, .74, -8, .98), (150, .86, -3, 1.0),
        (185, 1.0, 3, 1.0), (212, .90, -3, 1.0), (240, .86, -10, 1.0), (290, .85, 0, 1.0), (360, 1.02, 0, 1.0)]
# Where black ends, and what the dark and the light parts lean to. sRGB, 0 to 1.
BLACK = (.040, .038, .040)
DARK = (.008, .003, .002)
LIGHT = (.012, .004, -.014)


def between(rows, x):
    """The numbers of `rows` at `x`, without corners."""
    for low, high in zip(rows, rows[1:]):
        if x <= high[0]:
            t = (x - low[0]) / (high[0] - low[0])
            t = t * t * (3 - 2 * t)
            return [a + (b - a) * t for a, b in zip(low[1:], high[1:])]
    return list(rows[-1][1:])


def palette(r, g, b):
    """A colour of the picture, 0 to 1 as on the screen, in the colours of our game."""
    hue, lightness, _ = colorsys.rgb_to_hls(r, g, b)
    keep, turn, light = between(HUES, hue * 360)
    chroma = max(r, g, b) - min(r, g, b)
    # Greys have no hue to speak of: they come out as they went in.
    sure = min(chroma / .12, 1.0)
    keep, turn, light = 1 + (keep - 1) * sure, turn * sure, 1 + (light - 1) * sure
    # The same lightness to the eye, before and after.
    seen = .30 * r + .59 * g + .11 * b
    tone = colorsys.hls_to_rgb((hue + turn / 360) % 1, lightness, 0 if chroma == 0 else chroma / max(1 - abs(2 * lightness - 1), 1e-6))
    now = .30 * tone[0] + .59 * tone[1] + .11 * tone[2]
    out = [seen * light + (c - now) * keep for c in tone]
    dark, bright = (1 - seen) ** 3 * min(seen / .12, 1), seen ** 2 * (1 - seen) * 4
    return tuple(min(max(k + (1 - k) * c + d * dark + l * bright, 0), 1) for c, k, d, l in zip(out, BLACK, DARK, LIGHT))


def table():
    """The rows of the picture that Unreal reads: 16 squares side by side for blue, red to the right, green down."""
    top = SIZE - 1
    return [[tuple(round(c * 255) for c in palette(r / top, g / top, b / top)) for b in range(SIZE) for r in range(SIZE)] for g in range(SIZE)]


def write(file):
    rows = table()
    raw = b"".join(b"\0" + bytes(c for pixel in row for c in pixel) for row in rows)

    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    with open(file, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 2, 0, 0, 0))
                  + part(b"IDAT", zlib.compress(raw, 9)) + part(b"IEND", b""))


# What Unreal does with light before it is a picture (PostProcessCombineLUTs.usf), for the preview only.
TO = ((.6131, .3395, .0474), (.0702, .9164, .0134), (.0206, .1096, .8698))
BACK = ((1.7051, -.6218, -.0833), (-.1303, 1.1408, -.0105), (-.0240, -.1290, 1.1530))
SLOPE, TOE, SHOULDER, CLIP = .88, .55, .26, .04
TOE_AT = math.log10(.18) - .5 * math.log(.18 / (1 - TOE) / (2 - .18 / (1 - TOE))) * (1 - TOE) / SLOPE
STRAIGHT = (1 - TOE) / SLOPE - TOE_AT
SHOULDER_AT = SHOULDER / SLOPE - STRAIGHT


def film(light):
    x = math.log10(max(light, 1e-7))
    straight, room = SLOPE * (x + STRAIGHT), 1 + CLIP - SHOULDER
    low = 2 * (1 - TOE) / (1 + math.exp(-2 * SLOPE / (1 - TOE) * (x - TOE_AT))) if x < TOE_AT else straight
    high = 1 + CLIP - 2 * room / (1 + math.exp(2 * SLOPE / room * (x - SHOULDER_AT))) if x > SHOULDER_AT else straight
    t = min(max((x - TOE_AT) / (SHOULDER_AT - TOE_AT), 0), 1)
    t = 1 - t if SHOULDER_AT < TOE_AT else t
    t = t * t * (3 - 2 * t)
    return max(low + (high - low) * t, 0)


STEPS = [10 ** (-5 + 7 * k / 1400) for k in range(1401)]
SHOWN = [film(x) for x in STEPS]


def unfilm(shown):
    """The light that `film` shows so. White stands for a light a little above it."""
    import bisect
    at = bisect.bisect_left(SHOWN, min(shown, .985))
    return STEPS[min(at, len(STEPS) - 1)] if shown > 0 else 0.0


def mix(rows, c):
    return [sum(k * v for k, v in zip(row, c)) for row in rows]


def smooth(low, high, x):
    t = min(max((x - low) / (high - low), 0), 1)
    return t * t * (3 - 2 * t)


def graded(light, mood):
    """`mood`: exposure, contrast, colour (how strong colours are), shadows and lights (what those parts are multiplied by)."""
    c = [v * 2 ** mood.get("exposure", 0) for v in light]
    seen = .2722287 * c[0] + .6740818 * c[1] + .0536895 * c[2]
    out = [0.0, 0.0, 0.0]
    dark, bright = 1 - smooth(0, .09, seen), smooth(.5, 1, seen)
    for share, gain in ((dark, mood.get("shadows", (1, 1, 1))), (bright, mood.get("lights", (1, 1, 1))), (1 - dark - bright, (1, 1, 1))):
        for i in range(3):
            v = max(seen + (c[i] - seen) * mood.get("colour", 1), 0)
            out[i] += share * (v / .18) ** mood.get("contrast", 1) * .18 * gain[i]
    return out


def shown(r, g, b, mood, house=True):
    """A colour of a picture that the game drew, as `mood` and the palette would have made it."""
    line = [c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in (r, g, b)]
    light = [unfilm(max(c, 0)) for c in mix(TO, line)]
    line = mix(BACK, [film(c) for c in graded(light, mood)])
    out = [min(max(12.92 * c if c <= .0031308 else 1.055 * c ** (1 / 2.4) - .055, 0), 1) for c in line]
    return palette(*out) if house else tuple(out)

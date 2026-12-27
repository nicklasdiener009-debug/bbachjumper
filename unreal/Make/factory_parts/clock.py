"""The house of the great clock at the town, and its hands.

The house is one model for each part: `great_clock_ruin` and `_dials` stand from the start, and
`_foundations`, `_hall`, `_windows`, `_bells` and `_heavens` come with the five great deliveries. `great_clock_hands` shows seven minutes to twelve in its first state and a minute
more in each next one; in the last the works turn. The foundations are CLOCK_HALF_MM and
CLOCK_PLINTH_MM of crates/terrain. Places are metres east, up, north from the middle, as in
standin.py, whose pieces these are built from.
"""
import math

# Half the width east and north, and the height, of the foundations.
EAST, NORTH, PLINTH = 11.0, 9.0, 2.0
# The tower: half its width, where its walls end, and the middle of its four faces.
TOWER, TOP, FACE_UP, FACE = 3.5, 26.0, 21.0, 2.6
STATES = "m53 m54 m55 m56 m57 m58 m59 noon"
# The four ways out of the tower, each with the way to the right for one who looks at it.
SIDES = (((0, -1), (1, 0)), ((0, 1), (-1, 0)), ((1, 0), (0, 1)), ((-1, 0), (0, -1)))
BY_STATE = 1 << 13
SPIN, SWING = 1, 2


def on_face(side, right, up, out):
    """A place on one face of the tower: right and up from the middle of the clock, and out from the wall."""
    (e, n), (re, rn) = side
    far = TOWER + out
    return (e * far + re * right, FACE_UP + up, n * far + rn * right)


def plate(p, material, side, shape, out, shade=1.0):
    """A flat piece on a face. `shape`: corners (right, up), against the clock for one who looks."""
    p.face(material, [on_face(side, r, u, out) for r, u in shape], shade)


def turned(shape, clockwise):
    """Turned about the middle of the clock."""
    s, c = math.sin(clockwise), math.cos(clockwise)
    return [(r * c + u * s, u * c - r * s) for r, u in shape]


def disc(radius, sides):
    return [(radius * math.cos(math.tau * i / sides), radius * math.sin(math.tau * i / sides)) for i in range(sides)]


def bar(half, low, high):
    return [(-half, low), (half, low), (half, high), (-half, high)]


def dials(p, level):
    """The four faces: a bronze rim, a pale dial, twelve marks and the pin of the hands."""
    sides = (32, 24, 16, 8)[level]
    for side in SIDES:
        plate(p, "bronze", side, disc(FACE + 0.3, sides), 0.08)
        plate(p, "plaster", side, disc(FACE, sides), 0.14)
        if level < 3:
            for hour in range(12):
                long = 0.55 if hour % 3 == 0 else 0.3
                half = 0.11 if hour % 3 == 0 else 0.06
                mark = bar(half, FACE - 0.12 - long, FACE - 0.12)
                plate(p, "black_wood", side, turned(mark, math.tau * hour / 12), 0.2)
        if level < 2:
            plate(p, "bronze", side, disc(0.22, 8), 0.42)


def walls(p, x, z, low, high, thick, level, material="stone", gap=2.6):
    """Four walls with a way in on the south and north, built in courses."""
    courses = max(1, round((high - low) / (2.4, 3.2, 8.0, 99.0)[level]))
    step = (high - low) / courses
    for k in range(courses):
        a, b = low + k * step, low + (k + 1) * step - (0.03 if level < 2 else 0.0)
        shade = 0.86 + 0.14 * ((k * 37 % 11) / 10.0)
        for side in (-z, z - thick):
            if a < low + 3.0 and level < 2:
                p.box(material, (-x, a, side), (-gap / 2, b, side + thick), shade)
                p.box(material, (gap / 2, a, side), (x, b, side + thick), shade)
            else:
                p.box(material, (-x, a, side), (x, b, side + thick), shade)
        for side in (-x, x - thick):
            p.box(material, (side, a, -z + thick), (side + thick, b, z - thick), shade)


def window(p, at, up, wide, high, along_east, out):
    """A tall pointed window of coloured glass on a wall, standing `out` of the face at `at`."""
    colours = ("green_shingle", "white_cloth", "clay_tile")
    for i, colour in enumerate(colours):
        a, b = -wide / 2 + wide * i / 3 + 0.04, -wide / 2 + wide * (i + 1) / 3 - 0.04
        top = high if i == 1 else high * 0.82
        low_c, high_c = ((a, up, out - 0.04), (b, up + top, out + 0.04))
        if not along_east:
            low_c, high_c = (out - 0.04, up, a), (out + 0.04, up + top, b)
        shift = (at, 0, 0) if along_east else (0, 0, at)
        p.box(colour, tuple(map(sum, zip(low_c, shift))), tuple(map(sum, zip(high_c, shift))))
    # A sill and a head of pale stone.
    for y0, y1 in ((up - 0.3, up), (up + high, up + high + 0.25)):
        half = wide / 2 + 0.2
        if along_east:
            p.box("plaster", (at - half, y0, out - 0.12), (at + half, y1, out + 0.12))
        else:
            p.box("plaster", (out - 0.12, y0, at - half), (out + 0.12, y1, at + half))


def ruin(p, level):
    """What stands from the start: the old foundations and the tower of the stopped clock."""
    p.box("stone", (-EAST, -4.0, -NORTH), (EAST, PLINTH - 0.15, NORTH), 0.8)
    p.box("slate", (-EAST, PLINTH - 0.15, -NORTH), (EAST, PLINTH, NORTH), 0.85)
    walls(p, TOWER, TOWER, PLINTH, TOP, 0.7, level)
    if level < 2:
        for e in (-1, 1):
            for n in (-1, 1):
                for up, half, high in ((PLINTH, 0.75, 9.0), (PLINTH + 9.0, 0.6, 7.0), (PLINTH + 16.0, 0.45, 8.0)):
                    x, z = e * TOWER, n * TOWER
                    p.box("stone", (x - half, up, z - half), (x + half, up + high, z + half), 0.95)
        # The broken crown.
        for i, (e, n, high) in enumerate(((-3, -3, 1.6), (-1, -3, 0.7), (3, -1, 1.1), (3, 3, 2.1), (0, 3, 0.5), (-3, 1, 0.9))):
            p.box("stone", (e - 0.45, TOP, n - 0.45), (e + 0.45, TOP + high, n + 0.45), 0.85 + 0.02 * i)


def foundations(p, level):
    """One: the first new stones where the old ones lay, and the hoist that brought them."""
    if level < 3:
        walls(p, EAST - 0.4, NORTH - 0.4, PLINTH, PLINTH + 1.2, 1.0, level, gap=4.0)
    else:
        p.box("stone", (-EAST + 0.4, PLINTH, -NORTH + 0.4), (EAST - 0.4, PLINTH + 0.3, NORTH - 0.4))
    x, z = EAST - 2.5, -NORTH + 2.5
    p.box("oak", (x - 0.2, PLINTH, z - 0.2), (x + 0.2, PLINTH + 11.0, z + 0.2))
    p.box("dark_oak", (x - 4.0, PLINTH + 10.6, z - 0.15), (x + 1.2, PLINTH + 11.0, z + 0.15))
    if level < 2:
        p.rod("iron", (x - 3.8, PLINTH + 5.0, z), (x - 3.8, PLINTH + 10.6, z), 0.04, 6)
        p.box("stone", (x - 4.3, PLINTH + 4.2, z - 0.4), (x - 3.3, PLINTH + 5.0, z + 0.4))


def hall(p, level):
    """Two: walls, buttresses and a roof over the hall round the tower."""
    x, z = EAST - 0.8, NORTH - 0.8
    if level < 3:
        walls(p, x, z, PLINTH + 1.2, 10.0, 0.7, level, gap=3.0)
    else:
        p.box("stone", (-x, PLINTH, -z), (x, 10.0, z))
    if level < 3:
        for at in (-9.0, -5.0, 5.0, 9.0):
            for side in (-z, z):
                p.box("stone", (at - 0.4, PLINTH, side - 0.55), (at + 0.4, 8.5, side + 0.55), 0.92)
    # Two roofs that lean against the tower, over its east and west.
    for e in (-1, 1):
        inner, outer = e * TOWER, e * (x + 0.5)
        if level == 3:
            p.box("clay_tile", (min(inner, outer), 10.0, -z - 0.5), (max(inner, outer), 13.0, z + 0.5))
            continue
        ridge = e * (TOWER + x) / 2
        for k, (a, b) in enumerate(((outer, ridge), (ridge, inner))):
            low, high = (10.0, 14.5) if k == 0 else (14.5, 10.0)
            steps = (10, 7, 4, 2)[level]
            for i in range(steps):
                u, v = a + (b - a) * i / steps, a + (b - a) * (i + 1) / steps
                up = low + (high - low) * (i + 0.5) / steps
                p.box("clay_tile", (min(u, v), up - 0.3, -z - 0.5), (max(u, v), up + 0.3, z + 0.5), 0.9 + 0.1 * (i % 2))
        for side in (-z, z - 0.5) if level < 2 else ():
            p.box("oak", (min(e * TOWER, e * x), 9.6, side), (max(e * TOWER, e * x), 10.2, side + 0.5))


def windows(p, level):
    """Three: coloured light in the hall, and lamps before the doors."""
    x, z = EAST - 0.8, NORTH - 0.8
    along = (-7.0, -3.0, 3.0, 7.0) if level < 3 else (-5.0, 5.0)
    across = (-4.5, 0.0, 4.5) if level < 2 else (0.0,)
    for at in along:
        for side in (-z - 0.05, z + 0.05):
            window(p, at, 4.4, 1.6, 4.6, True, side) if level < 2 else p.box("green_shingle", (at - 0.8, 4.4, side - 0.04), (at + 0.8, 8.6, side + 0.04))
    for at in across:
        for side in (-x - 0.05, x + 0.05):
            window(p, at, 4.4, 1.6, 4.6, False, side) if level < 1 else p.box("clay_tile", (side - 0.04, 4.4, at - 0.8), (side + 0.04, 8.6, at + 0.8))
    if level < 2:
        for e in (-1, 1):
            for n in (-1, 1):
                p.box("iron", (e * 2.6 - 0.08, PLINTH, n * NORTH - 0.08), (e * 2.6 + 0.08, PLINTH + 2.4, n * NORTH + 0.08))
                p.box("bronze", (e * 2.6 - 0.25, PLINTH + 2.4, n * NORTH - 0.25), (e * 2.6 + 0.25, PLINTH + 2.9, n * NORTH + 0.25))


def bells(p, level):
    """Four: the bells above the clock and the spire over them."""
    for e in (-1, 0, 1):
        for n in (-1, 0, 1):
            if (e or n) and (level < 2 or e and n and level < 3):
                p.box("stone", (e * 3.1 - 0.35, TOP, n * 3.1 - 0.35), (e * 3.1 + 0.35, TOP + 4.0, n * 3.1 + 0.35))
    if level < 2:
        p.box("dark_oak", (-3.2, TOP + 3.0, -0.25), (3.2, TOP + 3.4, 0.25))
    sides = (12, 10, 8, 6)[level]

    def ring(y, r):
        return [(r * math.cos(math.tau * i / sides), y, r * math.sin(math.tau * i / sides)) for i in range(sides)]

    for x in (-1.9, 0.0, 1.9) if level < 2 else ():
        for low, high, a, b in ((1.4, 1.9, 0.85, 0.65), (1.9, 2.7, 0.65, 0.45), (2.7, 3.0, 0.45, 0.2)):
            under = [(px + x, py, pz) for px, py, pz in ring(TOP + low, a)]
            over = [(px + x, py, pz) for px, py, pz in ring(TOP + high, b)]
            p.solid("bronze", under, over)
    p.box("stone", (-4.0, TOP if level == 3 else TOP + 4.0, -4.0), (4.0, TOP + 4.6, 4.0))
    up, half = TOP + 4.6, 3.9
    steps = (12, 9, 4, 2)[level]
    for i in range(steps):
        high = 9.0 / steps
        p.box("slate", (-half, up, -half), (half, up + high, half), 0.9 + 0.1 * (i % 2))
        up, half = up + high, half - 3.5 / steps
    p.box("bronze", (-0.12, up, -0.12), (0.12, up + 2.5, 0.12))


def heavens(p, level):
    """Five: the Clock of Heavens. A ring of the zodiac round each face, the sun on the spire and banners."""
    sides = (32, 24, 8, 0)[level]
    for side in SIDES:
        inner, outer = disc(FACE + 0.45, sides or 1), disc(FACE + 0.75, sides or 1)
        for i in range(sides):
            j = (i + 1) % sides
            plate(p, "bronze", side, [inner[i], outer[i], outer[j], inner[j]], 0.12)
        if level < 2:
            for k in range(12):
                sign = turned([(-0.14, 3.42), (0.0, 3.28), (0.14, 3.42), (0.0, 3.56)], math.tau * (k + 0.5) / 12)
                plate(p, "white_cloth", side, sign, 0.16)
        for right in (-2.6, 2.6):
            plate(p, "clay_tile", side, [(right - 0.5, -9.0), (right, -8.4), (right + 0.5, -9.0), (right + 0.5, -4.2), (right - 0.5, -4.2)], 0.1)
    top = TOP + 4.6 + 9.0 + 2.5
    p.box("bronze", (-0.7, top, -0.7), (0.7, top + 1.4, 0.7))
    if level < 2:
        for e, n in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            p.box("bronze", (e * 1.5 - 0.2, top + 0.5, n * 1.5 - 0.2), (e * 1.5 + 0.2, top + 0.9, n * 1.5 + 0.2))


# The sign that floats over a team's home: how high the middle of its dial is.
SIGN_UP = 70.0
STAGES = 5


def sign(p, level, stage):
    """A sky lantern with a clock, seen from across the land. Under it hangs one bronze weight for each
    great delivery the team has made, above it the cloth grows with them, and its hands run from
    five minutes to twelve to noon."""
    sides = (16, 12, 8, 6)[level]
    half = TOWER
    p.box("dark_oak", (-half, SIGN_UP - half, -half), (half, SIGN_UP + half, half))
    # `plate` measures up from the clock of the tower.
    lift = SIGN_UP - FACE_UP

    def up(shape):
        return [(r, u + lift) for r, u in shape]

    minute = 55 + stage
    long = turned([(-0.18, -0.45), (0.18, -0.45), (0.0, 2.5)], math.tau * minute / 60)
    short = turned([(-0.28, -0.35), (0.28, -0.35), (0.0, 1.7)], math.tau * (11 + minute / 60) / 12)
    for side in SIDES:
        plate(p, "plaster", side, up(disc(FACE, sides)), 0.14)
        plate(p, "black_wood", side, up(long), 0.34)
        if level < 3:
            plate(p, "bronze", side, up(disc(FACE + 0.5, sides)), 0.08)
            plate(p, "black_wood", side, up(short), 0.28)
        if level < 2:
            for hour in range(12):
                plate(p, "black_wood", side, up(turned(bar(0.1, FACE - 0.6, FACE - 0.12), math.tau * hour / 12)), 0.2)
    # The cloth: rings from the neck over its widest to its crown.
    wide = 4.0 + 1.5 * stage
    foot = SIGN_UP + half

    def ring(y, r):
        return [(r * math.cos(math.tau * i / sides), y, r * math.sin(math.tau * i / sides)) for i in range(sides)]

    shape = ((0.0, 0.45), (0.35, 0.85), (0.75, 1.0), (1.15, 0.85), (1.45, 0.45), (1.55, 0.08))
    if level == 3:
        shape = shape[0], shape[2], shape[-1]
    for i, ((low, a), (high, b)) in enumerate(zip(shape, shape[1:])):
        cloth = "clay_tile" if i % 2 else "white_cloth"
        p.solid(cloth, ring(foot + low * wide, a * wide), ring(foot + high * wide, b * wide))
    if stage == STAGES and level < 3:
        top = foot + 1.55 * wide
        p.box("bronze", (-0.4, top, -0.4), (0.4, top + 5.0, 0.4))
        p.box("bronze", (-1.8, top + 5.0, -1.8), (1.8, top + 6.2, 1.8))
    # The weights, one for each delivery, on an iron rod.
    foot = SIGN_UP - half
    p.box("iron", (-0.2, foot - 4.5 * stage, -0.2), (0.2, foot, 0.2))
    if level == 3:
        p.box("bronze", (-1.0, foot - 4.5 * stage, -1.0), (1.0, foot - 1.5, 1.0))
    for i in range(stage if level < 3 else 0):
        y = foot - 4.5 * (i + 1)
        p.box("bronze", (-1.5, y, -1.5), (1.5, y + 3.0, 1.5))


# What stands from the start, and then one more part with each stage.
PARTS = (ruin, dials, foundations, hall, windows, bells, heavens)


def hands(new_piece, level):
    """Both hands of the four faces for every minute, and the works of the running clock."""
    p = new_piece()
    states = STATES.split()
    for number, name in enumerate(states):
        p.part(32 * (1 << number))
        minute = 53 + number
        if level < 3:
            # Both end in a point.
            long = [(-0.1, -0.45), (0.1, -0.45), (0.07, 2.0), (0.0, 2.35), (-0.07, 2.0)]
            short = [(-0.16, -0.35), (0.16, -0.35), (0.12, 1.3), (0.0, 1.65), (-0.12, 1.3)]
        else:
            long, short = [(-0.15, 0.0), (0.15, 0.0), (0.0, 2.5)], [(-0.2, 0.0), (0.2, 0.0), (0.0, 1.6)]
        long = turned(long, math.tau * minute / 60)
        short = turned(short, math.tau * (11 + minute / 60) / 12)
        for side in SIDES:
            plate(p, "iron", side, short, 0.28)
            plate(p, "black_wood", side, long, 0.34)
    # Once it runs: under each face a pendulum swings, and the sun wheel on the spire turns.
    running = 32 * (1 << states.index("noon"))
    if level < 2:
        for side in SIDES:
            (e, n), _ = side
            pivot = on_face(side, 0.0, -FACE - 0.6, 0.3)
            # The axis points out of the face; SWING's reach is in radians, see motion.hlsl.
            p.part(SWING + running, pivot, (e * 0.22, 0.0, n * 0.22), 1.0)
            plate(p, "iron", side, bar(0.06, -FACE - 3.2, -FACE - 0.6), 0.3)
            plate(p, "bronze", side, [(r, u - FACE - 3.4) for r, u in disc(0.5, 10)], 0.32)
    top = TOP + 4.6 + 9.0 + 2.5 + 0.7
    p.part(SPIN + running, (0.0, top, 0.0), (0.0, 1.0, 0.0), 1.0 / 12)
    for i in range((10, 8, 4, 2)[level]):
        a = math.tau * i / (10, 8, 4, 2)[level]
        x, z = 2.6 * math.cos(a), 2.6 * math.sin(a)
        p.box("bronze", (x - 0.25, top - 0.1, z - 0.25), (x + 0.25, top + 0.1, z + 0.25))
    p.part()
    return p


def all_of(new_piece):
    """Every model: its name, its four levels and its marks."""
    for part in PARTS:
        levels = []
        for level in range(4):
            p = new_piece()
            part(p, level)
            levels.append(p.out)
        yield f"great_clock_{part.__name__}", levels, []
    for stage in range(1, STAGES + 1):
        levels = []
        for level in range(4):
            p = new_piece()
            sign(p, level, stage)
            levels.append(p.out)
        yield f"team_clock_{stage}", levels, []
    yield "great_clock_hands", [hands(new_piece, n).out for n in range(4)], [f"states {STATES}"]

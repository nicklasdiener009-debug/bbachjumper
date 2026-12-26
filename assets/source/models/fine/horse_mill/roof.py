"""The two thatched roofs: a steep round cap on the drum where the ribs meet, with a bronze horse that shows the wind,
and a small steep gable in the west that keeps the rain off the bevel wheels. Both are small and high, so that the walk, the
wheel and the manger stay open to the sky.
"""
from hearth import drive
from hearth import frame as smith
from horse_mill.house import side
from horse_mill.sizes import *
from parts.shared import *
from power.common import ridge

GROUND = False
BOARD = .022
UP = V((0, 0, 1))
OUTER_X = -GABLE_FRONT                                  # drawn with x to the west, as side 4 is


def closed(mesh):
    shape = bmesh.new()
    shape.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.to_mesh(mesh)
    shape.free()
    return mesh


# the line of the cap: (distance from the middle, height), a little bell-shaped
CAP = [(1.14, 3.86), (.84, 4.01), (.56, 4.23), (.34, 4.46), (.16, 4.68)]


def cap_at(t):
    i = min(int(t * (len(CAP) - 1)), len(CAP) - 2)
    u = t * (len(CAP) - 1) - i
    return tuple(a + (b - a) * u for a, b in zip(CAP[i], CAP[i + 1]))


def course(t0, t1, thick, sides=110):
    """One layer of straw round the cap, its foot ragged and standing off the layer below."""
    d = dice()
    rings = [[], [], [], []]
    for i in range(sides):
        a = 2 * pi * i / sides
        way = V((math.cos(a), math.sin(a), 0))
        (r0, z0), (r1, z1) = cap_at(t0), cap_at(t1)
        drop = d.uniform(0, .050) if i % 2 else d.uniform(-.012, .012)
        low = way * (r0 + drop * .9) + UP * (z0 - drop * .7)
        high = way * r1 + UP * z1
        out = (way * .65 + UP * .75).normalized()
        rings[0].append(low)
        rings[1].append(low + out * thick * d.uniform(.8, 1.15))
        rings[2].append(high + out * .012)
        rings[3].append(high - out * .02)
    points = [p for r in rings for p in r]
    faces = [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) % 4 * sides + (i + 1) % sides, (k + 1) % 4 * sides + i) for k in range(4) for i in range(sides)]
    finish(closed(raw(points, faces)), "thatch", None, 0, grain=1)


def cap():
    lathe("oak_dark", [(.45, HUB[1] - .02), (1.04, 3.86), (1.06, 3.89), (.45, HUB[1] + .06), (.45, HUB[1] - .02)], sides=32, edge=.003, rounds=1)
    for t0, t1 in ((0, .34), (.24, .58), (.48, .80), (.72, 1.0)):
        course(t0, t1, .075 - .02 * t0)
    # hazel rods crossed over the straw, pinned, to hold the second layer down
    n = 20
    for i in range(n):
        for s in (-1, 1):
            path = []
            for q in range(4):
                t = .34 + .16 * q / 3
                r, z = cap_at(t)
                a = 2 * pi * (i + s * (q / 3 - .5)) / n
                path.append(V((r * math.cos(a), r * math.sin(a), z)) + (V((math.cos(a), math.sin(a), 0)) * .65 + UP * .75) * (.075 + .004 * s))
            sweep("oak", path, .008, round_=0)
    for t in (.34, .50):
        r, z = cap_at(t)
        r, z = r + .056, z + .062
        sweep("oak", [(r * math.cos(a), r * math.sin(a), z) for a in (2 * pi * i / 48 for i in range(48))], .011, closed=True, round_=0)
    # lead over the tip and the pivot of the vane
    lathe("iron_forged", [(0, 4.60), (.235, 4.60), (.175, 4.66), (.080, 4.70), (.040, 4.72), (0, 4.72)], sides=24, edge=.003, rounds=1)
    lathe("bronze", [(0, 4.70), (.050, 4.715), (.060, 4.74), (.030, 4.765), (.012, 4.775), (.012, 4.83), (0, 4.83)], sides=18)


def horse_vane():
    """A trotting horse cut from sheet bronze, on an arrow: it tells from far off what stands here."""
    rod("iron_forged", (0, 0, 4.80), (0, 0, 4.84), .012, 8, edge=0)
    with placed((0, 0, 4.835), turned(0, 0, -pi / 4)):
        rod("iron_forged", (-.36, 0, 0), (.36, 0, 0), .007, 8, edge=0)
        plate("bronze", [(.36, -.028), (.43, 0), (.36, .028)], .006, (0, 0, 0), FRONT, edge=0)
        plate("bronze", [(-.36, 0), (-.42, .030), (-.33, .020), (-.29, 0), (-.33, -.012), (-.42, -.012)], .006, (0, 0, 0), FRONT, edge=0)
        shape = [(-.150, .070), (-.175, .045), (-.205, .010), (-.180, .004), (-.150, .040), (-.125, .048), (-.145, .030), (-.135, .006), (-.112, .006), (-.118, .030),
                 (-.085, .050), (.030, .048), (.052, .030), (.040, .006), (.066, .006), (.082, .038), (.100, .050), (.140, .022), (.160, .030), (.118, .068),
                 (.140, .108), (.185, .098), (.205, .110), (.165, .145), (.140, .155), (.128, .150), (.105, .142), (.075, .115), (.020, .100), (-.060, .108),
                 (-.105, .112), (-.140, .100), (-.180, .112), (-.215, .085), (-.222, .045), (-.190, .072)]
        plate("bronze", shape[::-1] if area(shape[::-1]) > 0 else shape, .008, (0, 0, .006), FRONT, edge=.0012, rounds=1)


def straw(x0, x1, up, place, rows=4, thick=.085):
    """Thatch on one flat slope: x along the eaves, y up to the ridge, z out."""
    d, step = dice(), up / rows
    for k in range(rows):
        y0, y1 = k * step - (.05 if k == 0 else .02), min(up + .01, (k + 1) * step + .08)
        n = max(2, round((x1 - x0) / .030))
        foot = [(x0 + (x1 - x0) * i / n, y0 - (d.uniform(0, .060) if i % 2 else d.uniform(-.01, .012))) for i in range(n + 1)]
        line = foot + [(x1, y1), (x0, y1)]
        m = len(line)
        lift = lambda y: .010 * k + thick * max(0, y1 - y) / (y1 - y0)
        points = [(x, y, lift(y) - .03 + .01 * k) for x, y in line] + [(x, y, lift(y) + .030 + .01 * k) for x, y in line]
        faces = [tuple(range(m - 1, -1, -1)), tuple(range(m, 2 * m))] + [(i, (i + 1) % m, (i + 1) % m + m, i + m) for i in range(m)]
        finish(closed(raw(points, faces)), "thatch", place, 0, grain=1)


def gable_z(y, less=0.0):
    return GABLE_RIDGE - abs(y) * GABLE_STEEP - less


def barge(s, c):
    """The carved board that closes the end of the shingles: a slim ogee whose edge is cut in small cusps."""
    x = OUTER_X + .012
    top = lambda y: gable_z(y) + .075
    under, n = [], 5
    for i in range(n):                                  # pointed cusps along the lower edge
        for t in (0, .25, .5, .75):
            y = .030 + (GABLE_HALF + .02 - .030) * (i + t) / n
            under.append((y, top(y) - .150 - .030 * math.sin(pi * t)))
    end = GABLE_HALF + .020
    under += [(end, top(end) - .150), (end + .022, top(end) - .135), (end + .030, top(end) - .100), (end + .018, top(end) - .060), (end + .012, top(end + .012))]
    shape = [(0, top(0) + .004), (0, top(0) - .165)] + under
    shape = [(s * y, z) for y, z in flat(shape)]
    plate("oak", shape if area(shape) > 0 else shape[::-1], .026, (x, 0, 0), SIDE, edge=.003, rounds=1, grain=0)
    for i in range(5):
        y = .10 + .14 * i
        drive.nail((x + .013, s * y, top(y) - .070), towards((1, 0, 0)), .018)


def tip_z(y, line):
    """Height of an arch at this distance from its middle."""
    return next((a[1] + (b[1] - a[1]) * (-y - a[0]) / (b[0] - a[0]) for a, b in zip(line, line[1:]) if a[0] <= -y <= b[0]), 0)


def front():
    """The pointed arch on the ends of the ties, the post of the finial and a bronze star between them."""
    x, low = 4.700, TIE[1] + .031
    wide, band = .74, .070
    spring = low + .02
    line = pointed(wide, spring, 14, .86)
    out = outward(line, band)
    ring = [(-wide / 2 - band, low), *out, (wide / 2 + band, low), (wide / 2, low), *line[::-1], (-wide / 2, low)]
    under = lambda y: gable_z(y, BOARD + .100)
    ring = [(y, min(z, under(y))) for y, z in ring]
    plate("oak_dark", flat(ring)[::-1], .070, (x + .062, 0, 0), SIDE, edge=.004, rounds=1, grain=0)
    # a horseshoe, points up, on a forged bar across the arch
    z = 3.355
    half = next(q / 1000 for q in range(0, 500) if tip_z(q / 1000, line) < z) + .012
    smith.forged([(x + .062, -half, z), (x + .062, half, z)], (0, 0, 1), smith.drawn(.018, 1.5, .1), .010)
    outer = [(.074 * math.cos(a), .080 * math.sin(a)) for a in (math.radians(-238 + 296 * i / 24) for i in range(25))]
    inner = [(.046 * math.cos(a), .054 * math.sin(a)) for a in (math.radians(52 - 284 * i / 24) for i in range(25))]
    plate("bronze", outer + inner, .012, (x + .074, 0, z), SIDE, edge=.002, rounds=1)
    for i in range(7):
        a = math.radians(-215 + 250 * i / 6)
        drive.nail((x + .080, .060 * math.cos(a), z + .067 * math.sin(a)), towards((1, 0, 0)), .011)
    # the finial: a turned post through the ridge, bronze on its tip
    top = GABLE_RIDGE + .05
    drive.stopped("oak", .064, .064, top - .270, top + .030, .010, .04, (OUTER_X + .050, 0, 0))
    lathe("bronze", [(0, top + .030), (.044, top + .030), (.046, top + .038), (.026, top + .050), (.018, top + .070), (.030, top + .084), (.038, top + .104), (.032, top + .126), (.016, top + .150), (.006, top + .190), (0, top + .215)], (OUTER_X + .050, 0, 0), sides=20)
    lathe("oak", [(0, top - .345), (.012, top - .335), (.026, top - .312), (.028, top - .292), (.020, top - .280), (.030, top - .270), (0, top - .270)], (OUTER_X + .050, 0, 0), sides=16)


def gablet():
    slope = math.atan(GABLE_STEEP)
    c, s_ = math.cos(slope), math.sin(slope)
    back = -GABLE_BACK
    with side(4):
        for s in (-1, 1):
            along = V((-s, 0, 0))
            up = V((0, -s * c, s_))
            out = along.cross(up)
            place = at((0, s * GABLE_HALF, gable_z(GABLE_HALF)), Matrix((along, up, out)).transposed().to_4x4())
            a, b = sorted((-s * back, -s * (OUTER_X - .02)))
            straw(a, b, GABLE_HALF / c, place)
            for t in (.45, .62):             # hazel rods across the straw
                y, z = s * GABLE_HALF * (1 - t), gable_z(GABLE_HALF * (1 - t))
                lift = V((0, s * s_, c)) * .125
                rod("oak", V((back, y, z)) + lift, V((OUTER_X - .03, y, z)) + lift, .010, 6, edge=0)
            # a short post on the tie under each end of the wall plate
            y = s * TIE_Y
            eave = gable_z(TIE_Y, .13)
            for x in (4.62, 3.84):
                timber("oak", (x, y, TIE[1] - .002), (x, y, eave), .085, .085, .012, .06)
            timber("oak", (back + .04, y, eave - .04), (OUTER_X - .10, y, eave - .04), .085, .080, .010, .08)
            barge(s, c)
        for x in (4.70, 4.23, 3.80):         # rafters in pairs
            for s in (-1, 1):
                timber("oak", (x, s * (GABLE_HALF - .02), gable_z(GABLE_HALF - .02, .07)), (x, 0, gable_z(0, .07)), .055, .075, .008, .06)
        ridge((back - .03, 0, GABLE_RIDGE + .115), (OUTER_X + .02, 0, GABLE_RIDGE + .115), (0, GABLE_STEEP, 1), (0, -GABLE_STEEP, 1), wing=.13, each=.40)
        front()


def make():
    cap()
    horse_vane()
    gablet()

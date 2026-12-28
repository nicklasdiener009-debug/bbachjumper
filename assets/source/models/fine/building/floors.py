"""Floors, stairs and posts. A floor is 4 x 4 m and 0.2 m high and meets the next one edge to edge; stairs climb to the
north, 0.25 m a step, and fill the boxes of content/data; posts are 0.4 m square and 4 m high.

Every outer edge of a floor takes half a joint or half a board, so that two floors side by side read as one. Under the
joints lies a closed bed, so that nothing is seen through at any distance."""
import random

from kit import (Matrix, V, X90, at, box, finish, lathe, pointed, raw, sweep, turned)
import kit

pi = 3.141592653589793


def _flat(thing, coarse=True):
    """Crisp faces, and no points in between.

    Thinning leaves out a triangle whose corners all lie in the dark. So what can be seen is built to have a corner in
    the open: boards and flags touch their neighbours and are chamfered (no bed under open joints), and long faces
    with covered ends are fans from a point in the open, see sheet()."""
    thing.data.shade_flat()
    thing["coarse"] = coarse
    return thing


def sheets(surface, faces, grain=0):
    """One part of faces that are seen from one side only, each (ring, a point of it that stays in sight): a fan from
    that point to the ring (anticlockwise as seen). One part, so that what is seen only from below (never looked at
    from there when a level is made) stays with what is seen from the side."""
    points, tris = [], []
    for ring, open_point in faces:
        base, n = len(points), len(ring)
        points += list(ring) + [open_point]
        tris += [(base + i, base + (i + 1) % n, base + n) for i in range(n)]
    return _flat(finish(raw(points, tris), surface, None, 0, grain=grain))


def carcass(surface, base, low, joists=()):
    """What lies under a floor: its edge from `low` to `base`, the closed face over the joists, and the joists."""
    faces = [([(-2, -2, base - .001), (-2, 2, base - .001), (2, 2, base - .001), (2, -2, base - .001)], (.3, .1, base - .001))]
    corners = [(-2, -2), (2, -2), (2, 2), (-2, 2)]
    for (x0, y0), (x1, y1) in zip(corners, corners[1:] + corners[:1]):
        mid = ((x0 + x1) / 2 + .1 * (x0 != x1), (y0 + y1) / 2 + .1 * (y0 != y1), (low + base) / 2)
        faces.append(([(x0, y0, low), (x1, y1, low), (x1, y1, base), (x0, y0, base)], mid))
    for x, w, tall in joists:
        a, b, z = x - w / 2, x + w / 2, base - tall
        faces.append(([(a, -1.9, z), (a, 1.9, z), (b, 1.9, z), (b, -1.9, z)], (x, .1, z)))
        faces.append(([(a, -1.9, base), (a, 1.9, base), (a, 1.9, z), (a, -1.9, z)], (a, .1, z + tall / 2)))
        faces.append(([(b, -1.9, z), (b, 1.9, z), (b, 1.9, base), (b, -1.9, base)], (b, .1, z + tall / 2)))
    sheets(surface, faces)


def plank(surface, size, middle, grain=0, edge=.006, turn=None, coarse=True):
    """coarse False: with points in between, for a timber whose ends are covered and whose middle shows."""
    return _flat(box(surface, size, middle, turn, edge, rounds=1, grain=grain), coarse)


def stone(surface, outline, high, chamfer=.012, place=(0, 0, 0), turn=None, deep=None):
    """A dressed stone: an outline (anticlockwise, convex), `high` along z up to 0, its front edges chamfered,
    `chamfer` wide and `deep` down (as deep as wide unless told)."""
    n, c = len(outline), chamfer
    pts = [V((x, y, 0)) for x, y in outline]
    inset = []
    for i, p in enumerate(pts):
        a, b = (p - pts[i - 1]).normalized(), (pts[(i + 1) % n] - p).normalized()
        na, nb = V((-a.y, a.x, 0)), V((-b.y, b.x, 0))
        inset.append(p + (na + nb) * (c / (1 + na.dot(nb))))
    points = [(p.x, p.y, -high) for p in pts] + [(p.x, p.y, -(deep or c)) for p in pts] + [(p.x, p.y, 0) for p in inset]
    faces = [tuple(range(2 * n, 3 * n))]
    for ring in (0, n):
        faces += [(ring + i, ring + (i + 1) % n, ring + n + (i + 1) % n, ring + n + i) for i in range(n)]
    return _flat(finish(raw(points, faces), surface, at(place, turn), 0, grain=0))


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def head(surface, place, radius, high=.0025, sides=6, turn=None):
    """The head of a peg or nail, a low point over its sides."""
    start = kit.dice().random() * pi
    ring = [(radius * _cos(start + 2 * pi * i / sides), radius * _sin(start + 2 * pi * i / sides), 0) for i in range(sides)]
    faces = [(i, (i + 1) % sides, sides) for i in range(sides)]
    return _flat(finish(raw(ring + [(0, 0, high)], faces), surface, at(place, turn), 0, grain=0))


def _cos(a):
    return V((1, 0, 0)).dot(turned(0, 0, a) @ V((1, 0, 0)))


def _sin(a):
    return V((0, 1, 0)).dot(turned(0, 0, a) @ V((1, 0, 0)))


# ------------------------------------------------------------------------------------------------ plank floors

# Sixteen courses of two widths, the same in all three floors, so that the courses run on from floor to floor.
COURSES = [.27, .23, .25, .25] * 4


def plank_floor(version):
    d = random.Random(31 + version)
    base = .165                                                                 # under the boards
    carcass("oak_dark", base, .09, [(x, .13, .1) for x in (-.64, .64)])
    for x in (-1.9175, 1.9175):
        plank("oak_dark", (.155, 3.84, base), (x, 0, base / 2), grain=1, edge=.012)
    for s in (-1, 1):
        plank("oak_dark", (3.99, .08, base), (0, s * 1.955, base / 2), edge=.008)  # rim
    def board(surface, x0, y0, x1, y1, top, grain=0, chamfer=.0075):
        thing = stone(surface, rect(x0, y0, x1, y1), top - base, chamfer, (0, 0, top), deep=.018)
        if grain:
            _turn_grain(thing)
    for s in (-1, 1):                                                           # half a binding board at either end
        x0, x1 = sorted((s * 1.915, s * 2.0))
        board("oak_dark", x0, -2, x1, 2, .199, 1)
        for i in range(8):
            head("iron_forged", (s * 1.955, -1.75 + i * .5, .198), .017, .004, 4)
    end = 1.915                                                                 # where the planks meet the binding
    spans = [(-end, end)]
    if version == 1:            # a binder across the middle
        spans = [(-end, -.082), (.082, end)]
        board("oak_dark", -.082, -2, .082, 2, .2, 1)
        for i in range(8):
            for x in (-.04, .04):
                head("iron_forged", (x, -1.75 + i * .5, .199), .014, .004, 4)
    y = -2.0
    for i, w in enumerate(COURSES):
        for a, b in spans:
            if version == 0:
                cuts = [a, (-.64, .64)[i // 2 % 2], b] if i % 2 else [a, b]
            elif version == 1:
                cuts = [a, b]
            else:
                cuts = [a, (-.64, 0, .64)[(i * 2) % 3], b]
            for p, q in zip(cuts, cuts[1:]):
                board("oak", p, y, q, y + w, .1985 - d.uniform(0, .0022))
                for x in (p + .06, q - .06):
                    head("oak_dark", (x, y + w / 2 + (.055 if i % 2 else -.055), .1975), .019, .0035)
        y += w
    # Tarred oakum driven into the long joints: the dark line that tells one plank from the next.
    lines, y = [], -2.0
    for w in [0] + COURSES:
        y += w
        low, high = max(y - .0055, -2.0), min(y + .0055, 2.0)
        for a, b in spans:
            lines.append(([(a, low, .1925), (b, low, .1925), (b, high, .1925), (a, high, .1925)], ((a + b) / 2 + .3, (low + high) / 2, .1925)))
    sheets("oak_dark", lines)
    if version == 2:            # two forged cramps that hold a split board
        for x, y in ((-1.2, -.5), (1.15, .77)):
            plank("iron_forged", (.035, .36, .006), (x, y, .1975), grain=1, edge=0)
            for s in (-1, 1):
                plank("iron_forged", (.12, .045, .007), (x, y + s * .18, .1975), edge=0)


def _turn_grain(thing):
    """For a board that runs north."""
    layer = thing.data.uv_layers.active
    for corner in layer.data:
        corner.uv = (corner.uv[1], corner.uv[0])


# ------------------------------------------------------------------------------------------------ stone floors

def stone_floor(version):
    d = random.Random(17 + version)
    base = .165                                                                 # under the flags
    carcass("stone_cut", base, .1)
    for s in (-1, 1):                                                           # dressed kerb
        for i in range(4):
            mid = -1.5 + i
            plank("stone_cut", (.992, .1, base), (mid, s * 1.945, base / 2), edge=.012)
            long, shift = (.992, 0) if i in (1, 2) else (.892, .05 if i == 0 else -.05)
            plank("stone_cut", (.1, long, base), (s * 1.945, mid + shift, base / 2), grain=1, edge=.012)
    g = 0                       # flags touch: their chamfers make the joint
    def flag(outline, low=0.0016):
        stone("stone_cut", outline, .2 - base, .013, (0, 0, .2 - d.uniform(0, low)), deep=.024)
    if version == 0:            # square flags with cut corners, a slate diamond where four meet
        k = .2
        for i in range(4):
            for j in range(4):
                x0, y0, x1, y1 = -2 + i + g, -2 + j + g, -1 + i - g, -1 + j - g
                flag([(x0 + k, y0), (x1 - k, y0), (x1, y0 + k), (x1, y1 - k), (x1 - k, y1), (x0 + k, y1), (x0, y1 - k), (x0, y0 + k)])
        r = k
        for i in range(5):
            for j in range(5):
                x, y = -2 + i, -2 + j
                ring = [(x + r, y), (x, y + r), (x - r, y), (x, y - r)]
                if abs(x) == 2 or abs(y) == 2:          # cut at the edge of the floor
                    cut = []
                    for a, b in zip(ring, ring[1:] + ring[:1]):
                        inside = [abs(p[0]) <= 2 + 1e-6 and abs(p[1]) <= 2 + 1e-6 for p in (a, b)]
                        if inside[0]:
                            cut.append(a)
                        if inside[0] != inside[1]:
                            for axis in (0, 1):
                                for side in (-2, 2):
                                    if (a[axis] - side) * (b[axis] - side) < 0:
                                        t = (side - a[axis]) / (b[axis] - a[axis])
                                        cut.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
                    if abs(x) == 2 and abs(y) == 2:
                        cut.append((x, y))
                        mx, my = sum(p[0] for p in cut) / len(cut), sum(p[1] for p in cut) / len(cut)
                        cut.sort(key=lambda p: V((p[0] - mx, p[1] - my)).angle_signed(V((1, 0))))
                    ring = cut
                stone("slate", ring, .2 - base, .007, (0, 0, .199))
    else:                       # four pinwheels of long flags round a slate square
        a, b = 1.3, .7
        for cx in (-1, 1):
            for cy in (-1, 1):
                x, y = cx - 1, cy - 1
                for x0, y0, x1, y1 in ((0, 0, a, b), (a, 0, 2, a), (b, a, 2, 2), (0, b, b, 2)):
                    flag(rect(x + x0 + g, y + y0 + g, x + x1 - g, y + y1 - g))
                stone("slate", rect(x + b, y + b, x + a, y + a), .2 - base, .012, (0, 0, .199))
                stone("stone_cut", [(cx + .15, cy), (cx, cy + .15), (cx - .15, cy), (cx, cy - .15)], .02, .01, (0, 0, .2))


# ------------------------------------------------------------------------------------------------ floors with a way for a lift

SHAFT = .55


def _around(z, x=2.0, hole=SHAFT):
    """A level face from -x to x with the way left out, as four rings."""
    return [rect(-x, -x, x, -hole), rect(-x, hole, x, x), rect(-x, -hole, -hole, hole), rect(hole, -hole, x, hole)]


def _shaft(surface, low, high):
    """The sides of the way, seen from inside it."""
    h = SHAFT
    corners = [(-h, -h), (h, -h), (h, h), (-h, h)]
    faces = []
    for (x0, y0), (x1, y1) in zip(corners, corners[1:] + corners[:1]):
        mid = ((x0 + x1) / 2, (y0 + y1) / 2, (low + high) / 2)
        faces.append(([(x1, y1, low), (x0, y0, low), (x0, y0, high), (x1, y1, high)], mid))
    sheets(surface, faces)


def _rim():
    for s in (-1, 1):
        plank("iron_forged", (2 * SHAFT + .12, .06, .012), (0, s * (SHAFT + .03), .194), edge=.003)
        plank("iron_forged", (.06, 2 * SHAFT, .012), (s * (SHAFT + .03), 0, .194), edge=.003)
        for t in (-.42, 0, .42):
            head("iron_forged", (t, s * (SHAFT + .03), .1995), .015, .004, 4)
            head("iron_forged", (s * (SHAFT + .03), t, .1995), .015, .004, 4)


def plank_belt_floor():
    d = random.Random(37)
    base = .165
    faces = []
    for ring in _around(base - .001):
        pts = [(x, y, base - .001) for x, y in ring][::-1]
        faces.append((pts, (sum(p[0] for p in pts) / 4 + .05, sum(p[1] for p in pts) / 4, base - .001)))
    for a, b in (((-2, -2), (2, -2)), ((2, -2), (2, 2)), ((2, 2), (-2, 2)), ((-2, 2), (-2, -2))):
        mid = ((a[0] + b[0]) / 2 + .1 * (a[0] != b[0]), (a[1] + b[1]) / 2 + .1 * (a[1] != b[1]), .12)
        faces.append(([(*a, .09), (*b, .09), (*b, base), (*a, base)], mid))
    sheets("oak_dark", faces)
    _shaft("oak_dark", 0, base + .02)
    for x in (-.64, .64):
        plank("oak_dark", (.13, 3.8, .1), (x, 0, base - .05), grain=1, edge=.008)
    for x in (-1.9175, 1.9175):
        plank("oak_dark", (.155, 3.84, base), (x, 0, base / 2), grain=1, edge=.012)
    for s in (-1, 1):
        plank("oak_dark", (3.99, .08, base), (0, s * 1.955, base / 2), edge=.008)

    def board(surface, x0, y0, x1, y1, top, grain=0):
        thing = stone(surface, rect(x0, y0, x1, y1), top - base, .0075, (0, 0, top), deep=.018)
        if grain:
            _turn_grain(thing)
    for s in (-1, 1):
        x0, x1 = sorted((s * 1.915, s * 2.0))
        board("oak_dark", x0, -2, x1, 2, .199, 1)
        for i in range(8):
            head("iron_forged", (s * 1.955, -1.75 + i * .5, .198), .017, .004, 4)
    y = -2.0
    for w in COURSES:
        lo, hi = y, y + w
        y = hi
        parts = [(lo, hi, [(-1.915, 1.915)])]
        if lo < SHAFT and hi > -SHAFT:
            parts = [(max(lo, -SHAFT), min(hi, SHAFT), [(-1.915, -SHAFT - .06), (SHAFT + .06, 1.915)])]
            parts += [(lo, -SHAFT, [(-1.915, 1.915)])] if lo < -SHAFT - .02 else []
            parts += [(SHAFT, hi, [(-1.915, 1.915)])] if hi > SHAFT + .02 else []
        for a, b, spans in parts:
            for p, q in spans:
                board("oak", p, a, q, b, .1945 - d.uniform(0, .002))
                for x in (p + .06, q - .06):
                    head("oak_dark", (x, (a + b) / 2, .1935), .019, .0035)
    for s in (-1, 1):            # trimmers that frame the way
        x0, x1 = sorted((s * SHAFT, s * (SHAFT + .06)))
        board("oak_dark", x0, -SHAFT, x1, SHAFT, .199, 1)
    _rim()


def stone_belt_floor():
    d = random.Random(19)
    base = .165
    faces = []
    for ring in _around(base - .001):
        pts = [(x, y, base - .001) for x, y in ring][::-1]
        faces.append((pts, (sum(p[0] for p in pts) / 4 + .05, sum(p[1] for p in pts) / 4, base - .001)))
    for a, b in (((-2, -2), (2, -2)), ((2, -2), (2, 2)), ((2, 2), (-2, 2)), ((-2, 2), (-2, -2))):
        mid = ((a[0] + b[0]) / 2 + .1 * (a[0] != b[0]), (a[1] + b[1]) / 2 + .1 * (a[1] != b[1]), .12)
        faces.append(([(*a, .1), (*b, .1), (*b, base), (*a, base)], mid))
    sheets("stone_cut", faces)
    _shaft("stone_cut", 0, base + .02)
    for s in (-1, 1):
        for i in range(4):
            mid = -1.5 + i
            plank("stone_cut", (.992, .1, base), (mid, s * 1.945, base / 2), edge=.012)
            long, shift = (.992, 0) if i in (1, 2) else (.892, .05 if i == 0 else -.05)
            plank("stone_cut", (.1, long, base), (s * 1.945, mid + shift, base / 2), grain=1, edge=.012)

    def flag(x0, y0, x1, y1, surface="stone_cut"):
        stone(surface, rect(x0, y0, x1, y1), .2 - base, .013, (0, 0, .2 - d.uniform(0, .0016)), deep=.024)
    end, k = 1.89, .84
    for x0, x1 in ((-end, -.9), (-.9, 0), (0, .9), (.9, end)):          # beyond the way, four to a side
        flag(x0, -end, x1, -k)
        flag(x0, k, x1, end)
    for x0, x1 in ((-end, -k), (k, end)):
        flag(x0, -k, x1, 0)
        flag(x0, 0, x1, k)
    for s in (-1, 1):            # the ring of dressed stone round the way, slate at its corners
        y0, y1 = sorted((s * SHAFT, s * k))
        flag(-SHAFT, y0, SHAFT, y1)
        x0, x1 = sorted((s * SHAFT, s * k))
        flag(x0, -SHAFT, x1, SHAFT)
        for t in (-1, 1):
            a, b = sorted((t * SHAFT, t * k))
            flag(x0, a, x1, b, "slate")
    _rim()


# ------------------------------------------------------------------------------------------------ timber stairs

def prism_x(surface, outline, x0, x1, edge=.008, grain=1):
    """An outline in y, z (anticlockwise seen from the east) from x0 to x1."""
    n = len(outline)
    points = [(x, y, z) for x in (x0, x1) for y, z in outline]
    faces = [tuple(range(n))[::-1], tuple(range(n, 2 * n))] + [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    thing = finish(raw(points, faces), surface, None, edge, rounds=1, grain=grain)
    return _flat(thing)


def _arch(surface, wide, spring, sharp, place, turn, w, t, steps=5):
    """Two curved braces that meet in a point, standing in the x, z of `turn`."""
    line = [(x, 0, z) for x, z in pointed(wide, spring, steps, sharp)]
    for half in (line[:steps + 1], line[steps:]):
        _flat(sweep(surface, half, [(-w / 2, -t / 2), (w / 2, -t / 2), (w / 2, t / 2), (-w / 2, t / 2)], place, turn))


def timber_stairs(version):
    d = random.Random(41 + version)
    for i in range(16):
        y, z = -2 + .25 * i, .25 * (i + 1)
        deep = .3 if i < 15 else .25
        m = ((-.62, .7, .05), (.58, -.08, -.66))[version][i % 3]
        for a, b in ((-1.875, m), (m, 1.875)):
            plank("oak", (b - a, deep, .06), ((a + b) / 2, y + deep / 2, z - .03 - d.uniform(0, .0015)), edge=.011)
        front = y + .04
        sheets("oak_dark", [([(-1.875, front, max(z - .27, 0)), (1.875, front, max(z - .27, 0)), (1.875, front, z - .05), (-1.875, front, z - .05)],
                             (.4, front, z - .08))])
        for s in (-1, 1):
            head("oak_dark", (s * 1.8, y + .11, z + .0002), .02, .004)
    # A soffit behind the risers: underneath it is boarded, and from far off no step can open a hole.
    a, b = 1.875, 1.95 - .04
    sheets("oak_dark", [([(-a, -b, 0), (-a, 2.0, 2.0 + b), (a, 2.0, 2.0 + b), (a, -b, 0)], (.4, 0, b)),
                        ([(a, 2.0, 2.0 + b), (-a, 2.0, 2.0 + b), (-a, 2.0, 4.0), (a, 2.0, 4.0)], (.4, 2.0, 2.02 + b))])
    side = [(-2.0, 0), (-1.82, 0), (2.0, 3.82), (2.0, 4.0), (1.66, 4.0), (-2.0, .34)]
    for s in (-1, 1):
        a, b = sorted((s * 1.87, s * 1.99))
        prism_x("oak_dark", side, a, b, .014)
        for i in range(1, 16, 2):               # pegs through the string into the treads
            head("oak", (s * 1.99, -2 + .25 * i + .13, .25 * (i + 1) - .03), .024, .01, 6, turned(0, s * pi / 2, 0))
        # The frame under the upper end: a post at the back, one under the middle, braces to a point between them.
        plank("oak_dark", (.15, .17, 3.7), (s * 1.9, 1.9, 1.85), grain=2, edge=.018, coarse=False)
        plank("oak_dark", (.13, .15, 2.14), (s * 1.91, .2, 1.07), grain=2, edge=.018, coarse=False)
        _arch("oak_dark", 1.55, 1.05, .78, (s * 1.91, 1.045, 0), turned(0, 0, pi / 2), .11, .1, 4)
        plank("oak_dark", (.1, .11, .72), (s * 1.91, 1.045, 2.54), grain=2, edge=0)
        plank("stone_cut", (.26, .26, .07), (s * 1.87, 1.87, .035), edge=.015)
        plank("stone_cut", (.22, .24, .07), (s * 1.88, .2, .035), edge=.015)
        if version == 1:                        # forged straps over the joint of post and string
            for y in (-1.2, .2, 1.6):
                plank("iron_forged", (.01, .07, .5), (s * 1.992, y, y + 2.09), grain=2, edge=0, turn=turned(-pi / 4, 0, 0))
    prism_x("oak_dark", [(-1.68, 0), (-1.46, 0), (2.0, 3.46), (2.0, 3.68), (1.93, 3.86)], -.08, .08, .012)
    plank("oak_dark", (3.72, .13, .18), (0, 1.9, 3.5), edge=.016, coarse=False)               # tie beam and pointed braces at the back
    _arch("oak_dark", 3.62, .95, .76, (0, 1.9, 0), None, .13, .11, 7)
    for s in (-1, 1):
        head("oak", (s * 1.9, 1.986, 3.5), .032, .012, 8, turned(-pi / 2, 0, 0))


# ------------------------------------------------------------------------------------------------ stone stairs

def _face(way):
    """A turn that stands a stone on a face that looks `way`: its x along the wall, its y up, its z out."""
    out = V(way)
    along = V((0, 0, 1)).cross(out)
    return Matrix(((along.x, 0, out.x), (along.y, 0, out.y), (along.z, 1, out.z))).to_4x4()


def _arch_stones(wide, spring, band, n, sharp, place, turn, foot=0.0, legs=1):
    """A pointed arch of single dressed stones on a face, its jambs standing on `foot`."""
    r = wide * sharp
    c = r - wide / 2
    angle = _acos(c / r)
    for s in (-1, 1):
        for i in range(n):
            t0, t1 = angle * i / n + .004 / r, angle * (i + 1) / n - .004 / r
            ring = [(c - q * _cos(t), spring + q * _sin(t)) for q, t in ((r, t0), (r, t1), (r + band, t1), (r + band, t0))]
            if i == n - 1:
                ring = [(min(x, -.004), y) for x, y in ring]
            ring = [(s * x, y) for x, y in ring]
            stone("stone_cut", _anticlockwise(ring), .06, .012, place, turn)
        for j in range(legs):
            a, b = foot + (spring - foot) * j / legs, foot + (spring - foot) * (j + 1) / legs
            x0, x1 = sorted((s * wide / 2, s * (wide / 2 + band)))
            stone("stone_cut", rect(x0, a + .004, x1, b - .004), .06, .012, place, turn)


def _acos(x):
    import math
    return math.acos(x)


def _anticlockwise(ring):
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(ring, ring[1:] + ring[:1]))
    return ring if area > 0 else ring[::-1]


def stone_stairs(version):
    d = random.Random(23)
    for i in range(16):
        y, z = -2 + .25 * i, .25 * (i + 1)
        back = y + .25 + (.05 if i < 15 else 0)
        m = (-.66, .72, .04, -.1)[i % 4]
        ends = [-2.0, m, 2.0]
        for a, b in zip(ends, ends[1:]):
            plank("stone_cut", (b - a, back - y, .075), ((a + b) / 2, (y + back) / 2, z - .0375 - d.uniform(0, .0012)), edge=.014,
                  coarse=False)
        front = y + .035                                                        # riser, set back under the nosing
        end, low, high = min(y + .26, 2.0), max(z - .27, 0), z - .07
        faces = [([(-1.995, front, low), (1.995, front, low), (1.995, front, high), (-1.995, front, high)], (.4, front, high - .025))]
        for s in (-1, 1):                   # the end of the step over the brick
            ring = [(1.995 * s, front, low), (1.995 * s, end, low), (1.995 * s, end, high), (1.995 * s, front, high)]
            faces.append((ring[::s], (1.995 * s, (front + end) / 2, (low + high) / 2)))
        sheets("stone_cut", faces)
    # The body: brick under the steps, a little inside the dressed stone.
    body = [(-1.94, 0), (1.95, 0), (1.95, 3.96)]
    for i in range(15, -1, -1):
        body += [(-2 + .25 * i + .06, .25 * (i + 1) - .04), (-2 + .25 * i + .06, .25 * i)]
    prism_x("brick_laid", body[:-1], -1.945, 1.945, 0, 2)
    for s in (-1, 1):
        turn = _face((s, 0, 0))
        place = (s * 2.0, 0, 0)
        u = lambda y: s * y             # place along the face of a point at y
        for y, wide, spring, band, n, legs in ((.7, 1.3, .72, .16, 4, 1), (-.55, .56, .34, .11, 3, 1)):
            _arch_stones(wide, spring, band, n, .82, (s * 2.0, y, 0), turn, .22, legs)
        for a, b in ((-1.74, -.9), (-.9, -.05), (-.05, .85), (.85, 1.68)):              # plinth
            x0, x1 = sorted((u(a), u(b)))
            stone("stone_cut", rect(x0 + .004, 0, x1 - .004, .22), .06, .018, place, turn)
        for j in range(12):             # long and short stones up the back corner
            long = .46 if j % 2 else .3
            x0, x1 = sorted((u(2.0), u(2.0 - long)))
            top = min(.3 * (j + 1), 3.74)
            if .3 * j < top:
                stone("stone_cut", rect(x0, .3 * j + .004, x1, top - .004), .06, .012, place, turn)
    turn = _face((0, 1, 0))
    for s in (-1, 1):                   # the back: corners, a high arch and its plinth
        for j in range(12):
            long = .3 if j % 2 else .46
            x0, x1 = sorted((s * 1.94, s * (2.0 - long)))
            top = min(.3 * (j + 1), 3.74)
            stone("stone_cut", rect(x0, .3 * j + .004, x1, top - .004), .06, .012, (0, 1.999, 0), turn)
        stone("stone_cut", rect(*((-1.55, 0, -.004, .22) if s < 0 else (.004, 0, 1.55, .22))), .06, .018, (0, 2.0, 0), turn)
    _arch_stones(2.5, 1.45, .2, 5, .82, (0, 2.0, 0), turn, .22, 2)
    stone("stone_cut", [(-.09, 3.3), (.09, 3.3), (.14, 3.72), (-.14, 3.72)], .08, .02, (0, 2.004, 0), turn)    # keystone


# ------------------------------------------------------------------------------------------------ posts

def _turned(surface, rows, sides=8, bevel=0, start=pi / 8):
    """rows [(half width across the flats, z)], closed at both ends."""
    k = 1 / _cos(pi / sides)
    profile = [(0, rows[0][1])] + [(h * k, z) for h, z in rows] + [(0, rows[-1][1])]
    # Turned by its points and not as a whole: the piece is measured by the boxes round its parts.
    return _flat(lathe(surface, profile, sides=sides, edge=bevel, start=start, end=start + 2 * pi), False)


def timber_post():
    _turned("stone_cut", [(.188, 0), (.2, .016), (.2, .17), (.182, .195)], 4, start=pi / 4)
    _turned("stone_cut", [(.165, .19), (.165, .27), (.148, .31)], 8)
    # A square foot, then eight sides up to the square head.
    plank("oak_dark", (.28, .28, .34), (0, 0, .47), grain=2, edge=.012)
    _turned("oak_dark", [(.14, .63), (.12, .71), (.12, 3.04), (.14, 3.12)], 8)
    plank("oak_dark", (.28, .28, .44), (0, 0, 3.34), grain=2, edge=.012)
    for z in (.36, 3.17):                       # forged bands
        plank("iron_forged", (.296, .296, .055), (0, 0, z), edge=.006)
    for q in range(4):
        spin = turned(0, 0, q * pi / 2)
        out = lambda x, y, z: tuple(spin @ V((x, y, z)))
        stand = spin @ X90
        for z, x in ((.36, -.075), (.36, .075), (3.17, -.075), (3.17, .075)):
            head("iron_forged", out(x, -.149, z), .015, .008, 4, stand)
        head("oak", out(0, -.141, .53), .022, .01, 6, stand)
        _arch("oak", .17, 3.27, .9, out(0, -.141, 0), spin, .024, .016, 3)   # a small pointed arch carved on each face
    # The head: a neck, a swelling corbel and the plate that carries.
    plank("oak", (.31, .31, .05), (0, 0, 3.585), edge=.012)
    _turned("oak_dark", [(.14, 3.6), (.145, 3.7), (.19, 3.85)], 4, start=pi / 4)
    plank("oak_dark", (.4, .4, .15), (0, 0, 3.925), edge=.022)


def stone_post():
    _turned("stone_cut", [(.188, 0), (.2, .015), (.2, .19), (.185, .21)], 4, start=pi / 4)
    _turned("stone_cut", [(.185, .2), (.185, .25), (.16, .28), (.158, .33), (.12, .38)], 8)
    for a, b in ((.37, 1.42), (1.42, 2.47), (2.47, 3.52)):          # three drums with their joints
        _turned("stone_cut", [(.103, a), (.11, a + .007), (.11, b - .007), (.103, b)], 8)
    for q in range(4):                                             # four slim shafts at the corners
        x, y = V((turned(0, 0, q * pi / 2) @ V((.105, .105, 0)))).xy
        _flat(lathe("stone_cut", [(.036, .34), (.036, 3.56)], (x, y, 0), sides=8), False)
        for z in (1.42, 2.47):
            _flat(lathe("slate", [(.036, -.028), (.047, -.012), (.047, .012), (.036, .028)], (x, y, z), sides=8))
    for z in (1.42, 2.47):                                          # rings that tie the shafts
        _turned("slate", [(.112, z - .028), (.128, z - .012), (.128, z + .012), (.112, z + .028)], 8)
    _turned("stone_cut", [(.13, 3.52), (.16, 3.55), (.16, 3.58), (.135, 3.61), (.14, 3.68), (.165, 3.77), (.19, 3.82)], 8)
    _turned("slate", [(.19, 3.815), (.196, 3.855)], 4, start=pi / 4)
    _turned("stone_cut", [(.188, 3.855), (.2, 3.87), (.2, 3.985), (.188, 4.0)], 4, start=pi / 4)


PIECES = {"plank_belt_floor": plank_belt_floor, "stone_belt_floor": stone_belt_floor, 
    "plank_floor": lambda: plank_floor(0), "plank_floor_2": lambda: plank_floor(1), "plank_floor_3": lambda: plank_floor(2),
    "stone_floor": lambda: stone_floor(0), "stone_floor_2": lambda: stone_floor(1),
    "timber_stairs": lambda: timber_stairs(0), "timber_stairs_2": lambda: timber_stairs(1),
    "stone_stairs": lambda: stone_stairs(0),
    "timber_post": timber_post, "stone_post": stone_post,
}
# Joints and heads lie a few millimetres apart: near by they are moved less than the usual, or they would cross.
FINER = {name: .3 for name in PIECES}

"""The houses of the villages and the town, the two clock towers, and the small things of a market: stall, well,
lamp post, field fence and cart. Metres, x east, y north, z up; every model is made to the boxes of world/specs.py.

A house is built from its name (wide x deep, the side of the door, the height of the walls) and a look from HOUSES:
walls of timber framing, dressed stone, brick or boards under a roof of tiles, slates, shingles or thatch.

Walls are drawn in their own places (u, v, d): u along the wall as seen from outside, v up, d out of the face that
stops a body. Stones and planks meet with their chamfers in a V, so no joint shows light and none has a back.
Far off each model is a few plain faces onto which the whole is baked (see _finish)."""
import math
import random

import kit
from kit import V, finish, lathe, raw

pi = math.pi
TAN = math.tan(math.radians(48))        # pitch of the house roofs
FOOT = -1.2                             # the footing goes this far into uneven ground
WALL = .35

_masses = []        # (deepest level that still has it, list of points) : plain faces for far off


# ------------------------------------------------------------------------------------------------ parts

def _newell(points):
    n = V((0, 0, 0))
    for a, b in zip(points, points[1:] + points[:1]):
        n += V(((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)))
    return n


def mesh(surface, points, faces, out=None, fine=False, grain=None):
    """A part from points and faces. out: a direction the faces look to (one for all, or one per face); faces that
    run the other way round are turned. fine: points are put in between, so that shade can fall off along it."""
    points = [V(p) for p in points]
    faces = [list(f) for f in faces]
    if out is not None:
        for i, f in enumerate(faces):
            way = out[i] if isinstance(out, list) else out
            if _newell([points[k] for k in f]).dot(way) < 0:
                f.reverse()
    if surface == "brick_laid" and grain is None:
        grain = 2                                   # courses lie level: the picture's upright runs up
    thing = finish(raw(points, faces), surface, None, 0, grain=grain)
    if not fine:
        thing["coarse"] = True
    return thing


def face(surface, points, out, fine=False, grain=None):
    return mesh(surface, points, [range(len(points))], V(out), fine, grain)


def solid(surface, outline, along, c=0.0, caps=(True, True)):
    """A closed bar: the flat outline [points] carried by the vector `along`."""
    a = [V(p) for p in outline]
    along = V(along)
    b = [p + along for p in a]
    n = len(a)
    middle = sum(a + b, V((0, 0, 0))) / (2 * n)
    faces, ways = [], []
    for i in range(n):
        f = [i, (i + 1) % n, (i + 1) % n + n, i + n]
        faces.append(f)
        pts = [(a + b)[k] for k in f]
        ways.append(sum(pts, V((0, 0, 0))) / 4 - middle)
    if caps[0]:
        faces.append(list(range(n)))
        ways.append(-along)
    if caps[1]:
        faces.append(list(range(n, 2 * n)))
        ways.append(along)
    return mesh(surface, a + b, faces, ways, grain=None)


def bar(surface, a, b, wide, high=None, c=.012, caps=(True, True), up=(0, 0, 1)):
    """A squared timber or stone from a to b with its long edges taken off: `wide` level, `high` towards up."""
    a, b = V(a), V(b)
    high = high or wide
    d = (b - a).normalized()
    side = d.cross(V(up))
    if side.length < .05:
        side = d.cross(V((1, 0, 0)))
    side.normalize()
    top = side.cross(d)
    w, h = wide / 2, high / 2
    c = min(c, w * .6, h * .6)
    ring = [(-w + c, -h), (w - c, -h), (w, -h + c), (w, h - c), (w - c, h), (-w + c, h), (-w, h - c), (-w, -h + c)]
    if not c:
        ring = [(-w, -h), (w, -h), (w, h), (-w, h)]
    return solid(surface, [a + side * x + top * y for x, y in ring], b - a, caps=caps)


def cuboid(surface, low, high, c=.012):
    """An upright block between two corners, its upright edges taken off."""
    (x0, y0, z0), (x1, y1, z1) = low, high
    c = min(c, (x1 - x0) * .3, (y1 - y0) * .3)
    ring = [(x0 + c, y0), (x1 - c, y0), (x1, y0 + c), (x1, y1 - c), (x1 - c, y1), (x0 + c, y1), (x0, y1 - c), (x0, y0 + c)]
    return solid(surface, [(x, y, z0) for x, y in ring], (0, 0, z1 - z0))


def quad_box(surface, low, high, leave=""):
    """A plain box; leave: sides left out, of "wesnbt"."""
    (x0, y0, z0), (x1, y1, z1) = low, high
    p = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    sides = {"w": ((0, 1, 3, 2), (-1, 0, 0)), "e": ((4, 6, 7, 5), (1, 0, 0)), "s": ((0, 4, 5, 1), (0, -1, 0)),
             "n": ((2, 3, 7, 6), (0, 1, 0)), "b": ((0, 2, 6, 4), (0, 0, -1)), "t": ((1, 5, 7, 3), (0, 0, 1))}
    kept = [v for k, v in sides.items() if k not in leave]
    return mesh(surface, p, [f for f, _ in kept], [V(w) for _, w in kept])


def mass(points, last=3):
    _masses.append((last, [V(p) for p in points]))


def mass_box(low, high, last=3, leave=""):
    (x0, y0, z0), (x1, y1, z1) = low, high
    sides = {"s": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
             "n": [(x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)],
             "w": [(x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)],
             "e": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
             "t": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
             "b": [(x0, y1, z0), (x1, y1, z0), (x1, y0, z0), (x0, y0, z0)]}
    for k, v in sides.items():
        if k not in leave:
            mass(v, last)


def _finish(reach=.12):
    """Sets how the game files of this model are made: nothing is thrown out for being indoors, and the further
    levels are the noted faces."""
    from parts import auto_far
    made = list(_masses)

    def draw(d):
        for last, points in made:
            if d.level <= last:
                d.face(*points, reach=reach, deep=reach * 2 + .2)

    auto_far.levels = lambda *m: {level: (draw, 0, 1, 0) for level in (1, 2, 3)}
    auto_far.near = lambda area, node, low, high, size: .003 if max(high - low) < .2 else .005


# ------------------------------------------------------------------------------------------------ a wall's own places

class Wall:
    """The face of a wall: origin at the middle of its foot, out to where it looks."""

    def __init__(self, side, half_across, long, middle=(0, 0)):
        self.side = side
        self.n = V({"S": (0, -1, 0), "E": (1, 0, 0), "N": (0, 1, 0), "W": (-1, 0, 0)}[side])
        self.u = V((0, 0, 1)).cross(self.n)
        self.o = V((middle[0], middle[1], 0)) + self.n * half_across
        self.long = long

    def p(self, u, v, d=0.0):
        return self.o + self.u * u + V((0, 0, v)) + self.n * d

    def flat(self, surface, outline, d, fine=False, grain=None, inward=False):
        return face(surface, [self.p(u, v, d) for u, v in outline], -self.n if inward else self.n, fine, grain)

    def rect(self, surface, u0, u1, v0, v1, d, fine=False, grain=None, inward=False):
        return self.flat(surface, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], d, fine, grain, inward)

    def stone(self, surface, outline, d, c=.02, back=None, grain=None):
        """A dressed face with this outline (convex, against the clock), its front at d, the edges falling by c. With
        `back` also its sides down to that depth."""
        line = [V((u, v, 0)) for u, v in outline]
        middle = sum(line, V((0, 0, 0))) / len(line)
        inner = []
        for i, q in enumerate(line):
            a, b = (q - line[i - 1]).normalized(), (line[(i + 1) % len(line)] - q).normalized()
            na, nb = V((-a.y, a.x, 0)), V((-b.y, b.x, 0))
            inner.append(q + (na + nb) * (c / max(.35, 1 + na.dot(nb))))
        n = len(line)
        low = d - c * .8
        points = [self.p(q.x, q.y, d) for q in inner] + [self.p(q.x, q.y, low) for q in line]
        faces = [list(range(n))] + [[n + i, n + (i + 1) % n, (i + 1) % n, i] for i in range(n)]
        ways = [self.n]
        for i in range(n):
            mid = (line[i] + line[(i + 1) % n]) / 2 - middle
            ways.append(self.u * mid.x + V((0, 0, mid.y)) + self.n * .2)
        if back is not None:
            points += [self.p(q.x, q.y, back) for q in line]
            for i in range(n):
                faces.append([2 * n + i, 2 * n + (i + 1) % n, n + (i + 1) % n, n + i])
                ways.append(ways[1 + i])
        return mesh(surface, points, faces, ways, grain=grain)

    def block(self, surface, u0, u1, v0, v1, d, c=.02, back=None, grain=None):
        return self.stone(surface, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], d, c, back, grain)

    def timber(self, surface, a, b, wide, d=.025, back=-.06, c=.014):
        """A beam in the face from a to b [(u, v)], standing proud."""
        a, b = V((a[0], a[1], 0)), V((b[0], b[1], 0))
        t = (b - a).normalized()
        s = V((-t.y, t.x, 0)) * (wide / 2)
        line = [a - s, b - s, b + s, a + s]
        self.stone(surface, [(q.x, q.y) for q in line], d + kit.dice().uniform(-.002, .002), c, back, grain=None)

    def ribbon(self, surface, path, wide, d, back=-.04):
        """A curved brace along [(u, v)]."""
        left, right = [], []
        for i, q in enumerate(path):
            t = (V(path[min(i + 1, len(path) - 1)]) - V(path[max(i - 1, 0)])).normalized()
            left.append((q[0] - t.y * wide / 2, q[1] + t.x * wide / 2))
            right.append((q[0] + t.y * wide / 2, q[1] - t.x * wide / 2))
        points, faces, ways = [], [], []
        for i in range(len(path) - 1):
            k = len(points)
            ring = [right[i], right[i + 1], left[i + 1], left[i]]
            points += [self.p(u, v, d) for u, v in ring] + [self.p(u, v, back) for u, v in ring]
            t = V((path[i + 1][0] - path[i][0], path[i + 1][1] - path[i][1], 0)).normalized()
            side = self.u * -t.y + V((0, 0, t.x))
            faces += [[k, k + 1, k + 2, k + 3], [k + 4, k + 5, k + 1, k], [k + 3, k + 2, k + 6, k + 7]]
            ways += [self.n, -side, side]
        mesh(surface, points, faces, ways)

    def disc(self, surface, u, v, r, d, sides=16, back=None, teeth=0):
        if teeth:
            line = []
            for i in range(teeth):
                for f, q in ((-.3, .8), (-.18, 1.0), (.18, 1.0), (.3, .8)):
                    a = 2 * pi * (i + f) / teeth
                    line.append((u + q * r * math.cos(a), v + q * r * math.sin(a)))
        else:
            line = [(u + r * math.cos(2 * pi * i / sides), v + r * math.sin(2 * pi * i / sides)) for i in range(sides)]
        self.flat(surface, line, d)
        back = d - .03 if back is None else back
        for (a0, a1), (b0, b1) in zip(line, line[1:] + line[:1]):
            face(surface, [self.p(a0, a1, back), self.p(b0, b1, back), self.p(b0, b1, d), self.p(a0, a1, d)],
                 self.u * ((a0 + b0) / 2 - u) + V((0, 0, (a1 + b1) / 2 - v)))


def clip(line, a, b, c):
    """What of an outline has a u + b v <= c."""
    out = []
    for i, q in enumerate(line):
        p = line[i - 1]
        dp, dq = a * p[0] + b * p[1] - c, a * q[0] + b * q[1] - c
        if (dp <= 0) != (dq <= 0):
            t = dp / (dp - dq)
            out.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
        if dq <= 0:
            out.append(q)
    return out


def _area(line):
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(line, line[1:] + line[:1]))) / 2


def pointed_line(wide, spring, rise, steps=6):
    """The line of a pointed arch over `wide` from height `spring` to spring + rise, from the right to the left."""
    half = wide / 2
    cx = (rise * rise - half * half) / (2 * half)          # the middle of the right side lies left of the middle
    r = half + cx
    top = math.atan2(rise, cx)
    right = [(-cx + r * math.cos(top * i / steps), spring + r * math.sin(top * i / steps)) for i in range(steps + 1)]
    return right + [(-u, v) for u, v in reversed(right[:-1])]


def arch_stones(w, surface, u, wide, spring, rise, band, d, back, stones=5, c=.012):
    inner = pointed_line(wide, spring, rise, stones)
    outer = pointed_line(wide + 2 * band, spring, rise + band * 1.15, stones)
    for i in range(len(inner) - 1):
        w.stone(surface, [(u + inner[i][0], inner[i][1]), (u + outer[i][0], outer[i][1]),
                          (u + outer[i + 1][0], outer[i + 1][1]), (u + inner[i + 1][0], inner[i + 1][1])], d, c, back)


def courses_of_stones(w, surface, spans, v0, v1, d, high=.34, long=(.45, .95), c=.022, under=(), seed=0):
    """Courses of dressed stones over the runs [(u0, u1)], cut to the half planes `under`."""
    rows = max(1, round((v1 - v0) / high))
    h = (v1 - v0) / rows
    dice = random.Random(seed)
    for r in range(rows):
        a, b = v0 + r * h, v0 + (r + 1) * h
        for u0, u1 in spans:
            u = u0
            while u < u1 - 1e-6:
                wide = dice.uniform(*long)
                if u1 - u - wide < long[0] * .7:
                    wide = u1 - u
                line = [(u, a), (u + wide, a), (u + wide, b), (u, b)]
                for plane in under:
                    line = clip(line, *plane)
                if len(line) > 2 and _area(line) > .012:
                    w.stone(surface, line, d - dice.uniform(0, .012), c)
                u += wide


# ------------------------------------------------------------------------------------------------ roofs

class Slope:
    """One side of a pitched roof: t along the ridge, s up the slope from the eave, h out of it."""

    def __init__(self, axis, side, half_across, eave_z, pitch, middle=(0, 0)):
        self.axis, self.side = axis, side
        self.across, self.eave = half_across, eave_z
        self.cos, self.sin = math.cos(pitch), math.sin(pitch)
        self.long = half_across / self.cos
        self.middle = V((middle[0], middle[1], 0))

    def p(self, t, s, h=0.0):
        a = self.side * (self.across - s * self.cos + h * self.sin)
        z = self.eave + s * self.sin + h * self.cos
        return self.middle + (V((t, a, z)) if self.axis == "x" else V((a, t, z)))

    @property
    def normal(self):
        a = self.side * self.sin
        return V((0, a, self.cos)) if self.axis == "x" else V((a, 0, self.cos))

    @property
    def up(self):
        a = -self.side * self.cos
        return V((0, a, self.sin)) if self.axis == "x" else V((a, 0, self.sin))

    @property
    def along(self):
        return V((1, 0, 0)) if self.axis == "x" else V((0, 1, 0))


COVERS = {  # surface, width of one, height of a course that shows, thickness, ragged end, pointed end
    "tile": ("tile_clay", .27, .27, .05, .006, .06),
    "slate": ("slate", .36, .30, .032, .025, 0.0),
    "shingle": ("oak_dark", .24, .27, .045, .04, 0.0),
    "thatch": ("thatch", .55, .42, .14, .07, 0.0),
}


def cover(slope, kind, t0, t1, seed, clip_t=None):
    """The tiles, slates, shingles or straw of one slope. clip_t(s) -> (least t, most t), for a slope that narrows."""
    surface, wide, high, thick, ragged, point = COVERS[kind]
    d = random.Random(seed)
    long = slope.long
    n = max(1, round(long / high))
    e = long / n
    n0 = slope.normal
    for c in range(n):
        lo0, hi = c * e - (.03 if c == 0 else .01), min(long + .02, (c + 1) * e + .07)
        a_end, b_end = (t0, t1) if clip_t is None else clip_t(min(long, c * e + e * .5))
        if b_end - a_end < .05:
            continue
        cuts = [a_end]
        first = wide * (.5 if c % 2 else 1.0)
        x = a_end + first
        while x < b_end - wide * .4:
            cuts.append(x)
            x += wide * (d.uniform(.75, 1.3) if kind in ("shingle", "thatch", "slate") else 1.0)
        cuts.append(b_end)
        for a, b in zip(cuts, cuts[1:]):
            lo = lo0 + d.uniform(-ragged, ragged * .4) * (c > 0)
            th = thick * d.uniform(.85, 1.15)
            g = .004
            a_, b_ = a + g, b - g
            if point:
                line = [(a_, lo + point), ((a + b) / 2, lo), (b_, lo + point), (b_, hi), (a_, hi)]
                butt = [(0, 1), (1, 2)]
                side = (2, 3)
            else:
                line = [(a_, lo), (b_, lo), (b_, hi), (a_, hi)]
                butt = [(0, 1)]
                side = (1, 2)
            height = lambda s: .012 + (th - .012) * min(1, max(0, (hi - s) / (hi - lo)))
            m = len(line)
            points = [slope.p(t, s, height(s)) for t, s in line] + [slope.p(t, s, .004) for t, s in line]
            faces, ways = [list(range(m))], [n0]
            for i, j in butt:
                faces.append([i, j, j + m, i + m])
                ways.append(-slope.up)
            i, j = side
            faces.append([i, j, j + m, i + m])
            ways.append(slope.along)
            mesh(surface, points, faces, ways, grain=None)


def under_side(slope, surface, t0, t1, s1=None):
    """Boards under the covering: what is seen from below and from inside."""
    s1 = slope.long if s1 is None else s1
    n = max(1, round((s1 + .02) / .3))
    w = (s1 + .02) / n
    for i in range(n):
        a, b = -.02 + i * w, -.02 + (i + 1) * w
        ring = [(a, -.005), (a + .018, -.028), (b - .018, -.028), (b, -.005)]
        points = [slope.p(t, s, h) for t in (t0, t1) for s, h in ring]
        mesh(surface, points, [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6]], -slope.normal)
    for t, way in ((t0, -1), (t1, 1)):
        face(surface, [slope.p(t, -.02, -.028), slope.p(t, s1, -.028), slope.p(t, s1, .004), slope.p(t, -.02, .004)], slope.along * way)
    face(surface, [slope.p(t0, -.02, -.028), slope.p(t1, -.02, -.028), slope.p(t1, -.02, .004), slope.p(t0, -.02, .004)], -slope.up)
    face(surface, [slope.p(t0, -.02, .002), slope.p(t1, -.02, .002), slope.p(t1, s1, .002), slope.p(t0, s1, .002)], slope.normal)


def ridge_line(kind, axis, t0, t1, z, middle=(0, 0)):
    surface = {"tile": "tile_clay", "slate": "slate", "shingle": "oak_dark", "thatch": "thatch"}[kind]
    big = 1.7 if kind == "thatch" else 1.0
    n = max(1, round((t1 - t0) / .42))
    w = (t1 - t0) / n

    def p(t, a, h):
        return V((middle[0], middle[1], 0)) + (V((t, a, z + h)) if axis == "x" else V((a, t, z + h)))
    for i in range(n):
        a, b = t0 + i * w, t0 + (i + 1) * w
        rings = []
        for t, r in ((a, .125 * big), (b + .03, .148 * big)):
            rings.append([p(t, -r * math.cos(q), r * math.sin(q) - .02) for q in (math.radians(-20 + 44 * k) for k in range(6))])
        points = rings[0] + rings[1]
        faces = [[k, k + 1, k + 7, k + 6] for k in range(5)] + [list(range(6, 12))]
        along = V((1, 0, 0)) if axis == "x" else V((0, 1, 0))
        ways = [sum((points[j] for j in f), V((0, 0, 0))) / 4 - p((a + b) / 2, 0, -.05) for f in faces[:-1]] + [along]
        mesh(surface, points, faces, ways)
        if kind == "tile":      # a little crest on every tile
            x = b - .04
            solid(surface, [p(x, -.035, .12), p(x, .035, .12), p(x, .055, .165), p(x, 0, .225), p(x, -.055, .165)],
                  (p(x + .03, 0, 0) - p(x, 0, 0)))
    face(surface, [p(t0, -.117, -.063), p(t0, -.114, .06), p(t0, 0, .105), p(t0, .114, .06), p(t0, .117, -.063)],
         -(p(1, 0, 0) - p(0, 0, 0)))


def finial(place, high=.55):
    """An iron spike with a ball at the end of a ridge."""
    x, y, z = place
    lathe("iron_forged", [(.045, 0), (.02, .06), (.018, high * .55), (.065, high * .66), (.02, high * .75), (.012, high * .9), (0, high)], (x, y, z), sides=6)
    kit.parts[-1][0]["coarse"] = True


# ------------------------------------------------------------------------------------------------ pieces of a house

def shutters(w, u_half, v0, v1, seed):
    """Two open shutters flat against the wall beside an opening."""
    wide = u_half * .96
    for s in (-1, 1):
        a, b = sorted((s * (u_half + .17), s * (u_half + .17 + wide)))
        n = 3
        for i in range(n):
            x0, x1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
            w.block("oak", x0, x1, v0 + .02, v1 - .02, .075, .012, .03, grain=None)
        for v in (v0 + .16, v1 - .16):
            w.block("iron_forged", a + (0 if s > 0 else .08), b - (.08 if s > 0 else 0), v - .02, v + .02, .087, .004, .07)
        w.disc("iron_forged", a + .09 if s < 0 else b - .09, (v0 + v1) / 2, .035, .092, 8, .075)


def window_frame(w, u_half, v0, v1, d=.03):
    """The oak frame in the reveal of a window: jambs, head, sill board and a mullion at the back."""
    for s in (-1, 1):
        u = s * (u_half + .055)
        bar("oak_dark", w.p(u, v0 - .02, -WALL / 2 + d / 2), w.p(u, v1 + .02, -WALL / 2 + d / 2), .11, WALL + d, up=w.n)
    bar("oak_dark", w.p(-u_half - .11, v1 + .06, -WALL / 2 + .02), w.p(u_half + .11, v1 + .06, -WALL / 2 + .02), WALL + .04, .12)
    bar("oak", w.p(-u_half - .15, v0 - .05, -WALL / 2 + .05), w.p(u_half + .15, v0 - .05, -WALL / 2 + .05), WALL + .1, .1)
    # leading: thin iron bars set back, the light still goes through
    for u in (-u_half / 3, u_half / 3):
        bar("iron_forged", w.p(u, v0, -.25), w.p(u, v1, -.25), .022, .022, 0, caps=(False, False), up=w.n)
    bar("iron_forged", w.p(-u_half, (v0 + v1) / 2, -.25), w.p(u_half, (v0 + v1) / 2, -.25), .022, .022, 0, caps=(False, False))


def door_frame(w, high=2.3):
    for s in (-1, 1):
        u = s * .89
        bar("oak_dark", w.p(u, 0, -WALL / 2 + .03), w.p(u, high + .02, -WALL / 2 + .03), .18, WALL + .06, .03, up=w.n)
        # a knee under the lintel
        w.stone("oak_dark", [(s * .8, high - .34), (s * .8, high), (s * .5, high)] if s > 0 else
                [(s * .8, high - .34), (s * .5, high), (s * .8, high)], .0, .014, -.14)
    bar("oak_dark", w.p(-1.06, high + .11, -WALL / 2 + .05), w.p(1.06, high + .11, -WALL / 2 + .05), WALL + .1, .22, .03)
    w.block("stone_cut", -.8, .8, -.14, .045, .03, .02, -WALL - .02)


def door_leaf(w, sign):
    """The door itself, swung in and lying against the inner wall."""
    d0 = -WALL - .045
    a, b = sorted((sign * .99, sign * 2.29))
    for i in range(5):
        x0, x1 = a + (b - a) * i / 5, a + (b - a) * (i + 1) / 5
        w.stone("oak", [(x0, .05), (x0, 2.24), (x1, 2.24), (x1, .05)][::-1], d0 - .0, .0, None) if False else None
        face("oak", [w.p(x0 + .006, .05, d0 - .04), w.p(x1 - .006, .05, d0 - .04), w.p(x1 - .006, 2.24, d0 - .04), w.p(x0 + .006, 2.24, d0 - .04)], -w.n)
    face("oak_dark", [w.p(a, .05, d0 - .02), w.p(b, .05, d0 - .02), w.p(b, 2.24, d0 - .02), w.p(a, 2.24, d0 - .02)], -w.n)
    for v in (.4, 1.9):
        bar("iron_forged", w.p(a, v, d0 - .045), w.p(b - .2 if sign > 0 else b, v, d0 - .045), .012, .09, .004)


def hood(w, roof, high=2.3, out=.55):
    """A little pointed roof over the door, on two brackets."""
    foot, top, half = high + .28, high + .92, 1.2
    surface = COVERS[roof][0]
    for s in (-1, 1):
        a, b = w.p(s * half, foot, 0), w.p(0, top, 0)
        ring = [a, b, b + w.n * out, a + w.n * out]
        up = (b - a).cross(w.n).normalized()
        if up.z < 0:
            up = -up
        face("oak_dark", ring, -up)
        # boards or tiles in three rows
        for i in range(3):
            lo, hi = i / 3, min(1.0, (i + 1) / 3 + .06)
            for k in range(3):
                d0, d1 = out * k / 3 + .004, out * (k + 1) / 3 - .004
                q = [a.lerp(b, lo) + w.n * d0 + up * .075, a.lerp(b, lo) + w.n * d1 + up * .075,
                     a.lerp(b, hi) + w.n * d1 + up * .035, a.lerp(b, hi) + w.n * d0 + up * .035]
                face(surface, q, up)
                face(surface, [q[0] - up * .06, q[1] - up * .06, q[1], q[0]], a - b)
        bar("oak_dark", a + w.n * (out - .04), b + w.n * (out - .04), .09, .13, up=up)
        # bracket
        u = s * 1.0
        bar("oak_dark", w.p(u, high - .05, .01), w.p(u, foot + .12, out - .1), .09, .1)
        bar("oak_dark", w.p(u, foot + .12, -.02), w.p(u, foot + .12, out - .02), .09, .11)
        mass([ring[0] + up * .06, ring[3] + up * .06, ring[2] + up * .06, ring[1] + up * .06] if s > 0 else
             [ring[1] + up * .06, ring[2] + up * .06, ring[3] + up * .06, ring[0] + up * .06], 2)
    bar("oak_dark", w.p(0, top - .5, out - .05), w.p(0, top + .12, out - .05), .09, .09)
    w.disc("oak", 0, foot + .2, .17, out - .02, teeth=8, back=out - .09)


def sign(w, u, seed):
    """A hanging shop sign on a forged arm, above head height."""
    a = w.p(u, 3.02, .0)
    bar("iron_forged", a, a + w.n * .85, .035, .035, .006)
    bar("iron_forged", w.p(u, 2.55, .0), a + w.n * .55, .022, .022, 0)
    for q in (.3, .75):
        bar("iron_forged", w.p(u, 3.02, q), w.p(u, 2.86, q), .012, .012, 0)
    ring = [(q, 2.86 - v) for q, v in ((.22, 0), (.83, 0), (.83, .36), (.525, .52), (.22, .36))]
    solid("oak", [w.p(u - .02, v, q) for q, v in ring], w.u * .04)
    centre = w.p(u, 2.62, .525)
    for s in (-1, 1):
        line = []
        for i in range(10):
            for f, r in ((-.3, .8), (-.15, 1), (.15, 1), (.3, .8)):
                t = 2 * pi * (i + f) / 10
                line.append(centre + w.u * s * .026 + w.n * (r * .14 * math.cos(t)) + V((0, 0, r * .14 * math.sin(t))))
        face("iron_forged", line, w.u * s)


# ------------------------------------------------------------------------------------------------ the four kinds of wall

def _spans(half, gap):
    """The runs of a wall below and above its opening: [(u0, u1, v0, v1)] for a wall from 0 to H (given later)."""
    g, v0, v1 = gap
    return g, v0, v1


def panels(w, surface, half, high, gap, d, fine, inward=False, low=0.0):
    """A flat face of the wall with the opening left out."""
    g, v0, v1 = gap
    w.rect(surface, -half, -g, low, high, d, fine, inward=inward)
    w.rect(surface, g, half, low, high, d, fine, inward=inward)
    w.rect(surface, -g, g, v1, high, d, fine, inward=inward)
    if v0 > low:
        w.rect(surface, -g, g, low, v0, d, fine, inward=inward)


def plinth(w, half, gap, door, top=.45, d=.055, seed=1):
    spans = [(-half - d, -.98), (.98, half + d)] if door else [(-half - d, half + d)]
    dice = random.Random(seed)
    for u0, u1 in spans:
        u = u0
        while u < u1 - 1e-6:
            wide = dice.uniform(.6, 1.1)
            if u1 - u - wide < .45:
                wide = u1 - u
            w.block("stone_cut", u, u + wide, FOOT, top, d - dice.uniform(0, .015), .035)
            u += wide
        # its top, a narrow ledge
        face("stone_cut", [w.p(u0, top, d - .03), w.p(u1, top, d - .03), w.p(u1, top, -.03), w.p(u0, top, -.03)], (0, 0, 1))


def timber_wall(w, house, gap, door):
    half, high = w.long / 2, house["high"]
    g, v0, v1 = gap
    dice = random.Random(house["seed"] * 7 + ord(w.side))
    panels(w, "lime", half - .02, high, gap, -.025, True)
    plinth(w, half, gap, door, seed=house["seed"] + ord(w.side))
    # sill and plate
    for u0, u1 in ([(-half, -.95), (.95, half)] if door else [(-half, half)]):
        w.timber("oak_dark", (u0, .53), (u1, .53), .18, .045)
    w.timber("oak_dark", (-half, high - .09), (half, high - .09), .2, .04)
    jamb = g + .08 if not door else .9
    posts = [-jamb, jamb]
    n = max(1, round((half - .2 - jamb) / 1.25))
    for k in range(1, n):
        posts += [-(jamb + (half - .11 - jamb) * k / n), jamb + (half - .11 - jamb) * k / n]
    for u in posts:
        if not (door and abs(u) == jamb):
            w.timber("oak_dark", (u, .62), (u, high - .19), .15, .03)
    head = v1 + (.34 if door else .2)
    for s in (-1, 1):
        a, b = sorted((s * (jamb + .07), s * (half - .11)))
        w.timber("oak_dark", (a, head), (b, head), .14, .022)
        if not door:
            w.timber("oak_dark", (a, v0 - .05), (b, v0 - .05), .14, .022)
    if not door:
        w.timber("oak_dark", (0, .62), (0, v0 - .12), .13, .02)
        for s in (-1, 1):
            w.ribbon("oak_dark", [(s * jamb * .98, .62), (s * jamb * .8, v0 - .3), (s * .08, v0 - .14)], .09, .014)
    w.timber("oak_dark", (0 if door else 0, head + .08), (0, high - .19), .13, .02)
    w.ribbon("oak_dark", [(-jamb, head + .07), (-jamb * .55, high - .42), (-.05, high - .26)], .09, .014)
    w.ribbon("oak_dark", [(jamb, head + .07), (jamb * .55, high - .42), (.05, high - .26)], .09, .014)
    # the outer bays are braced with pointed arches of curved timber
    edge = half - .11
    inner = max([abs(u) for u in posts if abs(u) < edge - .2], default=jamb)
    for s in (-1, 1):
        mode = house["braces"]
        foot_u, top_u = s * edge, s * inner
        if mode == 0:
            w.ribbon("oak_dark", [(foot_u, .62), (s * (edge - .1), head * .6), (s * (inner + .35), head - .28), (top_u, head - .07)], .11, .016)
            w.ribbon("oak_dark", [(foot_u, high - .19), (s * (edge - .16), head + .42), (top_u, head + .07)], .09, .016)
        elif mode == 1:
            mid = (foot_u + top_u) / 2
            w.timber("oak_dark", (foot_u, .62), (top_u, head - .07), .11, .018)
            w.timber("oak_dark", (top_u, .62), (foot_u, head - .07), .11, .012)
            w.ribbon("oak_dark", [(top_u, head + .07), (mid, high - .32), (foot_u, high - .19)], .08, .016)
        else:
            w.ribbon("oak_dark", [(top_u, .62), (s * (inner + .12), head * .62), (foot_u, head - .2)], .11, .016)
            w.timber("oak_dark", (foot_u, head + .07), (top_u, high - .19), .1, .018)
    # pegs where the joints are
    for u in posts + [-half + .11, half - .11]:
        for v in (.53, high - .09):
            if not (door and v < 1 and abs(u) < 1):
                w.disc("oak", u, v, .028, .052, 5, .03)
    if door:
        door_frame(w)
    else:
        window_frame(w, g, v0, v1)
        shutters(w, g, v0, v1, house["seed"])


def stone_wall(w, house, gap, door):
    half, high = w.long / 2, house["high"]
    g, v0, v1 = gap
    seed = house["seed"] * 11 + ord(w.side)
    plinth(w, half, gap, door, seed=seed)
    side = g if not door else .8
    around = side + .2
    courses_of_stones(w, "stone_cut", [(-half, -around), (around, half)], .45, v1 + .22, 0, seed=seed)
    courses_of_stones(w, "stone_cut", [(-half, half)], v1 + .22, high - .16, 0, seed=seed + 1)
    if not door:
        courses_of_stones(w, "stone_cut", [(-around, around)], .45, v0 - .12, 0, seed=seed + 2)
    # string course under the eaves
    k = max(1, round(w.long / 1.3))
    for i in range(k):
        w.block("lime", -half - .04 + (w.long + .08) * i / k, -half - .04 + (w.long + .08) * (i + 1) / k, high - .16, high + .06, .05, .025, -.05)
    # quoins
    n = max(1, round((high - .61) / .34))
    for i in range(n):
        a, b = .45 + (high - .61) * i / n, .45 + (high - .61) * (i + 1) / n
        for s in (-1, 1):
            u0, u1 = sorted((s * (half + .035), s * (half - (.52 if i % 2 else .3))))
            w.block("lime", u0, u1, a + .004, b - .004, .035, .022, -.03)
    # dressed jambs, long and short by turns, deep into the wall
    low = 0 if door else v0
    m = max(2, round((v1 - low) / .36))
    for i in range(m):
        a, b = low + (v1 - low) * i / m, low + (v1 - low) * (i + 1) / m
        for s in (-1, 1):
            u0, u1 = sorted((s * side, s * (side + (.34 if i % 2 else .22))))
            w.block("lime", u0, u1, a + .004, b - .004, .04, .022, -.06)
            face("lime", [w.p(s * side, a, -WALL), w.p(s * side, b, -WALL), w.p(s * side, b, .02), w.p(s * side, a, .02)], w.u * -s)
    w.block("lime", -side - .26, side + .26, v1, v1 + .22, .06, .03, -.08)
    face("lime", [w.p(-side, v1, -WALL), w.p(side, v1, -WALL), w.p(side, v1, .02), w.p(-side, v1, .02)], (0, 0, -1))
    rise = .5 if not door else .72
    foot = v1 + .22
    if foot + rise + .2 < high - .14:
        arch_stones(w, "lime", 0, side * 2 + .1, foot, rise, .17, .05, -.04, 5)
        if door:
            w.disc("lime", 0, foot + rise * .42, .19, .055, teeth=10, back=-.01)
        else:
            w.disc("iron_forged", 0, foot + rise * .4, .1, .035, teeth=8, back=-.01)
    if door:
        w.block("stone_cut", -.82, .82, -.14, .045, .06, .025, -WALL - .02)
    else:
        w.block("lime", -g - .22, g + .22, v0 - .14, v0, .12, .03, -.05)
        face("lime", [w.p(-g, v0, -WALL), w.p(g, v0, -WALL), w.p(g, v0, .02), w.p(-g, v0, .02)], (0, 0, 1))
        shutters(w, g + .1, v0, v1, house["seed"])
        for u in (-g / 3, g / 3):
            bar("iron_forged", w.p(u, v0, -.2), w.p(u, v1, -.2), .025, .025, 0, caps=(False, False), up=w.n)
        bar("iron_forged", w.p(-g, (v0 + v1) / 2, -.2), w.p(g, (v0 + v1) / 2, -.2), .025, .025, 0, caps=(False, False))


def brick_wall(w, house, gap, door):
    half, high = w.long / 2, house["high"]
    g, v0, v1 = gap
    seed = house["seed"] * 13 + ord(w.side)
    plinth(w, half, gap, door, seed=seed)
    panels(w, "brick_laid", half, high, (gap[0], gap[1], gap[2]), -.015, True, low=.45)
    if door:        # beside the door the brick goes down to the ground
        for s in (-1, 1):
            a, b = sorted((s * .8, s * .98))
            w.rect("brick_laid", a, b, 0, .45, -.015, True)
    side = g if not door else .8
    n = max(1, round((high - .61) / .27))
    for i in range(n):
        a, b = .45 + (high - .61) * i / n, .45 + (high - .61) * (i + 1) / n
        for s in (-1, 1):
            u0, u1 = sorted((s * (half + .035), s * (half - (.46 if i % 2 else .28))))
            w.block("stone_cut", u0, u1, a + .004, b - .004, .035, .022, -.03)
    k = max(1, round(w.long / 1.2))
    for i in range(k):
        x0, x1 = -half - .04 + (w.long + .08) * i / k, -half - .04 + (w.long + .08) * (i + 1) / k
        w.block("stone_cut", x0, x1, high - .16, high + .06, .06, .025, -.05)
    # a string course level with the window heads
    for u0, u1 in ((-half + .46, -side - .24), (side + .24, half - .46)):
        k = max(1, round((u1 - u0) / 1.0))
        for i in range(k):
            w.block("stone_cut", u0 + (u1 - u0) * i / k, u0 + (u1 - u0) * (i + 1) / k, v1 - .02, v1 + .11, .045, .02, -.03)
        # pilaster and iron anchors on long walls
        if u1 - u0 > 1.6:
            u = (u0 + u1) / 2
            for q in (-1, 1):
                x = u + q * (u1 - u0) / 4
                for ang in (.7, -.7):
                    w.timber("iron_forged", (x - .13 * math.cos(ang), 2.55 - .13 * math.sin(ang)), (x + .13 * math.cos(ang), 2.55 + .13 * math.sin(ang)), .035, .02, -.02, .005)
        # a blind pointed arch in the brick
        if u1 - u0 > 1.0:
            wide = min(1.5, u1 - u0 - .35)
            u = (u0 + u1) / 2
            arch_stones(w, "stone_cut", u, wide, v0 + .25, .55, .11, .035, -.02, 4)
            for s in (-1, 1):
                w.block("stone_cut", u + s * wide / 2 + (0 if s > 0 else -.11), u + s * wide / 2 + (.11 if s > 0 else 0), .62, v0 + .25, .035, .012, -.02)
            w.block("stone_cut", u - wide / 2 - .11, u + wide / 2 + .11, .5, .62, .06, .02, -.02)
    low = 0 if door else v0
    m = max(2, round((v1 - low) / .36))
    for i in range(m):
        a, b = low + (v1 - low) * i / m, low + (v1 - low) * (i + 1) / m
        for s in (-1, 1):
            u0, u1 = sorted((s * side, s * (side + (.3 if i % 2 else .2))))
            w.block("stone_cut", u0, u1, a + .004, b - .004, .035, .022, -.05)
            face("stone_cut", [w.p(s * side, a, -WALL), w.p(s * side, b, -WALL), w.p(s * side, b, .02), w.p(s * side, a, .02)], w.u * -s)
    w.block("stone_cut", -side - .24, side + .24, v1, v1 + .2, .06, .03, -.08)
    face("stone_cut", [w.p(-side, v1, -WALL), w.p(side, v1, -WALL), w.p(side, v1, .02), w.p(-side, v1, .02)], (0, 0, -1))
    if v1 + .2 + .7 < high - .14:
        arch_stones(w, "stone_cut", 0, side * 2 + .1, v1 + .2, .56, .15, .05, -.03, 5)
        w.disc("stone_cut", 0, v1 + .43, .16, .05, teeth=8, back=-.02)
    if door:
        w.block("stone_cut", -.82, .82, -.14, .045, .06, .025, -WALL - .02)
    else:
        w.block("stone_cut", -g - .2, g + .2, v0 - .13, v0, .11, .03, -.05)
        face("stone_cut", [w.p(-g, v0, -WALL), w.p(g, v0, -WALL), w.p(g, v0, .02), w.p(-g, v0, .02)], (0, 0, 1))
        shutters(w, g + .1, v0, v1, house["seed"])
        for u in (-g / 3, g / 3):
            bar("iron_forged", w.p(u, v0, -.2), w.p(u, v1, -.2), .025, .025, 0, caps=(False, False), up=w.n)
        bar("iron_forged", w.p(-g, (v0 + v1) / 2, -.2), w.p(g, (v0 + v1) / 2, -.2), .025, .025, 0, caps=(False, False))


def board_wall(w, house, gap, door):
    """Upright planks on a stone foot, in a heavy frame."""
    half, high = w.long / 2, house["high"]
    g, v0, v1 = gap
    plinth(w, half, gap, door, seed=house["seed"] + ord(w.side))
    jamb = g if not door else .98
    for a, b, lo, hi in ((-half, -jamb, .5, high - .1), (jamb, half, .5, high - .1),
                         (-jamb, jamb, (v1 + .2) if not door else v1 + .2, high - .1)) + (() if door else ((-g, g, .5, v0),)):
        n = max(1, round((b - a) / .24))
        for i in range(n):
            x0, x1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
            w.block("oak", x0, x1, lo, hi, -.008 - (i % 2) * .006, .014, grain=None)
    for u0, u1 in ([(-half, -.95), (.95, half)] if door else [(-half, half)]):
        w.timber("oak_dark", (u0, .53), (u1, .53), .18, .045)
    w.timber("oak_dark", (-half, high - .09), (half, high - .09), .2, .04)
    for s in (-1, 1):
        w.timber("oak_dark", (s * (jamb + .09), v1 + .27), (s * (half - .11), v1 + .27), .14, .03)
        u = s * (jamb + half - .11) / 2
        w.timber("oak_dark", (u, .62), (u, high - .19), .14, .035)
        w.ribbon("oak_dark", [(u, v1 - .45), (u - s * .14, v1), (u - s * .48, v1 + .2)], .09, .042)
        w.ribbon("oak_dark", [(u, v1 - .45), (u + s * .14, v1), (u + s * .48, v1 + .2)], .09, .042)
        w.timber("oak_dark", (s * (half - .11), .62), (s * (half - .11), high - .19), .14, .035)
        for v in (.53, v1 + .27, high - .09):
            w.disc("iron_forged", s * (half - .11), v, .03, .058, 6, .04)
    if door:
        door_frame(w)
    else:
        window_frame(w, g, v0, v1)
        shutters(w, g, v0, v1, house["seed"])


WALLS = {"timber": timber_wall, "stone": stone_wall, "brick": brick_wall, "board": board_wall}


# ------------------------------------------------------------------------------------------------ gables

def gable(w, house, half, high, z_top):
    """The triangle above an end wall. z_top: height of its point, under the boards of the roof."""
    style = house["gable"]
    rise = z_top - high
    slope = rise / half
    under = ((-slope, 1, z_top), (slope, 1, z_top))
    tri = [(-half, high), (half, high), (0, z_top)]
    inner = {"timber": "lime", "stone": "stone_cut", "brick": "brick_laid", "board": "oak"}[house["walls"]]
    w.flat(inner, tri, -.16, True, inward=True)
    top = lambda u: z_top - slope * abs(u)
    if style == "timber":
        w.flat("lime", tri, -.025, True)
        w.timber("oak_dark", (-half, high + .14), (half, high + .14), .18, .05)
        collar = high + rise * .5
        x = (z_top - collar) / slope
        w.timber("oak_dark", (-x, collar), (x, collar), .14, .032)
        w.timber("oak_dark", (0, high + .22), (0, z_top - .15), .14, .02)
        for s in (-1, 1):
            w.timber("oak_dark", (s * half, high + .06), (0, z_top - .06), .2, .045)
            u = s * half * .5
            w.timber("oak_dark", (u, high + .22), (u, top(u) - .1), .12, .022)
            w.ribbon("oak_dark", [(u, high + .24), (u - s * half * .06, high + rise * .34), (s * .07, collar - .09)], .11, .016)
            w.ribbon("oak_dark", [(s * half * .86, high + .23), (s * half * .68, high + rise * .22), (u + s * .06, top(u) - rise * .12)], .08, .014)
            w.ribbon("oak_dark", [(s * x * .86, collar + .07), (s * x * .5, collar + rise * .22), (s * .06, collar + rise * .27)], .08, .014)
    elif style == "boards":
        n = round(2 * half / .25)
        for i in range(n):
            a, b = -half + 2 * half * i / n, -half + 2 * half * (i + 1) / n
            line = [(a, high), (b, high), (b, z_top + 1), (a, z_top + 1)]
            for plane in under:
                line = clip(line, *plane)
            if len(line) > 2:
                w.stone("oak", line, .0 - (i % 2) * .016, .014, grain=None)
                # pointed foot of each board over the wall below
                face("oak", [w.p(a + .01, high, .012), w.p((a + b) / 2, high - .12, .012), w.p(b - .01, high, .012)], w.n)
        w.timber("oak_dark", (-half, high + .08), (half, high + .08), .16, .045)
    else:
        surface = "stone_cut" if style == "stone" else "brick_laid"
        if style == "stone":
            courses_of_stones(w, "stone_cut", [(-half, half)], high + .06, z_top, 0, .34, under=under, seed=house["seed"] * 3 + ord(w.side))
        else:
            w.flat("brick_laid", tri, -.015, True)
            w.block("stone_cut", -half * .62, half * .62, high + rise * .36, high + rise * .36 + .13, .04, .02, -.03)
        trim = "lime" if house["walls"] == "stone" else "stone_cut"
        for s in (-1, 1):
            k = 5
            for i in range(k):
                a, b = s * half * (1 - i / k), s * half * (1 - (i + 1) / k)
                line = [(a, top(a)), (b, top(b)), (b, top(b) - .22), (a, max(high, top(a) - .22))]
                if _area(line) < .01:
                    continue
                w.stone(trim, line[::-1] if s < 0 else line, .045, .022, -.03)
    # a pointed window with louvres in the point
    foot = high + rise * (.56 if style == "timber" else .5)
    wide, up = min(.7, half * .2), rise * .1
    if style == "timber":
        foot = high + rise * .12
        u = 0
        wide, up = .5, .35
        foot = high + .42
    line = pointed_line(wide, foot + up, wide * .62, 5)
    w.flat("oak_dark", [(-wide / 2, foot), (wide / 2, foot)] + line, .034)
    for i in range(4):
        v = foot + .08 + (up + .12) * i / 4
        bar("oak", w.p(-wide / 2 + .03, v, .05), w.p(wide / 2 - .03, v - .02, .05), .03, .07, 0, caps=(False, False), up=V((0, 0, 1)))
    trim = {"timber": "oak_dark", "boards": "oak_dark"}.get(style, "lime" if house["walls"] == "stone" else "stone_cut")
    arch_stones(w, trim, 0, wide, foot + up, wide * .62, .09, .07, .0, 4)
    for s in (-1, 1):
        w.block(trim, *sorted((s * wide / 2, s * (wide / 2 + .09))), foot, foot + up, .07, .012, .0)
    w.block(trim, -wide / 2 - .14, wide / 2 + .14, foot - .1, foot, .11, .02, .0)


# ------------------------------------------------------------------------------------------------ chimney, inside

def chimney(x, y, z0, z1, surface, along):
    wx, wy = (.72, .55) if along == "x" else (.55, .72)
    if surface == "brick_laid":
        quad_box("brick_laid", (x - wx / 2, y - wy / 2, z0), (x + wx / 2, y + wy / 2, z1), "bt")
    else:
        for side, half, long in (("S", wy / 2, wx), ("N", wy / 2, wx), ("E", wx / 2, wy), ("W", wx / 2, wy)):
            w = Wall(side, half, long, (x, y))
            n = round((z1 - z0) / .3)
            for i in range(n):
                a, b = z0 + (z1 - z0) * i / n, z0 + (z1 - z0) * (i + 1) / n
                cut = long * (.12 if i % 2 else -.12)
                w.block(surface, -long / 2, cut, a, b, .0, .018)
                w.block(surface, cut, long / 2, a, b, .0, .018)
    cap = "stone_cut"
    cuboid(cap, (x - wx / 2 - .07, y - wy / 2 - .07, z1), (x + wx / 2 + .07, y + wy / 2 + .07, z1 + .14), .03)
    cuboid(cap, (x - wx / 2 + .03, y - wy / 2 + .03, z1 + .14), (x + wx / 2 - .03, y + wy / 2 - .03, z1 + .22), .03)
    for s in (-1, 1):
        px, py = (x + s * .17, y) if along == "x" else (x, y + s * .17)
        lathe("iron_forged", [(.11, 0), (.085, .06), (.085, .28), (.115, .3), (.115, .34), (.07, .34)], (px, py, z1 + .22), sides=8)
        kit.parts[-1][0]["coarse"] = True
    mass_box((x - wx / 2, y - wy / 2, z0), (x + wx / 2, y + wy / 2, z1 + .22), 3, "b")


def inside(house, walls, hx, hy, high, door):
    """Floor, ceiling beams and plain things along the walls: nothing a body would walk through from knee to head."""
    d = random.Random(house["seed"] + 90)
    ix, iy = hx - WALL, hy - WALL
    n = round(2 * iy / .26)
    for i in range(n):
        a, b = -iy + 2 * iy * i / n, -iy + 2 * iy * (i + 1) / n
        cut = d.uniform(-ix * .6, ix * .6)
        for x0, x1 in ((-ix, cut), (cut, ix)):
            z = .032 + d.uniform(-.003, .003)
            face("oak", [(x0 + .004, a + .008, z), (x1 - .004, a + .008, z), (x1 - .004, b - .008, z), (x0 + .004, b - .008, z)], (0, 0, 1))
    face("oak_dark", [(-ix, -iy, .018), (ix, -iy, .018), (ix, iy, .018), (-ix, iy, .018)], (0, 0, 1), True)
    mass([(-ix, -iy, .03), (ix, -iy, .03), (ix, iy, .03), (-ix, iy, .03)], 2)
    # tie beams across the shorter way
    short_x = hx <= hy
    span, long = (ix, iy) if short_x else (iy, ix)
    k = max(2, round(2 * long / 2.0))
    for i in range(1, k):
        q = -long + 2 * long * i / k
        a = (-span - .1, q, high - .1) if short_x else (q, -span - .1, high - .1)
        b = (span + .1, q, high - .1) if short_x else (q, span + .1, high - .1)
        bar("oak_dark", a, b, .16, .2, .02, caps=(False, False))
    # things along the walls, on the sides that have no door
    others = [w for w in walls if w.side != door]
    for k, w in enumerate(others):
        half = w.long / 2 - WALL
        inner = lambda u, v, q: w.p(u, v, -WALL - q)        # q: out from the inner face into the room
        u0, u1 = .85, min(half - .25, 2.6)
        s = -1 if k % 2 else 1
        a, b = sorted((s * u0, s * u1))
        if u1 - u0 < .5:
            continue
        if k == 0:          # a low bed: frame, straw sack, pillow and blanket
            a, b = sorted((s * .7, s * min(half - .05, 2.6)))
            bar("oak_dark", inner(a, .14, .48), inner(b, .14, .48), .92, .14, .02)
            bar("lime", inner(a + .05, .27, .48), inner(b - .05, .27, .48), .82, .12, .05)
            pillow = b - .25 if s > 0 else a + .25
            bar("lime", inner(pillow - .18, .37, .48), inner(pillow + .18, .37, .48), .62, .1, .05)
            blanket = (a + .03, a + (b - a) * .62) if s > 0 else (b - (b - a) * .62, b - .03)
            bar("oak_dark", inner(blanket[0], .345, .48), inner(blanket[1], .345, .48), .87, .06, .025)
            for u in (a, b):
                bar("oak_dark", inner(u, 0, .48), inner(u, .5, .48), .92, .07, .02, up=w.u)
        elif k == 1:        # shelves with crocks
            for v in (1.25, 1.75):
                bar("oak", inner(a, v, .075), inner(b, v, .075), .15, .035, .006)
                u = a + .12
                while u < b - .1:
                    r = d.uniform(.045, .062)
                    lathe("stone_cut" if d.random() < .6 else "oak_dark", [(r * .7, 0), (r, r * .6), (r * .95, r * 1.6), (r * .55, r * 2.1), (r * .65, r * 2.4), (0, r * 2.4)], inner(u, v + .018, .075)[:], sides=8)
                    kit.parts[-1][0]["coarse"] = True
                    u += d.uniform(.17, .3)
            bar("oak", inner(a, .42, .14), inner(b, .42, .14), .28, .05, .01)
            for u in (a + .1, b - .1):
                bar("oak_dark", inner(u, 0, .14), inner(u, .4, .14), .07, .22, .01, up=w.u)
        else:               # a rail of pegs with tools
            bar("oak_dark", inner(a, 1.75, .04), inner(b, 1.75, .04), .06, .09, .01)
            for j, u in enumerate((a + .12, (a + b) / 2, b - .12)):
                bar("oak", inner(u, 1.72, .09), inner(u + .03, .95 + j * .08, .09), .035, .035, .006, up=w.n)
                head = .95 + j * .08
                if j != 1:
                    bar("iron_forged", inner(u - .11, head, .09), inner(u + .17, head, .09), .05, .07, .008)
                else:
                    lathe("iron_forged", [(0, 0), (.11, .02), (.09, .09), (0, .1)], inner(u + .03, head, .09)[:], sides=8)
                    kit.parts[-1][0]["coarse"] = True


# ------------------------------------------------------------------------------------------------ the house

# id: walls, roof, gables, look of the braces, has a sign, chimney end, seed
HOUSES = {
    "place_house_9x8e_36": ("timber", "tile", "timber", 0, True, 1, 1),
    "place_house_9x8w_36": ("stone", "slate", "stone", 0, False, -1, 2),
    "place_house_8x9e_36": ("brick", "tile", "brick", 0, True, -1, 3),
    "place_house_8x9w_36": ("timber", "shingle", "boards", 1, False, 1, 4),
    "place_house_9x8n_36": ("brick", "slate", "brick", 0, False, 1, 5),
    "place_house_10x7s_36": ("timber", "tile", "timber", 2, True, -1, 6),
    "place_house_7x6e_30": ("timber", "shingle", "timber", 2, False, -1, 7),
    "place_house_6x6w_30": ("stone", "shingle", "boards", 0, False, 1, 8),
    "place_house_6x7e_30": ("brick", "tile", "brick", 0, False, 1, 9),
    "place_house_7x7w_30": ("timber", "tile", "timber", 1, False, -1, 10),
    "place_house_7x6n_30": ("stone", "slate", "stone", 0, False, 1, 11),
    "place_house_6x6n_30": ("timber", "shingle", "boards", 0, False, -1, 12),
    "place_house_8x6s_30": ("timber", "thatch", "timber", 1, False, 1, 13),
    "place_house_9x6s_28": ("board", "shingle", "boards", 0, False, -1, 14),
}


def house(name):
    walls_of, roof, gable_of, braces, has_sign, chimney_end, seed = HOUSES[name]
    size, high = name.removeprefix("place_house_").split("_")
    wide, deep = size.split("x")
    door = deep[-1].upper()
    wide, deep, high = int(wide), int(deep[:-1]), int(high) / 10
    hx, hy = wide / 2, deep / 2
    info = dict(walls=walls_of, gable=gable_of, braces=braces, seed=seed, high=high)
    axis = "x" if wide >= deep else "y"
    ha, hr = (hy, hx) if axis == "x" else (hx, hy)       # half across the ridge, half along it
    over, over_end = .5, .38
    eave = high + .12 - over * TAN
    ridge = high + .12 + ha * TAN
    walls = []
    for side in "SENW":
        along_x = side in "SN"
        w = Wall(side, hy if along_x else hx, wide if along_x else deep)
        walls.append(w)
        is_door = side == door
        gap = (.8, 0.0, 2.3) if is_door else (.5, .9, 2.0)
        WALLS[walls_of](w, info, gap, is_door)
        # the inner face
        inner = {"timber": "lime", "stone": "lime", "brick": "lime", "board": "oak"}[walls_of]
        if walls_of == "brick":
            inner = "brick_laid"
        if walls_of == "stone":
            inner = "stone_cut"
        panels(w, inner, w.long / 2 - (WALL if side in "EW" else .0), high, gap, -WALL, True, inward=True)
        if walls_of in ("timber", "board"):
            for u in (-w.long / 2 + WALL + .07, w.long / 2 - WALL - .07):
                w.rect("oak_dark", u - .07, u + .07, .03, high, -WALL - .012, inward=True)
            if not is_door:
                w.rect("oak_dark", -w.long / 2 + WALL, w.long / 2 - WALL, high - .42, high - .3, -WALL - .014, inward=True)
        # far off
        g, v0, v1 = gap
        half = w.long / 2
        for d, way in ((0, 1), (-WALL, -1)):
            for u0, u1, a, b in ((-half, -g, FOOT, high), (g, half, FOOT, high), (-g, g, v1, high)) + (((-g, g, FOOT, v0),) if v0 else ()):
                ring = [w.p(u0, a, d), w.p(u1, a, d), w.p(u1, b, d), w.p(u0, b, d)]
                mass(ring if way > 0 else ring[::-1], 3 if way > 0 else 2)
        if is_door:
            door_frame  # the frame stands with the wall
            hood(w, roof)
            door_leaf(w, 1 if seed % 2 else -1)
    # corner posts of timber houses
    if walls_of in ("timber", "board"):
        for sx in (-1, 1):
            for sy in (-1, 1):
                cuboid("oak_dark", (sx * hx - .2 if sx > 0 else -hx - .045, sy * hy - .2 if sy > 0 else -hy - .045, .44),
                       (hx + .045 if sx > 0 else -hx + .2, hy + .045 if sy > 0 else -hy + .2, high), .03)
    # roof
    ends = [w for w in walls if (w.side in "EW") == (axis == "x")]
    z_top = high + .12 + ha * TAN - .03
    for w in ends:
        gable(w, info, ha, high, z_top)
        mass([w.p(-ha, high, 0), w.p(ha, high, 0), w.p(0, z_top, 0)])
        mass([w.p(ha, high, -.16), w.p(-ha, high, -.16), w.p(0, z_top, -.16)], 2)
    t0, t1 = -hr - over_end, hr + over_end
    pitch = math.atan(TAN)
    for side in (-1, 1):
        slope = Slope(axis, side, ha + over, eave, pitch)
        cover(slope, roof, t0, t1, seed * 31 + side)
        under_side(slope, "oak_dark" if roof != "thatch" else "oak", t0 + .02, t1 - .02)
        for h, last in ((.045 if roof != "thatch" else .1, 3), (-.03, 1)):
            ring = [slope.p(t0, -.03, h), slope.p(t1, -.03, h), slope.p(t1, slope.long, h), slope.p(t0, slope.long, h)]
            a = (ring[1] - ring[0]).cross(ring[2] - ring[0]).dot(slope.normal)
            mass(ring if (a > 0) == (h > 0) else ring[::-1], last)
        # rafter ends under the eave
        k = max(2, round((t1 - t0 - .3) / .95))
        for i in range(k + 1):
            t = t0 + .15 + (t1 - t0 - .3) * i / k
            a, b = slope.p(t, -.01, -.1), slope.p(t, over / slope.cos + .25, -.1)
            bar("oak_dark", a, b, .11, .14, .012, up=slope.normal)
        # bargeboards with a pendant at the foot
        for t in (t0 - .01, t1 + .01):
            bar("oak_dark", slope.p(t, -.05, -.02), slope.p(t, slope.long + .03, -.02), .075, .2, .018, up=slope.normal)
            p = slope.p(t, -.02, -.08)
            bar("oak_dark", p + V((0, 0, .06)), p - V((0, 0, .24)), .09, .09, .02, up=slope.along)
    for t, way in ((t0 + .01, -1), (t1 - .01, 1)):
        p = V((t, 0, ridge)) if axis == "x" else V((0, t, ridge))
        finial(p, .7)
        bar("oak_dark", p + V((0, 0, .14)), p - V((0, 0, .55)), .12, .12, .022, up=(1, 0, 0))
    ridge_line(roof, axis, t0, t1, ridge + .02)
    # chimney near one end, well down one side of the ridge; inside, its breast against the end wall
    ct = chimney_end * (hr - .62)
    ca = (1 if seed % 2 else -1) * ha * .42
    cx, cy = (ct, ca) if axis == "x" else (ca, ct)
    top = ridge + .45
    chimney(cx, cy, high - .02, top, "brick_laid" if walls_of == "brick" else "stone_cut", axis)
    breast = next(w for w in ends if (w.p(0, 0).x if axis == "x" else w.p(0, 0).y) * chimney_end > 0)
    u = (V((cx, cy, 0)) - breast.o).dot(breast.u)
    stone = "brick_laid" if walls_of == "brick" else "stone_cut"
    q = -WALL - .13
    breast.rect(stone, u - .6, u - .36, .03, 1.15, q, inward=True)
    breast.rect(stone, u + .36, u + .6, .03, 1.15, q, inward=True)
    breast.rect("oak_dark", u - .36, u + .36, .03, 1.0, -WALL - .02, inward=True)
    bar("oak_dark", breast.p(u - .72, 1.24, q - .0), breast.p(u + .72, 1.24, q), .16, .18, .02)
    breast.flat(stone, [(u - .55, 1.33), (u + .55, 1.33), (u + .3, high), (u - .3, high)], q + .03, inward=True)
    for s in (-1, 1):
        for a, b in ((.36, .36), (.6, .6)):
            face(stone, [breast.p(u + s * a, .03, -WALL), breast.p(u + s * a, .03, q), breast.p(u + s * a, 1.15, q), breast.p(u + s * a, 1.15, -WALL)],
                 breast.u * (s if a > .5 else -s))
    bar("iron_forged", breast.p(u - .3, .2, -WALL - .08), breast.p(u + .3, .2, -WALL - .08), .03, .03, 0)
    bar("stone_cut", breast.p(u - .7, .035, -WALL - .25), breast.p(u + .7, .035, -WALL - .25), .5, .05, .012)
    # sign by the door, shop houses
    if has_sign:
        w = next(w for w in walls if w.side == door)
        sign(w, -(w.long / 2 - .55), seed)
    inside(info, walls, hx, hy, high, door)
    _finish(.13)


# ------------------------------------------------------------------------------------------------ the clock tower

STOPPED = (11, 53)


def dial(w, v, r):
    """A clock face: a toothed stone ring, the white disc with iron strokes, hands that stand at 11:53."""
    def ring(surface, r0, r1, d, sides=32, back=None):
        for i in range(sides):
            a, b = 2 * pi * i / sides, 2 * pi * (i + 1) / sides
            pts = [(r0 * math.cos(a), v + r0 * math.sin(a)), (r1 * math.cos(a), v + r1 * math.sin(a)),
                   (r1 * math.cos(b), v + r1 * math.sin(b)), (r0 * math.cos(b), v + r0 * math.sin(b))]
            w.flat(surface, pts, d)
            for (x0, y0), (x1, y1), s in ((pts[1], pts[2], 1), (pts[3], pts[0], -1)):
                face(surface, [w.p(x0, y0, back if back is not None else d - .08), w.p(x1, y1, back if back is not None else d - .08), w.p(x1, y1, d), w.p(x0, y0, d)],
                     (w.u * math.cos((a + b) / 2) + V((0, 0, math.sin((a + b) / 2)))) * s)
    w.disc("lime", 0, v, r * .9, .12, 36, back=.0)
    ring("brass", r * .89, r * 1.0, .19, 36, .0)
    ring("iron_forged", r * .62, r * .645, .135, 36, .11)
    teeth = 36
    for i in range(teeth):
        a = 2 * pi * i / teeth
        pts = []
        for f, q in ((-.3, .99), (-.17, 1.1), (.17, 1.1), (.3, .99)):
            t = a + 2 * pi * f / teeth
            pts.append((q * r * math.cos(t), v + q * r * math.sin(t)))
        w.stone("stone_cut", pts[::-1], .12, .018, .0)

    def stroke(a, r0, r1, wide, d, surface="iron_forged"):
        x, y = math.sin(a), math.cos(a)
        s = wide / 2
        pts = [(x * r0 - y * s, v + y * r0 + x * s), (x * r0 + y * s, v + y * r0 - x * s),
               (x * r1 + y * s, v + y * r1 - x * s), (x * r1 - y * s, v + y * r1 + x * s)]
        w.flat(surface, pts, d)
        for p, q in zip(pts, pts[1:] + pts[:1]):
            face(surface, [w.p(*p, d - .02), w.p(*q, d - .02), w.p(*q, d), w.p(*p, d)],
                 w.u * ((p[0] + q[0]) / 2 - x * (r0 + r1) / 2) + V((0, 0, (p[1] + q[1]) / 2 - v - y * (r0 + r1) / 2)))
    for k in range(12):
        a = 2 * pi * k / 12
        count = 3 if k == 0 else 2 if k % 3 == 0 else 1
        for j in range(count):
            stroke(a + (j - (count - 1) / 2) * .075, r * .68, r * .85, r * .035, .15)
    for k in range(60):
        if k % 5:
            stroke(2 * pi * k / 60, r * .83, r * .87, r * .012, .135)
    hour, minute = STOPPED
    ha, ma = 2 * pi * (hour % 12 + minute / 60) / 12, 2 * pi * minute / 60
    for a, long, wide, d in ((ha, .52, .085, .185), (ma, .8, .055, .215)):
        stroke(a, -r * .16, r * long * .72, r * wide, d)
        x, y = math.sin(a), math.cos(a)
        tip_ = r * long
        s = r * wide * 1.1
        base = r * long * .68
        w.flat("iron_forged", [(x * base + y * s, v + y * base - x * s), (x * tip_, v + y * tip_), (x * base - y * s, v + y * base + x * s),
                               (x * base * .9, v + y * base * .9)], d + .002)
    w.disc("brass", 0, v, r * .09, .25, 12, back=.12, teeth=10)
    mass([w.p(r * 1.05 * math.cos(2 * pi * i / 16), v + r * 1.05 * math.sin(2 * pi * i / 16), .16) for i in range(16)])


def lancet(w, u, foot, wide, up, seed, louvres=True):
    """A pointed window of the shaft: dark, with louvres, in a frame of dressed stone."""
    spring = foot + up
    line = pointed_line(wide, spring, wide * .8, 5)
    w.flat("oak_dark", [(u - wide / 2, foot), (u + wide / 2, foot)] + [(u + x, y) for x, y in line], .03)
    if louvres:
        k = max(2, round((up + wide * .3) / .22))
        for i in range(k):
            v = foot + .1 + (up + wide * .2) * i / k
            face("oak_dark", [w.p(u - wide / 2 + .02, v + .12, .035), w.p(u + wide / 2 - .02, v + .12, .035),
                              w.p(u + wide / 2 - .02, v, .1), w.p(u - wide / 2 + .02, v, .1)], w.n + V((0, 0, .5)))
            face("oak_dark", [w.p(u - wide / 2 + .02, v, .1), w.p(u + wide / 2 - .02, v, .1),
                              w.p(u + wide / 2 - .02, v - .04, .09), w.p(u - wide / 2 + .02, v - .04, .09)], w.n)
    band = max(.11, wide * .16)
    arch_stones(w, "lime", u, wide, spring, wide * .8, band, .11, .0, 5)
    m = max(2, round(up / .42))
    for i in range(m):
        a, b = foot + up * i / m, foot + up * (i + 1) / m
        for s in (-1, 1):
            x0, x1 = sorted((u + s * wide / 2, u + s * (wide / 2 + band * (1.5 if i % 2 else 1))))
            w.block("lime", x0, x1, a, b, .11, .02, .0)
    w.block("lime", u - wide / 2 - band - .06, u + wide / 2 + band + .06, foot - .18, foot, .14, .03, .0)


def band_course(w, half, v0, v1, d, seed, surface="lime"):
    k = max(2, round(2 * half / 1.1))
    for i in range(k):
        a, b = -half - d + 2 * (half + d) * i / k, -half - d + 2 * (half + d) * (i + 1) / k
        w.block(surface, a, b, v0, v1, d, min(.05, (v1 - v0) * .25), -.02)
    face(surface, [w.p(-half - d, v1, d - .04), w.p(half + d, v1, d - .04), w.p(half + d, v1, -.05), w.p(-half - d, v1, -.05)], (0, 0, 1))
    face(surface, [w.p(-half - d, v0, d - .04), w.p(half + d, v0, d - .04), w.p(half + d, v0, -.02), w.p(-half - d, v0, -.02)], (0, 0, -1))


def pyramid(surface_kind, half, z0, apex, seed, flare=.0):
    """A spire of four slated faces."""
    pitch = math.atan2(apex - z0, half)
    for k, (axis, side) in enumerate((("x", -1), ("x", 1), ("y", -1), ("y", 1))):
        slope = Slope(axis, side, half, z0, pitch)
        long = slope.long
        cover(slope, surface_kind, -half, half, seed + k, clip_t=lambda s: (-half * max(0, 1 - s / long), half * max(0, 1 - s / long)))
        mass([slope.p(-half, 0, .04), slope.p(half, 0, .04), slope.p(0, long, .04)] if (axis, side) in (("x", -1), ("y", 1))
             else [slope.p(half, 0, .04), slope.p(-half, 0, .04), slope.p(0, long, .04)])
        face(COVERS[surface_kind][0], [slope.p(-half, 0, 0), slope.p(half, 0, 0), slope.p(0, long, 0)], slope.normal)
        # a lead-grey roll on every arris
        bar("iron_forged", slope.p(half, 0, .03), slope.p(0, long, .03), .09, .09, .02)


def clock_tower(name):
    high = int(name.rsplit("_", 1)[1])
    big = high > 20
    half = 3.6 if big else 2.0
    seed = high
    clock_v, r = high - half - .2, half * .72
    walls = [Wall(side, half, 2 * half) for side in "SENW"]
    bands = [(3.3, 3.62)]
    if big:
        bands += [(10.0, 10.3), (clock_v - r - 1.0, clock_v - r - .64)]
    else:
        bands += [(clock_v - r - .66, clock_v - r - .4)]
    course = .46 if big else .4
    for w in walls:
        door = w.side == "S"
        # At the corners the north and south walls' stones run through and the others' stop against them: two faces
        # in one plane flicker.
        end = half + .09 if w.side in "SN" else half - .03
        # plinth
        spans = [(-end, -1.12), (1.12, end)] if door else [(-end, end)]
        for u0, u1 in spans:
            courses_of_stones(w, "stone_cut", [(u0, u1)], .12, .78, .09, .33, (.7, 1.2), .045, seed=seed + ord(w.side))
            courses_of_stones(w, "stone_cut", [(u0, u1)], FOOT, .12, .1, .66, (.8, 1.3), .045, seed=seed + 1)
            face("stone_cut", [w.p(u0, .78, .05), w.p(u1, .78, .05), w.p(u1, .78, -.04), w.p(u0, .78, -.04)], (0, 0, 1))
        # ashlar between the bands
        marks = [.78] + [v for b in bands for v in b] + [high]
        for k, (a, b) in enumerate(zip(marks[0::2], marks[1::2])):
            if b - a < .1:
                continue
            if door and a < 2.4:
                courses_of_stones(w, "stone_cut", [(-half, -1.06), (1.06, half)], a, b, 0, course, (.55, 1.2), .026, seed=seed + ord(w.side) + k)
                courses_of_stones(w, "stone_cut", [(-1.06, 1.06)], 2.62, b, 0, course, (.55, 1.0), .026, seed=seed + 40)
            else:
                courses_of_stones(w, "stone_cut", [(-half, half)], a, b, 0, course, (.55, 1.2), .026, seed=seed + ord(w.side) + k * 7)
        # behind everything, so that no gap between two stones looks into the dark
        for u0, u1, a, b in ([(-half, -.8, FOOT, high), (.8, half, FOOT, high), (-.8, .8, 2.4, high)] if door
                             else [(-half, half, FOOT, high)]):
            w.rect("stone_cut", u0, u1, a, b, -.03)
        for k, (a, b) in enumerate(bands):
            band_course(w, half, a, b, .11 if k else .08, seed)
            if w.side in "SN":                  # the corner stone of the band
                for s in (-1, 1):
                    u0, u1 = sorted((s * (half - .1), s * (half + (.125 if k else .095))))
                    w.block("lime", u0, u1, a - .005, b + .005, .125 if k else .095, .02, -.05)
        # corner pilasters: dressed stones long and short by turns
        for a, b in zip([.78] + [b for _, b in bands], [a for a, _ in bands] + [high]):
            n = max(1, round((b - a) / (course * 1.0)))
            for i in range(n):
                v0, v1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
                long = (.78 if i % 2 else .5) * (1 if big else .72)
                for s in (-1, 1):
                    u0, u1 = sorted((s * end, s * (half - long)))
                    w.block("lime", u0, u1, v0, v1, .09, .028, -.03)
            for s in (-1, 1):       # behind the joints, and closing the corner with the next wall's
                u0, u1 = sorted((s * (half + .06), s * (half - .3)))
                w.rect("lime", u0, u1, a, b, .06)
        # the dial, under a pointed hood of stone
        dial(w, clock_v, r)
        arch_stones(w, "lime", 0, 2 * r * 1.16, clock_v + r * .3, r * 1.2, r * .11, .2, .0, 7, .02)
        for s in (-1, 1):
            x0, x1 = sorted((s * r * 1.16, s * r * 1.27))
            w.block("lime", x0, x1, clock_v - r * .5, clock_v + r * .3, .2, .025, .0)
            w.block("lime", x0 - .08, x1 + .08, clock_v - r * .72, clock_v - r * .5, .26, .04, .0)
        # windows
        if big:
            for u in (-1.05, 1.05):
                lancet(w, u, 10.95, 1.05, 2.0, seed)
            for u in (-.75, .75):
                lancet(w, u, 5.1, .42, 1.5, seed, False)
            w.disc("lime", 0, 13.95, .55, .1, teeth=12, back=.0)
            w.disc("oak_dark", 0, 13.95, .3, .115, 16, back=.09)
            for k in range(3):
                a = k * pi / 3
                w.timber("lime", (-.3 * math.cos(a), 13.95 - .3 * math.sin(a)), (.3 * math.cos(a), 13.95 + .3 * math.sin(a)), .05, .13, .1, .006)
            if not door:
                lancet(w, 0, 1.6, .55, .9, seed, False)
        else:
            lancet(w, 0, 4.45, .55, 1.15, seed)
        # far off
        if door:
            for u0, u1, a, b in ((-half, -.8, FOOT, high), (.8, half, FOOT, high), (-.8, .8, 2.4, high)):
                mass([w.p(u0, a, 0), w.p(u1, a, 0), w.p(u1, b, 0), w.p(u0, b, 0)])
        else:
            mass([w.p(-half, FOOT, 0), w.p(half, FOOT, 0), w.p(half, high, 0), w.p(-half, high, 0)])
        mass([w.p(-half - .09, high - .4, .12), w.p(half + .09, high - .4, .12), w.p(half + .09, high, .12), w.p(-half - .09, high, .12)], 2)

    # the door: jambs, a pointed tympanum with a great gear, the leaf swung in
    w = walls[0]
    for i in range(6):
        a, b = .4 * i, .4 * (i + 1)
        for s in (-1, 1):
            x0, x1 = sorted((s * .8, s * (1.2 if i % 2 else 1.05)))
            w.block("lime", x0, x1, a, b, .13, .03, -.05)
    for s in (-1, 1):
        face("lime", [w.p(s * .8, 0, -.5), w.p(s * .8, 2.4, -.5), w.p(s * .8, 2.4, .1), w.p(s * .8, 0, .1)], w.u * -s)
    w.block("lime", -1.14, 1.14, 2.4, 2.66, .15, .04, -.06)
    face("lime", [w.p(-.8, 2.4, -.5), w.p(.8, 2.4, -.5), w.p(.8, 2.4, .1), w.p(-.8, 2.4, .1)], (0, 0, -1))
    w.flat("oak_dark", [(-.95, 2.66), (.95, 2.66)] + pointed_line(1.9, 2.66, .5, 5)[1:-1], .03)
    rise = .5
    arch_stones(w, "lime", 0, 1.9, 2.66, rise, .2, .16, -.02, 6)
    w.disc("brass", 0, 2.88, .2, .09, teeth=12, back=.02)
    w.disc("iron_forged", 0, 2.88, .07, .11, 8, back=.08)
    w.block("stone_cut", -.82, .82, -.14, .045, .12, .03, -.5)
    for x0, x1 in ((.86, 1.66),):
        for i in range(4):
            a, b = x0 + (x1 - x0) * i / 4, x0 + (x1 - x0) * (i + 1) / 4
            face("oak_dark", [w.p(a + .006, .05, -.56), w.p(b - .006, .05, -.56), w.p(b - .006, 2.36, -.56), w.p(a + .006, 2.36, -.56)], -w.n)
        for v in (.45, 1.95):
            bar("iron_forged", w.p(x0, v, -.57), w.p(x1 - .12, v, -.57), .014, .09, .004)

    # the room at the foot
    ih = half - .5
    for side in "SENW":
        w = Wall(side, ih, 2 * ih)
        if side == "S":
            for u0, u1, a, b in ((-ih, -.8, 0, 3.2), (.8, ih, 0, 3.2), (-.8, .8, 2.4, 3.2)):
                w.rect("lime", u0, u1, a, b, 0, True, inward=True)
        else:
            w.rect("lime", -ih, ih, 0, 3.2, 0, True, inward=True)
        # inner side of the walls faces the middle of the room
        for obj, _ in kit.parts[-(3 if side == "S" else 1):]:
            pass
    n = round(2 * ih / .7)
    for i in range(n):
        for j in range(n):
            x0, y0 = -ih + 2 * ih * i / n, -ih + 2 * ih * j / n
            s = 2 * ih / n
            face("stone_cut", [(x0 + .01, y0 + .01, .03), (x0 + s - .01, y0 + .01, .03), (x0 + s - .01, y0 + s - .01, .03), (x0 + .01, y0 + s - .01, .03)], (0, 0, 1))
    face("oak_dark", [(-ih, -ih, .015), (ih, -ih, .015), (ih, ih, .015), (-ih, ih, .015)], (0, 0, 1), True)
    face("oak_dark", [(-ih, -ih, 3.2), (ih, -ih, 3.2), (ih, ih, 3.2), (-ih, ih, 3.2)], (0, 0, -1), True)
    for x in (-ih * .55, 0, ih * .55):
        bar("oak_dark", (x, -ih, 3.08), (x, ih, 3.08), .18, .22, .025, caps=(False, False))
    # the works that stopped: wheels high on the back wall, a long pendulum at rest
    back = Wall("N", ih, 2 * ih)
    for u, v, rr, teeth in ((-.42, 2.45, .46, 20), (.27, 2.2, .3, 14)):
        line = []
        for i in range(teeth):
            for f, q in ((-.3, .87), (-.16, 1), (.16, 1), (.3, .87)):
                a = 2 * pi * (i + f) / teeth
                line.append((u + q * rr * math.cos(a), v + q * rr * math.sin(a)))
        back.flat("brass", line, -.08, inward=True)
        for k in range(3):
            a = k * pi / 3
            bar("iron_forged", back.p(u - rr * .8 * math.cos(a), v - rr * .8 * math.sin(a), -.09),
                back.p(u + rr * .8 * math.cos(a), v + rr * .8 * math.sin(a), -.09), .05, .02, .004, up=back.n)
    bar("iron_forged", back.p(.75, 2.95, -.07), back.p(.75, .9, -.07), .03, .02, 0, up=back.n)
    lathe("brass", [(0, 0), (.16, .02), (.16, .05), (0, .07)], back.p(.75, .9, -.07)[:], kit.towards(-back.n), sides=14)
    kit.parts[-1][0]["coarse"] = True

    # crown: corbels, cornice, a pointed gable over every dial, corner pinnacles and the spire
    for w in walls:
        k = 7 if big else 4
        for i in range(k):
            u = -half + .4 + (2 * half - .8) * i / (k - 1)
            w.stone("stone_cut", [(u - .11, high - .42), (u + .11, high - .42), (u + .11, high - .02), (u - .11, high - .02)], .14, .02, .0)
            w.stone("stone_cut", [(u - .11, high - .2), (u + .11, high - .2), (u + .11, high), (u - .11, high)], .28, .02, .0)
        band_course(w, half, high, high + .4, .35, seed, "stone_cut")
    mass_box((-half - .35, -half - .35, high), (half + .35, half + .35, high + .4))
    z = high + .4
    apex = high + (10.5 if big else 6.2)
    pyramid("slate", half - .08, z, apex, seed)
    gable_up = half * .95
    for w in walls:
        gw = half * .56
        tri = [(-gw, z), (gw, z), (0, z + gable_up)]
        w.flat("stone_cut", tri, .02)
        courses_of_stones(w, "stone_cut", [(-gw, gw)], z, z + gable_up, .06, .34, (.5, .9), .022,
                          under=((-gable_up / gw, 1, z + gable_up), (gable_up / gw, 1, z + gable_up)), seed=seed + ord(w.side))
        lancet(w, 0, z + .28, half * .2, half * .16, seed, False)
        mass([w.p(-gw, z, .06), w.p(gw, z, .06), w.p(0, z + gable_up, .06)])
        inward = half * .95
        for s in (-1, 1):
            # its own little roof runs back into the spire
            a, b, c = w.p(s * (gw + .1), z, .12), w.p(0, z + gable_up + .14, .12), w.p(0, z + gable_up + .14, -inward)
            e = w.p(s * (gw + .1), z, -half * .4)
            out = w.u * s + V((0, 0, .7))
            face("slate", [a, b, c, e], out)
            face("slate", [a, b, c, e], -out)
            bar("lime", w.p(s * (gw + .06), z - .02, .09), w.p(0, z + gable_up + .1, .09), .16, .2, .03, up=w.n)
            mass([a, b, c, e] if _newell([a, b, c, e]).dot(out) > 0 else [e, c, b, a], 2)
        p = w.p(0, z + gable_up + .1, .06)
        finial(p, .9 if big else .6)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * (half + .05), sy * (half + .05)
            t = half * .17
            cuboid("lime", (x - t, y - t, z), (x + t, y + t, z + half * .5), .07)
            cuboid("stone_cut", (x - t - .08, y - t - .08, z + half * .5), (x + t + .08, y + t + .08, z + half * .56), .04)
            tip_ = (x, y, z + half * 1.3)
            base = [(x - t, y - t, z + half * .56), (x + t, y - t, z + half * .56), (x + t, y + t, z + half * .56), (x - t, y + t, z + half * .56)]
            for i in range(4):
                a, b = V(base[i]), V(base[(i + 1) % 4])
                face("slate", [a, b, tip_], (a + b) / 2 - V((x, y, a.z)) + V((0, 0, .2)))
                mass([a, b, tip_], 2)
            finial(tip_, .6 if big else .4)
            mass_box((x - t, y - t, z), (x + t, y + t, z + half * .56), 3, "b")
    # the spire's point: a ball, a gear for a weather vane
    top = apex
    lathe("brass", [(.05, -.35), (.13, -.1), (.07, .12), (.22, .35), (.07, .6), (.035, .7), (.03, 1.6), (0, 1.62)], (0, 0, top), sides=10)
    kit.parts[-1][0]["coarse"] = True
    line = []
    for i in range(12):
        for f, q in ((-.3, .8), (-.16, 1), (.16, 1), (.3, .8)):
            a = 2 * pi * (i + f) / 12
            line.append((q * .42 * math.cos(a), 0, top + 1.25 + q * .42 * math.sin(a)))
    face("brass", line, (0, -1, 0))
    face("brass", line, (0, 1, 0))
    bar("iron_forged", (-.75, 0, top + .9), (.75, 0, top + .9), .04, .04, 0)
    _finish(.2)


# ------------------------------------------------------------------------------------------------ the market

def _post(x, y, z0, z1, wide, surface="oak_dark"):
    cuboid(surface, (x - wide / 2, y - wide / 2, z0), (x + wide / 2, y + wide / 2, z1), wide * .18)


def _turned(surface, profile, place, sides=16, turn=None):
    lathe(surface, profile, place, turn, sides=sides)
    kit.parts[-1][0]["coarse"] = True


def stall():
    for a in (-1.1, 1.1):
        for b in (-.7, .7):
            _post(a, b, FOOT, 2.32, .13)
            _post(a, b, FOOT, .2, .17)
    # counter: planks on a frame, a skirt of boards with pointed feet
    for i in range(3):
        bar("oak", (-1.2, -.5 + .2 * i + .1, .915), (1.2, -.5 + .2 * i + .1, .915), .192, .065, .012)
    for y in (-.48, .06):
        bar("oak_dark", (-1.1, y, .83), (1.1, y, .83), .05, .11, .01)
    for x in (-1.15, 1.15):
        bar("oak_dark", (x, -.7, .83), (x, .7, .83), .07, .11, .01)
    for i in range(10):
        x0 = -1.03 + i * .206
        solid("oak", [(x0, -.485, .78), (x0 + .196, -.485, .78), (x0 + .196, -.485, .42), (x0 + .098, -.485, .3), (x0, -.485, .42)], (0, .03, 0))
    for s in (-1, 1):
        bar("oak_dark", (s * 1.1, -.7, 1.75), (s * .7, -.7, 2.25), .07, .07)
    # the awning: striped cloth over a pitched frame, with a scalloped edge
    for y in (-.7, .7):
        bar("oak_dark", (-1.3, y, 2.27), (1.3, y, 2.27), .09, .09)
    for x in (-1.1, 0, 1.1):
        bar("oak_dark", (x, -.96, 2.34), (x, 0, 2.78), .06, .06)
        bar("oak_dark", (x, .96, 2.34), (x, 0, 2.78), .06, .06)
        bar("oak_dark", (x, 0, 2.27), (x, 0, 2.76), .07, .07)
    bar("oak", (-1.42, 0, 2.82), (1.42, 0, 2.82), .07, .07)
    n = 10
    for i in range(n):
        x0, x1 = -1.4 + 2.8 * i / n, -1.4 + 2.8 * (i + 1) / n
        cloth = "wool" if i % 2 else "linen"
        for s in (-1, 1):
            rows = [(0, 2.85), (s * .34, 2.67), (s * .68, 2.52), (s * 1.0, 2.4)]
            for (y0, z0), (y1, z1) in zip(rows, rows[1:]):
                q = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)]
                face(cloth, q, (0, s * .4, 1))
                face(cloth, [(p[0], p[1], p[2] - .012) for p in q], (0, -s * .4, -1))
            y, z = rows[-1]
            face(cloth, [(x0, y, z), (x1, y, z), (x1, y + s * .005, z - .12), ((x0 + x1) / 2, y + s * .005, z - .21), (x0, y + s * .005, z - .12)], (0, s, 0))
            face(cloth, [(x0, y - s * .006, z), (x1, y - s * .006, z), (x1, y, z - .12), ((x0 + x1) / 2, y, z - .21), (x0, y, z - .12)], (0, -s, 0))
    # goods on the counter: loaves, a tray of small crocks, rolled cloth
    d = random.Random(4)
    for i in range(4):
        x = -1.0 + i * .17 + (.05 if i > 1 else 0)
        _turned("oak", [(0, 0), (.07, .01), (.08, .05), (.055, .095), (0, .11)], (x, -.33 + (i % 2) * .17, .95), 9)
    for i in range(5):
        _turned("linen", [(.035, 0), (.055, .05), (.05, .12), (.028, .15), (.034, .17), (0, .17)], (-.12 + i * .13, -.3 + d.uniform(-.04, .08), .95), 9)
    for i, cloth in enumerate(("wool", "linen", "wool")):
        _turned(cloth, [(0, 0), (.06, 0), (.06, .42), (0, .42)], (.62 + i * .17, -.42, .95 + .06), 10, kit.turned(-pi / 2, 0, 0))
    # the sack and the cask that stand behind
    _turned("linen", [(0, 0), (.22, .02), (.27, .1), (.25, .2), (.19, .3), (.09, .36), (.11, .42), (0, .42)], (-.6, .5, 0), 12)
    _turned("rope", [(.095, .355), (.115, .365), (.095, .385)], (-.6, .5, 0), 10)
    _turned("oak", [(.21, 0), (.265, .18), (.29, .38), (.265, .57), (.22, .75), (.195, .75), (.19, .71), (0, .71)], (.7, .5, 0), 16)
    for z, rad in ((.1, .242), (.6, .256)):
        _turned("iron_forged", [(rad, z), (rad + .012, z), (rad + .012, z + .045), (rad - .005, z + .045)], (.7, .5, 0), 16)
    mass_box((-1.2, -.5, .3), (1.2, .1, .95), 3)
    for a in (-1.1, 1.1):
        for b in (-.7, .7):
            mass_box((a - .065, b - .065, 0), (a + .065, b + .065, 2.32), 2, "tb")
    for s in (-1, 1):
        ring = [(-1.4, s * 1.0, 2.4), (1.4, s * 1.0, 2.4), (1.4, 0, 2.85), (-1.4, 0, 2.85)]
        mass(ring if s < 0 else ring[::-1])
        mass(ring[::-1] if s < 0 else ring)
    mass_box((.45, .25, 0), (.95, .75, .75), 2, "b")
    mass_box((-.85, .3, 0), (-.35, .7, .36), 2, "b")
    _finish(.1)


def well():
    for side, half in (("S", .95), ("E", .95), ("N", .95), ("W", .95)):
        w = Wall(side, half, 1.9)
        courses_of_stones(w, "stone_cut", [(-half, half)], FOOT, .03, .0, .41, (.5, .8), .025, seed=ord(side))
        courses_of_stones(w, "stone_cut", [(-half, half)], .03, .78, .0, .25, (.34, .62), .028, seed=ord(side) + 1)
        inner = Wall(side, .65, 1.3)
        inner.rect("cobble", -.65, .65, -.2, .8, 0, True, inward=True)
    # coping: two long stones a side, mitred at the corners
    for side in "SENW":
        w = Wall(side, 0, 1.9)
        for a, b in ((-.97, 0), (0, .97)):
            o0, o1 = a, b
            i0, i1 = max(a, -.62), min(b, .62)
            top = [w.p(o0, .9, .97), w.p(o1, .9, .97), w.p(i1, .9, .62), w.p(i0, .9, .62)]
            face("stone_cut", top, (0, 0, 1))
            face("stone_cut", [w.p(o0, .78, .97), w.p(o1, .78, .97), w.p(o1, .9, .97), w.p(o0, .9, .97)], w.n)
            face("stone_cut", [w.p(i0, .78, .62), w.p(i1, .78, .62), w.p(i1, .9, .62), w.p(i0, .9, .62)], -w.n)
            face("stone_cut", [w.p(o0, .78, .97), w.p(o1, .78, .97), w.p(i1, .78, .62), w.p(i0, .78, .62)], (0, 0, -1))
    face("iron_forged", [(-.65, -.65, .22), (.65, -.65, .22), (.65, .65, .22), (-.65, .65, .22)], (0, 0, 1), True)
    # posts with knees, the windlass with its crank, rope and bucket
    for s in (-1, 1):
        _post(s * .85, 0, .85, 2.45, .15)
        for t in (-1, 1):
            bar("oak_dark", (s * .85, t * .34, .9), (s * .85, t * .05, 1.45), .09, .09)
        bar("oak_dark", (s * .83, 0, 2.0), (s * .42, 0, 2.4), .08, .08)
        bar("oak_dark", (s * .85, -.66, 2.4), (s * .85, .66, 2.4), .11, .1)
        for y in (-.66, .66):
            bar("oak_dark", (s * .85, y, 2.42), (s * .85, 0, 2.95), .08, .08, up=(1, 0, 0))
    bar("oak_dark", (-1.02, 0, 2.38), (1.02, 0, 2.38), .1, .1)
    _turned("oak", [(0, 0), (.09, 0), (.11, .1), (.11, 1.4), (.09, 1.5), (0, 1.5)], (-.75, 0, 1.55), 12, kit.turned(0, pi / 2, 0))
    for k in range(7):
        _turned("rope", [(.108, 0), (.128, .02), (.108, .04)], (-.14 + k * .042, 0, 1.55), 10, kit.turned(0, pi / 2, 0))
    bar("iron_forged", (.74, 0, 1.55), (1.0, 0, 1.55), .035, .035, 0)
    bar("iron_forged", (1.0, 0, 1.55), (1.0, -.22, 1.36), .035, .035, 0)
    bar("oak", (.97, -.22, 1.36), (1.14, -.22, 1.36), .05, .05)
    _turned("rope", [(.011, 0), (.011, .42), (0, .42)], (0, -.11, 1.1), 6)
    _turned("oak", [(0, .02), (.13, .02), (.135, 0), (.175, .28), (.15, .28), (.12, .06), (0, .06)], (0, -.11, .9), 14)
    _turned("iron_forged", [(.168, .2), (.182, .2), (.186, .24), (.172, .24)], (0, -.11, .9), 14)
    bar("iron_forged", (-.16, -.11, 1.16), (0, -.11, 1.3), .016, .016, 0)
    bar("iron_forged", (.16, -.11, 1.16), (0, -.11, 1.3), .016, .016, 0)
    # a shingled roof
    pitch = math.radians(40)
    for side in (-1, 1):
        slope = Slope("x", side, .85, 2.43, pitch)
        cover(slope, "shingle", -1.17, 1.17, 3 + side)
        under_side(slope, "oak", -1.15, 1.15)
        ring = [slope.p(-1.17, 0, .04), slope.p(1.17, 0, .04), slope.p(1.17, slope.long, .04), slope.p(-1.17, slope.long, .04)]
        mass(ring if side < 0 else ring[::-1])
        mass(ring[::-1] if side < 0 else ring, 1)
        for t in (-1.18, 1.18):
            bar("oak_dark", slope.p(t, -.03, 0), slope.p(t, slope.long, 0), .06, .11, .012, up=slope.normal)
    z = 2.43 + .85 * math.tan(pitch)
    ridge_line("shingle", "x", -1.17, 1.17, z + .02)
    for s in (-1, 1):
        finial((s * 1.15, 0, z + .08), .4)
    for side in "SENW":
        w = Wall(side, .95, 1.9)
        mass([w.p(-.95, FOOT, 0), w.p(.95, FOOT, 0), w.p(.95, .9, 0), w.p(-.95, .9, 0)])
        w = Wall(side, .65, 1.3)
        mass([w.p(.65, .2, 0), w.p(-.65, .2, 0), w.p(-.65, .9, 0), w.p(.65, .9, 0)], 2)
        top = Wall(side, 0, 1.9)
        mass([top.p(-.95, .9, .95), top.p(.95, .9, .95), top.p(.65, .9, .65), top.p(-.65, .9, .65)], 2)
    mass([(-.65, -.65, .22), (.65, -.65, .22), (.65, .65, .22), (-.65, .65, .22)], 2)
    for s in (-1, 1):
        mass_box((s * .85 - .075, -.075, .9), (s * .85 + .075, .075, 2.45), 2, "tb")
    _finish(.1)


def lamp_post():
    _turned("stone_cut", [(.24, FOOT), (.24, .08), (.17, .2), (.14, .34), (0, .34)], (0, 0, 0), 8)
    _post(0, 0, .3, 2.9, .17)
    for z in (.46, 1.9, 2.82):
        cuboid("iron_forged", (-.1, -.1, z), (.1, .1, z + .07), .022)
    for k in range(4):
        a = k * pi / 2
        c, s = math.cos(a), math.sin(a)
        path = [(.085, 2.35), (.2, 2.55), (.2, 2.82), (.13, 2.96), (.19, 3.0)]
        for (r0, z0), (r1, z1) in zip(path, path[1:]):
            bar("iron_forged", (c * r0, s * r0, z0), (c * r1, s * r1, z1), .022, .022, 0, up=(-s, c, 0))
    cuboid("iron_forged", (-.2, -.2, 2.96), (.2, .2, 3.02), .04)
    # the lantern: iron corners, a warm glow behind thin bars
    low, top = [(-.12, -.12), (.12, -.12), (.12, .12), (-.12, .12)], [(-.17, -.17), (.17, -.17), (.17, .17), (-.17, .17)]
    for i in range(4):
        a, b = low[i], low[(i + 1) % 4]
        c, e = top[(i + 1) % 4], top[i]
        out = (a[0] + b[0], a[1] + b[1], -.05)
        face("fire", [(a[0] * .9, a[1] * .9, 3.02), (b[0] * .9, b[1] * .9, 3.02), (c[0] * .9, c[1] * .9, 3.34), (e[0] * .9, e[1] * .9, 3.34)], out)
        bar("iron_forged", (*a, 3.0), (*e, 3.36), .03, .03, 0)
        bar("iron_forged", ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, 3.02), ((e[0] + c[0]) / 2, (e[1] + c[1]) / 2, 3.34), .014, .014, 0)
        bar("iron_forged", (*e, 3.35), (*c, 3.35), .034, .034, 0)
        roof = [(x * 1.45, y * 1.45, 3.36) for x, y in (e, c)]
        face("slate", [roof[0], roof[1], (0, 0, 3.66)], (out[0], out[1], .2))
        face("iron_forged", [roof[0], roof[1], (0, 0, 3.38)], (0, 0, -1))
        mass([roof[0], roof[1], (0, 0, 3.66)])
        mass([(*a, 3.0), (*b, 3.0), (*c, 3.36), (*e, 3.36)], 2)
    finial((0, 0, 3.62), .3)
    mass_box((-.085, -.085, 0), (.085, .085, 3.0), 3, "tb")
    _finish(.08)


def fence():
    d = random.Random(8)
    # posts: one at the start as the box says, a lighter one that carries the far end of the rail
    for y, wide, top in ((0, .17, 1.1), (1.72, .11, .96), (3.34, .13, 1.02)):
        cuboid("oak", (-wide / 2, y - wide / 2, FOOT), (wide / 2, y + wide / 2, top - .07), wide * .22)
        ring = [(-wide / 2, y - wide / 2, top - .07), (wide / 2, y - wide / 2, top - .07), (wide / 2, y + wide / 2, top - .07), (-wide / 2, y + wide / 2, top - .07)]
        for i in range(4):
            a, b = V(ring[i]), V(ring[(i + 1) % 4])
            face("oak", [a, b, (0, y, top + .02)], (a + b) / 2 - V((0, y, top - .2)))
        mass_box((-wide / 2, y - wide / 2, 0), (wide / 2, y + wide / 2, top), 3, "b")
    for z, high, x in ((.875, .13, 0), (.47, .1, .015)):
        for y0, y1 in ((0, 1.72), (1.72, 3.4)):
            bar("oak_dark", (x + d.uniform(-.012, .012), y0, z + d.uniform(-.015, .015)), (x + d.uniform(-.012, .012), y1, z + d.uniform(-.015, .015)), .075, high, .022)
        mass_box((x - .04, 0, z - high / 2), (x + .04, 3.4, z + high / 2), 2)
    for y in (0, 1.72, 3.34):
        for z in (.875, .47):
            for s in (-1, 1):
                _turned("iron_forged", [(.018, 0), (.012, .012), (0, .015)], (s * (.085 if y == 0 else .068), y, z), 6, kit.towards((s, 0, 0)))
    _finish(.08)


def _wheel(x, r=.62):
    s = 1 if x > 0 else -1
    n = 20
    for i in range(n):
        a, b = 2 * pi * i / n, 2 * pi * (i + 1) / n
        for surface, r0, r1, half in (("oak_dark", r - .11, r - .025, .045), ("iron_forged", r - .025, r, .052)):
            pts = [(x - half, r0 * math.cos(a), r + r0 * math.sin(a)), (x - half, r1 * math.cos(a), r + r1 * math.sin(a)),
                   (x - half, r1 * math.cos(b), r + r1 * math.sin(b)), (x - half, r0 * math.cos(b), r + r0 * math.sin(b))]
            solid(surface, pts, (2 * half, 0, 0), caps=(True, True)) if surface == "oak_dark" else solid(surface, pts, (2 * half, 0, 0))
    for i in range(10):
        a = 2 * pi * i / 10
        bar("oak", (x, .08 * math.cos(a), r + .08 * math.sin(a)), (x, (r - .1) * math.cos(a), r + (r - .1) * math.sin(a)), .045, .06, .012, up=(1, 0, 0))
    turn = kit.turned(0, pi / 2, 0)
    _turned("oak_dark", [(0, 0), (.09, 0), (.13, .06), (.13, .18), (.09, .24), (0, .24)], (x - .12, 0, r), 12, turn)
    _turned("iron_forged", [(.132, 0), (.14, 0), (.14, .035), (.132, .035)], (x + s * .06 - .017, 0, r), 12, turn)
    _turned("iron_forged", [(0, 0), (.045, 0), (.04, .06), (0, .07)], (x + s * .12, 0, r), 8, turn if s > 0 else kit.turned(0, -pi / 2, 0))
    ring = [(x + s * .06, r * math.cos(2 * pi * i / 16), r + r * math.sin(2 * pi * i / 16)) for i in range(16)]
    mass(ring if s > 0 else ring[::-1])
    mass(ring[::-1] if s > 0 else ring, 2)


def village_cart():
    d = random.Random(2)
    for i in range(5):      # bed
        x = -.48 + i * .24
        bar("oak", (x, -1.2, .77), (x, 1.2, .77), .23, .09, .012)
    for s in (-1, 1):
        for z, h in ((.93, .13), (1.14, .115)):
            bar("oak", (s * .6, -1.2, z), (s * .6, 1.2, z), .06, h, .012)
        for k in range(4):
            y = -1.14 + k * .76
            bar("oak_dark", (s * .66, y, .66), (s * .66, y, 1.28), .085, .085, .016, up=(0, 1, 0))
            cuboid("iron_forged", (s * .66 - .05, y - .05, 1.23), (s * .66 + .05, y + .05, 1.255), .01)
        bar("oak_dark", (s * .42, -1.2, .67), (s * .42, 2.7, .67), .095, .1, .018)
        for y in (-.9, .9):
            cuboid("iron_forged", (s * .63 - .012, y - .03, .7), (s * .63 + .012, y + .03, 1.22), .004)
    for y in (-.8, .8):
        bar("oak_dark", (-.6, y, .69), (.6, y, .69), .1, .07, .012)
    bar("oak_dark", (-.55, -1.2, .98), (.55, -1.2, .98), .06, .3, .012)
    bar("oak_dark", (-.47, 2.66, .67), (.47, 2.66, .67), .07, .07, .012)
    bar("oak_dark", (0, 2.66, FOOT), (0, 2.66, .66), .11, .11, .02)
    bar("iron_forged", (-.9, 0, .62), (.9, 0, .62), .09, .09, .02)
    bar("oak_dark", (-.55, 0, .65), (.55, 0, .65), .16, .11, .02)
    for x in (-.8, .8):
        _wheel(x)

    def sack(x, y, z, lean):
        turn = kit.turned(d.uniform(-.08, .08), d.uniform(-.08, .08), lean)
        first = len(kit.parts)
        _turned("linen", [(0, 0), (.2, .015), (.265, .09), (.255, .17), (.2, .27), (.085, .33), (.11, .4), (0, .39)], (x, y, z), 10, turn)
        _turned("rope", [(.09, .322), (.108, .334), (.09, .352)], (x, y, z), 8, turn)
        for thing, _ in kit.parts[first:]:
            thing.scale = (1.0, .76, 1.0)
    for x, y, z in ((-.28, -.8, .815), (.28, -.82, .815), (.27, -.22, .815), (-.27, -.22, .815), (-.27, .36, .815), (.28, .36, .815), (.26, -.8, 1.14)):
        sack(x, y, z, d.uniform(-.25, .25))
    # a coil of rope at the back of the bed
    for k in range(3):
        for i in range(14):
            a, b = 2 * pi * i / 14, 2 * pi * (i + 1) / 14
            r = .2 - k * .02
            bar("rope", (r * math.cos(a), .9 + r * math.sin(a), .835 + k * .04), (r * math.cos(b), .9 + r * math.sin(b), .835 + k * .04), .045, .045, 0, caps=(False, False))
    mass_box((-.66, -1.2, .72), (.66, 1.2, .82), 3)
    for s in (-1, 1):
        for way in (1, -1):
            ring = [(s * .63, -1.2, .82), (s * .63, 1.2, .82), (s * .63, 1.2, 1.2), (s * .63, -1.2, 1.2)]
            mass(ring if way * s > 0 else ring[::-1], 3 if way > 0 else 2)
        mass_box((s * .42 - .05, 1.2, .62), (s * .42 + .05, 2.7, .72), 2)
    for x, y in ((-.28, -.8), (.28, -.8), (.27, -.22), (-.27, -.22), (-.27, .36), (.28, .36)):
        mass_box((x - .2, y - .15, .82), (x + .2, y + .15, 1.12), 2, "b")
    _finish(.1)


def _fresh(build, *args):
    def make():
        _masses.clear()
        build(*args)
    return make


PIECES = {
    **{name: _fresh(house, name) for name in HOUSES},
    **{name: _fresh(clock_tower, name) for name in ("place_clock_tower_11", "place_clock_tower_24")},
    "place_stall": _fresh(stall), "place_well": _fresh(well), "place_lamp_post": _fresh(lamp_post),
    "place_fence": _fresh(fence), "place_village_cart": _fresh(village_cart),
}

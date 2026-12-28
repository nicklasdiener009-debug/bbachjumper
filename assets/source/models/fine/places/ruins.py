"""Ruins, the shrine, the watchtower, the old workshop, the visitor gate, the stone circle, the battlefield and
the wreck. Each is drawn over the boxes world/specs.py lists for it, which are what stops a body.

Metres, x east, y north, z up. A box of the specs (x, y up, z north) is (x, z, y) here.
"""
import math
import random

from mathutils import Matrix

import kit
from kit import V, at, finish, pi, raw, turned

FOOT = -1.2                                 # every wall, post and foot goes this far down
_boxes = {}


def boxes(name):
    """[(kind, x0, y0, z0, x1, y1, z1)] in the kit's directions."""
    if not _boxes:
        import specs
        _boxes.update(specs.specs())
    return [(k, a, c, b, d, f, e) for k, a, b, c, d, e, f in _boxes[name]]


def dice():
    return kit.dice()


def u(a, b):
    return kit.dice().uniform(a, b)


# ------------------------------------------------------------------------------------------------ cheap parts

def sheet(surface, pts, faces, grain=0):
    """Thin things seen from both sides: the back has points of its own, a millimetre behind."""
    all_, out = list(pts), list(faces)
    for f in faces:
        a, b, c = (V(pts[i]) for i in f[:3])
        n = (b - a).cross(c - a).normalized() * .0015
        k = len(all_)
        all_ += [V(pts[i]) - n for i in f]
        out.append(tuple(range(k + len(f) - 1, k - 1, -1)))
    return mesh(surface, all_, out, grain, fix=False)


def mesh(surface, points, faces, grain=None, fix=True):
    """A closed or open part; `fix` turns its faces outwards."""
    m = raw(points, faces)
    if fix:
        import bmesh
        shape = bmesh.new()
        shape.from_mesh(m)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(m)
        shape.free()
    thing = finish(m, surface, None, 0, grain=grain)
    thing["coarse"] = True
    return thing


def hexa(surface, pts, grain=None):
    """Eight corners: the lower four round, then the upper four."""
    return mesh(surface, pts, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], grain)


def block(surface, x0, y0, z0, x1, y1, z1, c=.02, jit=0.0, turn=0.0, grain=None, tilt=(0, 0)):
    """A box with chamfered edges and corners, as dressed or broken stone and squared timber."""
    mid = V(((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))
    half = (abs(x1 - x0) / 2, abs(y1 - y0) / 2, abs(z1 - z0) / 2)
    c = min(c, min(half) * .6)
    spin = turned(tilt[0], tilt[1], turn)
    pts, index = [], {}
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                s = (sx, sy, sz)
                j = V((u(-jit, jit), u(-jit, jit), u(-jit, jit))) if jit else V((0, 0, 0))
                for axis in range(3):       # the point of this corner that lies on the face across `axis`
                    p = V([s[i] * (half[i] - (0 if i == axis else c)) for i in range(3)])
                    index[s + (axis,)] = len(pts)
                    pts.append(mid + spin @ (p + j))
    faces = []
    for axis in range(3):
        a, b = [i for i in range(3) if i != axis]
        for s in (-1, 1):
            ring = []
            for sa, sb in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                key = [0, 0, 0]
                key[axis], key[a], key[b] = s, sa, sb
                ring.append(index[tuple(key) + (axis,)])
            faces.append(tuple(ring))
    for along in range(3):                  # the twelve edges
        a, b = [i for i in range(3) if i != along]
        for sa in (-1, 1):
            for sb in (-1, 1):
                k0, k1 = [0, 0, 0], [0, 0, 0]
                k0[a], k0[b], k0[along] = sa, sb, -1
                k1[a], k1[b], k1[along] = sa, sb, 1
                faces.append((index[tuple(k0) + (a,)], index[tuple(k0) + (b,)], index[tuple(k1) + (b,)], index[tuple(k1) + (a,)]))
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                faces.append(tuple(index[(sx, sy, sz, i)] for i in range(3)))
    return mesh(surface, pts, faces, grain)


def slabx(surface, x0, y0, z0, x1, y1, z1, grain=None):
    """A plain box, twelve triangles."""
    return hexa(surface, [(x, y, z) for z in (z0, z1) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))], grain)


def bar(surface, a, b, wide, high=None, c=.012, roll=0.0):
    """Squared timber or iron from a to b."""
    a, b = V(a), V(b)
    high = high or wide
    long = (b - a).length
    turn = (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4() @ turned(0, 0, roll)
    with kit.placed((a + b) / 2, turn):
        if c:
            return block(surface, -wide / 2, -high / 2, -long / 2, wide / 2, high / 2, long / 2, c, grain=2)
        return slabx(surface, -wide / 2, -high / 2, -long / 2, wide / 2, high / 2, long / 2, grain=2)


def loft(surface, rings, cap=(True, True), grain=2):
    n = len(rings[0])
    pts = [p for r in rings for p in r]
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i)
             for k in range(len(rings) - 1) for i in range(n)]
    if cap[0]:
        faces.append(tuple(range(n))[::-1])
    if cap[1]:
        faces.append(tuple(range((len(rings) - 1) * n, len(rings) * n)))
    return mesh(surface, pts, faces, grain)


def ring(cx, cy, z, rx, ry=None, n=8, start=None, jit=0.0):
    ry = rx if ry is None else ry
    start = pi / n if start is None else start
    return [(cx + rx * math.cos(start + 2 * pi * i / n) * (1 + u(-jit, jit)),
             cy + ry * math.sin(start + 2 * pi * i / n) * (1 + u(-jit, jit)), z) for i in range(n)]


def round_(surface, cx, cy, profile, n=10, jit=0.0, start=None):
    """profile [(radius, z)] bottom up."""
    return loft(surface, [ring(cx, cy, z, r, n=n, jit=jit, start=start) for r, z in profile])


def flat(surface, outline, y0, y1, grain=2):
    """A plate with this outline in x, z between two depths."""
    n = len(outline)
    pts = [(x, y, z) for y in (y0, y1) for x, z in outline]
    faces = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)] + [tuple(range(n)), tuple(range(n, 2 * n))[::-1]]
    return mesh(surface, pts, faces, grain)


def cog(surface, r, teeth, thick, place, turn=None, spokes=6):
    """A gear lying in x, y of its own, `thick` along z: a toothed rim, spokes and hub."""
    with kit.placed(place, turn):
        h = thick / 2
        outer, inner = [], []
        for i in range(teeth):
            for f, q in ((-.3, .86), (-.18, 1.0), (.18, 1.0), (.3, .86)):
                a = 2 * pi * (i + f) / teeth
                outer.append((q * r * math.cos(a), q * r * math.sin(a)))
                inner.append((.66 * r * math.cos(a), .66 * r * math.sin(a)))
        n = len(outer)
        pts = [(x, y, -h) for x, y in outer] + [(x, y, h) for x, y in outer] + [(x, y, -h) for x, y in inner] + [(x, y, h) for x, y in inner]
        faces = []
        for i in range(n):
            j = (i + 1) % n
            faces += [(i, j, n + j, n + i), (n + i, n + j, 3 * n + j, 3 * n + i), (j, i, 2 * n + i, 2 * n + j),
                      (2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j)]
        mesh(surface, pts, faces, 0)
        for i in range(spokes):
            a = 2 * pi * i / spokes
            bar(surface, (0, 0, 0), (.68 * r * math.cos(a), .68 * r * math.sin(a), 0), r * .13, thick * .7, 0)
        round_(surface, 0, 0, [(r * .2, -h * 1.5), (r * .2, h * 1.5)], n=8)


FACE_S, FACE_N = turned(pi / 2), turned(pi / 2, 0, pi)          # a gear's z then looks south, or north
FACE_E, FACE_W = turned(pi / 2, 0, pi / 2), turned(pi / 2, 0, -pi / 2)


def clock(x, y, z, r, face=-1, dial="lime"):
    """A clock on a wall face at depth y that looks to -y (face -1) or +y, stopped at 11:53."""
    with kit.placed((x, y, z), turned(0, 0, 0 if face < 0 else pi)):
        def disc(surface, radius, d0, d1, n=28):
            loft(surface, [[(radius * math.cos(2 * pi * i / n), -d, radius * math.sin(2 * pi * i / n)) for i in range(n)] for d in (d0, d1)])
        disc(dial, r * .9, 0, .09)
        n = 28
        for i in range(n):                      # the bronze rim
            a, b = 2 * pi * i / n, 2 * pi * (i + 1) / n
            pts = [(q * r * math.cos(t), -d, q * r * math.sin(t)) for d in (0, .14) for q, t in ((.88, a), (1.04, a), (1.04, b), (.88, b))]
            hexa("bronze", pts)
        for i in range(12):
            a = 2 * pi * i / 12
            lo = .66 if i % 3 else .6
            bar("iron_forged", (r * lo * math.sin(a), -.1, r * lo * math.cos(a)), (r * .82 * math.sin(a), -.1, r * .82 * math.cos(a)),
                r * (.05 if i % 3 else .09), .025, 0)
        for turn, long, wide, d in (((11 + 53 / 60) / 12, .5, .11, .115), (53 / 60, .78, .07, .135)):
            a = 2 * pi * turn
            s, c = math.sin(a), math.cos(a)
            out = [(-.16, wide / 2), (long * .75, wide * .35), (long, 0), (long * .75, -wide * .35), (-.16, -wide / 2)]
            flat("iron_forged", [(r * (p * s + q * c), r * (p * c - q * s)) for p, q in out], -d - .012, -d)
        disc("bronze", r * .09, .09, .17, 10)


# ------------------------------------------------------------------------------------------------ masonry

def pillow(surface, o, along, out, a, b, z0, z1, proud, back=.1, c=.022, gap=.012):
    """One stone in the face of a wall: o + along * a..b, its front `proud` of the plane through o."""
    o, along, out = V(o), V(along), V(out)
    z = V((0, 0, 1))
    a, b, z0, z1 = a + gap / 2, b - gap / 2, z0 + gap / 2, z1 - gap / 2
    c = min(c, (b - a) * .25, (z1 - z0) * .25)
    f = proud + u(-.012, .012)
    pts = []
    for d, i in ((-back, 0), (f - c, 0), (f, c)):
        pts += [o + along * p + z * q + out * d for p, q in ((a + i, z0 + i), (b - i, z0 + i), (b - i, z1 - i), (a + i, z1 - i))]
    faces = [(k * 4 + i, k * 4 + (i + 1) % 4, (k + 1) * 4 + (i + 1) % 4, (k + 1) * 4 + i) for k in range(2) for i in range(4)]
    faces.append((8, 9, 10, 11))
    mesh(surface, pts, faces)


def cuts(a, b, lo, hi):
    out = [a]
    while b - out[-1] > hi:
        out.append(out[-1] + u(lo, hi))
    if b - out[-1] < lo * .6 and len(out) > 1:
        out.pop()
    out.append(b)
    return out


def face(surface, o, along, out, a, b, z0, z1, course=.3, long=(.38, .7), proud=.0, c=.022, skip=None):
    """A face of coursed stones."""
    n = max(1, round((z1 - z0) / course))
    h = (z1 - z0) / n
    for i in range(n):
        line = cuts(a, b, *long)
        for p, q in zip(line, line[1:]):
            if skip and skip((p + q) / 2, z0 + (i + .5) * h):
                continue
            pillow(surface, o, along, out, p, q, z0 + i * h, z0 + (i + 1) * h, proud, c=c)


def masonry(x0, y0, x1, y1, z0, z1, surface="stone_cut", core="cobble", sides="NSEW", course=.3, top=True, foot=True):
    """A solid wall or pier of this footprint, dressed on the named sides."""
    if foot:
        slabx(surface, x0 + .02, y0 + .02, FOOT, x1 - .02, y1 - .02, .02)
    slabx(core, x0 + .045, y0 + .045, z0, x1 - .045, y1 - .045, z1 - (.04 if top else 0))
    for s, o, along, out, long in (("S", (0, y0 + .015, 0), (1, 0, 0), (0, -1, 0), (x0, x1)), ("N", (0, y1 - .015, 0), (1, 0, 0), (0, 1, 0), (x0, x1)),
                                   ("W", (x0 + .015, 0, 0), (0, 1, 0), (-1, 0, 0), (y0, y1)), ("E", (x1 - .015, 0, 0), (0, 1, 0), (1, 0, 0), (y0, y1))):
        if s in sides:
            face(surface, o, along, out, long[0], long[1], z0, z1 - (.06 if top else 0), course)
    if top:
        wide_x = x1 - x0 >= y1 - y0
        line = cuts(*((x0, x1) if wide_x else (y0, y1)), .45, .8)
        for p, q in zip(line, line[1:]):
            if wide_x:
                block(surface, p + .006, y0 - .02, z1 - .1, q - .006, y1 + .02, z1 + u(-.01, .02), .03)
            else:
                block(surface, x0 - .02, p + .006, z1 - .1, x1 + .02, q - .006, z1 + u(-.01, .02), .03)


def broken(columns, axis, c0, c1, surface="stone_cut", core="cobble", course=.3):
    """A ruined wall: columns [(a, b, height)] along `axis` (0 x, 1 y), c0..c1 across."""
    columns = sorted(columns)
    along = (1, 0, 0) if axis == 0 else (0, 1, 0)
    start, end = columns[0][0], columns[-1][1]

    def xy(a, c):
        return (a, c) if axis == 0 else (c, a)

    def put(a0, a1, d0, d1, z0, z1, surf, **kw):
        (p, q), (r, s) = xy(a0, d0), xy(a1, d1)
        return block(surf, min(p, r), min(q, s), z0, max(p, r), max(q, s), z1, **kw)

    lines = []
    for i in range(int(max(h for _, _, h in columns) / course) + 1):
        lines.append(cuts(start, end, .4, .75))
    for k, (a, b, h) in enumerate(columns):
        rows = max(0, int((h - .12) / course))
        put(a, b, c0 + .02, c1 - .02, FOOT, .02, surface, c=0.001)
        put(a, b, c0 + .05, c1 - .05, 0, max(.1, rows * course), core, c=0.001)
        for side, sign in ((c0 + .015, -1), (c1 - .015, 1)):
            o, out = (V((*xy(0, side), 0)), V((*xy(0, sign), 0)))
            for i in range(rows):
                for p, q in zip(lines[i], lines[i][1:]):
                    p, q = max(p, a), min(q, b)
                    if q - p > .06:
                        pillow(surface, o, along, out, p, q, i * course, (i + 1) * course, 0.0)
        for end_a, sign, n in ((a, -1, k - 1), (b, 1, k + 1)):      # where the neighbour is lower, the end shows
            low = columns[n][2] if 0 <= n < len(columns) and abs(columns[n][0 if sign > 0 else 1] - end_a) < .01 else 0
            first = max(0, int((low - .12) / course))
            o = V((*xy(end_a - sign * .015, 0), 0))
            for i in range(first, rows):
                pillow(surface, o, V((*xy(0, 1), 0)), V((*xy(sign, 0), 0)), c0, c1, i * course, (i + 1) * course, 0.0)
        # the broken top: loose stones up to the height of the box
        base, x = rows * course, a
        line = cuts(a, b, .28, .55)
        for p, q in zip(line, line[1:]):
            top = h + u(-.11, .1)
            deep = u(.0, .07)
            if top - base > .34:
                mid = base + (top - base) * u(.45, .65)
                put(p + .008, q - .008, c0 + .02, c1 - .02, base, mid, surface, c=.028, jit=.012)
                q2 = p + (q - p) * u(.55, .9)
                put(p + .02, q2, c0 + .04 + deep, c1 - .03, mid, top, surface, c=.04, jit=.025, turn=u(-.06, .06))
            else:
                put(p + .008, q - .008, c0 + deep * .5, c1 - deep, base, max(base + .1, top), surface, c=.045, jit=.025)


def arch(surface, cx, z_spring, wide, band, y0, y1, sharp=.9, n=6, only=(-1, 1), stop=None):
    """A pointed arch of wedge stones standing in x, z. wide: the clear width."""
    r = wide * sharp
    cc = r - wide / 2
    top = math.acos(cc / (r + band / 2))
    for s in only:
        count = n if stop is None else stop
        for i in range(count):
            t0, t1 = top * i / n + .006, top * (i + 1) / n - .006
            pts = []
            for t in (t0, t1):
                for q in (r, r + band):
                    pts.append((cc - q * math.cos(t), z_spring + q * math.sin(t)))
            ring_ = [pts[0], pts[1], pts[3], pts[2]]
            ring_ = [(min(p, -.004), z) for p, z in ring_]
            flat(surface, [(cx - s * p, z) for p, z in ring_], y0 + u(0, .012), y1)


def leaves(centre, spread, n, normal=(0, -1, 0), size=.11, surface="leaf"):
    """A tuft or a patch of ivy: small folded leaves, seen from both sides."""
    c, nrm = V(centre), V(normal).normalized()
    a = nrm.orthogonal().normalized()
    b = nrm.cross(a)
    pts, faces = [], []
    for i in range(n):
        r, t = math.sqrt(u(0, 1)), u(0, 2 * pi)
        p = c + a * (spread[0] * r * math.cos(t)) + b * (spread[1] * r * math.sin(t)) + nrm * u(.0, .05)
        s = size * u(.6, 1.2)
        d = (a * u(-1, 1) + b * u(-1, 1)).normalized()
        e = nrm.cross(d).normalized()
        lift = nrm * s * .35
        k = len(pts)
        pts += [p - d * s * .6, p + e * s * .4 + lift * .5, p + d * s * .7 + lift, p - e * s * .4 + lift * .5]
        faces += [(k, k + 1, k + 2), (k, k + 2, k + 3)]
    sheet(surface, pts, faces)


def grass(x, y, n=10, high=.2, surface="leaf"):
    pts, faces = [], []
    for i in range(n):
        px, py = x + u(-.12, .12), y + u(-.12, .12)
        t, w, h = u(0, pi), u(.012, .022), high * u(.5, 1.2)
        dx, dy = math.cos(t) * w, math.sin(t) * w
        k = len(pts)
        pts += [(px - dx, py - dy, -.02), (px + dx, py + dy, -.02), (px + u(-.09, .09), py + u(-.09, .09), h)]
        faces += [(k, k + 1, k + 2)]
    sheet(surface, pts, faces)


def flag(x, y, rx, ry, z=.03, surface="stone_cut"):
    """A worn flagstone lying in the ground."""
    n = 6
    base = ring(x, y, -.1, rx, ry, n, start=u(0, pi), jit=.18)
    top = [(x + (p - x) * .9, y + (q - y) * .9, z + u(-.01, .008)) for p, q, _ in base]
    loft(surface, [base, [(p, q, z - .025) for p, q, _ in base], top], cap=(False, True), grain=0)


def broken_floor(number):
    """The nave's paving: flags that were laid joint to joint, still lying in patches. Where they are gone there is
    grass, and at the edge of a patch a flag is often only a corner of itself."""
    d = random.Random(number + 3)
    xs = [-5.4 + i * .9 for i in range(13)]
    ys = [-4.6 + j * .75 for j in range(13)]
    at = {(i, j): (x + d.uniform(-.09, .09) * (0 < i < 12), y + d.uniform(-.08, .08) * (0 < j < 12))
          for i, x in enumerate(xs) for j, y in enumerate(ys)}
    turn = [d.uniform(0, 6.28) for _ in range(3)]

    def left(i, j):     # slow waves, so that what is left and what is gone each lie together
        x, y = xs[i] + .45, ys[j] + .37
        worn = math.sin(1.1 * x + turn[0]) * math.sin(.9 * y + turn[1]) + .6 * math.sin(.7 * (x + y) + turn[2])
        return worn + (1.2 if abs(x) < 1.1 else 0) > -.05 + d.uniform(-.2, .2)

    there = {(i, j) for i in range(12) for j in range(12) if left(i, j)}
    for i in range(12):
        for j in range(12):
            if (i, j) not in there:
                if d.random() < .3:
                    grass(xs[i] + .45, ys[j] + .37, 8, .2)
                continue
            quad = [at[i, j], at[i + 1, j], at[i + 1, j + 1], at[i, j + 1]]
            alone = sum((i + a, j + b) in there for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            if alone < 3 and d.random() < .55:
                quad.pop(d.randrange(4))
            mx, my = sum(p[0] for p in quad) / len(quad), sum(p[1] for p in quad) / len(quad)
            z = .03 + d.uniform(-.01, .008)
            ring_at = lambda by, h: [(mx + (x - mx) * by, my + (y - my) * by, h) for x, y in quad]
            loft("stone_cut", [ring_at(.985, -.1), ring_at(.985, z - .022), ring_at(.945, z)], cap=(False, True), grain=0)


def rock(surface, x0, y0, x1, y1, z1, z0=-.15):
    """A broken stone filling its box."""
    block(surface, x0 + .02, y0 + .02, z0, x1 - .02, y1 - .02, z1, min(x1 - x0, y1 - y0, z1) * .22, jit=.035, turn=u(-.12, .12))


# ------------------------------------------------------------------------------------------------ roofs

def slope(a, b, c, d, surface="slate", wide=.28, course=.26, thick=.028, back="oak_dark", skip=None):
    """A roof face: a, b the eave from left to right, c above b, d above a (c may equal d). Seen from outside
    the corners run anticlockwise. Overlapping slates over a closed boarding."""
    a, b, c, d = (V(p) for p in (a, b, c, d))
    nrm = (b - a).cross(d - a if (d - a).length > 1e-3 else c - a).normalized()
    ex = (b - a).normalized()
    ey = nrm.cross(ex)
    local = [((p - a).dot(ex), (p - a).dot(ey)) for p in (a, b, c, d)]
    height = max(local[2][1], local[3][1])

    def span(v):
        t = min(1.0, max(0.0, v / height))
        return (local[0][0] + (local[3][0] - local[0][0]) * t, local[1][0] + (local[2][0] - local[1][0]) * t)

    def p3(x, v, h):
        return a + ex * x + ey * v + nrm * h

    if back and not skip:
        pts = [a, b, c, d] if (c - d).length > 1e-3 else [a, b, c]
        sheet(back, [p - nrm * .02 for p in pts], [tuple(range(len(pts)))])
    n = max(1, round(height / course))
    ch = height / n
    pts, faces = [], []
    for i in range(n):
        v0, v1 = i * ch - (.05 if i == 0 else .0), min(height, (i + 1.25) * ch)
        lo, hi = span(max(0, i * ch))
        x = lo - (i % 2) * wide / 2
        while x < hi - .02:
            w = wide * u(.85, 1.15)
            x0, x1 = max(x, lo), min(x + w, hi)
            x += w
            if x1 - x0 < .05 or (skip and skip(p3((x0 + x1) / 2, v0 + ch / 2, 0))):
                continue
            lo1, hi1 = span(v1)
            t0, t1 = max(x0, lo1), min(x1, hi1)
            if t1 < t0:
                t0 = t1 = (lo1 + hi1) / 2
            drop = u(-.015, .02)
            h = thick + u(.004, .014)
            k = len(pts)
            pts += [p3(x0 + .006, v0 + drop, h), p3(x1 - .006, v0 + drop, h), p3(t1 - .003, v1, .012), p3(t0 + .003, v1, .012),
                    p3(x0 + .006, v0 + drop, .0), p3(x1 - .006, v0 + drop, .0)]
            faces += [(k, k + 1, k + 2, k + 3), (k + 4, k + 5, k + 1, k), (k + 5, k + 2, k + 1), (k + 4, k, k + 3)]
    if faces:
        mesh(surface, pts, faces, 1, fix=False)


def pyramid(cx, cy, half, z0, z1, surface="slate", trim="oak_dark", top=0.0, **kw):
    """A steep four-sided roof with hips."""
    low = [(cx - half, cy - half, z0), (cx + half, cy - half, z0), (cx + half, cy + half, z0), (cx - half, cy + half, z0)]
    up = [(cx - top, cy - top, z1), (cx + top, cy - top, z1), (cx + top, cy + top, z1), (cx - top, cy + top, z1)]
    for i in range(4):
        j = (i + 1) % 4
        slope(low[i], low[j], up[j], up[i], surface, **kw)
        bar(trim, low[i], up[i], .11, .11, .02)
        bar(trim, low[i], low[j], .09, .16, .015)


def finial(cx, cy, z, r=.28, high=1.3):
    """An iron spike with a gear for a vane and a bronze ball."""
    round_("bronze", cx, cy, [(.1, z - .15), (.17, z + .02), (.1, z + .16), (.05, z + .24)], n=8)
    bar("iron_forged", (cx, cy, z), (cx, cy, z + high), .045, .045, 0)
    cog("bronze", r, 12, .05, (cx, cy, z + high * .62), FACE_S, spokes=4)
    round_("bronze", cx, cy, [(.02, z + high), (.07, z + high + .09), (.0 + .006, z + high + .26)], n=6)


def lantern(x, y, z, from_z=None, wall=None):
    """An iron lantern; hung on a chain from from_z, or on an arm from the wall point."""
    for sx in (-1, 1):
        for sy in (-1, 1):
            bar("iron_forged", (x + sx * .1, y + sy * .1, z - .15), (x + sx * .1, y + sy * .1, z + .13), .024, .024, 0)
    round_("iron_forged", x, y, [(.16, z + .12), (.17, z + .15), (.02, z + .3)], n=4)
    round_("iron_forged", x, y, [(.03, z - .24), (.14, z - .17), (.14, z - .14)], n=4)
    round_("bronze", x, y, [(.04, z - .14), (.075, z - .03), (.05, z + .07), (.01, z + .1)], n=6)
    if from_z is not None:
        bar("iron_forged", (x, y, z + .28), (x, y, from_z), .022, .022, 0)
    if wall is not None:
        bar("iron_forged", wall, (x, y, z + .42), .035, .035, 0)
        bar("iron_forged", (wall[0], wall[1], wall[2] - .35), ((x + wall[0]) / 2, (y + wall[1]) / 2, (z + .42 + wall[2]) / 2), .025, .025, 0)
        bar("iron_forged", (x, y, z + .42), (x, y, z + .28), .02, .02, 0)


# ------------------------------------------------------------------------------------------------ the ruins

def ruin(number):
    name = f"place_ruin_{number}"
    rows = boxes(name)
    walls = {"N": [], "S": [], "W": [], "E": []}
    pillars, loose = [], []
    for k, x0, y0, z0, x1, y1, z1 in rows:
        if k == "wall" and abs((y0 + y1) / 2) > 4.8 and abs((x0 + x1) / 2) <= 6:
            walls["N" if y0 > 0 else "S"].append((x0, x1, z1))
        elif k == "wall" and abs((x0 + x1) / 2) > 5.8:
            walls["E" if x0 > 0 else "W"].append((y0, y1, z1))
        elif k == "pillar":
            pillars.append((x0, y0, x1, y1, z1))
        else:
            loose.append((x0, y0, x1, y1, z1))
    broken(walls["N"], 0, 4.7, 5.3)
    for part in ([c for c in walls["S"] if c[0] < 0], [c for c in walls["S"] if c[0] > 0]):
        broken(part, 0, -5.3, -4.7)
    broken(walls["W"], 1, -6.3, -5.7)
    broken(walls["E"], 1, 5.7, 6.3)
    # the corners close up
    for x, y, h in ((-6, 4.7, min(walls["W"][-1][2], walls["N"][0][2])), (5.7, 4.7, min(walls["E"][-1][2], walls["N"][-1][2])),
                    (-6, -5.3, min(walls["W"][0][2], walls["S"][0][2])), (5.7, -5.3, min(walls["E"][0][2], walls["S"][-1][2]))):
        x0 = -6.3 if x < 0 else 5.7
        y0 = 4.7 if y > 0 else -5.3
        masonry(x0, y0, x0 + .6, y0 + .6, 0, max(.5, h), top=False)
        block("stone_cut", x0 + .02, y0 + .02, max(.5, h) - .02, x0 + .56, y0 + .56, max(.5, h) + .14, .05, jit=.025, turn=u(-.1, .1))
    # plinth, dressed, at the foot of the walls
    for x0, y0, x1, y1 in ((-6.3, 5.3, 6.3, 5.37), (-6.3, -5.37, -1.4, -5.3), (1.4, -5.37, 6.3, -5.3), (-6.37, -5.3, -6.3, 5.3), (6.3, -5.3, 6.37, 5.3)):
        along_x = x1 - x0 > y1 - y0
        line = cuts(x0 if along_x else y0, x1 if along_x else y1, .6, 1.0)
        for p, q in zip(line, line[1:]):
            block("stone_cut", *((p + .01, y0, -.3, q - .01, y1, .24) if along_x else (x0, p + .01, -.3, x1, q - .01, .24)), c=.03)
    # the doorway: dressed jambs, a threshold, the foot of its arch
    for s in (-1, 1):
        h = [c for c in walls["S"] if abs(c[0 if s > 0 else 1] - s * 1.4) < .01][0][2]
        z, i = 0, 0
        while z < h - .25:
            w = .42 if i % 2 else .26
            block("stone_cut", *sorted((s * 1.4, s * (1.4 + w)))[:1], -5.36, z + .006, sorted((s * 1.4, s * (1.4 + w)))[1], -4.64, z + .294, .03)
            z, i = z + .3, i + 1
    for i in range(4):
        block("stone_cut", -1.36 + i * .68, -5.35, -.3, -1.36 + (i + 1) * .68 - .012, -4.65, .05, .02)
    # ---- what still stands high: a gable with half a wheel window on the tallest run of the north wall
    cols = walls["N"]
    best = max(range(len(cols) - 2), key=lambda i: min(c[2] for c in cols[i:i + 3]))
    run = cols[best:best + 3]
    base = min(c[2] for c in run) - .15
    a, b = run[0][0] + .05, run[-1][1] - .05
    mid, half = (a + b) / 2, (b - a) / 2
    lean = 1 if number != 1 else -1         # which side of the gable has stood
    wz = base + 1.0
    rr = .62
    n = 0
    z = base
    while z < base + 2.5:
        h = .26
        for side in (-1, 1):
            reach = half * (1 - (z - base) / 2.9)
            if side != lean:
                reach = min(reach, half * max(0, 1 - (z - base) / 1.3))
            inner = math.sqrt(max(0, (rr + .2) ** 2 - (z + h / 2 - wz) ** 2)) if abs(z + h / 2 - wz) < rr + .2 else 0
            if reach - inner > .14:
                line = cuts(inner, reach, .28, .55)
                for p, q in zip(line, line[1:]):
                    xa, xb = sorted((mid + side * p, mid + side * q))
                    block("stone_cut", xa + .006, 4.74 + u(0, .02), z, xb - .006, 5.24 - u(0, .02), z + h - .012, .028, jit=.008)
        z += h
        n += 1
    for i in range(16):             # the round window's stones; the fallen side has lost some
        t0, t1 = 2 * pi * i / 16 + .015, 2 * pi * (i + 1) / 16 - .015
        cx_ = math.cos((t0 + t1) / 2)
        if cx_ * lean < -.15 and math.sin((t0 + t1) / 2) > -.3:
            continue
        outline = [(mid + q * math.cos(t), wz + q * math.sin(t)) for q, t in ((rr, t0), (rr + .22, t0), (rr + .22, t1), (rr, t1))]
        flat("stone_cut", outline, 4.68, 5.28)
    for i in range(6):              # its tracery, a wheel of stone
        t = 2 * pi * i / 6 + pi / 6
        if math.cos(t) * lean < -.3 and math.sin(t) > -.3:
            continue
        bar("stone_cut", (mid, 5.0, wz), (mid + rr * math.cos(t), 5.0, wz + rr * math.sin(t)), .1, .14, .015)
    cog("stone_cut", .24, 8, .2, (mid, 5.0, wz), FACE_S, spokes=0)
    block("stone_cut", mid + lean * .12 - .18, 4.72, z - .06, mid + lean * .12 + .18, 5.26, z + .34, .09, jit=.03)
    # ---- blind pointed arches in the faces of the tall walls
    for i, (x0, x1, h) in enumerate(cols):
        if h > 2.5 and not (best <= i < best + 3):
            cx = (x0 + x1) / 2
            arch("stone_cut", cx, 1.45, .66, .14, 4.62, 4.72, .95, 4)
            for s in (-1, 1):
                for z in (.6, .9, 1.2):
                    block("stone_cut", cx + s * .33 - (.14 if s < 0 else 0), 4.62, z, cx + s * .33 + (.14 if s > 0 else 0), 4.72, z + .29, .02)
            block("stone_cut", cx - .5, 4.6, .48, cx + .5, 4.72, .6, .025)
    if True:                        # one great arch under the gable
        arch("stone_cut", mid, max(.6, base - 1.55), min(2.3, b - a - .5), .2, 4.62, 4.72, .85, 6)
    for s in (-1, 1):
        w = min(2.3, b - a - .5)
        for z in [i * .3 for i in range(int(max(.6, base - 1.55) / .3))]:
            block("stone_cut", mid + s * w / 2 - (.2 if s < 0 else 0), 4.62, z + .006, mid + s * w / 2 + (.2 if s > 0 else 0), 4.72, z + .294, .025)
    # ---- the pillars of the hall
    for i, (x0, y0, x1, y1, h) in enumerate(pillars):
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        if x1 - x0 > 1.5:           # the fallen one, in its drums
            x = x0
            while x < x1 - .1:
                w = min(u(.55, .8), x1 - x)
                yy, tz = cy + u(-.04, .04), h / 2 - .02
                loft("stone_cut", [[(px, yy + .26 * math.cos(2 * pi * k / 10), tz + .26 * math.sin(2 * pi * k / 10)) for k in range(10)]
                                   for px in (x + .02, x + w - .03)])
                x += w
            continue
        masonry(x0, y0, x1, y1, 0, .001, top=False)
        block("stone_cut", x0, y0, -.3, x1, y1, .22, .04)
        block("stone_cut", x0 + .04, y0 + .04, .22, x1 - .04, y1 - .04, .34, .05)
        top = h - .34 if h > 2.4 else h
        z = .34
        while z < top - .12:
            d = min(.55, top - z)
            round_("stone_cut", cx, cy, [(.27, z + .006), (.29, z + .03), (.285, z + d - .03), (.265, z + d - .006)], n=8)
            z += d
        if h > 2.4:                 # a capital, and the springing of a vault that is gone
            round_("stone_cut", cx, cy, [(.27, h - .34), (.44, h - .14)], n=8)
            block("stone_cut", x0 - .03, y0 - .03, h - .14, x1 + .03, y1 + .03, h + .02, .035)
            if i == 0:
                for k in range(3):
                    t0, t1 = k * .2, (k + 1) * .2 - .015
                    R = 2.1
                    p = [(cx + R - R * math.cos(t), h + R * math.sin(t)) for t in (t0, t1)]
                    bar("stone_cut", (p[0][0], cy, p[0][1]), (p[1][0], cy, p[1][1]), .3, .26, .035)
        else:
            rock("stone_cut", x0 + .08, y0 + .08, x1 - .1, y1 - .12, h + u(.1, .16), h - .05)
    for x0, y0, x1, y1, h in loose:
        rock("stone_cut", x0, y0, x1, y1, h)
    # ---- beams that fell, the floor, the green
    if number == 1:     # a chimney that outlived its house
        for z in range(9):
            zz = max(c[2] for c in walls["E"]) - .2 + z * .3
            x = 6.0
            for s in (-1, 1):
                block("stone_cut", x - .27, -.2 + s * .24 - .22, zz, x + .27, -.2 + s * .24 + .22, zz + .285, .03, jit=.008)
        block("stone_cut", 5.66, -.75, zz + .29, 6.34, .35, zz + .42, .03)
    bar("oak_dark", (-5.9, 1.0, min(2.0, walls["W"][4][2] + .6)), (-4.4, 3.7, .08), .2, .22, .02) if number != 0 else None
    bar("oak_dark", (5.95, 2.2, walls["E"][6][2] + .05), (4.3, 1.0, .1), .18, .2, .02) if number == 2 else None
    for x, y in ((-5.45, -1.2), (-5.4, -.8)):
        bar("oak_dark", (x - .1, y - 1.4, .07), (x + .12, y + 1.3, .1), .16, .13, .02)
    broken_floor(number)
    d = random.Random(number + 3)
    for j in range(5):
        flag(d.uniform(-.3, .3), -5.9 - j * .7, .45, .34)
    for x0, x1, h in cols:
        if d.random() < .7:
            leaves(((x0 + x1) / 2 + d.uniform(-.3, .3), 4.66, h * d.uniform(.35, .75)), (.45, min(.8, h * .4)), 60, (0, -1, 0))
        leaves(((x0 + x1) / 2, 5.35, h * .55), (.5, h * .4), 45, (0, 1, 0))
    for part, x, nx in (("W", -6.34, -1), ("W", -5.66, 1), ("E", 6.34, 1)):
        for y0, y1, h in walls[part]:
            if d.random() < .4:
                leaves((x, (y0 + y1) / 2, h * .6), (.45, h * .38), 45, (nx, 0, 0))
                leaves((x - nx * .25, (y0 + y1) / 2, h + .02), (.25, .4), 14, (0, 0, 1))
    for _ in range(36):
        x, y = d.choice(((d.uniform(-6.6, 6.6), d.choice((-5.45, 5.45, 4.55))), (d.choice((-6.45, -5.55, 5.55, 6.45)), d.uniform(-5, 5))))
        if not (abs(x) < 1.6 and y < -4):
            grass(x, y, 9, .25)


# ------------------------------------------------------------------------------------------------ the shrine

def shrine():
    # two steps of dressed stone and a patterned floor
    for half, z0, z1 in ((3.6, -.3, .25), (3.0, .25, .5)):
        for s in (-1, 1):
            line = cuts(-half, half, .8, 1.2)
            for p, q in zip(line, line[1:]):
                block("stone_cut", p + .008, *sorted((s * half, s * (half - .55)))[:1], z0, q - .008, sorted((s * half, s * (half - .55)))[1], z1, .03)
            line = cuts(-half + .55, half - .55, .8, 1.2)
            for p, q in zip(line, line[1:]):
                a, b = sorted((s * half, s * (half - .55)))
                block("stone_cut", a, p + .008, z0, b, q - .008, z1, .03)
    slabx("cobble", -3.55, -3.55, FOOT, 3.55, 3.55, .12)
    slabx("cobble", -2.5, -2.5, .1, 2.5, 2.5, .46)
    n = 8
    w = 4.9 / n
    for i in range(n):
        for j in range(n):
            x, y = -2.45 + i * w, -2.45 + j * w
            r = math.hypot(x + w / 2, y + w / 2)
            block("slate" if 1.0 < r < 1.6 or (i + j) % 2 == 0 and r > 2.2 else "stone_cut", x + .006, y + .006, .42, x + w - .006, y + w - .006,
                  .5 + u(-.003, .001), .012)
    cog("bronze", .7, 24, .025, (0, 0, .503), spokes=8)
    # ---- four piers with bases and capitals, pointed arches between them
    for x in (-2.5, 2.5):
        for y in (-2.5, 2.5):
            block("stone_cut", x - .25, y - .25, .5, x + .25, y + .25, .78, .04)
            round_("stone_cut", x, y, [(.27, .78), (.23, .86), (.22, 3.02), (.25, 3.08), (.22, 3.12)], n=8)
            for k in range(4):
                a = k * pi / 2
                round_("stone_cut", x + .22 * math.cos(a), y + .22 * math.sin(a), [(.075, .78), (.06, 3.05)], n=6)
            round_("stone_cut", x, y, [(.24, 3.1), (.36, 3.34)], n=4, start=pi / 4)
            block("stone_cut", x - .28, y - .28, 3.3, x + .28, y + .28, 3.62, .04)
    for turn in range(4):
        with kit.placed(turn=turned(0, 0, turn * pi / 2)):
            arch("stone_cut", 0, 2.45, 4.45, .24, -2.64, -2.36, .62, 9)
            for s in (-1, 1):
                for p, q, z in ((2.25, 1.65, 3.18), (2.25, 1.2, 3.42)):
                    a, b = sorted((s * p, s * q))
                    block("stone_cut", a, -2.58, z, b, -2.42, z + .22, .02)
            line = cuts(-2.9, 2.9, .7, 1.1)
            for p, q in zip(line, line[1:]):
                block("stone_cut", p + .006, -2.78, 3.62, q - .006, -2.22, 3.86, .04)
            block("oak_dark", -3.05, -3.0, 3.86, 3.05, -2.3, 3.98, .025)
            for k in range(9):
                x = -2.8 + k * .7
                bar("oak_dark", (x, -2.4, 3.92), (x, -3.3, 3.8), .1, .13, .015)
            # a small gable over every side
            flat("oak_dark", [(-.95, 4.02), (.95, 4.02), (0, 5.15)], -2.86, -2.7)
            cog("bronze", .27, 12, .06, (0, -2.89, 4.45), FACE_S)
            for s in (-1, 1):
                bar("oak_dark", (s * 1.12, -3.0, 3.93), (0, -3.0, 5.3), .1, .16, .02)
            slope((-1.1, -3.05, 3.98), (0, -3.05, 5.33), (0, -1.75, 5.33), (-1.1, -2.9, 3.98), wide=.24, course=.24)
            slope((0, -3.05, 5.33), (1.1, -3.05, 3.98), (1.1, -2.9, 3.98), (0, -1.75, 5.33), wide=.24, course=.24)
    # ---- the roof, a lantern and the spire
    pyramid(0, 0, 3.4, 3.93, 6.35, top=.85, wide=.3, course=.27)
    for x in (-.7, .7):
        for y in (-.7, .7):
            bar("oak_dark", (x, y, 6.2), (x, y, 7.25), .17, .17, .025)
    for turn in range(4):
        with kit.placed(turn=turned(0, 0, turn * pi / 2)):
            for s in (-1, 1):
                bar("oak_dark", (s * .66, -.7, 6.72), (0, -.7, 7.18), .08, .12, .015)
            block("oak_dark", -.8, -.8, 7.18, .8, -.62, 7.34, .02)
            block("oak_dark", -.8, -.8, 6.32, .8, -.62, 6.46, .02)
    pyramid(0, 0, 1.05, 7.3, 9.3, wide=.22, course=.22)
    finial(0, 0, 9.25, .3, 1.1)
    # ---- the stele with its clock, and a pointed head over it
    block("stone_cut", -1.6, 2.2, .5, 1.6, 2.6, .78, .05)
    slabx("cobble", -1.52, 2.24, .7, 1.52, 2.56, 2.85)
    for s, o in ((-1, 2.235), (1, 2.565)):
        face("stone_cut", (0, o, 0), (1, 0, 0), (0, s, 0), -1.52, 1.52, .78, 2.82, .34, (.4, .75))
    for s in (-1, 1):
        a, b = sorted((s * 1.36, s * 1.66))
        block("stone_cut", a, 2.14, .5, b, 2.66, 2.95, .05)
        round_("stone_cut", s * 1.51, 2.4, [(.2, 2.95), (.13, 3.05), (.11, 3.25), (.015, 3.62)], n=4, start=pi / 4)
    block("stone_cut", -1.7, 2.14, 2.82, 1.7, 2.66, 3.0, .04)
    arch("stone_cut", 0, 1.95, 1.65, .16, 2.08, 2.22, .62, 6)
    flat("stone_cut", [(-1.05, 3.0), (1.05, 3.0), (0, 3.72)], 2.24, 2.56)
    for s in (-1, 1):
        bar("stone_cut", (s * 1.15, 2.4, 2.97), (0, 2.4, 3.82), .46, .14, .03)
    cog("bronze", .2, 10, .06, (0, 2.19, 3.27), FACE_S)
    clock(0, 2.2, 2.05, .7, -1)
    # an iron lamp under the middle of the roof, and offerings at the foot of the stele
    bar("iron_forged", (-2.4, 0, 3.75), (2.4, 0, 3.75), .09, .09, .012)
    lantern(0, 0, 3.3, from_z=3.72)
    for x, r in ((-1.2, .1), (-.95, .07), (-1.35, .06)):
        round_("bronze", x, 2.02, [(r * .6, .5), (r, .56), (r * .55, .68), (r * .75, .74)], n=8)
    for s in (-1, 1):
        for y in (-3.3, 0, 3.3):
            grass(s * 3.75, y + u(-.4, .4), 10, .22)
            grass(y + u(-.4, .4), s * 3.75, 10, .22)


# ------------------------------------------------------------------------------------------------ the watchtower

def plank_floor(x0, y0, x1, y1, z0, z1, along_x=False, surface="oak"):
    """Boards on two joists."""
    lo, hi = (y0, y1) if along_x else (x0, x1)
    n = max(1, round((hi - lo) / .26))
    w = (hi - lo) / n
    for i in range(n):
        a, b = lo + i * w + .007, lo + (i + 1) * w - .007
        if along_x:
            block(surface, x0 + u(0, .025), a, z1 - .07, x1 - u(0, .025), b, z1 + u(-.004, .002), .009, grain=0)
        else:
            block(surface, a, y0 + u(0, .025), z1 - .07, b, y1 - u(0, .025), z1 + u(-.004, .002), .009, grain=1)
    if along_x:
        for x in (x0 + .09, x1 - .09):
            block("oak_dark", x - .08, y0, z0, x + .08, y1, z1 - .07, .014)
        for y in (y0 + .06, y1 - .06):
            block("oak_dark", x0, y - .055, z0 + .02, x1, y + .055, z1 - .072, .012)
    else:
        for y in (y0 + .09, y1 - .09):
            block("oak_dark", x0, y - .08, z0, x1, y + .08, z1 - .07, .014)
        for x in (x0 + .06, x1 - .06):
            block("oak_dark", x - .055, y0, z0 + .02, x + .055, y1, z1 - .072, .012)


def watchtower():
    posts = [(x, y) for x in (-2.6, 2.6) for y in (-2.6, 2.6)]
    for x, y in posts:
        block("oak_dark", x - .2, y - .2, .5, x + .2, y + .2, 8.62, .035)
        block("stone_cut", x - .31, y - .31, FOOT, x + .31, y + .31, .22, .06)
        block("stone_cut", x - .26, y - .26, .22, x + .26, y + .26, .55, .07)
        for z in (.75, 5.5, 8.35):
            block("iron_forged", x - .215, y - .215, z, x + .215, y + .215, z + .09, .012)
    # ---- the frame: rails, crossed braces above head height, knees
    for turn in range(4):
        with kit.placed(turn=turned(0, 0, turn * pi / 2)):
            for z in (2.55, 5.45, 8.35):
                bar("oak_dark", (-2.6, -2.6, z), (2.6, -2.6, z), .18, .24, .02)
            for s in (-1, 1):
                bar("oak", (-2.5 * s, -2.6 + s * .05, 2.66), (2.5 * s, -2.6 + s * .05, 5.32), .13, .13, .018)
                bar("oak_dark", (s * 2.5, -2.6, 1.75), (s * 1.7, -2.6, 2.48), .13, .14, .018)
                bar("oak_dark", (s * 2.5, -2.6, 7.6), (s * 1.55, -2.6, 8.3), .12, .13, .015)
            cog("iron_forged", .3, 10, .08, (0, -2.68, 3.99), FACE_S)
    # ---- first flight, landing, second flight, upper landing
    for k in range(10):
        y0, y1, z = -2.6 + k * .5, -2.1 + k * .5, .3 * (k + 1)
        block("oak", 3.03, y0 - .04, z - .08, 4.57, y1 - .005, z, .014, grain=0)
        face("oak_dark", (4.53, 0, 0), (0, 1, 0), (1, 0, 0), y0, y1, .1, z - .08, z, (.5, .5), c=.012) if z > .3 else None
        slabx("oak_dark", 3.07, y1 - .09, .0, 4.5, y1 - .04, z - .08)
    for x in (3.02, 4.58):
        bar("oak_dark", (x, -2.62, .12), (x, 2.42, 3.1), .1, .26, .016)
        for k in (1, 4, 7):
            y = -2.35 + k * .5
            block("stone_cut", x - .14, y - .14, FOOT, x + .14, y + .14, .14, .04)
    slabx("stone_cut", 3.02, -2.65, FOOT, 4.58, 2.4, .1)
    plank_floor(3.0, 2.4, 6.4, 4.0, 2.7, 3.0, along_x=False)
    for x, y, top in ((6.2, 3.8, 2.72), (6.2, -2.4, 5.72), (3.2, 3.8, 2.72)):
        if x == 3.2:
            bar("oak_dark", (2.75, 2.75, 1.9), (3.8, 3.7, 2.75), .15, .15, .018)
            continue
        block("oak_dark", x - .15, y - .15, .3, x + .15, y + .15, top, .028)
        block("stone_cut", x - .24, y - .24, FOOT, x + .24, y + .24, .34, .055)
        for s in (-1, 1):
            bar("oak_dark", (x, y, top - .8), (x, y + s * .65, top - .02), .1, .12, .014) if y + s * .65 < 4 else None
    for k in range(10):
        y0, y1, z = 1.9 - k * .5, 2.4 - k * .5, 3.3 + .3 * k
        block("oak", 4.83, y0 + .005, z - .08, 6.37, y1 + .04, z, .014, grain=0)
        slabx("oak_dark", 4.87, y0 + .04, z - .3, 6.33, y0 + .09, z - .08)
    for x in (4.84, 6.36):
        bar("oak_dark", (x, 2.42, 3.02), (x, -2.62, 6.02), .1, .26, .016)
    plank_floor(3.0, -4.2, 6.4, -2.6, 5.7, 6.0, along_x=True)
    plank_floor(3.0, -2.6, 4.8, -1.6, 5.7, 6.0, along_x=False)
    for x, y in ((6.2, -4.0), (3.4, -4.0)):
        bar("oak_dark", (2.75, -2.65, 4.3), (x, y, 5.75), .14, .15, .016)
    # ---- the deck and its rail
    plank_floor(-3.0, -3.0, 3.0, 3.0, 5.7, 6.0, along_x=True)
    for x in (-1.0, 1.0):
        block("oak_dark", x - .1, -3.0, 5.5, x + .1, 3.0, 5.72, .016)
    for x0, y0, x1, y1 in ((-3, 2.8, 3, 3), (-3, -3, -2.8, 2.8), (2.8, -1.6, 3, 2.8), (-2.8, -3, 1.6, -2.8)):
        ax = x1 - x0 > y1 - y0
        a, b, cc = (x0, x1, (y0 + y1) / 2) if ax else (y0, y1, (x0 + x1) / 2)
        p = lambda t, z: (t, cc, z) if ax else (cc, t, z)
        n = max(2, round((b - a) / 1.4))
        for i in range(n + 1):
            t = a + .08 + (b - a - .16) * i / n
            bar("oak_dark", p(t, 6.0), p(t, 7.02), .13, .13, .02)
            if i < n:
                t2 = a + .08 + (b - a - .16) * (i + 1) / n
                bar("oak", p(t + .05, 6.12), p(t2 - .05, 6.82), .06, .08, .01)
                bar("oak", p(t2 - .05, 6.12), p(t + .05, 6.82), .06, .08, .01)
        bar("oak_dark", p(a, 6.93), p(b, 6.93), .16, .12, .025)
        bar("oak", p(a, 6.1), p(b, 6.1), .08, .1, .012)
    # ---- the roof with a gable of brackets, spire and vane
    for turn in range(4):
        with kit.placed(turn=turned(0, 0, turn * pi / 2)):
            bar("oak_dark", (-3.0, -2.75, 8.6), (3.0, -2.75, 8.6), .2, .2, .02)
            for x in (-1.9, -.95, 0, .95, 1.9):
                bar("oak_dark", (x, -2.6, 8.62), (x, -3.35, 8.58), .1, .14, .014)
    pyramid(0, 0, 3.45, 8.68, 10.6, "slate", top=1.45, wide=.32, course=.28)
    pyramid(0, 0, 1.75, 10.55, 13.2, "slate", wide=.26, course=.26)
    for s, rot in ((-1, 0), (1, pi)):
        with kit.placed(turn=turned(0, 0, rot)):
            flat("oak", [(-.75, 9.2), (.75, 9.2), (0, 10.35)], -3.0, -2.2)
            cog("bronze", .27, 12, .07, (0, -3.04, 9.62), FACE_S)
            for q in (-1, 1):
                bar("oak_dark", (q * .92, -3.1, 9.12), (0, -3.1, 10.55), .1, .15, .02)
            slope((-.9, -3.15, 9.16), (0, -3.15, 10.58), (0, -1.45, 10.58), (-.9, -2.7, 9.16), wide=.22, course=.22)
            slope((0, -3.15, 10.58), (.9, -3.15, 9.16), (.9, -2.7, 9.16), (0, -1.45, 10.58), wide=.22, course=.22)
    finial(0, 0, 13.15, .36, 1.2)
    bar("oak_dark", (-2.6, 0, 8.45), (2.6, 0, 8.45), .14, .18, .016)
    lantern(0, 0, 8.05, from_z=8.4)
    # an alarm bell, and a pennant from the eave
    round_("bronze", 0, -1.6, [(.3, 7.55), (.25, 7.62), (.19, 7.95), (.1, 8.06), (.04, 8.1)], n=12)
    bar("oak_dark", (-2.6, -1.6, 8.25), (2.6, -1.6, 8.25), .14, .14, .016)
    bar("iron_forged", (0, -1.6, 8.05), (0, -1.6, 8.2), .05, .05, 0)


# ------------------------------------------------------------------------------------------------ small goods

def barrel(x, y, h=.95, wide=.62, z=0.0, lying=False):
    r = wide / 2
    prof = [(r * .86, 0), (r * .99, h * .2), (r * 1.07, h * .5), (r * .99, h * .8), (r * .86, h)]
    move = (x, y, z) if not lying else (x - h / 2, y, z + r)
    with kit.placed(move, turned(0, pi / 2, 0) if lying else None):
        round_("oak", 0, 0, prof, n=12)
        for t, q in ((.08, .93), (.27, 1.05), (.73, 1.05), (.92, .93)):
            round_("iron_forged", 0, 0, [(r * q * .995, h * t - .03), (r * q + .014, h * t - .025), (r * q + .014, h * t + .025), (r * q * .995, h * t + .03)], n=12)
        round_("oak_dark", 0, 0, [(r * .8, h - .01), (r * .8, h + .012)], n=12)


def crate(x0, y0, x1, y1, h, z=0.0):
    block("oak", x0 + .06, y0 + .06, z, x1 - .06, y1 - .06, z + h - .05, .012)
    for x in (x0, x1 - .1):
        for y in (y0, y1 - .1):
            block("oak_dark", x, y, z - .02, x + .1, y + .1, z + h, .016)
    for zz in (z + .06, z + h - .12):
        for y in (y0 + .015, y1 - .075):
            block("oak_dark", x0 + .02, y, zz, x1 - .02, y + .06, zz + .09, .01)
        for x in (x0 + .015, x1 - .075):
            block("oak_dark", x, y0 + .02, zz, x + .06, y1 - .02, zz + .09, .01)
    for i in range(4):
        w = (x1 - x0 - .06) / 4
        block("oak", x0 + .03 + i * w + .006, y0 + .03, z + h - .06, x0 + .03 + (i + 1) * w - .006, y1 - .03, z + h - .01, .008, grain=1)
    for s, y in ((1, y0 + .03), (-1, y1 - .03)):
        bar("oak_dark", (x0 + .1, y, z + .1), (x1 - .1, y, z + h - .1), .09, .03, .008)


def sack(x, y, wx, wy, z=0.0, surface="linen"):
    h = .36
    rings = []
    for q, t in ((.8, 0), (1.0, .28), (.96, .6), (.72, .88), (.4, 1.0)):
        rings.append([(x + wx / 2 * q * math.copysign(abs(math.cos(a)) ** .6, math.cos(a)) * (1 + u(-.06, .06)),
                       y + wy / 2 * q * math.copysign(abs(math.sin(a)) ** .6, math.sin(a)) * (1 + u(-.06, .06)),
                       z + h * t - .01) for a in (2 * pi * i / 10 for i in range(10))])
    loft(surface, rings)
    round_(surface, x + wx * .46, y, [(.035, z + .16), (.025, z + .22), (.075, z + .32)], n=6, jit=.2)


def wheel(x, y, z, r=.62, broken_=(), thick=.11, rim="oak_dark"):
    """A spoked wheel in x, z, its axle along y."""
    n = 14
    for i in range(n):
        if i in broken_:
            continue
        a, b = 2 * pi * i / n + .012, 2 * pi * (i + 1) / n - .012
        flat(rim, [(x + q * r * math.cos(t), z + q * r * math.sin(t)) for q, t in ((.84, a), (1.0, a), (1.0, b), (.84, b))], y - thick / 2, y + thick / 2)
        flat("iron_forged", [(x + q * r * math.cos(t), z + q * r * math.sin(t)) for q, t in ((1.0, a), (1.035, a), (1.035, b), (1.0, b))],
             y - thick * .4, y + thick * .4)
    for i in range(8):
        a = 2 * pi * i / 8 + .2
        long = .86 if (i * n // 8) not in broken_ else u(.35, .6)
        bar("oak", (x, y, z), (x + long * r * math.cos(a), y, z + long * r * math.sin(a)), .065, .06, .012)
    loft("oak_dark", [[(x + .13 * math.cos(2 * pi * i / 10), y + d, z + .13 * math.sin(2 * pi * i / 10)) for i in range(10)] for d in (-.11, .11)])
    loft("iron_forged", [[(x + .06 * math.cos(2 * pi * i / 8), y + d, z + .06 * math.sin(2 * pi * i / 8)) for i in range(8)] for d in (-.15, .15)])


def cart(cx, cy, broken_=False):
    """The two-wheeled cart of the specs: 2.4 m long, 1.2 wide, its bed 0.77 up."""
    for k in range(5):
        y = cy - .6 + k * .24
        short = u(.2, .7) if broken_ and k in (0, 3) else 0
        block("oak", cx - 1.2, y + .012, .73, cx + 1.2 - short, y + .228, .815, .012, grain=0)
    for x in (cx - 1.05, cx - .35, cx + .35, cx + 1.05):
        block("oak_dark", x - .05, cy - .66, .64, x + .05, cy + .66, .73, .012)
    for s in (-1, 1):
        for z in (.93, 1.14):
            if broken_ and s < 0 and z > 1:
                bar("oak", (cx - 1.2, cy + s * .6, z), (cx + .1, cy + s * .72, .95), .08, .12, .012)
                continue
            block("oak", cx - 1.2, cy + s * .6 - .035, z - .065, cx + 1.2, cy + s * .6 + .035, z + .065, .012, grain=0)
        for k in range(4):
            x = cx - 1.14 + k * .76
            bar("oak_dark", (x, cy + s * .66, .64), (x, cy + s * .66, 1.28), .09, .085, .016)
            bar("iron_forged", (x, cy + s * .71, .68), (x, cy + s * .71, .84), .05, .02, 0)
    block("oak_dark", cx - 1.25, cy - .62, .82, cx - 1.17, cy + .62, 1.15, .014)
    bar("iron_forged", (cx, cy - .9, .62), (cx, cy + .9, .62), .09, .09, .014)
    wheel(cx, cy - .8, .62)
    wheel(cx, cy + .8, .62, broken_=(2, 3, 4) if broken_ else ())


# ------------------------------------------------------------------------------------------------ the wreck

def wreck():
    cart(-3.2, 2.4, True)
    for x, y, a in ((-1.9, 1.5, .3), (-2.4, 3.6, -.5), (-4.7, 1.4, 1.2)):      # what broke off
        bar("oak", (x, y, .05), (x + .8 * math.cos(a), y + .8 * math.sin(a), .07), .14, .05, .01)
    for x0, y0, x1, y1, h in ((1.6, 2.0, 5.4, 2.35, .3), (2.2, 3.0, 4.6, 3.3, .22), (-5.0, -3.0, -4.6, .6, .28)):
        ax = x1 - x0 > y1 - y0
        cy, cx = (y0 + y1) / 2, (x0 + x1) / 2
        r = min(x1 - x0, y1 - y0) / 2
        ends = ((x0, cy), (x1, cy)) if ax else ((cx, y0), (cx, y1))
        (p, q), (s, t) = ends
        bar("oak_dark", (p, q, h - r * .9), (s, t, h - r * .9), r * 1.7, r * 1.7, r * .45)
        for k in (.12, .55, .86):
            m = (p + (s - p) * k, q + (t - q) * k, h - r * .9)
            bar("iron_forged", m, (m[0] + (.09 if ax else 0), m[1] + (0 if ax else .09), m[2]), r * 1.78, r * 1.78, r * .46)
        for _ in range(4):      # splinters at the broken end
            bar("oak", (s, t, h - r), (s + (u(.15, .35) if ax else u(-.1, .1)), t + (u(-.1, .1) if ax else u(.15, .35)), h - r + u(-.05, .15)), .04, .03, 0)
    for x, y in ((3.4, -2.6), (4.3, -1.8), (-3.6, -3.4)):
        crate(x - .375, y - .375, x + .375, y + .375, .75)
    barrel(2.4, -3.6)
    barrel(-2.0, 4.6, .7)
    for x, y, wx, wy in ((-4.4, 4.0, .56, .38), (4.8, .2, .6, .4), (.6, 4.8, .52, .36)):
        sack(x, y, wx, wy)
    # spilled goods: gears, ingots, a torn cloth over the fallen beams
    for x, y, r, tilt in ((-3.9, -2.2, .24, .08), (-3.3, -2.5, .17, -.1), (2.9, -1.6, .2, .05), (-1.4, 3.7, .2, .0), (3.9, 1.3, .28, .12)):
        cog("bronze", r, 12, .06, (x, y, .05), turned(tilt, 0, u(0, 3)))
    cog("bronze", .36, 16, .07, (4.02, -2.21, .34), turned(pi / 2 - .3, 0, -.6))
    for k in range(9):
        x, y = 1.9 + u(-.7, .7), -2.6 + u(-.5, .5)
        block("iron_forged", x - .14, y - .06, -.01, x + .14, y + .06, .07, .03, turn=u(0, 3))
    pts, faces = [], []
    for i in range(9):
        for j in range(5):
            x, y = 2.5 + i * .22, 1.75 + j * .24
            z = .34 * math.exp(-((y - 2.17) / .3) ** 2) + .02 + u(-.01, .025)
            pts.append((x + u(-.03, .03), y + (u(-.1, .1) if j in (0, 4) else 0), z))
    for i in range(8):
        for j in range(4):
            a = i * 5 + j
            faces += [(a, a + 5, a + 6, a + 1)]
    sheet("linen", pts, faces)
    d = random.Random(9)
    for _ in range(60):
        x, y = d.uniform(-5.4, 5.4), d.uniform(-4.4, 5.2)
        if abs(x) > 1.2 or abs(y) > 1.2:
            if d.random() < .5:
                bar("oak", (x, y, .012), (x + d.uniform(-.25, .25), y + d.uniform(-.25, .25), .02), .05, .02, 0)
            else:
                grass(x, y, 7, .22)


# ------------------------------------------------------------------------------------------------ the old workshop

def framed(a, b, c0, c1, axis, door=False):
    """A wall of the workshop from a to b along x (axis 0) or y, c0..c1 across: a stone base, a timber frame
    with plaster between above."""
    def P(t, c, z):
        return (t, c, z) if axis == 0 else (c, t, z)

    def box_(surface, t0, t1, d0, d1, z0, z1, ch=.015):
        p, q = P(t0, d0, z0), P(t1, d1, z1)
        block(surface, min(p[0], q[0]), min(p[1], q[1]), z0, max(p[0], q[0]), max(p[1], q[1]), z1, ch)

    p, q = P(a, c0, 0), P(b, c1, 0)
    masonry(min(p[0], q[0]), min(p[1], q[1]), max(p[0], q[0]), max(p[1], q[1]), 0, 1.2, sides="NSEW", course=.3, top=False)
    box_("stone_cut", a - .02, b + .02, c0 - .035, c1 + .035, 1.18, 1.3, .03)
    box_("lime", a + .03, b - .03, c0 + .075, c1 - .075, 1.3, 3.05, .005)
    for s, c in ((0, c0), (1, c1)):
        d0, d1 = (c + .012, c + .1) if s == 0 else (c - .1, c - .012)
        n = max(1, round((b - a) / 1.45))
        w = (b - a) / n
        for i in range(n + 1):
            t = min(b - .09, max(a + .09, a + i * w))
            box_("oak_dark", t - .085, t + .085, d0, d1, 1.3, 3.0)
        for z0, z1 in ((1.3, 1.42), (2.1, 2.24), (3.0, 3.2)):
            box_("oak_dark", a, b, d0 - .006 * (1 - s), d1 + .006 * s, z0, z1)
        mid = (d0 + d1) / 2
        for i in range(n):
            t0, t1 = a + i * w + .12, a + (i + 1) * w - .12
            if i % 2 == 0:
                bar("oak_dark", P(t0, mid, 2.26), P(t1, mid, 2.98), .09, .11, .012)
                bar("oak_dark", P(t1, mid, 1.44), P(t0, mid, 2.08), .09, .11, .012)
            else:
                bar("oak_dark", P(t1, mid, 2.26), P(t0, mid, 2.98), .09, .11, .012)
    box_("oak_dark", a - .03, b + .03, c0 - .03, c1 + .03, 3.18, 3.34, .025)


def old_workshop():
    framed(-5.5, 5.5, 4.0, 4.5, 0)
    framed(-2.0, 4.0, -5.5, -5.0, 1)
    framed(-2.0, 4.0, 5.0, 5.5, 1)
    for x in (-5.25, 0, 5.25):
        block("oak_dark", x - .175, -3.575, .4, x + .175, -3.225, 3.2, .03)
        block("stone_cut", x - .25, -3.65, FOOT, x + .25, -3.15, .45, .07)
        for s in (-1, 1):
            if abs(x + s * .8) < 5.5:
                bar("oak_dark", (x, -3.4, 2.35), (x + s * .8, -3.4, 3.05), .13, .14, .016)
    bar("oak_dark", (-5.6, -3.4, 3.2), (5.6, -3.4, 3.2), .26, .26, .03)
    for x in (-5.25, 5.25):
        bar("oak_dark", (x, -3.4, 3.22), (x, 4.25, 3.22), .2, .22, .02)
    bar("oak_dark", (0, -3.4, 3.22), (0, .9, 3.22), .18, .2, .02)
    # ---- the roof: ridge east to west; the back of the eastern part has fallen in
    yr, zr, ye, yn, ze = .55, 6.0, -3.9, 4.95, 3.28
    slope((-5.95, ye, ze), (5.95, ye, ze), (5.95, yr, zr), (-5.95, yr, zr), wide=.34, course=.3)
    slope((-1.45, yn, ze), (-5.95, yn, ze), (-5.95, yr, zr), (-1.45, yr, zr), wide=.34, course=.3)

    def back_z(y):
        return zr + (ze - zr) * (y - yr) / (yn - yr)
    # ragged remains along the break
    for x0, x1, ylow in ((-1.45, -1.0, 2.6), (-1.0, -.55, 1.9), (-.55, -.15, 1.2), (4.3, 5.0, 1.7), (5.0, 5.95, 3.1)):
        slope((x1, ylow, back_z(ylow)), (x0, ylow, back_z(ylow)), (x0, yr, zr), (x1, yr, zr), wide=.3, course=.28)
    for k in range(13):
        x = -5.75 + k * .958
        bar("oak_dark", (x, ye + .1, ze - .02), (x, yr, zr - .08), .1, .14, .014)
        snapped = x > -1.45
        end = yn - .1 if not snapped or k % 3 != 1 else 2.6
        bar("oak_dark", (x, yr, zr - .08), (x, end, back_z(end) - .08), .1, .14, .014)
    bar("oak_dark", (-5.95, yr, zr - .14), (5.95, yr, zr - .14), .18, .22, .02)
    bar("oak_dark", (-1.3, 2.75, back_z(2.75) - .14), (5.9, 2.75, back_z(2.75) - .14), .13, .16, .016)
    for x in (-5.92, -4.0, -2.0, 0.0, 2.0, 4.0, 5.92):
        round_("slate", x, yr, [(.11, zr - .02), (.11, zr + .07), (.02, zr + .14)], n=4, start=pi / 4)
    bar("slate", (-5.95, yr, zr + .02), (5.95, yr, zr + .02), .24, .12, .04)
    for x in (-5.25, 5.25):
        for y in (-3.4, .55, 4.25):
            top = zr - .25 if y == .55 else 3.4
            bar("oak_dark", (x, y, 3.2), (x, y, top), .17, .17, .02)
        bar("oak_dark", (x, -1.45, 3.25), (x, -1.45, 4.55), .13, .13, .016)
        bar("oak_dark", (x, -3.3, 4.3), (x, 4.15, 4.3), .15, .17, .018)
        for s, y in ((-1, -3.4), (1, 4.25)):
            bar("oak_dark", (x, y - s * .1, 3.35), (x, .55, 5.6), .14, .16, .018)
        # boarded gable over the walls
        for i in range(18):
            y = -2.9 + i * .385
            h = (zr - .3) - abs(y - yr) * (zr - ze) / (yr - ye)
            if h > 3.5 and not (x > 0 and y > 1.6 and i % 2):
                block("oak", x - .035, y - .18, 3.3, x + .035, y + .18, h, .012)
        s = -1 if x < 0 else 1
        cog("oak_dark", .42, 14, .1, (x + s * .09, .55, 4.95), FACE_W if s < 0 else FACE_E)
    # ---- the hearth with its hood, the chimney through the roof
    masonry(3.4, 2.6, 5.0, 4.0, 0, 1.0, core="stone_cut", course=.33, top=False)
    for x0, y0, x1, y1 in ((3.35, 2.55, 5.0, 2.85), (3.35, 2.85, 3.7, 4.0), (4.7, 2.85, 5.0, 4.0)):
        block("stone_cut", x0, y0, .96, x1, y1, 1.08, .025)
    for i in range(30):
        x, y = u(3.75, 4.65), u(2.9, 3.4)
        block("iron_forged", x - .07, y - .06, .98, x + .07, y + .06, u(1.02, 1.1), .03, jit=.02, turn=u(0, 3))
    masonry(3.9, 3.2, 4.8, 4.0, 1.0, 6.45, course=.3, top=False, foot=False)
    hexa("stone_cut", [(3.55, 2.72, 1.85), (4.95, 2.72, 1.85), (4.95, 3.3, 1.85), (3.55, 3.3, 1.85),
                       (3.9, 3.2, 2.6), (4.8, 3.2, 2.6), (4.8, 3.3, 2.6), (3.9, 3.3, 2.6)])
    bar("iron_forged", (3.55, 2.72, 1.85), (4.95, 2.72, 1.85), .09, .09, .012)
    block("stone_cut", 3.8, 3.1, 6.45, 4.9, 4.1, 6.65, .04)
    for x in (4.1, 4.6):
        round_("slate", x, 3.6, [(.15, 6.65), (.12, 7.05), (.14, 7.1)], n=8)
    # ---- the bench with its vice, tools on the wall, gears left over
    block("oak", -4.6, 3.0, .76, -1.6, 4.0, .9, .025, grain=0)
    for x in (-4.45, -3.1, -1.75):
        for y in (3.1, 3.9):
            block("oak_dark", x - .09, y - .09, 0, x + .09, y + .09, .76, .016)
    block("oak", -4.5, 3.12, .2, -1.7, 3.9, .28, .012, grain=0)
    block("oak_dark", -4.5, 3.04, .56, -1.7, 3.1, .76, .012)
    for x in (-4.3, -3.55, -2.35, -1.9):
        barrel(x, 3.5, .3, .26, .28) if x < -3 else crate(x - .18, 3.3, x + .18, 3.7, .3, .28)
    block("iron_forged", -2.0, 2.94, .9, -1.78, 3.18, 1.07, .025)
    cog("bronze", .24, 14, .05, (-3.7, 3.45, .93))
    cog("bronze", .15, 10, .05, (-3.15, 3.25, .93))
    for x, y in ((-2.8, 3.4), (-2.6, 3.75)):
        bar("oak", (x, y, .93), (x + .28, y - .15, .93), .045, .045, .012)
        block("iron_forged", x + .25, y - .22, .9, x + .33, y - .06, .98, .015)
    bar("oak_dark", (-4.9, 3.97, 1.9), (-2.0, 3.97, 1.9), .05, .07, .01)
    for x in (-4.6, -4.15, -3.7, -3.2, -2.75, -2.3):
        long = u(.3, .55)
        bar("oak", (x, 3.93, 1.88), (x, 3.93, 1.88 - long), .045, .045, .01)
        block("iron_forged", x - u(.06, .13), 3.89, 1.88 - long - .1, x + u(.04, .1), 3.97, 1.88 - long + .02, .012)
    clock(-1.0, 3.99, 2.4, .6, -1)
    for x, z, r in ((1.0, 2.45, .5), (1.72, 2.0, .28), (2.6, 2.6, .34)):
        cog("oak", r, int(r * 30), .09, (x, 3.93, z), FACE_S)
    # ---- the anvil on its block
    round_("oak_dark", 2.6, -.4, [(.27, -.2), (.24, .5), (.22, .55)], n=10)
    block("iron_forged", 2.42, -.55, .55, 2.8, -.25, .63, .025)
    block("iron_forged", 2.5, -.5, .62, 2.72, -.3, .7, .02)
    block("iron_forged", 2.3, -.575, .69, 2.86, -.225, .82, .025)
    loft("iron_forged", [[(2.85, -.55, .7), (2.85, -.25, .7), (2.85, -.25, .815), (2.85, -.55, .815)],
                         [(3.12, -.41, .77), (3.12, -.39, .77), (3.12, -.39, .8), (3.12, -.41, .8)]])
    # ---- the fallen beam, rubble, a barrel, and a winch hanging from a truss
    bar("oak_dark", (.5, 1.75, .11), (3.6, 1.75, .11), .3, .28, .035)
    for x0, y0, x1, y1, h in [(a, b, c, d, f) for k, a, b, e, c, d, f in boxes("place_old_workshop") if k == "stone" and f < .5]:
        rock("stone_cut", x0, y0, x1, y1, h)
    for k in range(14):
        x, y = u(.2, 3.0), u(1.2, 3.8)
        block("slate", x - .14, y - .1, -.02, x + .14, y + .1, .035, .012, turn=u(0, 3))
    barrel(-4.3, -1.0)
    round_("bronze", 0, -.7, [(.09, 2.6), (.09, 2.75)], n=10)
    bar("iron_forged", (0, -.7, 2.75), (0, -.7, 3.15), .025, .025, 0)
    lantern(-2.6, -3.4, 2.55, wall=(-2.6, -3.4, 3.1))
    for x in range(-7, 8):
        for y in range(-4, 6):
            px, py = x * .72, y * .74 - .1
            if -4.9 < px < 4.9 and -3.0 < py < 3.9 and u(0, 1) < .5 and not (3.2 < px and py > 2.4) and not (-4.8 < px < -1.4 and py > 2.8):
                flag(px, py, .37, .37, .025)


# ------------------------------------------------------------------------------------------------ the visitor gate

def visitor_gate():
    for s in (-1, 1):
        cx = s * 4
        x0, x1 = cx - 1.1, cx + 1.1
        masonry(x0, -1.1, x1, 1.1, 0, 4.82, core="stone_cut", course=.34, top=False)
        for x in (x0, x1):                      # corner stones, long and short
            for y in (-1.1, 1.1):
                for i in range(14):
                    lx, ly = (.46, .3) if i % 2 else (.3, .46)
                    block("stone_cut", min(x + .03 * (-1 if x == x0 else 1), x - math.copysign(lx, x - cx)), min(y + .03 * math.copysign(1, y), y - math.copysign(ly, y)),
                          i * .34 + .008, max(x + .03 * (-1 if x == x0 else 1), x - math.copysign(lx, x - cx)),
                          max(y + .03 * math.copysign(1, y), y - math.copysign(ly, y)), i * .34 + .332, .03)
        for z, out in ((0, .1), (.34, .06), (2.9, .07), (4.76, .09), (4.9, .14)):
            h = .34 if z < 1 else .14
            for side in range(4):
                with kit.placed((cx, 0, 0), turned(0, 0, side * pi / 2)):
                    for p, q in ((-1.1 - out, 0), (0, 1.1 + out)):
                        block("stone_cut", p + .006, -1.1 - out, z, q - .006, -.95, z + h, .035)
        slabx("cobble", x0 + .1, -1.0, 4.8, x1 - .1, 1.0, 5.02)
        for side in range(4):               # pointed windows and a gear above them
            with kit.placed((cx, 0, 0), turned(0, 0, side * pi / 2)):
                if side % 2 == 0 or (side == 1) == (s > 0):
                    flat("oak_dark", [(-.2, 1.5), (.2, 1.5), (.2, 2.15), (0, 2.45), (-.2, 2.15)], -1.125, -1.0)
                    arch("stone_cut", 0, 2.1, .42, .13, -1.19, -1.05, .95, 4)
                    for q in (-1, 1):
                        block("stone_cut", q * .21 - (.13 if q < 0 else 0), -1.19, 1.45, q * .21 + (.13 if q > 0 else 0), -1.05, 2.1, .02)
                    block("stone_cut", -.45, -1.2, 1.32, .45, -1.05, 1.46, .03)
                    bar("iron_forged", (0, -1.14, 1.5), (0, -1.14, 2.4), .03, .03, 0)
                cog("bronze", .34, 14, .08, (0, -1.13, 3.95), FACE_S)
        for a in (-.8, .8):
            for b in (-.8, .8):
                block("stone_cut", cx + a - .25, b - .25, 5.0, cx + a + .25, b + .25, 5.6, .05)
        # a lantern storey of timber under a steep spire
        for a in (-.8, .8):
            for b in (-.8, .8):
                bar("oak_dark", (cx + a, b, 5.55), (cx + a, b, 6.55), .2, .2, .03)
        for side in range(4):
            with kit.placed((cx, 0, 0), turned(0, 0, side * pi / 2)):
                for q in (-1, 1):
                    bar("oak_dark", (q * .75, -.82, 5.95), (0, -.82, 6.45), .09, .12, .015)
                block("oak_dark", -1.0, -.95, 6.45, 1.0, -.7, 6.65, .025)
        pyramid(cx, 0, 1.38, 6.62, 9.4, wide=.24, course=.24)
        finial(cx, 0, 9.35, .28, 1.1)
        # the low walls, their coping and a pier at the end
        a, b = sorted((s * 5.1, s * 7.5))
        masonry(a, -.4, b, .4, 0, 2.02, sides="NS", course=.34, top=False)
        line = cuts(a, b, .5, .8)
        for p, q in zip(line, line[1:]):
            loft("stone_cut", [[(x, -.47, 2.0), (x, .47, 2.0), (x, .47, 2.1), (x, 0, 2.32), (x, -.47, 2.1)] for x in (p + .006, q - .006)])
        e = s * 7.5
        block("stone_cut", min(e, e - s * .5), -.46, -.3, max(e, e - s * .5), .46, 2.34, .06)
        round_("stone_cut", e - s * .25, 0, [(.36, 2.34), (.3, 2.46), (.02, 2.86)], n=4, start=pi / 4)
        for y in (-.43, .43):
            for x in (s * 5.8, s * 6.7):
                arch("stone_cut", x, 1.05, .46, .1, y - .06, y + .06, .9, 3)
    # ---- the beam across, braced by a pointed arch of timber, roofed
    block("oak_dark", -2.9, -.5, 3.8, 2.9, .5, 4.6, .06, grain=0)
    for y in (-.38, .38):
        for q in (-1, 1):
            pts = [(q * 2.92, 2.2), (q * 2.72, 2.95), (q * 2.25, 3.42), (q * 1.45, 3.76), (q * .6, 3.86)]
            for p0, p1 in zip(pts, pts[1:]):
                bar("oak_dark", (p0[0], y, p0[1]), (p1[0], y, p1[1]), .2, .18, .025)
            bar("oak", (q * 2.82, y, 3.8), (q * 2.3, y, 3.4), .13, .12, .015)
        block("stone_cut", -2.98, y - .16, 1.95, -2.8, y + .16, 2.3, .04)
        block("stone_cut", 2.8, y - .16, 1.95, 2.98, y + .16, 2.3, .04)
    for x in (-2.4, -1.4, 1.4, 2.4):
        for y in (-.52, .52):
            block("iron_forged", x - .08, y - .02, 3.82, x + .08, y + .02, 4.58, .006)
    for f, y in ((-1, -.5), (1, .5)):
        clock(0, y + f * .05, 4.2, .55, f)
    for x in (-2.7, -1.35, 0, 1.35, 2.7):
        bar("oak_dark", (x, 0, 4.55), (x, 0, 5.4), .14, .14, .02)
        for s in (-1, 1):
            bar("oak_dark", (x, 0, 5.35), (x, s * .78, 4.62), .09, .11, .012)
    for y in (-.48, .48):
        bar("oak_dark", (-2.9, y, 4.72), (2.9, y, 4.72), .1, .12, .015)
        for x in (-2.0, -.7, .7, 2.0):
            cog("oak", .22, 10, .06, (x, y * .2, 4.95), FACE_S)
    slope((-2.92, -.86, 4.62), (2.92, -.86, 4.62), (2.92, 0, 5.55), (-2.92, 0, 5.55), wide=.26, course=.22)
    slope((2.92, .86, 4.62), (-2.92, .86, 4.62), (-2.92, 0, 5.55), (2.92, 0, 5.55), wide=.26, course=.22)
    bar("oak_dark", (-2.92, 0, 5.57), (2.92, 0, 5.57), .16, .12, .03)
    cog("bronze", .34, 14, .07, (0, 0, 6.0), FACE_S)
    for s in (-1, 1):
        lantern(s * 2.62, -1.3, 2.95, wall=(s * 2.95, -1.08, 3.5))
    # worn paving through the gate
    for i in range(-3, 4):
        for j in range(-4, 5):
            flag(i * .76 + (j % 2) * .2, j * .7, .4, .37, .025)


# ------------------------------------------------------------------------------------------------ the stone circle

def menhir(cx, cy, wx, wy, high, cap, toward):
    """A rough standing stone: wx wy at the foot, a cap that rounds to its top at high + cap."""
    n = 10
    def r(z, qx, qy, dx=0, dy=0):
        out = []
        for i in range(n):
            a = 2 * pi * (i + .5) / n
            c, s = math.cos(a), math.sin(a)
            k = 1 / max(abs(c), abs(s)) ** .65
            j = 1 + u(-.07, .05)
            out.append((cx + dx + c * k * qx / 2 * j, cy + dy + s * k * qy / 2 * j, z + (u(-.07, .07) if z > 0 else 0)))
        return out
    top = high + cap
    lean = (u(-.04, .04), u(-.04, .04))
    loft("stone_cut", [r(FOOT, wx, wy), r(.1, wx * 1.04, wy * 1.04), r(high * .35, wx * .96, wy * .93), r(high * .68, wx * .93, wy * .9, *lean),
                       r(high * .95, wx * .82, wy * .8, *lean), r(top - .05, wx * .6, wy * .55, *lean), r(top + .06, wx * .26, wy * .24, *lean)])
    for _ in range(3):
        a = u(0, 2 * pi)
        leaves((cx + math.cos(a) * wx * .47, cy + math.sin(a) * wy * .47, u(.15, 1.3)), (.2, .3), 16, (math.cos(a), math.sin(a), .15), .07)


def stone_circle():
    rows = boxes("place_stone_circle")
    lintels = []
    stones = {}
    for k, x0, y0, z0, x1, y1, z1 in rows:
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        r = math.hypot(cx, cy)
        if k == "stone" and r > 6 and x1 - x0 > 2:          # the fallen ones
            for p, q, zz in ((x0, x0 + (x1 - x0) * .66, z1), (x0 + (x1 - x0) * .69, x1, z1 * .8)):
                block("stone_cut", p, y0 + .04, -.3, q, y1 - .04, zz, .2, jit=.08, turn=u(-.04, .04))
            leaves((cx, cy, z1 + .01), (1.0, .4), 40, (0, 0, 1), .08)
        elif k == "stone" and r > 6:
            if z0 < 0:
                stones[(round(cx, 1), round(cy, 1))] = [cx, cy, x1 - x0, y1 - y0, z1, .25]
        elif k == "pillar" and x1 - x0 < 1.2:
            menhir(cx, cy, x1 - x0, y1 - y0, z1 - .28, .2, (-cx, -cy))
        elif k == "pillar" and x1 - x0 > 4:
            lintels.append((x0, y0, z0, x1, y1, z1))
        elif k in ("stone", "wall") and r < 6 and z1 < .5:
            rock("stone_cut", x0, y0, x1, y1, z1)
    for cx, cy, wx, wy, high, cap in stones.values():
        menhir(cx, cy, wx, wy, high, cap, (-cx, -cy))
        # on its inner face a carved arch with a cog in bronze
        a = math.atan2(-cx, -cy)
        with kit.placed((cx, cy, 0), turned(0, 0, -a + pi)):
            d = max(wx, wy) * .47
            cog("bronze", .2, 10, .1, (0, -d, 1.55), FACE_S, spokes=4)
            arch("stone_cut", 0, 1.6, .5, .08, -d - .05, -d + .1, .95, 4)
            for s in (-1, 1):
                bar("stone_cut", (s * .29, -d - .01, .75), (s * .29, -d - .01, 1.62), .08, .08, .012)
    for x0, y0, z0, x1, y1, z1 in lintels:
        block("stone_cut", x0, y0 + .02, z0 - .04, x1, y1 - .02, z1 + .02, .14, jit=.05)
        cy = (y0 + y1) / 2
        face_y = y0 if cy > 0 else y1
        cog("bronze", .24, 12, .09, (0, face_y, (z0 + z1) / 2), FACE_S if cy > 0 else FACE_N)
        leaves((u(-1, 1), cy, z1 + .03), (.9, .35), 35, (0, 0, 1), .08)
    # the altar: a carved block and on it the dial of a clock, lying, that stopped
    block("stone_cut", 2.1, -1.1, -.3, 3.1, 1.1, .12, .04)
    block("stone_cut", 2.2, -1.0, .12, 3.0, 1.0, .85, .05)
    for y in (-.62, 0, .62):
        with kit.placed((2.2, y, 0), turned(0, 0, -pi / 2)):
            arch("stone_cut", 0, .45, .34, .06, -.05, .02, .9, 3)
            for s in (-1, 1):
                bar("stone_cut", (s * .2, -.02, .18), (s * .2, -.02, .46), .06, .06, .01)
    block("stone_cut", 1.95, -1.3, .85, 3.25, 1.3, 1.05, .05)
    with kit.placed((2.6, 0, 1.04), turned(-pi / 2)):
        clock(0, 0, 0, .5, -1, "stone_cut")
    for y in (-.95, .95):
        round_("bronze", 2.6, y, [(.1, 1.04), (.18, 1.13), (.19, 1.17), (.15, 1.16), (.02, 1.1)], n=10)
    for i in range(36):
        a = 2 * pi * i / 36
        flag(5.6 * math.sin(a), 5.6 * math.cos(a), .42, .42, .03)
    for i in range(12):
        a = 2 * pi * (i + .5) / 12
        for r in (1.9, 3.1):
            if i % 3 == 0:
                flag(r * math.sin(a), r * math.cos(a), .35, .35, .02)
    d = random.Random(21)
    for _ in range(110):
        a, r = d.uniform(0, 2 * pi), d.uniform(2.0, 9.0)
        grass(r * math.sin(a), r * math.cos(a), 8, .2)


# ------------------------------------------------------------------------------------------------ the battlefield

def stake(x0, y0, x1, y1, h):
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    w = (x1 - x0) / 2
    lx, ly = u(-.08, .08), u(-.1, .1)
    start = u(0, 1)
    top = [(cx + lx + .006 * math.cos(2 * pi * i / 6), cy + ly + .006 * math.sin(2 * pi * i / 6), h + .06) for i in range(6)]
    loft("oak_dark", [ring(cx, cy, -.4, w * 1.1, n=6, start=start), ring(cx + lx * .7, cy + ly * .7, h - .28, w, n=6, start=start, jit=.1)])
    loft("oak", [ring(cx + lx * .7, cy + ly * .7, h - .28, w, n=6, start=start), top], cap=(False, True))


def banner(px, py, high, cloth):
    round_("stone_cut", px, py, [(.3, -.1), (.2, .12), (.1, .2)], n=7, jit=.15)
    round_("oak_dark", px, py, [(.065, -.4), (.055, high)], n=6)
    round_("iron_forged", px, py, [(.05, high), (.09, high + .1), (.005, high + .42)], n=4)
    x0, x1, z0, z1 = cloth
    bar("oak_dark", (px - .1, py, z1 + .04), (x1 + .08, py, z1 + .04), .05, .05, .008)
    nx, nz = 6, 9
    pts, faces = [], []
    low = [u(-.05, .32) for _ in range(nx + 1)]
    low[nx // 2] = .4
    for i in range(nx + 1):
        for j in range(nz + 1):
            t = j / nz
            x = x0 + (x1 - x0) * i / nx
            zb = z0 + low[i]
            pts.append((x, py + math.sin(i * 1.7 + j * .4) * .05 * (1 - t), zb + (z1 - zb) * t))
    for i in range(nx):
        for j in range(nz):
            if (i, j) in ((4, 3), (1, 5)):
                continue
            a = i * (nz + 1) + j
            faces += [(a, a + nz + 1, a + nz + 2, a + 1)]
    sheet("linen", pts, faces, 2)
    mid = (x0 + x1) / 2
    for s in (-1, 1):
        cog("iron_forged", .16, 10, .012, (mid, py + s * .06, z1 - .38), FACE_S, spokes=4)


def shield(x, y, r, turn):
    with kit.placed((x, y, .025), turned(u(-.08, .08), u(-.08, .08), turn)):
        round_("oak", 0, 0, [(r, 0), (r * .96, .035), (r * .5, .06)], n=12)
        for i in range(12):
            a, b = 2 * pi * i / 12, 2 * pi * (i + 1) / 12
            pts = [(q * r * math.cos(t), q * r * math.sin(t), z) for z in (.0, .055) for q, t in ((.88, a), (1.04, a), (1.04, b), (.88, b))]
            hexa("iron_forged", pts)
        round_("iron_forged", 0, 0, [(r * .28, .05), (r * .2, .11), (.01, .14)], n=8)
        bar("iron_forged", (-r * .9, 0, .055), (r * .9, 0, .055), .05, .02, 0)


def battlefield():
    rows = boxes("place_battlefield")
    for k, x0, y0, z0, x1, y1, z1 in rows:
        if k == "timber" and abs(x1 - x0 - .22) < .01:
            stake(x0, y0, x1, y1, z1 - .03)
    for y in (6.5, -7.0):       # what lashed the stakes together, broken here and there
        for a, b in ((-12.6, -8.4), (-5.3, -1.0), (2.1, 6.3), (9.4, 12.6)):
            if u(0, 1) < .85:
                bar("oak_dark", (a, y, .55), (b, y, u(.4, .65)), .08, .09, .014)
    for x, y, a in ((-6.9, 6.7, .4), (8.0, 6.1, -.9), (-2.5, -7.6, 2.6), (4.8, -6.6, 1.2), (.6, 6.9, .2), (11.6, -7.5, -2.3)):
        bar("oak_dark", (x, y, .06), (x + 1.2 * math.cos(a), y + 1.2 * math.sin(a), .1), .16, .15, .03)
    cart(-7, 1.5, True)
    # ---- the thrower: sills on the ground, uprights, a winch, the arm broken off
    for x in (4.6, 7.4):
        block("oak_dark", x - .15, -.3, .3, x + .15, 3.3, .6, .03)
        block("oak_dark", x - .15, 1.35, .55, x + .15, 1.65, 2.6, .03)
        for y in (.0, 3.0):
            block("stone_cut", x - .2, y - .2, -.3, x + .2, y + .2, .32, .06, jit=.02)
        for y in (-.15, 3.15):
            bar("oak_dark", (x, y, .55), (x, 1.5, 2.0), .17, .17, .022)
        for z in (.45, 2.53):
            block("iron_forged", x - .17, 1.33, z - .08, x + .17, 1.67, z + .08, .012)
    block("oak_dark", 4.4, 1.37, 2.4, 7.6, 1.63, 2.66, .03, grain=0)
    for y in (0, 3):
        block("oak_dark", 4.5, y - .12, .32, 7.5, y + .12, .56, .024, grain=0)
    loft("oak", [[(x, .75 + .17 * math.cos(2 * pi * i / 10), .5 + .17 * math.sin(2 * pi * i / 10)) for i in range(10)] for x in (4.4, 7.6)])
    for s, x in ((-1, 4.33), (1, 7.67)):
        cog("iron_forged", .46, 18, .08, (x, .75, .68), FACE_W if s < 0 else FACE_E)
        cog("bronze", .2, 9, .08, (x, 1.35, .55), FACE_W if s < 0 else FACE_E)
    for x in (5.3, 6.7):
        bar("linen", (x, .75, .66), (6.0, 1.5, 2.3), .035, .035, 0)
    bar("oak_dark", (6, 1.5, 2.55), (6, 2.35, 3.55), .24, .26, .03)        # the stump of the arm
    for k in range(5):
        bar("oak", (6 + u(-.08, .08), 2.3, 3.5), (6 + u(-.15, .15), 2.55 + u(0, .2), 3.75 + u(0, .25)), .05, .035, 0)
    bar("oak_dark", (6, -.35, .12), (6, -2.9, .1), .26, .22, .03)          # the rest of it
    for y in (-.9, -2.0):
        block("iron_forged", 5.85, y - .06, .0, 6.15, y + .06, .25, .01)
    for k, (x0, y0) in enumerate(((-.12, 0), (.14, -.05))):
        bar("iron_forged", (6 + x0, -2.9, .1), (6 + x0 * 2, -3.3, .03), .04, .04, 0)
    for x, y in ((3.2, 4.0), (3.7, 4.3), (3.4, 4.5)):
        round_("stone_cut", x, y, [(.12, -.05), (.23, .08), (.24, .24), (.15, .39), (.03, .43)], n=8, jit=.08)
    # ---- banners
    for k, x0, y0, z0, x1, y1, z1 in rows:
        if k == "cover" and z1 - z0 > 1:
            banner(x0 - .07, (y0 + y1) / 2, z1 + .15, (x0 + .01, x1, z0, z1))
    # ---- what was left behind
    n = 0
    for k, x0, y0, z0, x1, y1, z1 in rows:
        if abs(z1 - .1) < .01 and z0 < 0 and y0 > -8:
            cx, cy, a = (x0 + x1) / 2, (y0 + y1) / 2, u(0, 2 * pi)
            if n % 3 != 1:
                shield(cx, cy, min(x1 - x0, y1 - y0) * .55, a)
            else:                       # a helmet and a sword
                round_("iron_forged", cx + .2, cy + .1, [(.15, -.03), (.16, .06), (.13, .15), (.01, .21)], n=10)
                d = V((math.cos(a), math.sin(a), 0))
                p = V((cx, cy, .035))
                bar("iron_forged", p - d * .2, p + d * .55, .06, .018, 0)
                bar("iron_forged", p - d * .2 + d.orthogonal() * 0, p - d * .24, .26, .035, 0)
                bar("oak_dark", p - d * .24, p - d * .42, .045, .045, .008)
            n += 1
    for x, y, a in ((-3.5, 3.0, .5), (1.6, -4.4, 2.2), (9.2, 3.8, -.8), (-9.5, -4.2, 1.4), (8.8, -2.4, .2), (-2.6, -2.0, -1.1), (2.6, 5.0, 2.9)):
        d = V((math.cos(a), math.sin(a), 0))
        p = V((x, y, .04))
        bar("oak", p - d * .9, p + d * .9, .04, .04, 0)
        bar("iron_forged", p + d * .9, p + d * 1.2, .07, .018, 0)
    for x, y in ((-4.6, -2.4), (2.8, 1.8), (9.8, 1.0)):     # arrows standing in the earth
        for _ in range(6):
            px, py = x + u(-.6, .6), y + u(-.6, .6)
            top = (px + u(-.15, .15), py + u(-.3, -.05), u(.35, .6))
            bar("oak", (px, py, 0), top, .022, .022, 0)
            flat("linen", [(top[0], top[2] - .1), (top[0] + .05, top[2] - .08), (top[0] + .05, top[2] + .03), (top[0], top[2])], top[1] - .004, top[1] + .004)
    # ---- graves
    for k in range(5):
        x = -8 + k * 1.7
        flat("stone_cut", [(x - .25, -.3), (x + .25, -.3), (x + .25, .52), (x + .14, .72), (x, .82), (x - .14, .72), (x - .25, .52)], -11.58, -11.42)
        arch("stone_cut", x, .45, .24, .045, -11.43, -11.39, .9, 3)
        cog("iron_forged", .09, 8, .02, (x, -11.415, .52), FACE_N, spokes=4)
        loft("earth", [[(x + q * .42 * math.cos(2 * pi * i / 12), -10.6 + q * .78 * math.sin(2 * pi * i / 12), z) for i in range(12)]
                       for q, z in ((1.0, -.06), (.85, .07), (.45, .14))])
        for _ in range(3):
            block("stone_cut", x + u(-.3, .3) - .08, -10.0 + u(-.1, .1), -.03, x + u(-.3, .3) + .1, -9.85 + u(-.05, .1), .1, .04, jit=.02)
        grass(x + u(-.4, .4), -11.2, 10, .25, "linen")
    d = random.Random(31)
    for _ in range(55):
        x, y = d.uniform(-13, 13), d.uniform(-9, 9)
        if abs(x) > 2 or abs(y) > 2:
            grass(x, y, 7, .26, "linen")
    for x, y, r in ((-2.8, 5.0, 1.1), (7.8, -3.8, 1.4), (-9.8, 3.6, 1.0), (3.2, -5.2, .9), (-5.6, -3.4, 1.2)):   # scorched, churned earth
        pts = ring(x, y, .012, r, r * .7, 11, jit=.25)
        mesh("earth", pts + [(x, y, .03)], [(i, (i + 1) % 11, 11) for i in range(11)], 0, fix=False)


PIECES = {
    "place_ruin_0": lambda: ruin(0), "place_ruin_1": lambda: ruin(1), "place_ruin_2": lambda: ruin(2),
    "place_shrine": shrine, "place_watchtower": watchtower, "place_old_workshop": old_workshop,
    "place_visitor_gate": visitor_gate, "place_stone_circle": stone_circle, "place_battlefield": battlefield, "place_wreck": wreck,
}

"""The yard where every player starts. Each model is built over the boxes of world/specs.py for it (they stop a body),
so what stands there is read from them where the yard places things by chance.

Metres, x east, y north, z up (a box's x, y, z of the specs is here x, z, y). Feet reach 1.2 m down as stone.
"""
import math
import random
from functools import lru_cache

import bmesh
import kit
from kit import Matrix, V, at, pi, turned

FOOT = -1.2


@lru_cache(None)
def _specs():
    import specs
    return specs.specs()


def rows(name, kind=None):
    """The boxes of a model in our directions: (kind, x0, y0, z0, x1, y1, z1), z up."""
    return [(k, a, c, b, d, f, e) for k, a, b, c, d, e, f in _specs()[name] if kind is None or k == kind]


# ------------------------------------------------------------------------------------------------ parts

def part(surface, points, faces, place=None, sharp=32, grain=2, closed=True, smooth=False):
    """A part from points and faces. Flat shaded unless smooth, and not divided further."""
    mesh = kit.raw(points, faces)
    shape = bmesh.new()
    shape.from_mesh(mesh)
    if closed:
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.to_mesh(mesh)
    shape.free()
    thing = kit.finish(mesh, surface, place, 0, grain=grain)
    if smooth:
        thing.data.set_sharp_from_angle(angle=math.radians(sharp))
    else:
        thing.data.shade_flat()
    thing["coarse"] = True
    return thing


def frame(a, b, roll=0.0):
    """Local z from a to b, local x level, local y as far up as it goes."""
    a, b = V(a), V(b)
    z = (b - a).normalized()
    ref = V((0, 0, 1)) if abs(z.z) < .95 else V((0, 1, 0))
    x = ref.cross(z).normalized()
    y = z.cross(x)
    turn = Matrix((x, y, z)).transposed().to_4x4()
    return (b - a).length, Matrix.Translation(a) @ turn @ Matrix.Rotation(roll, 4, "Z")


def bar(surface, a, b, w, h=None, c=None, at_=(), wob=0.0, d=None, roll=0.0):
    """A squared timber or iron bar from a to b with chamfered edges, w level and h up. at_: heights 0..1 of more rings."""
    h = h or w
    long, place = frame(a, b, roll)
    c = min(w, h) * .14 if c is None else c
    x, y = w / 2, h / 2
    ring = [(x - c, -y), (x, -y + c), (x, y - c), (x - c, y), (-x + c, y), (-x, y - c), (-x, -y + c), (-x + c, -y)] if c > 0 else \
        [(x, -y), (x, y), (-x, y), (-x, -y)]
    d = d or kit.dice()
    stations = [0.0, *at_, 1.0]
    points = []
    for s in stations:
        ox, oy = (d.uniform(-wob, wob), d.uniform(-wob, wob)) if wob else (0, 0)
        points += [(px + ox, py + oy, s * long) for px, py in ring]
    n = len(ring)
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i)
             for k in range(len(stations) - 1) for i in range(n)]
    faces += [tuple(range(n))[::-1], tuple(range((len(stations) - 1) * n, len(stations) * n))]
    return part(surface, points, faces, place)


def block(surface, lo, hi, c=.02, jit=0.0):
    """A dressed stone or short piece from corner to corner."""
    size = [hi[i] - lo[i] for i in range(3)]
    mid = [(hi[i] + lo[i]) / 2 for i in range(3)]
    d = kit.dice()
    if jit:
        size = [s - d.uniform(0, jit) for s in size]
    thing = kit.box(surface, size, mid, edge=c, rounds=1)
    thing.data.shade_flat()
    thing["coarse"] = True
    return thing


def round_(surface, a, b, r0, r1=None, sides=10, caps=None, wob=0.0, stations=(), rim=None):
    """A log or pole. caps: surface of the sawn ends (else its own). rim: width of the bark ring at the ends."""
    r1 = r0 if r1 is None else r1
    long, place = frame(a, b)
    d = kit.dice()
    shape = [1 + d.uniform(-wob, wob) for _ in range(sides)]
    ss = [0.0, *stations, 1.0]
    points = []
    for s in ss:
        r = r0 + (r1 - r0) * s
        points += [(r * shape[i] * math.cos(2 * pi * i / sides), r * shape[i] * math.sin(2 * pi * i / sides), s * long) for i in range(sides)]
    n = sides
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(ss) - 1) for i in range(n)]
    ends = [tuple(range(n))[::-1], tuple(range((len(ss) - 1) * n, len(ss) * n))]
    if not caps:
        return part(surface, points, faces + ends, place, smooth=True, sharp=50)
    part(surface, points, faces, place, smooth=True, sharp=50, closed=False)
    for z, r, sign in ((0, r0, -1), (long, r1, 1)):
        k = 1 - (rim if rim is not None else .12)
        out = [(r * shape[i] * math.cos(2 * pi * i / n), r * shape[i] * math.sin(2 * pi * i / n), z) for i in range(n)]
        inner = [(x * k, y * k, z + sign * .006) for x, y, _ in out]
        ring = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
        part(surface, out + inner, [f if sign > 0 else f[::-1] for f in ring], place, closed=False)
        cap = tuple(range(n)) if sign > 0 else tuple(range(n))[::-1]
        part(caps, inner, [cap], place, closed=False, grain=0)


def turned_(surface, profile, place=(0, 0, 0), sides=12, turn=None, smooth=True, phase=0.0, closed=True):
    """[(radius, z)] turned round z."""
    n = sides
    points, faces = [], []
    for r, z in profile:
        points += [(r * math.cos(2 * pi * i / n + phase), r * math.sin(2 * pi * i / n + phase), z) for i in range(n)]
    for k in range(len(profile) - 1):
        faces += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    if closed:
        if profile[0][0] > 1e-4:
            faces.append(tuple(range(n))[::-1])
        if profile[-1][0] > 1e-4:
            faces.append(tuple(range((len(profile) - 1) * n, len(profile) * n)))
    return part(surface, points, faces, at(place, turn), smooth=smooth, sharp=40, closed=closed)


def ring(surface, middle, r, wide, high, sides=16, turn=None, phase=0.0):
    """A flat band: hoop, tyre or rim round z, `wide` radial and `high` along the axis."""
    a, b, h = r - wide / 2, r + wide / 2, high / 2
    n = sides
    prof = [(a, -h), (b, -h), (b, h), (a, h)]
    points = [(q * math.cos(2 * pi * i / n + phase), q * math.sin(2 * pi * i / n + phase), z) for i in range(n) for q, z in prof]
    faces = [(i * 4 + q, (i + 1) % n * 4 + q, (i + 1) % n * 4 + (q + 1) % 4, i * 4 + (q + 1) % 4) for i in range(n) for q in range(4)]
    return part(surface, points, faces, at(middle, turn), smooth=True, sharp=35)


def prism(surface, outline, thick, place=(0, 0, 0), turn=None):
    """A flat shape in its own x, y, `thick` along its z."""
    n = len(outline)
    points = [(x, y, z) for z in (-thick / 2, thick / 2) for x, y in outline]
    faces = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)] + [tuple(range(n))[::-1], tuple(range(n, 2 * n))]
    return part(surface, points, faces, at(place, turn), grain=1)


FACE_E = Matrix(((0, 0, 1, 0), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))       # x north, y up, thickness east
FACE_S = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))      # x east, y up, thickness south


def curve(surface, pts, w, h=None, c=None):
    """A bent bar through points, one squared piece per stretch, mitred together."""
    h = h or w
    pts = [V(p) for p in pts]
    plane = None
    for i in range(len(pts) - 2):
        n = (pts[i + 1] - pts[i]).cross(pts[i + 2] - pts[i + 1])
        if n.length > 1e-6:
            plane = n.normalized()
            break
    plane = plane or V((0, 1, 0))
    points = []
    c = min(w, h) * .18 if c is None else c
    for i, p in enumerate(pts):
        d = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        side = plane.cross(d).normalized()
        x, y = w / 2, h / 2
        for px, py in ((x - c, -y), (x, -y + c), (x, y - c), (x - c, y), (-x + c, y), (-x, y - c), (-x, -y + c), (-x + c, -y)):
            points.append(p + plane * px + side * py)
    faces = [(k * 8 + i, k * 8 + (i + 1) % 8, (k + 1) * 8 + (i + 1) % 8, (k + 1) * 8 + i) for k in range(len(pts) - 1) for i in range(8)]
    faces += [tuple(range(8))[::-1], tuple(range((len(pts) - 1) * 8, len(pts) * 8))]
    return part(surface, points, faces, grain=None)


def arch_brace(surface, post, beam, w=.09, h=.1, steps=5):
    """A bent knee from a post (lower point) to a beam (upper point): half a pointed arch."""
    a, b = V(post), V(beam)
    flat = V((b.x - a.x, b.y - a.y, 0))
    rise = b.z - a.z
    pts = [a + flat * (1 - math.cos(pi / 2 * i / steps)) + V((0, 0, rise * math.sin(pi / 2 * i / steps))) for i in range(steps + 1)]
    curve(surface, pts, w, h)


def stud(place, out, r=.018, surface="iron_forged"):
    """A nail or peg head."""
    turn = V(out).to_track_quat("Z", "Y").to_matrix().to_4x4()
    pts = [(r * math.cos(pi / 3 * i), r * math.sin(pi / 3 * i), 0) for i in range(6)] + [(0, 0, r * .55)]
    part(surface, pts, [(i, (i + 1) % 6, 6) for i in range(6)], at(place, turn), closed=False)


def cog(surface, middle, r, teeth, thick, turn=None, spokes=6):
    """A light gear: toothed rim, spokes, hub. Its axis is the local z."""
    inner = r * .72
    n = teeth * 4
    outer = []
    for i in range(n):
        q = r if i % 4 in (1, 2) else r * .86
        a = 2 * pi * (i - .5) / n
        outer.append((q * math.cos(a), q * math.sin(a)))
    pts = [(x, y, z) for z in (-thick / 2, thick / 2) for x, y in outer]
    pts += [(inner * math.cos(2 * pi * (i - .5) / n), inner * math.sin(2 * pi * (i - .5) / n), z) for z in (-thick / 2, thick / 2) for i in range(n)]
    faces = []
    for i in range(n):
        j = (i + 1) % n
        faces += [(i, j, n + j, n + i), (2 * n + i, 3 * n + i, 3 * n + j, 2 * n + j), (i, 2 * n + i, 2 * n + j, j), (n + i, n + j, 3 * n + j, 3 * n + i)]
    part(surface, pts, faces, at(middle, turn))
    base = at(middle, turn)
    with kit.placed(middle, turn):
        for i in range(spokes):
            a = 2 * pi * i / spokes
            bar(surface, (0, 0, 0), (inner * 1.02 * math.cos(a), inner * 1.02 * math.sin(a), 0), r * .13, thick * .6, c=0)
        turned_(surface, [(r * .2, -thick * .75), (r * .2, thick * .75)], sides=10, smooth=False)
    return base


def footing(x, y, w, d, top=0.0, c=.025):
    """A stone under a post or a thing, down into the ground."""
    block("stone_cut", (x - w / 2, y - d / 2, FOOT), (x + w / 2, y + d / 2, top), c=c)


# ------------------------------------------------------------------------------------------------ roofs

def shingles(surface, el, er, tr, tl, course=.3, wide=.24, thick=.028, under=None, seed=1):
    """Covers the quad eave-left, eave-right, top-right, top-left (top may shrink to a point) with lapped shingles."""
    el, er, tr, tl = V(el), V(er), V(tr), V(tl)
    n = (er - el).cross((tl + tr) / 2 - el).normalized()
    if n.z < 0:
        n = -n
    along = (er - el).normalized()
    slope = ((tl + tr) / 2 - (el + er) / 2).length
    rows_ = max(1, round(slope / course))
    d = random.Random(seed)
    left = lambda s: (el.lerp(tl, s) - el).dot(along)
    right = lambda s: (er.lerp(tr, s) - el).dot(along)
    up = lambda s: el.lerp(tl, s) - along * left(s)        # the point of the line at height s at 0 along
    points, faces = [], []
    for k in range(rows_):
        s0, s1 = k / rows_, min(1.0, (k + 1.45) / rows_)
        lo, hi = min(left(s0), left(s1)), max(right(s0), right(s1))
        x = lo - (k % 2) * wide * .5
        while x < hi - .02:
            w = wide * d.uniform(.75, 1.25)
            a0, b0 = max(x, left(s0)), min(x + w - .008, right(s0))
            a1, b1 = max(x, left(s1)), min(x + w - .008, right(s1))
            x += w
            if b0 - a0 < .03:
                continue
            if b1 < a1:
                a1 = b1 = (a1 + b1) / 2
            drop = d.uniform(-.018, .012) if k else 0.0
            step = slope / rows_
            low = up(s0) - (up(s1) - up(s0)).normalized() * -drop if step else up(s0)
            t = thick * d.uniform(.8, 1.25)
            i = len(points)
            points += [low + along * a0 + n * t, low + along * b0 + n * t, up(s1) + along * b1 + n * .006, up(s1) + along * a1 + n * .006,
                       low + along * a0, low + along * b0]
            faces += [(i, i + 1, i + 2, i + 3), (i + 4, i + 5, i + 1, i), (i + 1, i + 5, i + 2), (i + 4, i, i + 3)]
    part(surface, points, faces, grain=None, closed=False)
    if under:       # the boards under them, seen from below
        dn = n * -.035
        quad = [el, er, tr, tl]
        pts = [p - n * .004 for p in quad] + [p + dn for p in quad]
        f = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)]
        part(under, pts, f, grain=None, closed=(tl - tr).length > .01)


def pyramid(surface, hx, hy, z0, z1, ridge=0.0, mid=(0, 0), wood="oak_dark", **more):
    """A hipped roof over -hx..hx, -hy..hy from z0 up to z1; ridge: half its length along x."""
    mx, my = mid
    c = [(mx - hx, my - hy, z0), (mx + hx, my - hy, z0), (mx + hx, my + hy, z0), (mx - hx, my + hy, z0)]
    r0, r1 = (mx - ridge, my, z1), (mx + ridge, my, z1)
    shingles(surface, c[0], c[1], r1, r0, seed=1, **more)
    shingles(surface, c[1], c[2], r1, r1, seed=2, **more)
    shingles(surface, c[2], c[3], r0, r1, seed=3, **more)
    shingles(surface, c[3], c[0], r0, r0, seed=4, **more)
    for corner, top in ((c[0], r0), (c[1], r1), (c[2], r1), (c[3], r0)):
        bar(wood, V(corner) + V((0, 0, .03)), V(top) + V((0, 0, .05)), .11, .09)
    for a, b in zip(c, c[1:] + c[:1]):
        bar(wood, V(a) + V((0, 0, -.03)), V(b) + V((0, 0, -.03)), .09, .1)
    if ridge:
        bar(wood, (mx - ridge - .08, my, z1 + .07), (mx + ridge + .08, my, z1 + .07), .14, .1)


def finial(z, mid=(0, 0), surface="iron_forged", gear_=True, high=.9):
    """An iron spike with a knob and a small gear."""
    x, y = mid
    turned_(surface, [(.09, 0), (.11, .06), (.05, .12), (.03, .16), (.075, .24), (.075, .3), (.025, .38), (.012, high), (0, high + .08)], (x, y, z), sides=8)
    if gear_:
        cog(surface, (x, y, z + high * .7), .15, 10, .03, FACE_S, spokes=4)


# ------------------------------------------------------------------------------------------------ small things

def cask(x, y, z, high=.95, wide=.62, sides=14, hoops=4, bung=True):
    """Staves bellied, a chime, iron hoops, a sunk head."""
    r, rm = wide * .46, wide * .565
    rad = lambda s: r + (rm - r) * math.sin(pi * s)
    d = kit.dice()
    phase = d.random()
    n = sides * 3
    stations = (0, .14, .32, .5, .68, .86, 1.0) if high > .7 else (0, .2, .5, .8, 1.0)
    points, faces = [], []
    for s in stations:
        for i in range(n):
            q = rad(s) * (.965 if i % 3 == 0 else 1.0)
            a = 2 * pi * (i + (0 if i % 3 == 0 else (.12 if i % 3 == 2 else -.12) * -1)) / n + phase
            points.append((q * math.cos(a), q * math.sin(a), s * high))
    for k in range(len(stations) - 1):
        faces += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    part("oak", points, faces, at((x, y, z)), smooth=True, sharp=30, closed=False)
    # the chime and the sunk head
    for top, s in ((high, 1), (0.0, -1)):
        turned_("oak", [(r, top), (r - .025, top), (r - .03, top - s * .045)], (x, y, z), sides=sides, smooth=False, closed=False, phase=phase)
        pts = [((r - .03) * math.cos(2 * pi * i / sides + phase), (r - .03) * math.sin(2 * pi * i / sides + phase), top - s * .045) for i in range(sides)]
        part("oak_dark", pts, [tuple(range(sides)) if s > 0 else tuple(range(sides))[::-1]], at((x, y, z)), closed=False, grain=0)
    where = (.05, .24, .76, .95) if hoops == 4 else (.07, .5, .93)
    for s in where:
        ring("iron_forged", (x, y, z + s * high), rad(s) + .006, .012, .045, sides, phase=phase)
    if bung:
        turned_("oak_dark", [(.032, 0), (.028, .025)], (x + rm * math.cos(phase) * .99, y + rm * math.sin(phase) * .99, z + high * .5),
                sides=8, turn=turned(0, pi / 2, phase))


def sack(x0, y0, z0, x1, y1, z1, seed=0):
    """A filled sack within this footprint, its neck tied at the east end."""
    d = random.Random(seed)
    cx, cy, w, dp, h = (x0 + x1) / 2, (y0 + y1) / 2, x1 - x0, y1 - y0, (z1 - z0) + .11
    n = 12
    prof = [(0.0, .62), (.1, .9), (.35, 1.02), (.62, .94), (.85, .66), (1.0, .2)]
    points, faces = [], []
    for s, k in prof:
        for i in range(n):
            a = 2 * pi * i / n
            ca, sa = math.cos(a), math.sin(a)
            sq = lambda v: math.copysign(abs(v) ** .7, v)
            j = 1 + d.uniform(-.06, .06)
            points.append((cx + sq(ca) * w / 2 * k * j, cy + sq(sa) * dp / 2 * k * j, z0 + h * s + d.uniform(-.012, .012) * (s > 0)))
    for k in range(len(prof) - 1):
        faces += [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for i in range(n)]
    faces += [tuple(range(n))[::-1], tuple(range((len(prof) - 1) * n, len(prof) * n))]
    part("linen", points, faces, smooth=True, sharp=55, grain=None)
    ex, ez = cx + w * .4, z0 + h * .68
    turned_("linen", [(.075, 0), (.038, .07), (.042, .09), (.085, .17)], (ex - .03, cy, ez - .02), sides=8, turn=turned(0, pi * .34, 0))
    ring("rope", (ex + .035, cy, ez + .015), .045, .018, .025, 8, turned(0, pi * .34, 0))


def crate(x, y, z, side, seed=0, foot=True):
    """Boards on a frame: corner posts, rails, a slanting brace, iron at the corners."""
    d = random.Random(seed)
    h, a = side, side / 2
    for sx in (-1, 1):
        for sy in (-1, 1):
            px, py = x + sx * (a - .045), y + sy * (a - .045)
            bar("oak_dark", (px, py, z), (px, py, z + h), .09, .09, c=.012)
    n = 3
    for axis in (0, 1):
        for s in (-1, 1):
            def p(u, depth, zz):
                return (x + s * depth, y + u, z + zz) if axis == 0 else (x + u, y + s * depth, z + zz)
            u0, u1 = -a + .09, a - .09
            step = (h - .07) / n
            for i in range(n):
                zc = .015 + step * (i + .5)
                bar("oak", p(u0, a - .045 + d.uniform(-.006, .004), zc), p(u1, a - .045, zc), .03, step - .012, c=.006)
            flip = 1 if (axis + (s > 0)) % 2 else -1
            bar("oak_dark", p(u0 * flip, a - .022, .11), p(u1 * flip, a - .022, h - .11), .022, .075, c=.005)
            for zc in (.05, h - .05):
                bar("oak_dark", p(u0, a - .03, zc), p(u1, a - .03, zc), .045, .08, c=.008)
                for u in ((-a + .045, a - .045) if zc > h / 2 else ()):
                    stud(p(u, a + .001, zc), ((s, 0, 0) if axis == 0 else (0, s, 0)), .016)
    for i in range(4):
        w = (side - .02) / 4
        uc = -a + .01 + w * (i + .5)
        bar("oak", (x + uc, y - a + .02, z + h - .045), (x + uc, y + a - .02, z + h - .045 + d.uniform(-.004, .004)), w - .01, .04, c=.008)


def pebbles(x, y, rx, ry, n, seed, z=.02):
    d = random.Random(seed)
    for _ in range(n):
        px, py, s = x + d.uniform(-rx, rx), y + d.uniform(-ry, ry), d.uniform(.05, .11)
        turned_("stone_cut", [(s, -.05), (s * .9, z * d.uniform(.6, 1.6)), (0, z * 2)], (px, py, 0), sides=5, smooth=False, phase=d.random())


def split(x0, x1, y0, y1, z0, z1, seed, bark="bark", wood="oak", along_x=True):
    """A split billet inside this box: two or three cleft faces, a round of bark, pale sawn ends."""
    d = random.Random(seed)
    if not along_x:
        w0, w1, l0, l1 = x0, x1, y0, y1
    else:
        w0, w1, l0, l1 = y0, y1, x0, x1
    cw, cz, rw, rz = (w0 + w1) / 2, (z0 + z1) / 2, (w1 - w0) / 2 * 1.04, (z1 - z0) / 2 * 1.1
    kind = d.randrange(3)
    if kind == 0:       # a quarter
        out = [(-1, -1), (.9, -.9), (.75, .25), (.2, .8), (-.85, 1)]
    elif kind == 1:     # a half
        out = [(-1, -.8), (1, -.8), (.82, .3), (.3, .95), (-.4, .92), (-.9, .3)]
    else:               # a small round
        out = [(-.55, -1), (.55, -1), (1, -.3), (.8, .7), (0, 1), (-.8, .7), (-1, -.3)]
    flip = d.choice((-1, 1))
    out = [(u * flip, v) for u, v in out]
    if flip < 0:
        out = out[::-1]
    n = len(out)
    pt = lambda u, v, l: (l, cw + u * rw, cz + v * rz) if along_x else (cw + u * rw, l, cz + v * rz)
    points = [pt(u, v, l) for l in (l0, l1) for u, v in out]
    sides = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    rough = {0: (1, 2, 3), 1: (1, 2, 3, 4), 2: tuple(range(n))}[kind]
    if flip < 0:
        rough = tuple((n - 2 - i) % n for i in rough)
    part(bark, points, [sides[i] for i in rough], closed=False, grain=0 if along_x else 1)
    part(wood, points, [sides[i] for i in range(n) if i not in rough], closed=False, grain=0 if along_x else 1)
    for l, k in ((l0, 0), (l1, 1)):
        lift = .004 if k else -.004
        cap = [pt(u * .86, v * .86, l + lift) for u, v in out]
        rimf = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
        part(bark, [pt(u, v, l) for u, v in out] + cap, rimf, closed=False, grain=None)
        part(wood, cap, [tuple(range(n))], closed=False, grain=None)


# ------------------------------------------------------------------------------------------------ the pieces

def woodshed():
    d = random.Random(21)
    for y in (-2.6, 0, 2.6):
        for x, top in ((.9, 2.32), (-.9, 1.84)):
            bar("oak_dark", (x, y, .12), (x, y, top), .17, .17, at_=(.2, .5), wob=.004)
            footing(x, y, .24, .24, .14)
            for z in (.3, top - .25):
                block("iron_forged", (x - .095, y - .095, z), (x + .095, y + .095, z + .06), c=.008)
        bar("oak_dark", (-1.08, y, 1.84), (1.02, y, 1.84), .12, .12)
        # a knee under the high end, and struts to the roof
        arch_brace("oak_dark", (.82, y, 1.45), (.2, y, 1.86), .08, .09)
        bar("oak_dark", (.45, y, 1.86), (.9, y, 2.3), .08, .09)
    for x, z in ((.9, 2.375), (-.9, 1.895)):
        bar("oak_dark", (x, -2.82, z), (x, 2.82, z), .14, .15, at_=(.33, .66), wob=.004)
    for y in (-2.6, 0, 2.6):
        for s in (-1, 1):
            if abs(y + s * .65) < 2.7:
                arch_brace("oak_dark", (.9, y + s * .08, 1.75), (.9, y + s * .7, 2.31), .08, .09)
    for x, z in ((.975, 2.375), (-.975, 1.895)):
        for y in (-2.6, 0, 2.6):
            stud((x, y, z), (1 if x > 0 else -1, 0, 0), .03, "oak")
    cog("iron_forged", (.995, 0, 2.12), .17, 12, .035, FACE_E)
    # rafters and the shingled roof, rising to the open side
    low, high = (-1.45, 1.93), (1.42, 2.63)
    pitch = (high[1] - low[1]) / (high[0] - low[0])
    for y in (-2.85, -1.75, -.6, .6, 1.75, 2.85):
        bar("oak_dark", (-1.38, y, low[1] - .035), (1.34, y, high[1] - .07), .09, .1)
    shingles("oak_grey", (low[0] - .04, 3.02, low[1] + .03), (low[0] - .04, -3.02, low[1] + .03), (high[0], -3.02, high[1] + .04),
             (high[0], 3.02, high[1] + .04), course=.33, wide=.23, under="oak", seed=5)
    for y in (-3.03, 3.03):
        bar("oak_dark", (low[0] - .06, y, low[1] + .01), (high[0] + .03, y, high[1] + .03), .06, .13)
    bar("oak_dark", (high[0] + .02, -3.05, high[1] + .08), (high[0] + .02, 3.05, high[1] + .08), .13, .08)
    # boarded ends above the head
    for y in (-2.6, 2.6):
        x = -.82
        while x < .8:
            top = low[1] - .07 + pitch * (x + .09 - low[0])
            if top > 1.95:
                bar("oak", (x + .09, y, 1.9), (x + .09, y, top), .165, .035, c=.008)
            x += .175
    # the back wall of boards
    for k in range(9):
        z = .02 + k * .2
        for y0, y1 in ((-2.65, -.005), (.005, 2.65)):
            bar("oak", (-1.0 + d.uniform(-.006, .006), y0, z + .09), (-1.0 + d.uniform(-.006, .006), y1, z + .09), .045, .183, c=.008)
    block("stone_cut", (-1.07, -2.7, FOOT), (-.93, 2.7, .03), c=.02)
    # a bed of poles keeps the wood dry
    for x in (-.64, -.14):
        bar("oak_dark", (x, -2.5, .0), (x, 2.5, .0), .09, .09)
    for k, (_, x0, y0, z0, x1, y1, z1) in enumerate(r for r in rows("yard_woodshed", "roof") if r[4] < .05 and r[1] < -.6 and r[5] - r[2] < .5):
        split(x0, x1 + .02, y0, y1, max(z0, .03), z1, k)


def chopping():
    stump(0, 0, .5, .33)
    # the axe, driven into the block
    prism("iron_forged", [(-.05, .02), (.045, .0), (.075, .075), (.155, .13), (-.02, .13), (-.05, .1)], .045, (.04, .0, .485), FACE_E)
    bar("steel", (.04, .002, .49), (.04, .09, .488), .012, .02, c=.003)
    curve("oak", [(.04, .0, .56), (.04, -.015, .7), (.04, -.005, .84), (.04, .012, .95)], .034, .05)
    block("oak_dark", (.022, -.02, .945), (.058, .04, .975), c=.008)
    d = random.Random(3)
    for k, (kind, x0, y0, z0, x1, y1, z1) in enumerate(rows("yard_chopping")):
        if z1 < .2:
            split(x0, x1, y0, y1, -.015, z1, k, along_x=x1 - x0 > y1 - y0)
    for _ in range(26):
        x, y = d.uniform(-.75, .75), d.uniform(-.75, .75)
        a = d.uniform(0, pi)
        bar("oak", (x, y, .008), (x + .08 * math.cos(a), y + .08 * math.sin(a), .012), .03, .012, c=0)


def stump(x, y, top, r):
    n = 14
    d = kit.dice()
    j = [1 + d.uniform(-.06, .06) + (.12 if i % 4 == 0 else 0) for i in range(n)]
    prof = [(1.22, -.12), (1.1, .06), (.96, .18), (.93, top)]
    points, faces = [], []
    for k, z in prof:
        flare = lambda i: k * (j[i] if z < .1 else 1 + (j[i] - 1) * .4)
        points += [(x + r * flare(i) * math.cos(2 * pi * i / n), y + r * flare(i) * math.sin(2 * pi * i / n), z) for i in range(n)]
    for q in range(len(prof) - 1):
        faces += [(q * n + i, q * n + (i + 1) % n, (q + 1) * n + (i + 1) % n, (q + 1) * n + i) for i in range(n)]
    part("bark", points, faces, closed=False, smooth=True, sharp=45)
    last = points[-n:]
    mids = [(x + (p[0] - x) * .84, y + (p[1] - y) * .84, top + .008) for p in last]
    part("bark", last + mids, [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)], closed=False, grain=None)
    part("oak", mids, [tuple(range(n))], closed=False, grain=0)
    for k in (.55, .28):
        ring("oak_dark", (x, y, top + .008), r * k, .008, .004, 14)
    footing(x, y, r * 1.3, r * 1.3, -.05)


def anvil():
    stump(0, 0, .5, .32)
    ring("iron_forged", (0, 0, .39), .31, .014, .06, 16)
    iron = "iron_cast"
    # feet, waist and body, the horn to the east
    prism(iron, [(-.25, .5), (-.16, .5), (-.1, .53), (.1, .53), (.16, .5), (.25, .5), (.25, .565), (.13, .6), (.11, .66), (.14, .72),
                 (.27, .76), (.27, .88), (-.35, .88), (-.35, .8), (-.14, .72), (-.11, .66), (-.13, .6), (-.25, .565)], .17, (0, 0, 0), FACE_S)
    block(iron, (-.25, -.15, .5), (.25, .15, .555), c=.012)
    block(iron, (-.34, -.128, .8), (.27, .128, .875), c=.012)
    block("iron_forged", (-.35, -.13, .868), (.27, .13, .89), c=.006)
    turned_(iron, [(.092, 0), (.075, .08), (.047, .18), (.016, .27), (0, .285)], (.265, 0, .82), sides=12, turn=turned(0, pi / 2, 0))
    for sx in (-1, 1):
        for sy in (-1, 1):
            stud((sx * .21, sy * .125, .556), (0, 0, 1), .022)
    block("oak_dark", (-.27, -.1, .884), (.07, .1, .897), c=.003)
    bar("oak", (-.36, .02, .917), (.08, .02, .917), .042, .036)
    block("iron_forged", (.045, -.06, .89), (.155, .1, .99), c=.02)
    # tongs leaning at the block
    for s in (-1, 1):
        curve("iron_forged", [(-.3 + s * .03, -.24, .02), (-.29, -.235, .3), (-.29 - s * .025, -.23, .47), (-.29 - s * .02, -.22, .56)], .016, .016)


def rack():
    for y in (-1.1, 1.1):
        bar("oak_dark", (0, y, .1), (0, y, 1.82), .14, .14, at_=(.2,))
        footing(0, y, .2, .2, .12)
        prism("oak_dark", [(-.085, 0), (.085, 0), (.085, .025), (0, .1), (-.085, .025)], .17, (0, y, 1.82), FACE_E)
        for s in (-1, 1):
            arch_brace("oak_dark", (0, y - math.copysign(.05, y), 1.32), (0, y - math.copysign(.34, y), 1.62), .06, .06, 4)
        block("iron_forged", (-.08, y - .08, 1.5), (.08, y + .08, 1.545), c=.006)
    bar("oak_dark", (0, -1.25, 1.66), (0, 1.25, 1.66), .1, .12)
    bar("oak", (0, -1.15, .86), (0, 1.15, .86), .08, .08)
    for y in (-1.1, 1.1):
        stud((.072, y, 1.66), (1, 0, 0), .025, "oak")
        stud((.072, y, .86), (1, 0, 0), .022, "oak")
    cog("iron_forged", (.06, .16, 1.66), .085, 10, .025, FACE_E, spokes=4)
    bits = rows("yard_rack")[4:]
    hangs = [r for r in bits if r[0] == "cover"]
    for k, (_, x0, y0, z0, x1, y1, z1) in enumerate(hangs):
        y = (y0 + y1) / 2
        heads = [r for r in bits if r[0] == "roof" and abs((r[2] + r[5]) / 2 - y) < .13]
        curve("iron_forged", [(.06, y, 1.68), (.09, y, 1.74), (.105, y, 1.68), (.09, y, 1.6)], .012)
        if len(heads) == 1:     # a hammer, head down
            _, a, b, c, dd, e, f = heads[0]
            bar("oak", (.095, y, c + .06), (.095, y, 1.6), .032, .032)
            block("iron_cast", (.06, y - .09, c), (.14, y + .09, c + .09), c=.016)
            block("steel", (.066, y + .09, c + .01), (.134, y + .1, c + .08), c=.006)
        else:                   # tongs
            low = min(r[3] for r in heads)
            top = z0 + .05
            for s in (-1, 1):
                curve("iron_forged", [(.09 + s * .008, y + s * .012, 1.6), (.09 + s * .008, y + s * .03, top + .06), (.09 + s * .008, y - s * .012, top - .06),
                                      (.09, y - s * .055, low + .09), (.09, y - s * .035, low)], .017, .017)
            turned_("steel", [(.016, 0), (.016, .03)], (.08, y, top), sides=8, turn=turned(0, pi / 2, 0))
    # two hoops on the lower rail and a horseshoe
    for y in (-.62, .55):
        ring("iron_forged", (.055, y, .76), .095, .012, .035, 14, turned(0, pi / 2, 0))
    curve("iron_forged", [(.06, -.04 + .05 * math.sin(a), .775 - .055 * math.cos(a)) for a in (i * pi / 4 - pi * .75 for i in range(7))], .016, .03)


def trough():
    for s in (-1, 1):
        x = s * .94
        prism("oak_dark", [(-.33, 0), (.33, 0), (.33, .53), (.2, .6), (0, .65), (-.2, .6), (-.33, .53)], .12, (x, 0, 0), FACE_E)
        footing(x, 0, .16, .72, .03)
        cog("iron_forged", (x + s * .065, 0, .42), .1, 10, .016, FACE_E, spokes=4)
    for s in (-1, 1):
        for z, h in ((.28, .19), (.48, .19)):
            bar("oak", (-.9, s * .28, z), (.9, s * .28, z), .08, h, c=.012)
        for x in (-.55, .55):
            block("iron_forged", (x - .035, s * .28 - .048, .17), (x + .035, s * .28 + .048, .59), c=.006)
            for z in (.24, .52):
                stud((x, s * .329, z), (0, s, 0))
        bar("oak_dark", (-.94, s * .285, .605), (.94, s * .285, .605), .1, .035)
    bar("oak_dark", (-.9, 0, .16), (.9, 0, .16), .5, .08)
    part("slate", [(-.88, -.24, .47), (.88, -.24, .47), (.88, .24, .47), (-.88, .24, .47)], [(0, 1, 2, 3)], closed=False, grain=0)


def casks():
    for k, (x, y, h, w, z) in enumerate(((0, 0, .98, .62, 0), (.72, .12, .92, .62, 0), (.3, .72, .95, .62, 0), (-.7, -.5, .8, .62, 0),
                                         (.34, .24, .7, .5, .96))):
        cask(x, y, z, h, w, sides=12)
        if not z:
            footing(x, y, .4, .4, .005)
    # a tap in the first
    turned_("iron_forged", [(.028, 0), (.022, .1), (.03, .11), (.03, .13)], (0, -.33, .24), sides=8, turn=turned(pi / 2, 0, 0))
    bar("iron_forged", (0, -.43, .24), (0, -.43, .31), .018, .018)
    sacks_of("yard_casks")
    footing(-.75, .5, .4, .28, .02)
    footing(-.65, 1.05, .36, .26, .02)


def sacks_of(name):
    for k, (_, x0, y0, z0, x1, y1, z1) in enumerate(rows(name, "pillar")):
        sack(x0, y0, max(z0, 0), x1, y1, z1, k)


def well():
    d = random.Random(4)
    # the shaft of wedge stones, three courses and a coping
    n = 14
    for k, (z0, z1) in enumerate(((0, .26), (.26, .5), (.5, .72))):
        for i in range(n):
            a = 2 * pi * (i + .5 * (k % 2)) / n
            wedge(a + .012, a + 2 * pi / n - .012, .6, .87 + d.uniform(-.012, .012), z0 + .008, z1, "stone_cut")
    for i in range(10):
        a = 2 * pi * (i + .25) / 10
        wedge(a + .01, a + 2 * pi / 10 - .01, .55, .95, .72, .85 + d.uniform(-.008, .008), "stone_cut", c=.022)
    ring("stone_cut", (0, 0, -.56), .7, .22, 1.3, 14)
    turned_("slate", [(.62, .12), (0, .121)], sides=14, closed=False)
    for s in (-1, 1):
        x = s * .82
        bar("oak_dark", (x, 0, .05), (x, 0, 2.74), .15, .19, at_=(.3,))
        footing(x, 0, .22, .26, .06)
        arch_brace("oak_dark", (x - s * .06, 0, 1.3), (x - s * .42, 0, 1.64), .08, .08)
        for y in (-1, 1):
            arch_brace("oak_dark", (x, y * .08, 1.9), (x, y * .62, 2.3), .09, .08)
        bar("oak_dark", (x, -.9, 2.27), (x, .9, 2.27), .1, .11)
        bar("oak_dark", (x, -.88, 2.3), (x, 0, 2.76), .09, .09)
        bar("oak_dark", (x, .88, 2.3), (x, 0, 2.76), .09, .09)
        for z in (.95, 1.62):
            block("iron_forged", (x - .085, -.103, z), (x + .085, .103, z + .045), c=.006)
    bar("oak_dark", (-.95, 0, 1.69), (.95, 0, 1.69), .13, .14)
    bar("oak_dark", (-1.15, 0, 2.75), (1.15, 0, 2.75), .13, .11)
    for s in (-1, 1):
        shingles("tile_clay", (-1.13, s * .95, 2.22), (1.13, s * .95, 2.22), (1.13, 0, 2.82), (-1.13, 0, 2.82), course=.22, wide=.19, under="oak_dark", seed=7 + s)
        for x in (-1.14, 1.14):
            bar("oak_dark", (x, s * .99, 2.2), (x, 0, 2.83), .05, .1)
    bar("oak_dark", (-1.18, 0, 2.855), (1.18, 0, 2.855), .1, .07)
    for x in (-1.16, 1.16):
        finial(2.84, (x, 0), high=.4, gear_=False)
    # the windlass under the beam, with its crank and gear
    round_("oak", (-.73, 0, 1.45), (.73, 0, 1.45), .085, sides=10)
    for x in (-.02, .05, .12, .19):
        ring("oak", (x, 0, 1.45), .095, .03, .055, 10, turned(0, pi / 2, 0))
    cog("iron_forged", (-.66, 0, 1.45), .19, 14, .035, FACE_E)
    cog("iron_forged", (-.66, -.0, 1.7), .075, 8, .035, FACE_E, spokes=0)
    curve("iron_forged", [(.73, 0, 1.45), (.94, 0, 1.45), (.95, 0, 1.3), (.95, -.02, 1.22), (1.03, -.02, 1.22)], .028)
    bar("oak", (.96, -.02, 1.22), (1.04, -.02, 1.22), .045, .045)
    bar("oak", (.1, -.095, 1.07), (.1, -.095, 1.45), .022, .022, c=0)
    turned_("oak", [(.125, .84), (.158, 1.06), (.14, 1.06), (.112, .875), (0, .875)], (.1, -.095, 0), sides=12, smooth=False, closed=False)
    for z, r in ((.88, .135), (1.0, .153)):
        ring("iron_forged", (.1, -.095, z), r, .012, .03, 12)
    curve("iron_forged", [(.1 + .15 * math.cos(a), -.095, 1.04 + .12 * math.sin(a)) for a in (pi * i / 6 for i in range(7))], .014)


def wedge(a0, a1, r0, r1, z0, z1, surface, c=.016):
    """A stone of a ring, its outer edges chamfered."""
    pt = lambda a, r, z: (r * math.cos(a), r * math.sin(a), z)
    g, m = c / r1, (a0 + a1) / 2
    front = [pt(a0 + g, r1, z0 + c), pt(m, r1, z0 + c), pt(a1 - g, r1, z0 + c), pt(a1 - g, r1, z1 - c), pt(m, r1, z1 - c), pt(a0 + g, r1, z1 - c)]
    edge = [pt(a0, r1 - c, z0), pt(m, r1 - c, z0), pt(a1, r1 - c, z0), pt(a1, r1 - c, z1), pt(m, r1 - c, z1), pt(a0, r1 - c, z1)]
    back = [pt(a0, r0, z0), pt(m, r0, z0), pt(a1, r0, z0), pt(a1, r0, z1), pt(m, r0, z1), pt(a0, r0, z1)]
    pts = front + edge + back
    faces = [(0, 1, 4, 5), (1, 2, 3, 4)]
    for i in range(6):
        j = (i + 1) % 6
        faces += [(i, j, j + 6, i + 6), (i + 6, j + 6, j + 12, i + 12)]
    faces += [(17, 16, 13, 12), (16, 15, 14, 13)]
    part(surface, pts, faces, grain=None)


def crates():
    for k, (x, y, side, z) in enumerate(((0, 0, .9, 0), (.92, .05, .8, 0), (.25, .88, .7, 0), (.1, .05, .65, .88), (-.8, -.15, .55, 0))):
        crate(x, y, z, side, k)
        if not z:
            footing(x, y, side - .2, side - .2, .012)
    cask(.98, .95, 0, sides=11, hoops=3)
    footing(.98, .95, .4, .4, .005)
    curve("rope", [(.1 + .12 * math.cos(a), .05 + .12 * math.sin(a), 1.535 + .01 * (a > 6)) for a in (i * pi / 4 for i in range(14))], .03)


def wheel(x, y, r, side, spokes=12):
    """A cart wheel in the x-z plane with felloes, an iron tyre, spokes and a hub."""
    turn = turned(pi / 2, 0, 0)
    ring("iron_forged", (x, y, r), r - .012, .024, .105, 24, turn)
    ring("oak_dark", (x, y, r), r - .07, .095, .085, 24, turn)
    for i in range(spokes):
        a = 2 * pi * (i + .5) / spokes
        bar("oak", (x + .08 * math.cos(a), y, r + .08 * math.sin(a)), (x + (r - .1) * math.cos(a), y, r + (r - .1) * math.sin(a)), .045, .05, c=.01)
    turned_("oak_dark", [(.075, -.1), (.125, -.06), (.13, .06), (.085, .12)], (x, y, r), sides=12, turn=turned(pi / 2 if side < 0 else -pi / 2, 0, 0))
    ring("iron_forged", (x, y + side * .085, r), .11, .018, .025, 12, turn)
    turned_("iron_forged", [(.04, .1), (.035, .16), (0, .17)], (x, y, r), sides=8, turn=turned(pi / 2 if side < 0 else -pi / 2, 0, 0))


def cart(long, wide, load, name, turn=None, shafts=1):
    a, b = long / 2, wide / 2
    d = random.Random(long)
    for k in range(5):
        yc = -b + (k + .5) * wide / 5
        bar("oak", (-a, yc, .77 + d.uniform(-.006, .006)), (a, yc, .77), wide / 5 - .016, .08, c=.012)
    for s in (-1, 1):
        for z in (.93, 1.14):
            bar("oak", (-a, s * b, z), (a, s * b, z), .05, .13, c=.012)
        for k in range(4):
            px = -a + .06 + k * (long - .12) / 3
            bar("oak_dark", (px, s * (b + .058), .66), (px, s * (b + .058), 1.26), .085, .07)
            stud((px, s * (b + .095), .77), (0, s, 0), .02)
            stud((px, s * (b + .095), 1.14), (0, s, 0), .016)
        bar("oak_dark", (-a - .02, s * (b - .1), .68), (a + .02, s * (b - .1), .68), .09, .09)
        wheel(0, s * (b + .2), .62, s)
    bar("oak_dark", (0, -b - .24, .62), (0, b + .24, .62), .15, .13)
    for x in (-a, a):
        bar("oak_dark", (x, -b, .93), (x, b, .93), .06, .15)
        bar("oak_dark", (x, -b, 1.09), (x, b, 1.09), .045, .1)
    if shafts > 0:
        for s in (-1, 1):
            bar("oak", (a - .3, s * b * .7, .67), (a + 1.5, s * b * .5, .67), .085, .09)
            block("iron_forged", (a + 1.4, s * b * .52 - .06, .61), (a + 1.45, s * b * .52 + .06, .73), c=.008)
        bar("oak_dark", (a + 1.45, -b * .53, .66), (a + 1.45, b * .53, .66), .08, .07)
        bar("oak_dark", (a + 1.46, 0, -.05), (a + 1.46, 0, .65), .1, .1)
        footing(a + 1.46, 0, .16, .16, .03)
    else:       # unhitched: the shafts lie down from the bed to the ground
        for s in (-1, 1):
            bar("oak", (-a + 1.2, s * b * .7, .66), (-a - .02, s * b * .7, .64), .085, .09)
            bar("oak", (-a, s * b * .7, .64), (-a - 1.0, s * b * .55, .05), .085, .09)
        bar("oak_dark", (-a - .82, -b * .58, .155), (-a - .82, b * .58, .155), .07, .06)
        bar("oak_dark", (-a + .72, 0, -.05), (-a + .72, 0, .66), .12, .12)
        footing(-a + .72, 0, .18, .18, .03)


def cart_casks():
    cart(2.0, 1.1, "casks", "yard_cart_casks")
    for i in range(2):
        for j in (-.27, .27):
            cask(-.6 + i * .58, j, .81, .6, .42, sides=10, hoops=3, bung=False)
    curve("rope", [(.22, -.55, 1.1), (.2, -.3, 1.44), (.2, .3, 1.44), (.22, .55, 1.1)], .025)


def cart_sacks():
    # The thing was built turned: its length runs north.
    with kit.placed((0, 0, 0), turned(0, 0, pi / 2)):
        cart(2.2, 1.15, "sacks", "yard_cart_sacks", shafts=-1)
    sacks_of("yard_cart_sacks")


def fire():
    d = random.Random(9)
    for k, (kind, x0, y0, z0, x1, y1, z1) in enumerate(rows("yard_fire")[:13]):
        x, y, w = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2
        turned_("stone_cut", [(w * 1.0, -.1), (w * 1.12, z1 * .45), (w * .85, z1 * .9), (w * .4, z1 * 1.06), (0, z1 * 1.08)], (x, y, 0),
                sides=7, smooth=False, phase=d.random())
    turned_("coals", [(.54, -.05), (.45, .025), (.2, .05), (0, .055)], sides=14, smooth=False)
    for (x0, y0, x1, y1, z) in ((-.4, 0, .4, .02, .1), (.04, -.25, .08, .45, .16), (-.38, -.14, .17, -.1, .2)):
        round_("bark", (x0, y0, z), (x1, y1, z), .055, .045, sides=8, caps="coals", wob=.12)
    for x in (-.8, .8):
        bar("iron_forged", (x, 0, -.1), (x, 0, 1.3), .05, .05)
        footing(x, 0, .12, .12, .02)
        curve("iron_forged", [(x, -.06, 1.39), (x, -.025, 1.3), (x, .025, 1.3), (x, .06, 1.39)], .022)
        for s in (-1, 1):
            bar("iron_forged", (x, s * .28, 0), (x, 0, .42), .025, .025)
    bar("iron_forged", (-.9, 0, 1.33), (.9, 0, 1.33), .04, .04)
    kit.chain("iron_forged", (0, 0, 1.33), (0, 0, 1.06), .07, .008)
    curve("iron_forged", [(.21 * math.cos(a), 0, .83 + .23 * math.sin(a)) for a in (pi * i / 8 for i in range(9))], .016)
    turned_("iron_cast", [(0, .52), (.12, .535), (.2, .6), (.215, .69), (.19, .78), (.2, .81), (.222, .82)], sides=18, closed=False)
    turned_("iron_cast", [(.235, .815), (.23, .85), (.12, .872), (.03, .876), (.035, .9), (0, .91)], sides=18, closed=False)
    ring("iron_forged", (0, 0, .7), .217, .012, .03, 18)
    # two benches of halved trunks on stubby feet
    for k, (cx, cy, lx, ly) in enumerate(((0, 1.7, 2.0, .36), (-1.75, .1, .36, 1.6))):
        ex = lx > ly
        long, wide = (lx, ly) if ex else (ly, lx)
        p = lambda u, v, z: (cx + u, cy + v, z) if ex else (cx + v, cy + u, z)
        out = [(-.5, .42), (-.5, .37), (-.4, .29), (-.15, .25), (.15, .25), (.4, .29), (.5, .37), (.5, .42)]
        n = len(out)
        pts = [p(u * long, v * wide, z) for u in (-.5, .5) for v, z in out]
        part("bark", pts, [(i, i + 1, i + 1 + n, i + n) for i in range(n - 1)], closed=False, grain=0 if ex else 1)
        part("oak", pts, [(n - 1, 0, n, 2 * n - 1), tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))], closed=False, grain=None)
        for u in (-long * .32, long * .32):
            round_("bark", p(u, 0, -.05), p(u, 0, .28), .11, .09, sides=8, caps="oak", wob=.1)
            footing(*p(u, 0, 0)[:2], .18, .18, -.03)


def logs():
    all_ = rows("yard_logs")
    d = random.Random(6)
    for k in range(9):
        _, x0, y0, z0, x1, y1, z1 = all_[k * 5]
        y, x0, x1 = (y0 + y1) / 2, x0 + .012, x1 - .012
        z = (z0 + z1) / 2
        round_("bark", (x0, y, z), (x1, y + d.uniform(-.01, .01), z), .235, .205, sides=12, caps="oak", wob=.07, stations=(.35, .7), rim=.14)
        for x, s, r in ((x0, -1, .235), (x1, 1, .205)):
            for q in (.5,):
                ring("oak_dark", (x + s * .008, y, z), r * q, .007, .003, 12, turned(0, pi / 2, 0))
            a = d.uniform(0, 2 * pi)
            bar("oak_dark", (x + s * .009, y, z), (x + s * .009, y + r * .7 * math.cos(a), z + r * .7 * math.sin(a)), .006, .012, c=0)
        for _ in range(1):          # stubs of branches
            px, a = d.uniform(x0 + .5, x1 - .5), d.uniform(.2, 2.9)
            round_("bark", (px, y + .15 * math.cos(a), z + .15 * math.sin(a)), (px + .08, y + .25 * math.cos(a), z + .25 * math.sin(a)), .05, .035, sides=6, caps="oak")
    for x in (-1.4, 1.4):
        for s in (-1, 1):
            bar("oak_dark", (x, s * .98, .05), (x, s * .98, 1.02), .12, .12, at_=(.3,))
            prism("oak_dark", [(-.06, 0), (.06, 0), (0, .07)], .12, (x, s * .98, 1.02), FACE_E)
            footing(x, s * .98, .18, .18, .07)
            block("iron_forged", (x - .068, s * .98 - .068, .82), (x + .068, s * .98 + .068, .87), c=.006)
        bar("oak_dark", (x, -1.03, -.02), (x, 1.03, -.02), .12, .1)


def fence(name):
    def make():
        boxes = rows(name)
        d = random.Random(name)
        posts = [r for r in boxes if r[6] - r[3] > .9]
        ns = "_ns_" in name
        for _, x0, y0, z0, x1, y1, z1 in posts:
            x, y = (x0 + x1) / 2, (y0 + y1) / 2
            bar("oak_grey", (x, y, -.08), (x, y, z1 - .07), .15, .15, c=.03, at_=(.3,), wob=.006, d=d)
            turned_("oak_grey", [(.098, 0), (.1, .02), (0, .095)], (x, y, z1 - .07), sides=4, smooth=False, phase=pi / 4)
            footing(x, y, .17, .17, -.04, c=.02)
        for kind, x0, y0, z0, x1, y1, z1 in boxes:
            if z1 - z0 > .9:
                continue
            z = (z0 + z1) / 2
            a, b = ((( (x0 + x1) / 2, y0, z), ((x0 + x1) / 2, y1, z)) if ns else ((x0, (y0 + y1) / 2, z), (x1, (y0 + y1) / 2, z)))
            surface = "oak" if kind == "floor" else "oak_grey"
            bar(surface, (a[0], a[1], z + d.uniform(-.018, .018)), (b[0], b[1], z + d.uniform(-.018, .018)), .065, .115, c=.022,
                at_=(.33, .66), wob=.008, d=d)
            for e in (a, b):
                out = (1, 0, 0) if ns else (0, -1, 0)
                stud((e[0] + out[0] * .082, e[1] + out[1] * .082 + (0 if not ns else 0), z), out, .016, "iron_forged")
    return make


# ------------------------------------------------------------------------------------------------ the big things

def banner_cloth(x, y0, y1, z0, z1, surface, wave=.028, nz=10, ny=8, seed=0):
    """A cloth hanging in folds in the y-z plane round x."""
    f = lambda y, z: x + wave * math.sin((y - y0) / max(y1 - y0, .01) * 3 * pi + seed) * min(1, (z1 - z) * 1.2)
    pts, faces = [], []
    for s in (-.008, .008):
        base = len(pts)
        for i in range(nz + 1):
            z = z0 + (z1 - z0) * i / nz
            pts += [(f(y, z) + s, y, z) for y in (y0 + (y1 - y0) * j / ny for j in range(ny + 1))]
        q = [(base + i * (ny + 1) + j, base + i * (ny + 1) + j + 1, base + (i + 1) * (ny + 1) + j + 1, base + (i + 1) * (ny + 1) + j)
             for i in range(nz) for j in range(ny)]
        faces += q if s > 0 else [f_[::-1] for f_ in q]
    part(surface, pts, faces, smooth=True, sharp=50, closed=False, grain=None)
    return f


def emblem(x, z, r, sides=(-1, 1)):
    """A gear within a pointed arch, on both faces of a cloth."""
    for s in sides:
        cog("bronze", (x + s * .045, 0, z), r, 12, .022, FACE_E)
        line = kit.pointed(r * 2.5, -r * .5, 6, 1.0)
        curve("bronze", [(x + s * .045, a, z + b) for a, b in [(line[0][0], -r * 1.5)] + line + [(line[-1][0], -r * 1.5)]], .018, .05)


def banner():
    block("stone_cut", (-.4, -.4, FOOT), (.4, .4, .2), c=.04)
    block("stone_cut", (-.3, -.3, .2), (.3, .3, .45), c=.05)
    turned_("oak_dark", [(.14, .42), (.105, 1.2), (.09, 5.0), (.07, 7.6)], sides=8, smooth=False)
    for z, r in ((.5, .135), (1.2, .112), (3.0, .105), (7.0, .086), (7.55, .08)):
        ring("iron_forged", (0, 0, z), r, .016, .07, 8, phase=0)
    for s in (-1, 1):
        for t in (-1, 1):
            curve("iron_forged", [(s * .39, t * .0, .2), (s * .2, t * .0, .55), (s * .12, 0, 1.05)], .03) if t > 0 else \
                curve("iron_forged", [(0, s * .39, .2), (0, s * .2, .55), (0, s * .12, 1.05)], .03)
    bar("oak_dark", (.02, -.86, 7.07), (.02, .86, 7.07), .13, .12)
    for s in (-1, 1):
        turned_("bronze", [(.045, 0), (.075, .05), (.07, .09), (0, .16)], (.02, s * .85, 7.07), sides=8, turn=turned(-s * pi / 2, 0, 0))
        arch_brace("iron_forged", (.02, s * .07, 6.55), (.02, s * .55, 7.02), .025, .03)
    f = banner_cloth(.14, -.7, .7, 3.55, 7.02, "tile_clay", nz=14, ny=12)
    for s in (-1, 1):       # the two tails, pointed
        y0, y1 = sorted((s * .2, s * .7))
        for off in (-.008, .008):
            pts = [(f(y0, 3.55) + off, y0, 3.55), (f(y1, 3.55) + off, y1, 3.55), (f(y1, 3.55) + off, y1, 3.2), (.14 + off, (y0 + y1) / 2, 2.98),
                   (f(y0, 3.55) + off, y0, 3.2)]
            part("tile_clay", pts, [(0, 1, 2, 3, 4) if off < 0 else (4, 3, 2, 1, 0)], closed=False, grain=None)
        curve("linen", [(.14, y0, 3.2), (.14, (y0 + y1) / 2, 2.98), (.14, y1, 3.2)], .03, .04)
    for z0, z1 in ((6.36, 6.54), (6.6, 6.66), (3.75, 3.85)):
        banner_cloth(.14, -.705, .705, z0, z1, "linen", wave=.028, nz=1, ny=12) if False else None
        for s in (-1, 1):
            pts = [(f(y, (z0 + z1) / 2) + s * .012, y, z) for z in (z0, z1) for y in (-.7 + 1.4 * j / 12 for j in range(13))]
            q = [(j, j + 1, j + 14, j + 13) for j in range(12)]
            part("linen", pts, q if s > 0 else [a[::-1] for a in q], closed=False, grain=None)
    emblem(.14, 5.05, .27)
    finial(7.58, (0, 0), "bronze", high=.55)


def crane():
    d = random.Random(31)
    # the stone base, two courses of dressed blocks
    block("stone_cut", (-1.2, -1.2, FOOT), (1.2, 1.2, .2), c=.03)
    for z0, z1, n, shift in ((.0, .28, 3, 0), (.28, .55, 4, .5)):
        for side in range(4):
            with kit.placed((0, 0, 0), turned(0, 0, side * pi / 2)):
                xs = [-1.3] + [-1.3 + (2.14 / n) * (i + .5 * (shift > 0)) for i in range(1, n)] + [.84]
                for a, b in zip(xs, xs[1:]):
                    block("stone_cut", (a + .008, -1.3 + d.uniform(0, .02), z0 + .006), (b - .008, -.84, z1), c=.035)
    block("stone_cut", (-.86, -.86, .2), (.86, .86, .55), c=.04)
    bar("oak_dark", (0, 0, .45), (0, 0, 9.05), .55, .55, c=.07, at_=(.1, .4, .7), wob=.006)
    for z in (.7, 4.25, 5.55, 8.35, 9.0):
        block("iron_forged", (-.3, -.3, z), (.3, .3, z + .1), c=.012)
        for s in (-1, 1):
            for u in (-.18, .18):
                stud((s * .301, u, z + .05), (s, 0, 0), .025)
                stud((u, s * .301, z + .05), (0, s, 0), .025)
    for sx, sy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
        bar("oak_dark", (sx * 1.62, sy * 1.62, .34), (sx * .17, sy * .17, 4.22), .25, .25, at_=(.5,))
        block("iron_forged", (sx * 1.55 - .18, sy * 1.55 - .18, .0), (sx * 1.55 + .18, sy * 1.55 + .18, .5), c=.04)
        footing(sx * 1.55, sy * 1.55, .44, .44, .06)
        arch_brace("oak", (sx * 1.0, sy * 1.0, 2.05), (sx * .25, sy * .25, 2.55), .14, .14)
    # the jib, its pointed knee, stays and the king pin
    bar("oak_dark", (-6.4, 0, 8.75), (1.6, 0, 8.75), .34, .4, at_=(.25, .5, .75))
    bar("oak_dark", (-.22, 0, 5.62), (-4.45, 0, 8.55), .22, .24, at_=(.5,))
    arch_brace("oak", (-.28, 0, 6.9), (-2.45, 0, 8.55), .14, .17, 8)
    bar("oak", (-1.6, 0, 6.57), (-1.6, 0, 8.55), .12, .12)
    for x in (-6.2, -4.5, -2.4, -.4, .4, 1.4):
        block("iron_forged", (x - .06, -.19, 8.53), (x + .06, .19, 8.97), c=.012)
    for x in (-5.9, 1.55):
        for y in (-.1, .1):
            bar("iron_forged", (0, y, 10.62), (x, y, 8.98), .045, .045)
    bar("oak_dark", (0, 0, 9.0), (0, 0, 10.75), .28, .28)
    block("iron_forged", (-.18, -.18, 10.5), (.18, .18, 10.68), c=.02)
    pyramid("oak_dark", .34, .34, 10.75, 11.25, course=.2, wide=.16)
    finial(11.25, high=.55)
    # the counterweight: stones in an iron cradle
    for i in range(3):
        for k in range(2):
            x = .9 + i * .3 + (.0 if k == 0 else .06)
            block("stone_cut", (x, -.4, 7.9 + k * .32), (x + .28 - .04 * k, .4, 8.2 + k * .32), c=.04, jit=.02)
    for x in (.93, 1.77):
        for y in (-.41, .41):
            bar("iron_forged", (x, y, 7.86), (x, y * .5, 8.96), .04, .04)
        bar("iron_forged", (x, -.43, 7.87), (x, .43, 7.87), .06, .05)
    for y in (-.3, .3):
        bar("iron_forged", (.9, y, 7.86), (1.8, y, 7.86), .06, .05)
    # the treadwheel: two rims, spokes, the treads a man walks on
    cx, cz, R = 2.45, 1.95, 1.7
    turn = turned(pi / 2, 0, 0)
    for y in (-.55, .55):
        ring("oak_dark", (cx, y, cz), R, .2, .12, 40, turn)
        ring("iron_forged", (cx, y, cz), R + .11, .03, .13, 40, turn)
        for i in range(4):
            a = 2 * pi * i / 4
            bar("oak", (cx + .15 * math.cos(a), y, cz + .15 * math.sin(a)), (cx + (R - .07) * math.cos(a), y, cz + (R - .07) * math.sin(a)), .1, .08)
        cog("bronze", (cx, y + math.copysign(.08, y), cz), .36, 18, .06, FACE_S)
    for i in range(30):
        a = 2 * pi * i / 30
        r = R - .08
        with kit.placed((cx + r * math.cos(a), 0, cz + r * math.sin(a)), turned(0, -a, 0)):
            block("oak", (-.03, -.54, -.13), (.03, .54, .13), c=.012)
    round_("oak_dark", (cx, -.98, cz), (cx, .98, cz), .12, sides=10)
    for y in (-.9, .9):
        bar("oak_dark", (cx, y, .1), (cx, y, 2.1), .2, .2, at_=(.2,))
        block("iron_forged", (cx - .15, y - .11, cz - .16), (cx + .15, y + .11, cz + .16), c=.03)
        footing(cx, y, .28, .28, .12)
        for s in (-1, 1):
            bar("oak_dark", (cx + s * .55, y, .05), (cx, y, 1.3), .11, .11)
            footing(cx + s * .55, y, .16, .16, .07)
    bar("oak_dark", (.2, -.9, .3), (cx + .1, -.9, .3), .12, .14)
    bar("oak_dark", (.2, .9, .3), (cx + .1, .9, .3), .12, .14)
    # rope from the axle over the sheaves to the hook, and the load
    rope = [(cx - .1, .0, cz + .12), (.34, .0, 8.45), (.1, 0, 9.05), (-.3, 0, 9.05), (-5.86, 0, 9.05), (-5.9, 0, 8.9), (-5.9, 0, 4.62)]
    for a, b in zip(rope, rope[1:]):
        round_("rope", a, b, .03, sides=6)
    for x, z in ((.18, 9.02), (-5.88, 8.75)):
        cog("bronze", (x, 0, z), .24 if x < 0 else .2, 16, .07, FACE_S)
        for y in (-.19, .19):
            block("iron_forged", (x - .09, y - .02, z - .15), (x + .09, y + .02, z + .15), c=.008)
    turned_("iron_forged", [(.04, 4.4), (.11, 4.46), (.11, 4.6), (.04, 4.68)], (-5.9, 0, 0), sides=10)
    curve("iron_forged", [(-5.9, 0, 4.42), (-5.9, 0, 4.25), (-5.8, 0, 4.18), (-5.82, 0, 4.3)], .045)
    crate(-5.9, 0, 2.3, 1.3, 7)
    for k in range(5):
        y = -.6 + k * .3
        bar("oak", (-6.65, y, 2.25), (-5.15, y, 2.25), .27, .08)
    for sx in (-1, 1):
        for sy in (-1, 1):
            round_("rope", (-5.9 + sx * .68, sy * .68, 2.3), (-5.9, 0, 4.25), .022, sides=5)


def ladder(x, top, rail=.32, rung=.3, lean=0.0, wood="oak_dark"):
    for y in (-rail, rail):
        bar(wood, (x + lean, y, .02), (x, y, top), .075, .09, at_=(.33, .66))
        footing(x + lean, y, .12, .14, .05)
    for k in range(1, int(top / rung)):
        z = k * rung + .03
        xx = x + lean * (1 - z / top)
        bar("oak", (xx, -rail - .04, z), (xx, rail + .04, z), .045, .045)


def watchtower():
    d = random.Random(41)
    for sx in (-1, 1):
        for sy in (-1, 1):
            bar("oak_dark", (sx * 1.99, sy * 1.99, .35), (sx * 1.55, sy * 1.55, 7.02), .32, .32, c=.05, at_=(.12, .5), wob=.006)
            block("stone_cut", (sx * 2.0 - .25, sy * 2.0 - .25, FOOT), (sx * 2.0 + .25, sy * 2.0 + .25, .34), c=.05)
            block("stone_cut", (sx * 2.0 - .21, sy * 2.0 - .21, .34), (sx * 2.0 + .21, sy * 2.0 + .21, .5), c=.06)
            bar("oak_dark", (sx * 1.65, sy * 1.65, 7.0), (sx * 1.65, sy * 1.65, 9.62), .2, .2)
    post_at = lambda z: 2.0 - .45 * z / 7.0
    for low, high in ((.4, 3.4), (3.6, 6.6)):
        a, b = post_at(low) - .08, post_at(high) - .08
        for s in (-1, 1):
            bar("oak_dark", (-a, s * a, low), (b, s * b, high), .15, .17, at_=(.5,))
            bar("oak_dark", (s * a, a, low), (s * b, -b, high), .15, .17, at_=(.5,))
            for p, q in (((-a, s * a, low), (b, s * b, high)), ((s * a, a, low), (s * b, -b, high))):
                for e, o in ((p, q), (q, p)):
                    m = V(e).lerp(V(o), .035)
                    out = (0, s, 0) if p[1] == s * a else (s, 0, 0)
                    stud(m + V(out) * .09, out, .045)
    for z in (3.54, 6.74):
        h = post_at(z)
        for s in (-1, 1):
            bar("oak_dark", (-h - .14, s * (h + .02), z), (h + .14, s * (h + .02), z), .18, .19)
            bar("oak_dark", (s * (h + .02), -h - .14, z - .02), (s * (h + .02), h + .14, z - .02), .18, .19)
            for t in (-1, 1):
                arch_brace("oak_dark", (s * (h + .02) - s * .0, t * (h - .06), z - .75), (s * (h + .02), t * (h - .75), z - .08), .11, .13)
                arch_brace("oak_dark", (t * (h - .06), s * (h + .02), z - .75), (t * (h - .75), s * (h + .02), z - .08), .11, .13)
    for y in (-1.6, -.8, 0, .8, 1.6):
        bar("oak_dark", (-2.02, y, 6.94), (2.02, y, 6.94), .12, .12)
    for k in range(9):
        x = -1.73 + k * .433
        bar("oak", (x, -2.05 + d.uniform(-.02, .02), 7.08), (x, 2.05 + d.uniform(-.02, .02), 7.08), .418, .16, c=.02)
    # the parapet of pointed boards and two rails; east is open for the ladder
    pointed_board = [(-.22, 0), (.22, 0), (.22, .42), (.12, .52), (0, .6), (-.12, .52), (-.22, .42)]
    for s in (-1, 1):
        for k in range(5):
            x = -1.8 + k * .9
            prism("oak", pointed_board, .05, (x, s * 1.95, 7.16), FACE_S)
            cog("iron_forged", (x, s * 1.985, 7.42), .09, 8, .02, FACE_S, spokes=4) if k % 2 == 0 else None
        for y in (7.71, 8.21):
            bar("oak_dark", (-2.02, s * 1.95, y), (2.02, s * 1.95, y), .11, .12)
        for x in (-1.0, 1.0):
            bar("oak_dark", (x * .95, s * 1.95, 7.16), (x * .95, s * 1.95, 8.2), .08, .08)
    for y in (7.71, 8.21):
        bar("oak_dark", (-1.95, -2.0, y), (-1.95, 2.0, y), .11, .12)
    for k in range(5):
        prism("oak", pointed_board, .05, (-1.95, -1.55 + k * .775, 7.16), FACE_E)
    for sx in (-1, 1):
        for sy in (-1, 1):
            bar("oak_dark", (sx * 1.95, sy * 1.95, 7.1), (sx * 1.95, sy * 1.95, 8.3), .13, .13)
    # pointed arches under the roof
    for s in (-1, 1):
        for t in (-1, 1):
            arch_brace("oak_dark", (t * 1.63, s * 1.65, 8.7), (t * .05, s * 1.65, 9.5), .1, .12, 7)
            arch_brace("oak_dark", (s * 1.65, t * 1.63, 8.7), (s * 1.65, t * .05, 9.5), .1, .12, 7)
        bar("oak_dark", (-1.85, s * 1.65, 9.52), (1.85, s * 1.65, 9.52), .18, .17)
        bar("oak_dark", (s * 1.65, -1.85, 9.5), (s * 1.65, 1.85, 9.5), .18, .17)
    ladder(2.25, 8.2)
    pyramid("oak_grey", 2.35, 2.35, 9.58, 11.3, under="oak", course=.3, wide=.25)
    bar("oak_dark", (0, 0, 11.1), (0, 0, 12.5), .11, .11)
    finial(12.45, high=.45, gear_=True)
    turn = FACE_S
    prism("tile_clay", [(.06, 11.85), (.95, 11.85), (.72, 12.12), (.95, 12.4), (.06, 12.4)], .03, (0, 0, 0), turn)
    cog("iron_forged", (.34, -.025, 12.12), .13, 10, .02, FACE_S, spokes=4)


def water_tower():
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * 1.35, sy * 1.35
            bar("oak_dark", (x, y, .3), (x, y, 4.42), .3, .3, c=.045, at_=(.15, .5))
            block("stone_cut", (x - .24, y - .24, FOOT), (x + .24, y + .24, .12), c=.05)
            block("stone_cut", (x - .19, y - .19, .12), (x + .19, y + .19, .34), c=.05)
            for z in (.55, 4.05):
                block("iron_forged", (x - .165, y - .165, z), (x + .165, y + .165, z + .09), c=.012)
    for s in (-1, 1):
        bar("oak_dark", (-1.3, s * 1.4, .55), (1.3, s * 1.4, 4.0), .15, .18, at_=(.5,))
        bar("oak_dark", (s * 1.4, 1.3, .55), (s * 1.4, -1.3, 4.0), .15, .18, at_=(.5,))
        for t in (-1, 1):
            arch_brace("oak_dark", (t * 1.28, s * 1.35, 3.55), (t * .5, s * 1.35, 4.42), .12, .14)
            arch_brace("oak_dark", (s * 1.35, t * 1.28, 3.55), (s * 1.35, t * .5, 4.42), .12, .14)
        bar("oak_dark", (-1.75, s * 1.35, 4.52), (1.75, s * 1.35, 4.52), .22, .25)
        bar("oak_dark", (s * 1.35, -1.75, 4.5), (s * 1.35, 1.75, 4.5), .22, .25)
    for k in range(9):
        x = -1.6 + k * .4
        h = math.sqrt(max(1.9 ** 2 - x * x, .3))
        bar("oak", (x, -h, 4.66), (x, h, 4.66), .385, .07)
    # the tank of staves, hooped
    n = 40
    r = 1.93
    pts, faces = [], []
    zs = (4.68, 5.1, 6.15, 7.05, 7.32)
    for z in zs:
        for i in range(n * 3):
            q = r - (.028 if i % 3 == 0 else 0) - (z - 4.68) * .012
            a = 2 * pi * (i + (0 if i % 3 == 0 else -.1 if i % 3 == 1 else .1)) / (n * 3)
            pts.append((q * math.cos(a), q * math.sin(a), z))
    m = n * 3
    for k in range(len(zs) - 1):
        faces += [(k * m + i, k * m + (i + 1) % m, (k + 1) * m + (i + 1) % m, (k + 1) * m + i) for i in range(m)]
    part("oak", pts, faces, smooth=True, sharp=25, closed=False)
    turned_("oak", [(0, 4.69), (1.9, 4.69)], sides=n, closed=False, smooth=False)
    for z in (5.09, 6.19, 7.09):
        rr = r - (z - 4.68) * .012 + .012
        ring("iron_forged", (0, 0, z), rr, .03, .17, n)
        for i in range(8):
            a = 2 * pi * (i + .3) / 8
            block("iron_forged", (rr * math.cos(a) - .06, rr * math.sin(a) - .06, z - .11), (rr * math.cos(a) + .06, rr * math.sin(a) + .06, z + .11), c=.02)
    # a round roof of shingles
    m = 24
    for i in range(m):
        a, b = 2 * pi * i / m, 2 * pi * (i + 1) / m
        p = lambda q, ang, z: (q * math.cos(ang), q * math.sin(ang), z)
        shingles("oak_grey", p(2.2, a, 7.27), p(2.2, b, 7.27), (0, 0, 8.85), (0, 0, 8.85), course=.3, wide=.23, seed=i)
        bar("oak_dark", p(2.17, a, 7.24), p(2.17, b, 7.24), .09, .09, c=.012)
    turned_("oak_dark", [(2.12, 7.25), (0, 8.75)], sides=m, closed=False, smooth=False)
    turned_("bronze", [(.3, 8.66), (.2, 8.85), (.08, 8.95), (.1, 9.02), (0, 9.1)], sides=12, closed=False)
    finial(9.05, surface="iron_forged", high=.6)
    # the spout to the east, its sluice and pull
    for y in (-.11, .11):
        bar("oak_dark", (1.75, y, 4.97), (2.9, y, 4.9), .05, .17)
    bar("oak", (1.75, 0, 4.91), (2.9, 0, 4.84), .2, .045)
    for x in (2.2, 2.8):
        block("iron_forged", (x - .035, -.145, 4.8), (x + .035, .145, 4.94), c=.008)
    block("iron_forged", (1.86, -.2, 4.8), (1.96, .2, 5.25), c=.02)
    cog("bronze", (2.02, 0, 5.3), .17, 12, .04, FACE_E)
    kit.chain("iron_forged", (2.05, .16, 5.3), (2.05, .16, 4.3), .09, .01)
    ring("iron_forged", (2.05, .16, 4.24), .07, .016, .02, 10, turned(pi / 2, 0, 0))
    ladder(-2.15, 7.45, .28, .32)
    for z in (4.6, 6.0, 7.0):
        for y in (-.28, .28):
            bar("iron_forged", (-2.15, y, z), (-1.85, y, z), .04, .04)
    for s in (-1, 1):
        cog("iron_forged", (0, s * 1.5, 4.52), .2, 12, .04, FACE_S)


def barn():
    d = random.Random(51)
    xs = (-5.8, -1.9, 1.9, 5.8)
    for x in xs:
        for y in (-2.8, 2.8):
            bar("oak_dark", (x, y, .22), (x, y, 3.9), .34, .34, c=.05, at_=(.12, .5), wob=.006)
            block("stone_cut", (x - .28, y - .28, FOOT), (x + .28, y + .28, .25), c=.06)
            block("iron_forged", (x - .185, y - .185, .3), (x + .185, y + .185, .4), c=.012)
        bar("oak_dark", (x, -3.05, 4.025), (x, 3.05, 4.025), .24, .25, at_=(.5,))
        bar("oak_dark", (x, 0, 4.1), (x, 0, 6.05), .18, .18)
        for s in (-1, 1):
            arch_brace("oak_dark", (x, s * 2.68, 2.55), (x, s * 1.6, 3.92), .15, .18, 6)
            arch_brace("oak_dark", (x, s * .06, 4.6), (x, s * 1.25, 5.3), .1, .12)
            bar("oak_dark", (x, s * 3.35, 4.02), (x, 0, 6.1), .18, .18)
            stud((x - .171, s * 2.8, 3.76), (-1, 0, 0), .035, "oak")
            stud((x + .171, s * 2.8, 3.76), (1, 0, 0), .035, "oak")
        cog("iron_forged", (x + math.copysign(.11, x), 0, 4.55), .2, 12, .04, FACE_E)
    for y in (-2.8, 2.8):
        bar("oak_dark", (-6.05, y, 3.78), (6.05, y, 3.78), .24, .24, at_=(.25, .5, .75))
        for x in xs:
            for s in (-1, 1):
                if abs(x + s * .9) < 6:
                    arch_brace("oak_dark", (x + s * .15, y, 2.65), (x + s * 1.15, y, 3.7), .12, .16, 6)
    bar("oak_dark", (-6.3, 0, 6.165), (6.3, 0, 6.165), .22, .23, at_=(.33, .66))
    # rafters, purlins, then the shingles; the south-east is still to be laid
    eave_y, eave_z, top_z = 3.55, 4.08, 6.36
    slope = lambda y: top_z - (top_z - eave_z) * abs(y) / eave_y
    for s in (-1, 1):
        x = -6.15
        while x < 6.2:
            bar("oak", (x, s * (eave_y - .05), slope(eave_y - .05) - .13), (x, s * .05, slope(.05) - .13), .09, .12)
            x += .82
        for y in (1.2, 2.45):
            bar("oak_dark", (-6.25, s * y, slope(y) - .2), (6.25, s * y, slope(y) - .2), .12, .12, at_=(.5,))
    def roof(x0, x1, s, f0, f1, seed):
        y0, z0 = s * eave_y * (1 - f0), eave_z + (top_z - eave_z) * f0
        y1, z1 = s * eave_y * (1 - f1), eave_z + (top_z - eave_z) * f1
        a, b = (x0, x1) if s < 0 else (x1, x0)
        shingles("oak_grey", (a, y0, z0), (b, y0, z0), (b, y1, z1), (a, y1, z1), course=.36, wide=.3, under="oak", seed=seed)
    roof(-6.28, 6.28, 1, 0, 1, 11)
    roof(-6.28, -.2, -1, 0, .66, 12)
    roof(-6.28, 6.28, -1, .66, 1, 13)
    for k in range(6):          # battens waiting for the rest
        y = -3.3 + k * .41
        bar("oak", (-.25, y, slope(y) - .045), (6.25 - d.uniform(0, .2), y, slope(y) - .045), .07, .035)
    bar("oak_dark", (-6.35, 0, 6.43), (6.35, 0, 6.43), .2, .14, at_=(.5,))
    for x in (-6.31, 6.31):
        for s in (-1, 1):
            if x < 0 or s > 0:
                bar("oak_dark", (x, s * 3.62, 4.02), (x, 0, 6.45), .07, .18)
            else:
                bar("oak_dark", (x, s * 3.62, 4.02), (x, 0, 6.45), .07, .12)
        finial(6.45, (x, 0), high=.7)
    # the boarded west end, and its gable with a pointed light
    for k in range(7):
        y = -2.4 + k * .8
        for j in (-.195, .195):
            bar("oak", (-5.85, y + j, .02), (-5.85, y + j, 2.6 + .1 * (k % 2) + d.uniform(-.03, .03)), .375, .06, c=.015)
    for z in (.55, 2.25):
        bar("oak_dark", (-5.91, -2.75, z), (-5.91, 2.75, z), .05, .14)
        for k in range(14):
            stud((-5.94, -2.6 + k * .4, z), (-1, 0, 0), .025)
    block("stone_cut", (-5.95, -2.7, FOOT), (-5.75, 2.7, .03), c=.02)
    y = -2.7
    while y < 2.7:
        top = slope(y + .12) - .2
        if abs(y + .12) > .55:
            bar("oak", (-5.84, y + .12, 4.1), (-5.84, y + .12, top), .225, .045, c=.01)
        y += .24
    line = kit.pointed(1.0, 4.75, 8, 1.0)
    curve("oak_dark", [(-5.88, -.5, 4.1)] + [(-5.88, a, b) for a, b in line] + [(-5.88, .5, 4.1)], .1, .12)
    bar("oak_dark", (-5.86, 0, 4.1), (-5.86, 0, 5.6), .06, .08)
    # a loft of hay above the head, over the west bay
    for y in (-2.2, -1.1, 0, 1.1, 2.2):
        bar("oak", (-5.75, y, 4.19), (-1.9, y, 4.19), .1, .08)
    for x in [-5.4 + .34 * i for i in range(10)]:
        bar("oak", (x, -2.4, 4.25), (x, 2.4, 4.25), .31, .045)
    for k, (x, y, z) in enumerate(((-5.0, -1.6, 4.27), (-4.1, -1.7, 4.27), (-4.9, -.6, 4.27), (-4.6, -1.2, 4.72), (-5.0, 1.4, 4.27), (-3.9, 1.5, 4.27), (-3.0, -1.5, 4.27))):
        block("straw", (x - .4, y - .28, z), (x + .4, y + .28, z + .44), c=.12, jit=.05)
        for u in (-.2, .2):
            block("iron_forged" if False else "oak_dark", (x + u - .012, y - .285, z - .004), (x + u + .012, y + .285, z + .446), c=0)


def kiln():
    d = random.Random(61)
    radius = lambda z: _interp(z, ((0, 2.9), (.5, 2.86), (1.0, 2.75), (1.45, 2.57), (1.95, 2.37), (2.4, 2.1), (2.9, 1.78), (3.4, 1.45), (3.86, 1.1), (3.98, .9)))
    # a plinth of cut stone, then courses of fired clay
    for i in range(30):
        a = 2 * pi * i / 30
        wedge(a + .006, a + 2 * pi / 30 - .006, 2.55, 2.93 + d.uniform(-.015, .015), 0, .28, "stone_cut", c=.035)
        wedge(a + .11, a + 2 * pi / 30 + .1, 2.55, 2.9 + d.uniform(-.015, .015), .29, .52, "stone_cut", c=.035)
    ring("stone_cut", (0, 0, -.6), 2.6, .5, 1.3, 30)
    door = lambda a, z: abs(math.atan2(math.sin(a - pi / 2), math.cos(a - pi / 2))) * radius(z) < .7 and z < 1.75
    z, k = .52, 0
    while z < 3.82:
        h = .24 if z < 2.9 else .2
        h = min(h, 3.86 - z)
        r = radius(z + h / 2)
        n = max(10, int(2 * pi * r / .56))
        for i in range(n):
            a = 2 * pi * (i + .5 * (k % 2)) / n
            if door(a + pi / n, z + h / 2):
                continue
            wedge(a + .006, a + 2 * pi / n - .006, r - .3, r + d.uniform(-.012, .012), z + .006, z + h, "brick_fire", c=.018)
        z, k = z + h, k + 1
    for zz in (1.02, 2.4, 3.42):        # iron hoops; the lowest breaks at the door
        rr = radius(zz) + .012
        for i in range(30):
            a0, a1 = 2 * pi * i / 30, 2 * pi * (i + 1) / 30
            if not door((a0 + a1) / 2, zz):
                bar("iron_forged", (rr * math.cos(a0), rr * math.sin(a0), zz), (rr * math.cos(a1), rr * math.sin(a1), zz), .035, .1, c=.008)
                if i % 3 == 0:
                    stud(((rr + .02) * math.cos(a0 + .1), (rr + .02) * math.sin(a0 + .1), zz), (math.cos(a0), math.sin(a0), 0), .03)
    # the crown and the chimney with its cap
    turned_("brick_fire", [(1.16, 3.78), (.9, 3.98), (.55, 4.1), (0, 4.14)], sides=20, smooth=False, closed=False)
    ring("stone_cut", (0, 0, 3.94), 1.1, .16, .18, 20)
    for k in range(3):
        z0, z1 = 3.98 + k * .3, 3.98 + (k + 1) * .3 - .012
        o = .2 * (k % 2)
        for side in range(4):
            with kit.placed((0, 0, 0), turned(0, 0, side * pi / 2)):
                for a, b in ((-.55, -.05 + o), (-.05 + o, .68)):
                    block("brick_fire", (a + .006, -.68, z0), (b - .006, -.42, z1), c=.025)
    for side in range(4):
        with kit.placed((0, 0, 0), turned(0, 0, side * pi / 2)):
            block("stone_cut", (-.8, -.8, 4.86), (.55, -.36, 5.0), c=.04)
            for x in (-.5, .5):
                bar("iron_forged", (x, -.55, 4.98), (x, -.55, 5.3), .05, .05)
    pyramid("iron_forged", .72, .72, 5.28, 5.66, wood="iron_forged", course=.16, wide=.3)
    finial(5.64, high=.5)
    kit.mark("smoke_1", (0, 0, 5.15))
    # the door to the north: a pointed arch of stone, iron leaf, lintel
    for s in (-1, 1):
        block("stone_cut", (s * .66 - .13, 2.45, -.1), (s * .66 + .13, 2.96, .66), c=.04)
        block("stone_cut", (s * .66 - .12, 2.45, .68), (s * .66 + .12, 2.95, 1.3), c=.04)
    block("stone_cut", (-.78, 2.5, 1.3), (.78, 3.08, 1.55), c=.04)
    block("stone_cut", (-.6, 2.5, FOOT), (.6, 3.1, .06), c=.03)
    block("iron_forged", (-.55, 2.9, .06), (.55, 3.0, 1.3), c=.015)
    for z in (.3, .75, 1.12):
        block("iron_forged", (-.56, 2.99, z), (.4, 3.03, z + .08), c=.01)
        for k in range(5):
            stud((-.48 + k * .2, 3.03, z + .04), (0, 1, 0), .024)
    ring("iron_forged", (.3, 3.035, .62), .08, .018, .022, 12, turned(pi / 2, 0, 0))
    line = kit.pointed(1.44, 1.55, 7, .72)
    pts = [(a, 2.8 - max(0, b - 1.55) * .36, b) for a, b in line]
    curve("stone_cut", pts, .3, .2)
    prism("brick_fire", [(a * .86, b - .06) for a, b in line], .1, (0, 2.5, 0), FACE_S)
    cog("iron_forged", (0, 2.62, 1.85), .2, 12, .05, FACE_S)
    # smoke holes in the lowest courses
    for x in (-2.2, -1.0, 1.0, 2.2):
        y = math.sqrt(max(8.6 - x * x, 1))
        a = math.atan2(y, x)
        rr = radius(.82)
        with kit.placed((rr * math.cos(a), rr * math.sin(a), .82), turned(0, 0, a)):
            block("stone_cut", (-.08, -.17, .1), (.08, .17, .2), c=.025)
            block("stone_cut", (-.08, -.17, -.2), (.08, .17, -.11), c=.025)
            for s in (-1, 1):
                block("stone_cut", (-.08, s * .12 - .045, -.11), (.065, s * .12 + .045, .1), c=.015)
            block("coals", (-.05, -.08, -.11), (.022, .08, .1), c=0)
    ladder(3.15, 2.6, .3, .3, wood="oak")
    for y in (-.3, .3):
        bar("iron_forged", (3.15, y, 2.45), (2.0, y, 2.45), .035, .035)
    # billets ready beside the door's sides, against the wall
    for i, (x, y) in enumerate(((-2.0, -1.55), (-1.55, -2.0))):
        for row, z in enumerate((.02, .24)):
            a = math.atan2(y, x)
            with kit.placed((2.72 * math.cos(a), 2.72 * math.sin(a), 0), turned(0, 0, a)):
                for j in range(5 - row):
                    split(-.05, .22, -.5 + row * .1 + j * .2, -.31 + row * .1 + j * .2, z, z + .21, i * 20 + row * 7 + j)


def _interp(z, table):
    for (a, ra), (b, rb) in zip(table, table[1:]):
        if z <= b:
            return ra + (rb - ra) * max(0, z - a) / (b - a)
    return table[-1][1]


def clock(x, z, r, face):
    """A dial on a face that looks along x (face 1 east, -1 west), its hands at seven minutes to twelve."""
    turn = FACE_E
    turned_("stone_cut", [(0, -.03), (r, -.03), (r, .03), (0, .031)], (x, 0, z), sides=20, turn=FACE_E, smooth=False, closed=False)
    ring("bronze", (x + face * .025, 0, z), r, .05, .05, 24, turn)
    for i in range(12):
        a = i * pi / 6
        s, c = math.sin(a), math.cos(a)
        bar("iron_forged", (x + face * .035, s * r * .68, z + c * r * .68), (x + face * .035, s * r * .85, z + c * r * .85), .014 if i % 3 else .03, .008, c=0)
    for minutes, long, w in ((53 * 6, .8, .022), (11 * 30 + 26.5, .52, .036)):
        a = math.radians(minutes)
        s, c = math.sin(a) * face, math.cos(a)      # clockwise as seen from outside
        bar("iron_forged", (x + face * .05, -s * r * .15, z - c * r * .15), (x + face * .05, s * r * long, z + c * r * long), w, .012, c=0)
    turned_("bronze", [(.035, 0), (.02, .03), (0, .035)], (x + face * .05, 0, z), sides=8, turn=turned(0, face * pi / 2, 0))


def gate_tower(inward):
    def make():
        mid = -inward * .55
        d = random.Random(71)
        for x in (mid - .95, mid + .95):
            for y in (-1.05, 1.05):
                bar("oak_dark", (x, y, .66), (x, y, 7.42), .42, .42, c=.065, at_=(.08, .4, .7), wob=.006)
                block("stone_cut", (x - .35, y - .35, FOOT), (x + .35, y + .35, .42), c=.06)
                block("stone_cut", (x - .29, y - .29, .42), (x + .29, y + .29, .7), c=.08)
                for z in (.82, 2.3, 4.4, 6.9):
                    block("iron_forged", (x - .225, y - .225, z), (x + .225, y + .225, z + .09), c=.014)
                    stud((x, y + math.copysign(.226, y), z + .045), (0, y, 0), .03)
        for z in (2.72, 4.82):
            for s in (-1, 1):
                bar("oak_dark", (mid - 1.22, s * 1.05, z), (mid + 1.22, s * 1.05, z), .2, .24, at_=(.5,))
                bar("oak_dark", (mid + s * .95, -1.3, z - .02), (mid + s * .95, 1.3, z - .02), .2, .23, at_=(.5,))
        for s in (-1, 1):
            bar("oak_dark", (mid - .85, s * 1.05, .75), (mid + .85, s * 1.05, 2.58), .15, .17)
            bar("oak_dark", (mid + s * .95, -.95, 2.85), (mid + s * .95, .95, 4.68), .15, .17)
            for t in (-1, 1):
                arch_brace("oak_dark", (mid + s * .95, t * .85, 1.95), (mid + s * .95, t * .03, 2.62), .11, .13, 6)
                arch_brace("oak_dark", (mid + t * .76, s * 1.05, 3.9), (mid + t * .02, s * 1.05, 4.72), .11, .13, 6)
        for k in range(8):
            y = -1.2 + .343 * (k + .5) - .14
            bar("oak", (mid - 1.2, y, 4.975), (mid + 1.2, y, 4.975), .33, .09)
        # the watch box: pointed boards on three sides, a rail to the way
        board = lambda h: [(-.132, 0), (.132, 0), (.132, h - .11), (0, h), (-.132, h - .11)]
        for k in range(8):
            h = .97 + .12 * (k % 2)
            for s in (-1, 1):
                prism("oak", board(h), .065, (mid - 1.0 + k * .286, s * 1.135, 5.04), FACE_S)
            prism("oak", board(h), .065, (mid - inward * 1.07, -.98 + k * .28, 5.04), FACE_E)
        for s in (-1, 1):
            bar("oak_dark", (mid - 1.18, s * 1.175, 5.45), (mid + 1.18, s * 1.175, 5.45), .05, .11)
            for k in range(6):
                stud((mid - .9 + k * .36, s * 1.201, 5.45), (0, s, 0), .022)
        bar("oak_dark", (mid - inward * 1.11, -1.18, 5.45), (mid - inward * 1.11, 1.18, 5.45), .05, .11)
        bar("oak_dark", (mid + inward * 1.05, -1.15, 5.93), (mid + inward * 1.05, 1.15, 5.93), .14, .15)
        for k in range(5):
            bar("oak_dark", (mid + inward * 1.05, -.6 + k * .3, 5.0), (mid + inward * 1.05, -.6 + k * .3, 5.9), .06, .06)
        for s in (-1, 1):
            for t in (-1, 1):
                arch_brace("oak_dark", (mid + t * .8, s * 1.05, 6.55), (mid + t * .02, s * 1.05, 7.3), .11, .13, 6)
                arch_brace("oak_dark", (mid + s * .95, t * .9, 6.55), (mid + s * .95, t * .02, 7.3), .11, .13, 6)
            bar("oak_dark", (mid - 1.25, s * 1.05, 7.4), (mid + 1.25, s * 1.05, 7.4), .2, .18)
            bar("oak_dark", (mid + s * .95, -1.35, 7.38), (mid + s * .95, 1.35, 7.38), .2, .18)
        pyramid("tile_clay", 1.38, 1.55, 7.45, 9.35, ridge=.18, mid=(mid, 0), under="oak_dark", course=.25, wide=.22)
        # the clock on the roof front, under its own small gable
        cx = mid + inward * 1.2
        prism("oak_dark", [(-.5, 7.45), (.5, 7.45), (.5, 8.0), (0, 8.55), (-.5, 8.0)], .34, (cx - inward * .19, 0, 0), FACE_E)
        for s in (-1, 1):
            shingles("tile_clay", (cx + inward * .06, s * .6, 7.95), (cx - inward * .5, s * .6, 7.95), (cx - inward * .5, 0, 8.64), (cx + inward * .06, 0, 8.64),
                     course=.2, wide=.19, under="oak_dark", seed=9 + s)
        finial(8.62, (cx, 0), high=.35, gear_=False)
        clock(cx + inward * .0, 7.95, .36, inward)
        bar("oak_dark", (mid, 0, 9.2), (mid, 0, 10.6), .13, .13)
        finial(10.55, (mid, 0), high=.4, gear_=False)
        a, b = mid + inward * .06, mid + inward * 1.05
        prism("tile_clay", [(a, 9.9), (b, 9.9), (b - inward * .24, 10.22), (b, 10.55), (a, 10.55)], .035, (0, 0, 0), FACE_S)
        cog("bronze", (mid + inward * .4, -.03, 10.22), .15, 10, .02, FACE_S, spokes=4)
        # the banner to the way, above the head
        x = inward * .52
        bar("oak_dark", (x, -.9, 5.84), (x, .9, 5.84), .09, .1)
        for y in (-.75, .75):
            bar("iron_forged", (x, y, 5.86), (mid + inward * 1.05, y * 1.1, 5.95), .03, .03)
        f = banner_cloth(x + inward * .03, -.75, .75, 2.75, 5.8, "tile_clay", wave=.025, nz=10, ny=10, seed=inward)
        xx = x + inward * .03
        for off in (-.008, .008):
            pts = [(xx + off, -.75, 2.75), (f(0, 2.75) + off, 0, 2.3), (xx + off, .75, 2.75)]
            part("tile_clay", pts, [(0, 1, 2) if off > 0 else (2, 1, 0)], closed=False, grain=None)
        curve("bronze", [(xx, -.75, 2.75), (xx, 0, 2.3), (xx, .75, 2.75)], .03, .045)
        for z0 in (4.72, 4.86):
            for s in (-1, 1):
                pts = [(f(y, z) + s * .013, y, z) for z in (z0, z0 + .09) for y in (-.75 + .15 * j for j in range(11))]
                q = [(j, j + 1, j + 12, j + 11) for j in range(10)]
                part("bronze", pts, q if s > 0 else [a_[::-1] for a_ in q], closed=False, grain=None)
        emblem(xx, 3.75, .23)
    return make


PIECES = {
    "yard_woodshed": woodshed, "yard_chopping": chopping, "yard_logs": logs, "yard_anvil": anvil, "yard_rack": rack,
    "yard_trough": trough, "yard_casks": casks, "yard_well": well, "yard_crates": crates, "yard_cart_casks": cart_casks,
    "yard_fire": fire, "yard_cart_sacks": cart_sacks, "yard_crane": crane, "yard_watchtower": watchtower,
    "yard_water_tower": water_tower, "yard_barn": barn, "yard_kiln": kiln,
    "yard_gate_tower_east": gate_tower(1), "yard_gate_tower_west": gate_tower(-1), "yard_banner": banner,
    **{name: fence(name) for name in ("yard_fence_ns_18", "yard_fence_ns_13", "yard_fence_ns_15", "yard_fence_ew_14",
                                      "yard_fence_ew_12", "yard_fence_ew_9", "yard_fence_ew_8")},
}

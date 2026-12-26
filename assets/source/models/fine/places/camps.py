"""Farmstead, windmill, charcoal camp, hunting lodge, fishing hut, the two camps and what stands beside the roads.

Every model is made to the boxes of world/specs.py (x east, y up, z north there; x east, y north, z up here).
The farmstead's house and well and the lodge's house are other models; chests are drawn by the game.
"""
import math
import random
from functools import lru_cache

import bmesh

import kit
from kit import Matrix, V, at, finish, lathe, placed, raw, rod, sweep, towards, turned

pi = math.pi
FOOT = -1.2


@lru_cache(None)
def _specs():
    import specs
    return specs.specs()


def boxes(name, kind=None, where=None):
    """The boxes of a model as (kind, x0, x1, y0, y1, z0, z1) in the directions here."""
    out = [(k, x0, x1, y0, y1, z0, z1) for k, x0, z0, y0, x1, z1, y1 in _specs()[name]]
    return [b for b in out if (kind is None or b[0] == kind) and (where is None or where(b))]


# ------------------------------------------------------------------------------------------------ plain parts

def B(surface, x0, x1, y0, y1, z0, z1, edge=0.0, coarse=True, grain=None):
    """A block between these sides. edge 0: flat and cheap, else a small chamfer."""
    size = (x1 - x0, y1 - y0, z1 - z0)
    thing = kit.box(surface, size, ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), edge=edge, rounds=1, grain=grain)
    if not edge:
        thing.data.shade_flat()
    if coarse:
        thing["coarse"] = True
    return thing


def beam(surface, a, b, wide, high=None, edge=.012, roll=0):
    thing = kit.beam(surface, a, b, wide, high, edge=edge, roll=roll, rounds=1)
    if not edge:
        thing.data.shade_flat()
    thing["coarse"] = True
    return thing


def mesh(surface, points, faces, edge=0.0, grain=None, smooth=False, coarse=True, closed=True):
    """A part from points and faces; a closed one gets its faces turned outwards."""
    m = raw(points, faces)
    if closed:
        s = bmesh.new()
        s.from_mesh(m)
        bmesh.ops.recalc_face_normals(s, faces=s.faces)
        s.to_mesh(m)
        s.free()
        m.update()
    thing = finish(m, surface, None, edge, rounds=1, grain=grain)
    if not smooth and not edge:
        thing.data.shade_flat()
    if coarse:
        thing["coarse"] = True
    return thing


def hexa(surface, low, high, edge=0.0, grain=None):
    """A block from four points below and the four above them, both run round the same way."""
    faces = [(0, 1, 2, 3), (4, 5, 6, 7)] + [(i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4)]
    return mesh(surface, list(low) + list(high), faces, edge, grain)


def poly(surface, outline, a, b, axis="y", edge=0.0, grain=None):
    """A flat board with this outline, between a and b along the axis: y takes (x, z), x takes (y, z), z takes (x, y)."""
    put = {"y": lambda u, v, c: (u, c, v), "x": lambda u, v, c: (c, u, v), "z": lambda u, v, c: (u, v, c)}[axis]
    n = len(outline)
    points = [put(u, v, c) for c in (a, b) for u, v in outline]
    faces = [tuple(range(n)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    return mesh(surface, points, faces, edge, grain)


def cyl(surface, a, b, r, sides=10, r1=None, edge=0.0):
    """A round bar, cheap."""
    a, b = V(a), V(b)
    way = b - a
    thing = lathe(surface, [(0, 0), (r, 0), (r if r1 is None else r1, way.length), (0, way.length)], a,
                  way.to_track_quat("Z", "Y").to_matrix().to_4x4(), sides=sides, edge=edge)
    thing["coarse"] = True
    return thing


def turn_part(surface, profile, place, turn=None, sides=12):
    thing = lathe(surface, profile, place, turn, sides=sides)
    thing["coarse"] = True
    return thing


def line(surface, path, r, round_=1, closed=False):
    thing = sweep(surface, path, r, closed=closed, round_=round_)
    thing["coarse"] = True
    return thing


def peg(p, way, r=.028, surface="oak"):
    kit._repeat(("camppeg", r, surface), lambda: lathe(surface, [(r, -.004), (r * .8, .008), (0, .012)], sides=6),
                at(p, towards(way, kit.dice().random())))


def stone(x, y, z0, wide, deep, high, d, surface="stone_cut", jag=.03, edge=.018):
    """A rough dressed stone: its corners each a little off."""
    low, up = [], []
    for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        low.append((x + sx * wide / 2 + d.uniform(-jag, jag), y + sy * deep / 2 + d.uniform(-jag, jag), z0))
        up.append((x + sx * wide / 2 * .9 + d.uniform(-jag, jag), y + sy * deep / 2 * .9 + d.uniform(-jag, jag), z0 + high + d.uniform(-jag, jag) * .6))
    return hexa(surface, low, up, edge)


def courses(x0, x1, y0, y1, z0, z1, d, course=.26, long=.5, surface="stone_cut", joint=.018):
    """A low wall of single stones filling this block, the long way along x or y."""
    along_x = x1 - x0 >= y1 - y0
    a0, a1 = (x0, x1) if along_x else (y0, y1)
    rows = max(1, round((z1 - z0) / course))
    h = (z1 - z0) / rows
    for r in range(rows):
        a = a0
        first = True
        while a < a1 - .01:
            step = d.uniform(long * .75, long * 1.3) * (.6 if first and r % 2 else 1)
            first = False
            b = min(a1, a + step)
            if a1 - b < long * .4:
                b = a1
            off = d.uniform(-.008, .008)
            if along_x:
                B(surface, a + joint / 2, b - joint / 2, y0 + off, y1 + off, z0 + r * h, z0 + (r + 1) * h - joint, edge=.016)
            else:
                B(surface, x0 + off, x1 + off, a + joint / 2, b - joint / 2, z0 + r * h, z0 + (r + 1) * h - joint, edge=.016)
            a = b


def pad(x, y, top, wide, d, surface="stone_cut"):
    """The stone a post stands on, down into the ground."""
    B(surface, x - wide / 2 * .9, x + wide / 2 * .9, y - wide / 2 * .9, y + wide / 2 * .9, FOOT, top - .06)
    stone(x, y, top - .1, wide, wide, .1, d, surface, .012)


def post(x, y, top, wide, d, surface="oak_dark", foot="stone_cut"):
    if foot:
        pad(x, y, .09, wide + .14, d, foot)
    beam(surface, (x, y, .05 if foot else FOOT), (x, y, top), wide, edge=.014)


def curve(a, b, c, e=None, n=6):
    """Points of a quadratic (or cubic) curve."""
    out = []
    for i in range(n + 1):
        t, u = i / n, 1 - i / n
        if e is None:
            out.append(tuple(u * u * V(a) + 2 * u * t * V(b) + t * t * V(c)))
        else:
            out.append(tuple(u ** 3 * V(a) + 3 * u * u * t * V(b) + 3 * u * t * t * V(c) + t ** 3 * V(e)))
    return out


def bent(surface, path, wide, thick, edge=0.0):
    """A curved timber."""
    section = [(-wide / 2, -thick / 2), (wide / 2, -thick / 2), (wide / 2, thick / 2), (-wide / 2, thick / 2)]
    thing = sweep(surface, path, section)
    thing.data.shade_flat()
    thing["coarse"] = True
    return thing


def arch_braces(p, q, low, high, out, wide=.11, surface="oak_dark"):
    """Two curved braces that make a pointed arch between the posts at p and q (x, y)."""
    p, q = V((*p, 0)), V((*q, 0))
    mid = (p + q) / 2
    up = V((0, 0, 1))
    for foot in (p, q):
        a = foot + up * low
        c = mid + up * high
        b = foot + up * (low + (high - low) * .72) + (mid - foot) * .1
        bent(surface, [V(v) + V((*out, 0)) for v in curve(a, b, c, n=7)], wide, .07)


def gear_disc(surface, centre, r, teeth, thick, axis=(0, -1, 0)):
    """A small carved gear, cheap: toothed ring outline and a boss."""
    turn = V(axis).to_track_quat("Z", "Y").to_matrix().to_4x4()
    outline = []
    for i in range(teeth):
        for f, q in ((0, .84), (.18, 1), (.45, 1), (.63, .84)):
            a = 2 * pi * (i + f) / teeth
            outline.append((r * q * math.cos(a), r * q * math.sin(a)))
    n = len(outline)
    m = at(centre, turn)
    points = [m @ V((x, y, z)) for z in (-thick / 2, thick / 2) for x, y in outline]
    faces = [tuple(range(n)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    mesh(surface, points, faces)
    turn_part(surface, [(0, 0), (r * .34, 0), (r * .24, thick), (0, thick * 1.2)], V(centre) + V(axis) * thick * .4, turn, 10)


def boards(surface, x0, x1, z0, z1, y, thick, d, wide=.26, gap=.012, holes=()):
    """Upright planks in the plane across y. holes: (x0, x1, z0, z1) left open."""
    n = max(1, round((x1 - x0) / wide))
    w = (x1 - x0) / n
    for i in range(n):
        a, b = x0 + i * w + gap / 2, x0 + (i + 1) * w - gap / 2
        off = d.uniform(-.006, .006)
        spans = [(z0, z1)]
        for hx0, hx1, hz0, hz1 in holes:
            if a < hx1 and b > hx0:
                spans = [s for lo, hi in spans for s in ((lo, min(hi, hz0)), (max(lo, hz1), hi)) if s[1] - s[0] > .03]
        for lo, hi in spans:
            B(surface, a, b, y - thick / 2 + off, y + thick / 2 + off, lo, hi, edge=.008, grain=2)


def side_boards(surface, y0, y1, z0, z1, x, thick, d, wide=.26, gap=.012):
    n = max(1, round((y1 - y0) / wide))
    w = (y1 - y0) / n
    for i in range(n):
        off = d.uniform(-.006, .006)
        B(surface, x - thick / 2 + off, x + thick / 2 + off, y0 + i * w + gap / 2, y0 + (i + 1) * w - gap / 2, z0, z1, edge=.008, grain=2)


# ------------------------------------------------------------------------------------------------ roofs

class Slope:
    """One face of a roof between an eave and a ridge line; u along the eave, v up."""

    def __init__(self, eave0, eave1, ridge0, ridge1):
        self.e0, self.e1, self.r0, self.r1 = map(V, (eave0, eave1, ridge0, ridge1))
        n = (self.e1 - self.e0).cross((self.r0 + self.r1) / 2 - (self.e0 + self.e1) / 2).normalized()
        if n.z < 0:
            n = -n
        self.n = n
        self.long = ((self.r0 + self.r1) / 2 - (self.e0 + self.e1) / 2).length
        self.grain = 0 if abs(n.x) > abs(n.y) else 1

    def at(self, u, v, h=0.0):
        return self.e0.lerp(self.e1, u).lerp(self.r0.lerp(self.r1, u), v) + self.n * h

    def wide(self, v):
        return (self.at(1, v) - self.at(0, v)).length

    def deck(self, surface, down=-.05):
        hexa(surface, [self.at(0, 0, down - .04), self.at(1, 0, down - .04), self.at(1, 1, down - .04), self.at(0, 1, down - .04)],
             [self.at(0, 0, down), self.at(1, 0, down), self.at(1, 1, down), self.at(0, 1, down)])


def shingles(s, surface, d, row=.3, wide=.24, thick=.035):
    """Split shingles, row over row, on a closed deck."""
    s.deck(surface, -.01)
    rows = max(1, round(s.long / row))
    for r in range(rows):
        v0, v1 = r / rows, min(1.0, (r + 1.55) / rows)
        span = s.wide(v0)
        u = 0.0
        first = True
        while u < 1 - 1e-6:
            step = d.uniform(.75, 1.3) * wide / max(span, .1)
            if first and r % 2:
                step *= .55
            first = False
            b = min(1.0, u + step)
            if (1 - b) * span < wide * .4:
                b = 1.0
            gap = .006 / max(span, .1)
            lo = v0 + (0 if r == 0 else d.uniform(-.012, .006) / s.long)
            t = thick * d.uniform(.8, 1.25)
            a0, a1 = u + gap, b - gap
            # the butt stands proud, the head lies flat on the deck
            pts = [s.at(a0, lo, -.012), s.at(a1, lo, -.012), s.at(a1, lo, t), s.at(a0, lo, t), s.at(a0, v1, .004), s.at(a1, v1, .004)]
            mesh(surface, pts, [(0, 1, 2, 3), (3, 2, 5, 4), (0, 3, 4), (1, 5, 2)], grain=s.grain, closed=False)
            u = b


def thatch(s, d, rows=6, thick=.17, surface="thatch"):
    """Courses of thatch with thick ragged butts over a closed deck."""
    s.deck(surface, -.02)
    for r in range(rows):
        v0, v1 = r / rows, min(1.0, (r + 1.45) / rows)
        n = max(4, round(s.wide(v0) / .28))
        top, butt, head = [], [], []
        for i in range(n + 1):
            u = i / n
            jag = 0 if i in (0, n) else d.uniform(-.07, .05) / s.long
            t = thick * d.uniform(.8, 1.15)
            butt.append(s.at(u, v0 + jag, -.03))
            top.append(s.at(u, v0 + jag + .1 / s.long, t))
            head.append(s.at(u, v1, .02))
        k = n + 1
        faces = [(i, i + 1, k + i + 1, k + i) for i in range(n)]
        faces += [(k + i, k + i + 1, 2 * k + i + 1, 2 * k + i) for i in range(n)]
        faces += [(0, k, 2 * k), (n, 2 * k + n, k + n)]
        mesh(surface, butt + top + head, faces, grain=s.grain, closed=False)


# ------------------------------------------------------------------------------------------------ things lying about

def round_end(x0, x1, y0, y1, z0, z1):
    return ((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2)


def log(a, b, r, d, bark="bark", wood="oak", sides=9):
    """A round log: bark round it, pale sawn ends."""
    a, b = V(a), V(b)
    way = (b - a).normalized()
    cyl(bark, a, b, r, sides, r * d.uniform(.93, 1.03))
    turn = way.to_track_quat("Z", "Y").to_matrix().to_4x4()
    for end, s in ((a, -1), (b, 1)):
        turn_part(wood, [(r * .84, 0), (r * .8, .012), (0, .016)] if s > 0 else [(0, -.016), (r * .8, -.012), (r * .84, 0)], end, turn, sides)


def log_pile(name, where, d, bark="bark", wood="oak"):
    """Logs from their boxes, with a stake at each side that holds the stack."""
    found = boxes(name, "timber", where)
    for _, x0, x1, y0, y1, z0, z1 in found:
        z = max(z0, 0.0)
        if x1 - x0 > y1 - y0:
            r = (y1 - y0) / 2 * 1.04
            y, c = (y0 + y1) / 2, z + (z1 - z) / 2
            log((x0 + d.uniform(0, .12), y, c), (x1 - d.uniform(0, .12), y, c), r, d, bark, wood)
        else:
            r = (x1 - x0) / 2 * 1.04
            x, c = (x0 + x1) / 2, z + (z1 - z) / 2
            log((x, y0 + d.uniform(0, .12), c), (x, y1 - d.uniform(0, .12), c), r, d, bark, wood)
    lo = [min(b[i] for b in found) for i in (1, 3)]
    hi = [max(b[i] for b in found) for i in (2, 4)]
    along_x = hi[0] - lo[0] > hi[1] - lo[1]
    top = max(b[6] for b in found)
    for f in (.14, .86):
        for side in (0, 1):
            if along_x:
                x, y = lo[0] + (hi[0] - lo[0]) * f, (hi[1] + .05) if side else (lo[1] - .05)
                beam(wood, (x, y, FOOT), (x, y + (.06 if side else -.06), top * .7), .09)
            else:
                y, x = lo[1] + (hi[1] - lo[1]) * f, (hi[0] + .05) if side else (lo[0] - .05)
                beam(wood, (x, y, FOOT), (x + (.06 if side else -.06), y, top * .7), .09)


def sack(x, y, z, wide, deep, high, d, surface="rope", tie="oak_dark"):
    """A full sack, bellied, tied at the neck."""
    turn = at((0, 0, 0), turned(0, 0, d.uniform(-.25, .25))) @ Matrix.Diagonal((wide / 2 * 1.08, deep / 2 * 1.1, 1, 1))
    h = high
    profile = [(0, 0), (.82, .01), (1.0, h * .22), (.98, h * .45), (.8, h * .7), (.45, h * .86), (.2, h * .92), (.34, h * 1.08), (0, h * 1.02)]
    thing = lathe(surface, profile, (x, y, z), turn, sides=10)
    thing["coarse"] = True
    ring = [(x + wide * .12 * math.cos(a * pi / 4), y + deep * .12 * math.sin(a * pi / 4), z + h * .92) for a in range(8)]
    line(tie, ring, .014, 0, True)


def sacks(name, d, surface="rope", tie="oak_dark"):
    """Every sack of the boxes: a pillar with a wall on it and a fence bit beside."""
    rows = boxes(name)
    for i, b in enumerate(rows):
        if b[0] == "pillar" and i + 2 < len(rows) and rows[i + 1][0] == "wall" and rows[i + 2][0] == "fence":
            _, x0, x1, y0, y1, z0, z1 = b
            z = max(z0, 0)
            sack((x0 + x1) / 2, (y0 + y1) / 2, z, x1 - x0, y1 - y0, rows[i + 1][6] - z + .05, d, surface, tie)


def cask(x, y, z, high, wide, d, hoop="iron_forged", wood="oak"):
    r = wide / 2 * 1.02
    lathe_prof = [(0, .03), (r * .8, .03), (r * .8, 0), (r * .9, 0), (r * 1.0, high * .2), (r * 1.1, high * .5), (r * 1.0, high * .8),
                  (r * .9, high), (r * .8, high), (r * .8, high - .04), (0, high - .04)]
    thing = lathe(wood, lathe_prof, (x, y, z), turned(0, 0, d.random()), sides=14)
    thing["coarse"] = True
    for f in (.08, .25, .72, .89):
        rr = r * (.93 + .17 * (1 - abs(f - .5) * 2)) + .006
        turn_part(hoop, [(rr - .012, -.025), (rr + .004, -.025), (rr + .004, .025), (rr - .012, .025)], (x, y, z + high * f), None, 14)
    turn_part(hoop, [(0, 0), (.03, 0), (.025, .03), (0, .03)], (x + r * .3, y, z + high - .045), None, 6)


def crate(x, y, z, side, d, wood="oak", frame="oak_dark"):
    h = side / 2
    for sx in (-1, 1):
        for sy in (-1, 1):
            B(frame, x + sx * h - .05 - sx * .05, x + sx * h + .05 - sx * .05, y + sy * h - .05 - sy * .05, y + sy * h + .05 - sy * .05, z, z + side, edge=.008)
    for s in (-1, 1):
        for k in range(4):
            lo, hi = z + .03 + k * (side - .06) / 4, z + .03 + (k + 1) * (side - .06) / 4 - .014
            B(wood, x - h + .09, x + h - .09, y + s * (h - .05) - .014, y + s * (h - .05) + .014, lo, hi)
            B(wood, x + s * (h - .05) - .014, x + s * (h - .05) + .014, y - h + .09, y + h - .09, lo, hi)
        beam(frame, (x - h + .08, y + s * (h - .02), z + .08), (x + h - .08, y + s * (h - .02), z + side - .08), .06, .025, edge=0)
        beam(frame, (x + s * (h - .02), y - h + .08, z + side - .08), (x + s * (h - .02), y + h - .08, z + .08), .025, .06, edge=0)
    for k in range(4):
        B(wood, x - h + .02 + k * (side - .04) / 4, x - h + .02 + (k + 1) * (side - .04) / 4 - .012, y - h + .02, y + h - .02, z + side - .06, z + side - .02, edge=.006, grain=1)


def fire(x, y, d, iron=None, pot=False):
    """A ring of rough stones, charred logs laid over each other, ash."""
    for k in range(8):
        a = math.tau * k / 8
        stone(x + math.sin(a) * .7, y + math.cos(a) * .7, -.05, .3, .3, .3, d, "stone_cut", .05, .03)
        a += math.tau / 16
        stone(x + math.sin(a) * .72, y + math.cos(a) * .72, -.05, .18, .18, .18, d, "stone_cut", .04, .02)
    turn_part("oak_dark", [(.6, -.05), (.45, .03), (.2, .06), (0, .07)], (x, y, 0), None, 12)
    for k, a in enumerate((0, pi / 2, pi / 4, -pi / 4)):
        c, s = math.cos(a) * .48, math.sin(a) * .48
        log((x - c, y - s, .09 + k * .03), (x + c, y + s, .1 + k * .035), .06, d, "oak_dark", "oak_dark", 7)
    for k in range(14):
        a, r = d.uniform(0, math.tau), d.uniform(.05, .45)
        stone(x + r * math.cos(a), y + r * math.sin(a), .02, .09, .07, .08, d, "oak_dark", .02, 0)
    if pot and iron:
        turn_part(iron, [(0, .2), (.16, .21), (.25, .3), (.26, .38), (.2, .47), (.22, .5), (.19, .5), (.17, .46), (0, .44)], (x, y, 0), None, 14)
        line(iron, curve((x - .22, y, .47), (x, y, .76), (x + .22, y, .47), n=8), .012, 0)


def sag_sheet(surface, f, nu, nv, thick=.018):
    """Cloth: f(u, v) -> point, both faces drawn."""
    front = [V(f(i / nu, j / nv)) for j in range(nv + 1) for i in range(nu + 1)]
    k = nu + 1

    def normal(i, j):
        a = front[j * k + min(i + 1, nu)] - front[j * k + max(i - 1, 0)]
        b = front[min(j + 1, nv) * k + i] - front[max(j - 1, 0) * k + i]
        n = a.cross(b)
        return n.normalized() if n.length > 1e-9 else V((0, 0, 1))
    back = [p - normal(i % k, i // k) * thick for i, p in enumerate(front)]
    n = len(front)
    faces = []
    for j in range(nv):
        for i in range(nu):
            q = (j * k + i, j * k + i + 1, (j + 1) * k + i + 1, (j + 1) * k + i)
            faces.append(q)
            faces.append(tuple(n + p for p in q[::-1]))
    for i in range(nu):
        for row, way in ((0, 1), (nv, -1)):
            a, b = row * k + i, row * k + i + 1
            faces.append((b, a, a + n, b + n)[::way])
    for j in range(nv):
        for col, way in ((0, -1), (nu, 1)):
            a, b = j * k + col, (j + 1) * k + col
            faces.append((b, a, a + n, b + n)[::way])
    return mesh(surface, front + back, faces, smooth=True, closed=False)


def tent(x, y, d, cloth, trim="oak_dark", wood="oak", rope="oak", bed="leather"):
    """A ridge tent running north and south, open at both ends, its cloth sagging between the poles."""
    top, half, long = 2.0, 1.74, 1.66
    for side in (-1, 1):
        def f(u, v, side=side):
            sag = math.sin(u * pi) * .07 + math.sin(u * pi * 3) * .012
            w = v       # 0 at the ground, 1 at the ridge
            px = x + side * (half * (1 - w) + .02 - sag * math.sin(w * pi) * .9)
            pz = top * w - math.sin(u * pi) * .05 * w - sag * math.sin(w * pi) * .5 + .03
            return (px, y - long + 2 * long * u, pz)
        if side < 0:
            sag_sheet(cloth, lambda u, v: f(1 - u, v), 10, 6)
        else:
            sag_sheet(cloth, f, 10, 6)
        # hems and seams
        for u in (0, .5, 1):
            line(trim, [V(f(u, j / 6)) + V((side * .012, 0, .008)) for j in range(7)], .016 if u != .5 else .009, 0)
        line(trim, [V(f(i / 10, 0)) + V((side * .015, 0, .01)) for i in range(11)], .018, 0)
        for u in (.04, .35, .65, .96):
            p = V(f(u, 0))
            beam(wood, (p.x + side * .02, p.y, .2), (p.x + side * .12, p.y, -.25), .045, edge=0)
        # the end flaps, rolled back and tied
        for end in (-1, 1):
            yy = y + end * (long + .015)
            tri = [(x + side * 1.66, .02), (x + side * 1.05, .02), (x + side * .08, 1.9)]
            poly(cloth, tri if side > 0 else tri[::-1], yy - .012, yy + .012)
            line(trim, [(x + side * 1.05, yy + end * .02, .03), (x + side * .08, yy + end * .02, 1.9)], .028, 0)
    cyl(wood, (x, y - 1.85, top), (x, y + 1.85, top), .065, 9)
    for end in (-1, 1):
        cyl(wood, (x, y + end * 1.7, FOOT), (x, y + end * 1.7, top + .24), .055, 9)
        turn_part(trim, [(0, 0), (.07, .02), (.05, .1), (0, .2)], (x, y + end * 1.7, top + .22), None, 8)
        for side in (-1, 1):
            line(rope, [(x, y + end * 1.72, top + .15), (x + side * .7, y + end * 2.45, .02)], .009, 0)
            beam(wood, (x + side * .66, y + end * 2.4, .14), (x + side * .76, y + end * 2.52, -.15), .045, edge=0)
    # a bed of hides and a rolled blanket
    for side in (-1, 1):
        B(bed, x + side * .55 - .34, x + side * .55 + .34, y - 1.2, y + .9, 0, .08, edge=.03)
        cyl(cloth, (x + side * .55 - .32, y + 1.1, .13), (x + side * .55 + .32, y + 1.1, .13), .13, 9)
        for k in (-.18, .18):
            turn_part(trim, [(.134, -.02), (.142, -.02), (.142, .02), (.134, .02)], (x + side * .55 + k, y + 1.1, .13), turned(0, pi / 2), 9)


def wheel(x, y, z, r, d, wood="oak", dark="oak_dark", tyre="iron_forged", spokes=10, broken=False):
    """A spoked cart wheel in the x, z plane at y."""
    n = 20
    for i in range(n):
        a, b = math.tau * i / n, math.tau * (i + 1) / n
        if broken and i == 2:
            continue
        for surface, r0, r1, t in ((wood, r - .095, r - .03, .05), (tyre, r - .032, r, .058)):
            pts = [(x + q * math.cos(c), y + s, z + q * math.sin(c)) for s in (-t, t) for q, c in ((r0, a), (r1, a), (r1, b), (r0, b))]
            mesh(surface, pts, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    for i in range(spokes):
        a = math.tau * (i + .5) / spokes
        if broken and i == 1:
            continue
        c, s = math.cos(a), math.sin(a)
        cyl(wood, (x + .08 * c, y, z + .08 * s), (x + (r - .06) * c, y, z + (r - .06) * s), .03, 6, .022)
    turn = turned(pi / 2)
    turn_part(dark, [(0, -.14), (.07, -.14), (.11, -.08), (.115, .08), (.07, .14), (0, .14)], (x, y, z), turn, 12)
    for s in (-.1, .1):
        turn_part(tyre, [(.1, -.012), (.118, -.012), (.118, .012), (.1, .012)], (x, y + s, z), turn, 12)
    turn_part(tyre, [(0, -.2), (.03, -.2), (.03, .2), (0, .2)], (x, y, z), turn, 8)


def cart(x, y, turn, d, shafts=True, broken=False, tyre="iron_forged", long=2.4, wide=1.2):
    """A two-wheeled cart, its length along local x, turned about its middle."""
    with placed((x, y, 0), turned(0, 0, turn)):
        a0, a1, b = -long / 2, long / 2, wide / 2
        for k in range(5):
            gap = .02 if not (broken and k == 2) else .0
            end = a1 - (.55 if broken and k == 2 else 0)
            B("oak", a0, end, -b + k * wide / 5 + .008 + gap * 0, -b + (k + 1) * wide / 5 - .008, .73, .815, edge=.008, grain=0)
        for s in (-1, 1):
            B("oak_dark", a0 - .02, a1 + .02, s * (b - .1) - .05, s * (b - .1) + .05, .63, .735, edge=.012)
            for low, top in ((.87, 1.0), (1.08, 1.2)):
                if broken and s < 0 and low > 1:
                    beam("oak", (a0, s * b, 1.14), (.3, s * b - .02, .93), .05, .12, edge=.008)
                    continue
                B("oak", a0, a1, s * b - .028, s * b + .028, low, top, edge=.01, grain=0)
            for k in range(4):
                p = a0 + .06 + k * (long - .12) / 3
                beam("oak_dark", (p, s * (b + .055), .65), (p, s * (b + .065), 1.28), .08, .06, edge=.01)
                peg((p, s * (b + .1), 1.13), (0, s, 0), .02, "oak_dark")
            if shafts:
                beam("oak", (a1 - .3, s * b * .7, .67), (a1 + 1.5, s * b * .7, .67), .09, .095, edge=.018)
            wheel(0, s * (b + .2), .62, .62, d, tyre=tyre, broken=broken and s < 0)
        for p, up in ((a0, 1.16), (a1, 1.0)):
            for low in (.83, 1.0):
                if low + .15 <= up + .01:
                    B("oak", p - .025, p + .025, -b + .03, b - .03, low, low + .14, edge=.008)
        cyl("oak_dark", (0, -b - .26, .62), (0, b + .26, .62), .065, 8)
        if shafts:
            beam("oak_dark", (a1 + 1.46, -b * .75, .67), (a1 + 1.46, b * .75, .67), .08, edge=.014)
            beam("oak_dark", (a1 + 1.46, 0, .67), (a1 + 1.46, 0, -.1), .1, edge=.014)


# ------------------------------------------------------------------------------------------------ the farmstead

def _barn_wall(a, b, d, out, thick=.4):
    """A framed wall from a to b (x, y), along x or along y, on a stone plinth; out: the outer side, -1 or 1."""
    along_x = abs(b[0] - a[0]) > abs(b[1] - a[1])
    if along_x:
        length, y = b[0] - a[0], a[1]
        with placed((a[0], y, 0)):
            _barn_panel(length, d, out, thick)
    else:
        length = b[1] - a[1]
        with placed((a[0], a[1], 0), turned(0, 0, pi / 2)):
            _barn_panel(length, d, -out, thick)


def _barn_panel(length, d, out, thick):
    h = thick / 2
    B("stone_cut", .02, length - .02, -h + .03, h - .03, FOOT, .5)
    courses(0, length, -h - .02, h + .02, -.02, .55, d, .28, .62)
    n = max(1, round(length / 2.2))
    step = length / n
    posts = [.11] + [step * i for i in range(1, n)] + [length - .11]
    for p in posts:
        B("oak_dark", p - .11, p + .11, -h, h, .55, 3.4, edge=.016)
    for i, (p, q) in enumerate(zip(posts, posts[1:])):
        B("oak_dark", p + .11, q - .11, -h + .01, h - .01, .55, .71, edge=.012)
        B("oak_dark", p + .11, q - .11, -h + .03, h - .03, 2.5, 2.64, edge=.012)
        B("oak_dark", p + .11, q - .11, -h + .01, h - .01, 3.22, 3.4, edge=.012)
        boards("oak", p + .11, q - .11, .71, 2.5, out * .04, .1, d, .27)
        boards("oak", p + .11, q - .11, 2.64, 3.22, out * .04, .1, d, .27)
        arch_braces((p + .15, 0), (q - .15, 0), .75, 2.48, (0, out * .14))
        arch_braces((p + .15, 0), (q - .15, 0), .75, 2.48, (0, -out * .06))
        for s in (-1, 1):
            for px in (p, q):
                peg((px, s * (h + .001), .63), (0, s, 0))
                peg((px, s * (h + .001), 2.57), (0, s, 0))


def _gable(x0, x1, y, out, base, ridge, d, window=True):
    """A boarded gable under a roof with its ridge above the middle."""
    mid = (x0 + x1) / 2
    n = round((x1 - x0) / .3)
    w = (x1 - x0) / n

    def top(px):
        return base + (ridge - base) * (1 - abs(px - mid) / ((x1 - x0) / 2))
    for i in range(n):
        a, b = x0 + i * w + .006, x0 + (i + 1) * w - .006
        ta, tb = top(a) - .02, top(b) - .02
        peak = [(mid, top(mid) - .02)] if a < mid < b else []
        low = base + .1
        if max(ta, tb) <= low + .04:
            continue
        poly("oak", [(a, low), (b, low), (b, max(tb, low))] + peak + [(a, max(ta, low))], y - .04, y + .04, grain=2)
    yo = y + out * .09
    B("oak_dark", x0, x1, y - .13, y + .13, base - .02, base + .16, edge=.016)
    B("oak_dark", x0 + 1.6, x1 - 1.6, yo - .06, yo + .06, base + 1.45, base + 1.63, edge=.014)
    for s in (-1, 1):
        beam("oak_dark", (mid + s * (x1 - x0) / 2, yo, base + .06), (mid, yo, ridge - .04), .2, .13, edge=.018)
        beam("oak_dark", (mid + s * 1.75, yo, base + .1), (mid + s * 1.75, yo, top(mid + s * 1.75) - .05), .15, .11, edge=.012)
        bent("oak_dark", curve((mid + s * 1.7, yo, base + .2), (mid + s * 1.45, yo, base + 1.15), (mid + s * .6, yo, base + 1.45), n=7), .11, .08)
    if window:      # the hayloft door with its pointed head and a hoist beam
        for s in (-1, 1):
            B("oak_dark", mid + s * .62 - .07, mid + s * .62 + .07, yo - .08, yo + .08, base + .16, base + 1.1, edge=.012)
            bent("oak_dark", curve((mid + s * .62, yo, base + 1.08), (mid + s * .56, yo, base + 1.7), (mid, yo, base + 2.0), n=7), .13, .13)
        arch = [(mid - .55, base + .16), (mid + .55, base + .16), (mid + .55, base + 1.08), (mid + .4, base + 1.55), (mid, base + 1.92), (mid - .4, base + 1.55), (mid - .55, base + 1.08)]
        poly("oak_dark", arch, y + out * .045, y + out * .075)
        for k in range(-2, 3):
            B("oak", mid + k * .21 - .095, mid + k * .21 + .095, y + out * .075 - .012, y + out * .075 + .012, base + .2, base + 1.25 + (.32 if k == 0 else .22 if abs(k) == 1 else 0), edge=.005)
        for z in (base + .4, base + 1.05):
            B("oak_dark", mid - .54, mid + .4, y + out * .1 - .012, y + out * .1 + .012, z, z + .07)
        beam("oak_dark", (mid, y, base + 2.2), (mid, y + out * 1.05, base + 2.2), .14, .18, edge=.02)
        beam("oak_dark", (mid, yo, base + 1.85), (mid, y + out * .8, base + 2.14), .09, edge=.01)
        turn_part("oak", [(.03, -.05), (.14, -.05), (.1, 0), (.14, .05), (.03, .05)], (mid, y + out * .95, base + 2.0), turned(0, pi / 2), 12)
        line("rope", [(mid, y + out * 1.09, base + 2.0), (mid, y + out * 1.09, base + .7)], .016, 0)
        line("rope", [(mid, y + out * .81, base + 2.0), (mid, y + out * .25, base + .25)], .016, 0)
    gear_disc("oak_dark", (mid, y + out * .1, ridge - .62), .26, 10, .07, (0, out, 0))


def _hay(x0, x1, y0, y1, high, d):
    """A heap of loose hay filling its box."""
    nx, ny = 9, 8
    cx, cy, hx, hy = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2
    pts = []
    for j in range(ny + 1):
        for i in range(nx + 1):
            u, v = i / nx * 2 - 1, j / ny * 2 - 1
            edge = i in (0, nx) or j in (0, ny)
            h = high * max(0, 1 - abs(u) ** 3) ** .35 * max(0, 1 - abs(v) ** 3) ** .35
            pts.append((cx + u * hx * 1.04 + d.uniform(-.06, .06), cy + v * hy * 1.04 + d.uniform(-.06, .06),
                        -.02 if edge else h + d.uniform(-.08, .08)))
    k = nx + 1
    faces = [(j * k + i, j * k + i + 1, (j + 1) * k + i + 1, (j + 1) * k + i) for j in range(ny) for i in range(nx)]
    mesh("straw", pts, faces, closed=False, grain=0)
    for _ in range(int(hx * hy * 26)):      # loose stalks
        u, v = d.uniform(-.85, .85), d.uniform(-.85, .85)
        h = high * max(0, 1 - abs(u) ** 3) ** .35 * max(0, 1 - abs(v) ** 3) ** .35
        p = V((cx + u * hx, cy + v * hy, h - .02))
        q = p + V((d.uniform(-.3, .3), d.uniform(-.3, .3), d.uniform(.02, .16)))
        side = V((d.uniform(-1, 1), d.uniform(-1, 1), 0)).normalized() * .012
        mesh("straw", [p - side, p + side, q], [(0, 1, 2), (2, 1, 0)], closed=False)


def leaf_blade(base, way, long, wide, curl, surface="leaf"):
    """A leaf from a foot, bending over, seen from both sides."""
    base = V(base)
    way = V(way).normalized()
    side = way.cross(V((0, 0, 1))).normalized() * wide / 2
    out = V((way.x, way.y, 0)).normalized()
    pts = []
    for i, w in ((0, .25), (.4, 1), (.75, .75), (1, .06)):
        p = base + way * long * i + out * curl * i * i * long - V((0, 0, curl * i * i * long * .7))
        pts += [p - side * w, p + side * w]
    faces = [(0, 1, 3, 2), (2, 3, 5, 4), (4, 5, 7, 6)]
    mesh(surface, pts, faces + [f[::-1] for f in faces], closed=False, smooth=True)


def _bed(x0, x1, y0, y1, plants, kind, d):
    """A garden bed edged with boards: furrowed earth and what grows in it."""
    for y in (y0 + .025, y1 - .025):
        B("oak", x0, x1, y - .025, y + .025, -.1, .17, edge=.01, grain=0)
    for x in (x0 + .025, x1 - .025):
        B("oak", x - .025, x + .025, y0 + .05, y1 - .05, -.1, .17, edge=.01)
    for x in (x0, (x0 + x1) / 2, x1):
        for y in (y0, y1):
            B("oak_dark", x - .045, x + .045, y - .045, y + .045, FOOT, .23, edge=.012)
    n = 24
    pts = []
    for i in range(n + 1):
        x = x0 + .05 + (x1 - x0 - .1) * i / n
        pts += [(x, y0 + .05, .1), (x, y0 + .28, .15 + d.uniform(-.02, .02)), (x, (y0 + y1) / 2, .11 + d.uniform(-.02, .02)),
                (x, y1 - .28, .15 + d.uniform(-.02, .02)), (x, y1 - .05, .1)]
    mesh("oak_dark", pts, [(i * 5 + q, i * 5 + 5 + q, i * 5 + 6 + q, i * 5 + 1 + q) for i in range(n) for q in range(4)], closed=False, smooth=True)
    for x, y, high in plants:
        z = .12
        if kind == 0:       # cabbages: a head in a rosette
            r = .09 + high * .14
            turn_part("leaf", [(0, 0), (r * .8, r * .25), (r, r * .85), (r * .7, r * 1.45), (0, r * 1.65)], (x, y, z), turned(0, 0, d.random()), 8)
            for k in range(6):
                a = k * math.tau / 6 + d.random()
                leaf_blade((x, y, z), (math.cos(a), math.sin(a), .55), .27 + high * .2, .2, .25)
        elif kind == 1:     # leeks and onions: upright blades
            for dx, dy in ((-.1, -.12), (.1, .02), (-.04, .14)):
                for k in range(3):
                    a = k * 2.1 + d.random()
                    leaf_blade((x + dx, y + dy, z), (math.cos(a) * .25, math.sin(a) * .25, 1), high * .95 + .08, .045, .3)
        else:               # herbs and roots: low leafy tufts
            for k in range(11):
                a = k * 2.4 + d.random()
                leaf_blade((x + d.uniform(-.06, .06), y + d.uniform(-.06, .06), z), (math.cos(a), math.sin(a), d.uniform(.6, 2.0)), high * .8 + .1, .1, .35)


def place_farmstead():
    d = random.Random(31)
    name = "place_farmstead"
    # The barn, open to the south.
    _barn_wall((3, 9.8), (12, 9.8), d, 1)
    _barn_wall((3.2, 3.0), (3.2, 9.6), d, -1)
    _barn_wall((11.8, 3.0), (11.8, 9.6), d, 1)
    post(7.5, 3.2, 3.25, .3, d)
    B("oak_dark", 2.95, 12.05, 3.02, 3.38, 3.24, 3.5, edge=.025)
    B("oak_dark", 3.0, 3.36, 3.02, 3.4, -.02, 3.24, edge=.02)
    B("oak_dark", 11.64, 12.0, 3.02, 3.4, -.02, 3.24, edge=.02)
    for x, w in ((3.36, 1), (7.35, -1), (7.65, 1), (11.64, -1)):
        bent("oak_dark", curve((x, 3.2, 2.2), (x + w * .15, 3.2, 3.05), (x + w * 1.3, 3.2, 3.24), n=8), .16, .14)
        peg((x + w * .02, 3.03, 2.35), (0, -1, 0), .03)
    # tie beams inside and the purlins
    for y in (5.2, 7.5):
        B("oak_dark", 3.4, 11.6, y - .09, y + .09, 3.24, 3.42, edge=.016)
        beam("oak_dark", (7.5, y, 3.4), (7.5, y, 6.35), .16, edge=.014)
        for s in (-1, 1):
            beam("oak_dark", (7.5, y, 4.3), (7.5 + s * 2.1, y, 5.08), .1, edge=.01)
    eave, ridge, half = 3.3, 6.55, 5.2
    for s in (-1, 1):
        for z, k in ((0, .06), (.5, .53)):
            x = 7.5 + s * half * (1 - k)
            B("oak_dark", x - .07, x + .07, 2.55, 10.45, eave + (ridge - eave) * k - .2, eave + (ridge - eave) * k - .08)
        slope = Slope((7.5 + s * half, 2.4, eave), (7.5 + s * half, 10.65, eave), (7.5, 2.4, ridge), (7.5, 10.65, ridge))
        thatch(slope, d, 7, .19)
        for y in (2.42, 10.63):     # barge boards
            beam("oak_dark", (7.5 + s * (half + .05), y, eave - .02), (7.5 - s * .22, y, ridge + .36), .09, .22, edge=.016)
    # the ridge roll of straw, pinned with hazel crosses
    cyl("thatch", (7.5, 2.46, ridge + .08), (7.5, 10.6, ridge + .08), .22, 10)
    for k in range(10):
        y = 2.9 + k * .82
        for s in (-1, 1):
            beam("oak", (7.5 - s * .42, y - .3, ridge - .02), (7.5, y, ridge + .33), .035, edge=0)
            beam("oak", (7.5 - s * .42, y + .3, ridge - .02), (7.5, y, ridge + .33), .035, edge=0)
    for y in (2.46, 10.6):
        cyl("oak_dark", (7.5, y, ridge + .2), (7.5, y, ridge + 1.0), .045, 8)
    gear_disc("oak_dark", (7.5, 2.46, ridge + .95), .24, 10, .05)
    _gable(3.0, 12.0, 3.2, -1, 3.42, 6.38, d)
    _gable(3.0, 12.0, 9.8, 1, 3.42, 6.38, d, False)
    for _, x0, x1, y0, y1, z0, z1 in boxes(name, "cover", lambda b: b[1] > 3 and b[3] > 3):
        _hay(x0, x1, y0, y1, z1, d)
    # a hay fork and a rake against the wall
    for x, teeth in ((10.9, 3), (11.25, 6)):
        cyl("oak", (x, 3.9, 0), (11.55, 3.95, 1.7), .022, 6)
        B("oak_dark", x - .16, x + .16, 3.87, 3.93, 0, .06)
        for k in range(teeth):
            B("oak_dark", x - .15 + k * .3 / (teeth - 1) - .012, x - .15 + k * .3 / (teeth - 1) + .012, 3.88, 3.92, -.12, .02)
    # the pen: posts and split rails
    for k in range(5):
        for x, y in ((3 + k * 2, -11.0), (12.5, -11 + k * 2)):
            pad(x, y, .08, .24, d)
            beam("oak_dark", (x, y, 0), (x, y, 1.08), .15, edge=.022)
            turn_part("oak_dark", [(.1, 0), (.07, .05), (0, .1)], (x, y, 1.07), turned(0, 0, pi / 4), 4)
        for z in (.875, .42):
            beam("oak", (3 + k * 2, -11.03, z + d.uniform(-.02, .02)), (min(12.5, 5 + k * 2), -11.03, z + d.uniform(-.02, .02)), .08, .12, edge=.016)
            beam("oak", (12.47, -11 + k * 2, z + d.uniform(-.02, .02)), (12.47, -9 + k * 2, z + d.uniform(-.02, .02)), .08, .12, edge=.016)
    # the garden beds
    for k in range(5):
        y0, y1 = -4.4 - k * 1.7, -3.5 - k * 1.7
        plants = [((b[1] + b[2]) / 2, (b[3] + b[4]) / 2, b[6] - b[5])
                  for b in boxes(name, "cover", lambda b: b[1] < -5 and y0 < (b[3] + b[4]) / 2 < y1)]
        _bed(-12.5, -5.5, y0, y1, plants, (0, 1, 2, 0, 1)[k], d)
    cart(8, -5, pi / 2, d, tyre="oak_dark")
    for k, (x, y) in enumerate((x, y) for y in (-5.8, -5.2, -4.55) for x in (7.73, 8.27)):
        sack(x, y, .815, .56, .4, .46, d, "straw")
        if k % 2 == 0:
            sack(x + .05, y + .2, 1.18, .5, .38, .36, d, "straw")
    log_pile(name, lambda b: b[1] < -12.3 and b[2] < -12, d, "thatch", "oak")
    cask(-2.4, 6.6, 0, .97, .64, d, "oak_dark")
    B("stone_cut", -2.75, -2.05, 6.25, 6.95, FOOT, .02, edge=.02)


# ------------------------------------------------------------------------------------------------ the windmill

def _octagon(a, z):
    """The eight corners of an octagon whose sides stand a from the middle."""
    r = a / math.cos(pi / 8)
    return [(r * math.cos(pi / 8 + i * pi / 4), r * math.sin(pi / 8 + i * pi / 4), z) for i in range(8)]


def _pointed_window(centre, out, wide, high):
    """A small dark window with a pointed head in a wall that looks along `out`."""
    ang = math.atan2(out[1], out[0]) + pi / 2
    with placed(centre, turned(0, 0, ang)):
        w = wide / 2
        outline = [(-w, 0), (w, 0), (w, high * .6), (w * .6, high * .88), (0, high), (-w * .6, high * .88), (-w, high * .6)]
        poly("iron_forged", outline, -.05, .02)
        for s in (-1, 1):
            B("oak_dark", s * w - .05, s * w + .05, -.1, .03, 0, high * .6, edge=.01)
            bent("oak_dark", curve((s * w, -.035, high * .6), (s * w * .95, -.035, high * .92), (0, -.035, high + .06), n=6), .1, .13)
        B("oak_dark", -w - .12, w + .12, -.16, .03, -.1, 0, edge=.012)
        B("oak", -.018, .018, -.075, -.04, 0, high * .96)
        B("oak", -w, w, -.075, -.04, high * .42, high * .42 + .035)


def _sail(angle, torn, d):
    """One arm in the x, z plane, hub at the origin: stock, lattice and cloth."""
    u = V((math.cos(angle), 0, math.sin(angle)))
    p = V((math.sin(angle), 0, -math.cos(angle)))

    def pt(r, q, y=0.0):
        return u * r + p * q + V((0, y, 0))
    beam("oak_dark", pt(0, 0), pt(6.55, 0), .18, .14, edge=.022)
    r0, r1, w = 1.3, 6.5, 1.18
    for q in (.56, w):
        beam("oak", pt(r0, q, -.03), pt(r1, q, -.03), .065, .065, edge=.01)
    n = 12
    for i in range(n + 1):
        r = r0 + (r1 - r0) * i / n
        if torn and 6 <= i <= 7:
            beam("oak", pt(r, 0, -.01), pt(r - .2, .6, -.01), .05, .05, edge=0)
            continue
        beam("oak", pt(r, -.06, -.01), pt(r, w + .03, -.01), .055, .055, edge=.008)
    for i in range(n):
        if torn and 4 <= i <= 9:
            if i in (4, 9):     # rags
                a, b = r0 + (r1 - r0) * i / n, r0 + (r1 - r0) * (i + 1) / n
                if i == 9:
                    a, b = b, a
                tri = [pt(a, .09, .045), pt(b, .09, .045), pt(a, 1.14, .045)]
                mesh("linen", tri + [t + V((0, .012, 0)) for t in tri], [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)])
            continue
        a, b = r0 + (r1 - r0) * i / n, r0 + (r1 - r0) * (i + 1) / n
        sag_sheet("linen", lambda s, t: pt(a + (b - a) * s, .09 + (w - .12) * t, .035 + .05 * math.sin(s * pi) * math.sin(t * pi)), 2, 3, .012)
    for r in (.55, 1.05):
        B("iron_forged", -.02, .02, -.02, .02, -.02, .02) if False else beam("iron_forged", pt(r, -.11, -.02), pt(r, .11, -.02), .07, .19, edge=.006)


def place_windmill():
    d = random.Random(47)
    name = "place_windmill"
    # The stone ground floor: a solid core, dressed stones outside, quoins at the corners.
    for x0, x1, y0, y1 in ((-2.93, 2.93, 2.45, 2.93), (-2.93, -0.8, -2.93, -2.45), (0.8, 2.93, -2.93, -2.45), (-2.93, -2.45, -2.45, 2.45), (2.45, 2.93, -2.45, 2.45)):
        B("stone_cut", x0, x1, y0, y1, FOOT, 3.14)
    B("stone_cut", -.8, .8, -2.93, -2.45, 2.42, 3.14)
    for turn in range(4):
        with placed(turn=turned(0, 0, turn * pi / 2)):
            z, row = -.04, 0
            while z < 3.1:
                h = .39
                q = .62 if row % 2 else .4
                # corner stone, long on alternate faces
                B("stone_cut", -3.04, -3.04 + q, -3.04, -2.9, z, z + h - .025, edge=.022)
                B("stone_cut", 3.04 - (1.02 - q), 3.04, -3.04, -2.9, z, z + h - .025, edge=.022)
                a, end = -3.04 + q, 3.04 - (1.02 - q)
                while a < end - .02:
                    b = min(end, a + d.uniform(.55, .9))
                    if end - b < .3:
                        b = end
                    lo, hi = a + .012, b - .012
                    if turn == 0 and z < 2.42 and lo < .8 and hi > -.8:
                        for p, s in ((lo, min(hi, -.82)), (max(lo, .82), hi)):
                            if s - p > .08:
                                B("stone_cut", p, s, -3.0 + d.uniform(-.012, .008), -2.9, z, z + h - .025, edge=.018)
                    else:
                        B("stone_cut", lo, hi, -3.0 + d.uniform(-.012, .008), -2.9, z, z + h - .025, edge=.018)
                    a = b
                z += h
                row += 1
    # The door: jambs, a pointed arch of stones over it (above the opening), a gear in the tympanum.
    for s in (-1, 1):
        z = 0
        for k, h in enumerate((.44, .36, .44, .36, .4, .4)):
            w = .34 if k % 2 == 0 else .24
            B("stone_cut", min(s * .8, s * (.8 + w)), max(s * .8, s * (.8 + w)), -3.11, -2.6, z, z + h - .018, edge=.025)
            z += h
        path = curve((s * .98, -3.08, 2.4), (s * .86, -3.08, 3.0), (0, -3.08, 3.32), n=8)
        bent("stone_cut", path, .2, .24)
    B("oak_dark", -1.0, 1.0, -3.06, -2.55, 2.4, 2.56, edge=.02)
    gear_disc("oak_dark", (0, -3.05, 2.84), .2, 10, .06)
    B("stone_cut", -.85, .85, -3.25, -2.4, FOOT, .02, edge=.02)
    # Inside: a floor of flags, ceiling beams, the upright shaft with its great spur wheel.
    for i in range(6):
        for j in range(6):
            B("stone_cut", -2.45 + i * .816 + .012, -2.45 + (i + 1) * .816 - .012, -2.45 + j * .816 + .012, -2.45 + (j + 1) * .816 - .012, -.12, .012 + d.uniform(-.008, .006), edge=.012)
    B("oak", -2.93, 2.93, -2.93, 2.93, 3.12, 3.18)
    for y in (-1.7, -.55, .55, 1.7):
        B("oak_dark", -2.45, 2.45, y - .09, y + .09, 2.92, 3.12, edge=.016)
    B("oak_dark", -.14, .14, -2.45, 2.45, 2.86, 2.98, edge=.014)
    cyl("oak_dark", (0, 0, 2.3), (0, 0, 3.15), .17, 8)
    gear_disc("oak", (0, 0, 2.55), 1.0, 28, .13, (0, 0, -1))
    for k in range(4):
        a = k * pi / 2 + pi / 4
        beam("oak_dark", (0, 0, 2.45), (math.cos(a) * .82, math.sin(a) * .82, 2.45), .09, .06, edge=.008)
    gear_disc("oak_dark", (1.22, 0, 2.55), .24, 9, .15, (0, 0, -1))
    cyl("iron_forged", (1.22, 0, 2.3), (1.22, 0, 3.14), .045, 8)
    line("iron_forged", [(-1.3, 1.0, 3.0), (-1.3, 1.0, 2.25)], .014, 0)
    sack(-1.3, 1.0, 1.85, .46, .36, .42, d)
    for y in (-1.2, .2):        # shelves on the west wall
        B("oak", -2.45, -2.33, y, y + 1.1, 1.55, 1.6, edge=.008)
        for k in range(3):
            turn_part("oak_dark", [(0, 0), (.07, 0), (.09, .1), (.05, .18), (.06, .2), (0, .2)], (-2.39, y + .2 + k * .34, 1.6), None, 8)
    # The smock: eight weatherboarded sides that lean in, on a skirt of shingles over the stone.
    z0, z1, a0, a1 = 3.3, 10.45, 2.8, 1.9

    def half(z):
        return a0 + (a1 - a0) * (z - z0) / (z1 - z0)
    low, high = _octagon(3.22, 3.12), _octagon(2.72, 3.72)
    for i in range(8):
        j = (i + 1) % 8
        shingles(Slope(low[i], low[j], high[i], high[j]), "oak_dark", d, .25, .26)
    mesh("oak_dark", _octagon(3.2, 3.1) + _octagon(2.6, 3.2), [(i, (i + 1) % 8, (i + 1) % 8 + 8, i + 8) for i in range(8)], closed=False)
    mesh("oak_dark", _octagon(a0 - .12, z0) + _octagon(a1 - .12, z1),
         [(i, (i + 1) % 8, (i + 1) % 8 + 8, i + 8) for i in range(8)], closed=False)
    rows = 24
    h = (z1 - 3.6) / rows
    for r in range(rows):
        za, zb = 3.6 + r * h, 3.6 + (r + 1) * h + .03
        lo, hi = _octagon(half(za) + .03, za), _octagon(half(zb) - .02, zb)
        for i in range(8):
            j = (i + 1) % 8
            foot = _octagon(half(za) - .08, za)
            pts = [lo[i], lo[j], hi[j], hi[i], foot[i], foot[j]]
            mesh("oak", pts, [(0, 1, 2, 3), (4, 5, 1, 0)], closed=False, grain=1 if i in (1, 2, 5, 6) else 0)
    lo, hi = _octagon(half(3.6) + .05, 3.6), _octagon(half(z1) + .05, z1)
    for i in range(8):
        beam("oak_dark", lo[i], hi[i], .2, .17, edge=.02)
    for z in (3.66, 6.9, z1 - .06):
        ring = _octagon(half(z) + .06, z)
        for i in range(8):
            beam("oak_dark", ring[i], ring[(i + 1) % 8], .1, .15, edge=.014)
    for ang, z in ((-pi / 2, 4.6), (0, 4.9), (pi, 4.9), (pi / 2, 5.0), (0, 7.6), (pi, 7.6), (pi / 2, 7.7), (-pi / 2, 7.2)):
        out = (math.cos(ang), math.sin(ang))
        _pointed_window((out[0] * (half(z) + .09), out[1] * (half(z) + .09), z), out, .5, .85)
    # The cap: a curb, a tall eight-sided roof of shingles, finial.
    for i, (p, q) in enumerate(zip(_octagon(2.12, 10.5), _octagon(2.12, 10.5)[1:] + _octagon(2.12, 10.5)[:1])):
        beam("oak_dark", p, q, .2, .26, edge=.022)
    eaves, waist, tip = _octagon(2.34, 10.55), _octagon(1.52, 11.85), _octagon(.14, 13.45)
    for i in range(8):
        j = (i + 1) % 8
        shingles(Slope(eaves[i], eaves[j], waist[i], waist[j]), "oak_dark", d, .27, .27)
        shingles(Slope(waist[i], waist[j], tip[i], tip[j]), "oak_dark", d, .3, .26)
        beam("oak", waist[i], tip[i], .07, edge=.008)
        beam("oak", eaves[i], waist[i], .07, edge=.008)
    turn_part("oak_dark", [(.22, 13.35), (.24, 13.45), (.1, 13.55), (.07, 13.8), (.13, 13.9), (.07, 14.0), (0, 14.02)], (0, 0, 0), None, 8)
    cyl("iron_forged", (0, 0, 14), (0, 0, 14.6), .02, 6)
    gear_disc("iron_forged", (0, 0, 14.5), .2, 10, .04)
    # The windshaft and the four sails.
    beam("oak_dark", (0, -1.6, 9.2), (0, -3.22, 9.25), .42, edge=.05)
    B("oak_dark", -.4, .4, -2.55, -1.6, 8.82, 9.02, edge=.02)
    turn_part("iron_forged", [(.23, 0), (.25, 0), (.25, .12), (.23, .12)], (0, -2.85, 9.245), turned(pi / 2), 12)
    with placed((0, -3.24, 9.25)):
        for arm, angle in enumerate((pi / 4, 3 * pi / 4, 5 * pi / 4, 7 * pi / 4)):
            _sail(angle, arm == 2, d)
        B("oak_dark", -.27, .27, -.14, .08, -.27, .27, edge=.04)
        gear_disc("iron_forged", (0, -.17, 0), .34, 12, .07)
    # Old millstones, sacks and a crate beside the mill.
    for x, y, z in ((-4.6, -1.0, 0), (-4.5, -1.1, .31)):
        turn_part("stone_cut", [(.1, z - .02), (.64, z - .02), (.68, z + .04), (.68, z + .27), (.63, z + .3), (.1, z + .3), (.1, z - .02)], (x, y, 0), None, 20)
        for k in range(10):
            a = k * pi / 5 + z
            beam("oak_dark", (x + .16 * math.cos(a), y + .16 * math.sin(a), z + .297), (x + .58 * math.cos(a + .25), y + .58 * math.sin(a + .25), z + .297), .025, .012, edge=0)
        B("oak_dark", x - .09, x + .09, y - .09, y + .09, z - .02, z + .29)
    B("stone_cut", -5.0, -4.2, -1.4, -.6, FOOT, 0)
    sacks(name, d)
    crate(-4.4, 1.6, 0, .75, d)
    B("stone_cut", -4.75, -4.05, 1.25, 1.95, FOOT, 0)


# ------------------------------------------------------------------------------------------------ charcoal camp

def _clamp(x, y, size, d, open_side):
    """A charcoal clamp: logs stood round and covered with sods and earth, a vent of stones on top."""
    profile = [(2.55, -.25), (2.42, .28), (2.12, .7), (1.75, 1.15), (1.35, 1.6), (.95, 1.98), (.55, 2.23), (.22, 2.3), (0, 2.3)]
    n = 24
    pts = []
    for q, (r, z) in enumerate(profile):
        for i in range(n):
            a = math.tau * i / n
            j = 1 + (d.uniform(-.045, .045) if 0 < q < len(profile) - 2 else 0)
            pts.append((x + r * size * j * math.cos(a), y + r * size * j * math.sin(a), z * size + (d.uniform(-.05, .05) if 0 < q < 7 else 0)))
    faces = []
    for q in range(len(profile) - 1):
        for i in range(n):
            a = math.tau * (i + .5) / n
            if q < 2 and abs(math.remainder(a - open_side, math.tau)) < .55:
                continue
            faces.append((q * n + i, q * n + (i + 1) % n, (q + 1) * n + (i + 1) % n, (q + 1) * n + i))
    mesh("earth", pts, faces, closed=False, smooth=False)
    # the foot of logs that shows all round
    for i in range(int(40 * size)):
        a = math.tau * i / int(40 * size)
        gap = abs(math.remainder(a - open_side, math.tau))
        r0, r1 = 2.56 * size, 2.05 * size
        top = .42 * size + d.uniform(-.06, .08)
        if gap < .6:
            r0, r1, top = 2.42 * size, 1.82 * size, .95 * size + d.uniform(-.1, .1)
        log((x + r0 * math.cos(a), y + r0 * math.sin(a), -.05), (x + r1 * math.cos(a), y + r1 * math.sin(a), top), .085 * size + d.uniform(-.01, .015), d, "bark", "oak", 7)
    # sods laid on the flanks and vent holes
    for i in range(26):
        a, q = d.uniform(0, math.tau), d.randrange(2, 6)
        if abs(math.remainder(a - open_side, math.tau)) < .6 and q < 3:
            continue
        r, z = profile[q]
        stone(x + r * size * .99 * math.cos(a), y + r * size * .99 * math.sin(a), z * size - .08, .32 * size, .32 * size, .14, d, "earth", .07, 0)
    for i in range(6):
        a = i * math.tau / 6 + .4
        turn_part("oak_dark", [(0, 0), (.09, 0), (.07, .02), (0, .025)], (x + 1.98 * size * math.cos(a), y + 1.98 * size * math.sin(a), .92 * size),
                  V((math.cos(a), math.sin(a), .8)).to_track_quat("Z", "Y").to_matrix().to_4x4(), 8)
    for i in range(7):
        a = math.tau * i / 7
        stone(x + .2 * math.cos(a), y + .2 * math.sin(a), 2.22 * size, .17, .17, .2, d, "stone_cut", .03, .015)
    turn_part("oak_dark", [(0, 0), (.14, 0), (0, .06)], (x, y, 2.32 * size), None, 8)


def place_charcoal_camp():
    d = random.Random(53)
    name = "place_charcoal_camp"
    _clamp(-5, 4, 1.0, d, -.6)
    _clamp(5.2, 4.6, .85, d, -2.3)
    _clamp(5.6, -4.6, .7, d, 2.7)
    # a ladder on the great clamp and a rake by the second
    for s in (-.2, .2):
        beam("oak", (-5 + 2.75, 4 + s - .7, 0), (-5 + .5, 4 + s - .15, 2.3), .07, edge=.008)
    for k in range(1, 8):
        t = k / 8
        beam("oak", (-2.25 - 2.25 * t, 3.1 + .55 * t, 2.3 * t), (-2.25 - 2.25 * t, 3.5 + .55 * t, 2.3 * t), .04, edge=0)
    cyl("oak", (3.0, 6.7, 0), (4.3, 5.9, 1.35), .025, 6)
    B("oak_dark", 2.75, 3.25, 6.66, 6.74, -.02, .05)
    for k in range(5):
        B("oak_dark", 2.77 + k * .11, 2.8 + k * .11, 6.68, 6.72, -.1, 0)
    tent(-5, -4.5, d, "linen", trim="oak_dark", bed="bark")
    log_pile(name, lambda b: b[2] - b[1] > 3 and b[3] > 6, d)
    log_pile(name, lambda b: b[1] < -8 and b[4] - b[3] > 3, d)
    fire(0, -4.6, d, "oak_dark")
    sack(2.4, -7.2, 0, .58, .4, .5, d, "linen")
    sack(3.1, -7.0, 0, .54, .38, .48, d, "linen")
    # a chopping block with an axe, and split billets
    log((1.7, 6.0, -.1), (1.7, 6.0, .34), .3, d)
    beam("oak", (1.7, 6.0, .34), (1.95, 6.3, .48), .04, edge=.006)
    B("stone_cut", 1.64, 1.74, 5.94, 6.06, .3, .4, edge=.01)
    for k in range(9):
        a = d.uniform(0, pi)
        x, y = 1.2 + d.uniform(-.7, .6), 5.4 + d.uniform(-.45, .35)
        log((x, y, .05), (x + .35 * math.cos(a), y + .35 * math.sin(a), .05), .055, d, "bark", "oak", 5)


# ------------------------------------------------------------------------------------------------ hunting lodge

def rack(x0, x1, y, d, post_surface="oak_dark"):
    for x in (x0, x1):
        pad(x, y, .06, .22, d)
        cyl(post_surface, (x, y, 0), (x, y, 1.96), .06, 8, .052)
        for s in (-1, 1):
            beam(post_surface, (x, y + s * .34, -.05), (x, y, .55), .06, edge=.006)
    cyl("oak", (x0 - .16, y, 1.86), (x1 + .16, y, 1.86), .055, 8)
    for x in (x0, x1):
        for k in (-.02, .025):
            turn_part("linen", [(.066, -.012), (.078, -.012), (.078, .012), (.066, .012)], (x, y, 1.86 + k), turned(0, pi / 2), 8)


def hide(x, y, low, top, d, wide=.42):
    """A hide pegged out: hung from two cords, weighted by two more."""
    w, h = wide / 2, top - low
    outline = [(-w * .5, top - .1), (-w * .15, top - .15), (w * .15, top - .15), (w * .5, top - .1), (w * 1.05, top - .14), (w * .72, top - h * .3),
               (w * .8, top - h * .65), (w * 1.1, low + .02), (w * .45, low + .1), (0, low), (-w * .45, low + .1), (-w * 1.1, low + .02),
               (-w * .8, top - h * .65), (-w * .72, top - h * .3), (-w * 1.05, top - .14)]
    poly("leather", [(x + u + d.uniform(-.015, .015), z) for u, z in outline], y - .012, y + .012)
    for s in (-1, 1):
        line("linen", [(x + s * w * .45, y, top - .11), (x + s * w * .4, y, top + .06)], .008, 0)


def antlers(x, y, z, out=-1):
    poly("linen", [(x - .06, z), (x, z - .2), (x + .06, z), (x + .09, z + .1), (x - .09, z + .1)], y, y + out * .08)
    for s in (-1, 1):
        main = curve((x + s * .06, y + out * .05, z + .08), (x + s * .46, y + out * .16, z + .1), (x + s * .46, y + out * .14, z + .5), n=8)
        line("linen", main, .022, 0)
        for i, up in ((2, .2), (4, .24), (6, .18)):
            p = V(main[i])
            line("linen", [p, p + V((-s * .05, out * .08, up))], .015, 0)


def _porch_floor(x0, x1, y0, y1, top, d):
    for x in [x0 + .12 + (x1 - x0 - .24) * i / 6 for i in range(7)]:
        B("oak_dark", x - .07, x + .07, y0 + .05, y1, top - .2, top - .055)
        for y in (y0 + .14, y1 - .15):
            B("stone_cut", x - .13, x + .13, y - .13, y + .13, FOOT, top - .19)
    n = round((y1 - y0) / .25)
    w = (y1 - y0) / n
    for j in range(n):
        a = x0
        while a < x1 - .01:
            b = min(x1, a + d.uniform(2.2, 3.6))
            if x1 - b < .7:
                b = x1
            B("oak", a + .004, b - .004, y0 + j * w + .008, y0 + (j + 1) * w - .008, top - .06, top + d.uniform(-.006, .004), edge=.008, grain=0)
            a = b
    B("oak_dark", x0, x1, y0 - .02, y0 + .05, top - .2, top - .065, edge=.012)


def place_hunting_lodge():
    d = random.Random(61)
    name = "place_hunting_lodge"
    _porch_floor(-4.5, 4.5, -1.0, 1.5, .18, d)
    posts = (-4.3, -1.6, 1.6, 4.3)
    for x in posts:
        pad(x, -.8, .22, .34, d)
        beam("oak_dark", (x, -.8, .2), (x, -.8, 2.5), .19, edge=.028)
        for z in (.34, 2.18):
            B("oak_dark", x - .125, x + .125, -.925, -.675, z, z + .09, edge=.02)
    B("oak_dark", -4.55, 4.55, -.91, -.69, 2.46, 2.66, edge=.022)
    for a, b in zip(posts, posts[1:]):
        for x, s in ((a + .09, 1), (b - .09, -1)):
            w = (b - a) / 2 - .09
            bent("oak_dark", curve((x, -.8, 1.75), (x + s * w * .06, -.8, 2.36), (x + s * w, -.8, 2.47), n=8), .12, .1)
        for x in (a, b):
            peg((x, -.915, 2.56), (0, -1, 0), .03)
    for k in range(9):
        x = -4.75 + k * 1.1875
        beam("oak_dark", (x, -1.3, 2.62), (x, 1.5, 3.02), .09, .12, edge=.012)
    slope = Slope((-4.95, -1.45, 2.66), (4.95, -1.45, 2.66), (-4.95, 1.55, 3.09), (4.95, 1.55, 3.09))
    shingles(slope, "oak_dark", d, .34, .27, .04)
    B("oak", -4.95, 4.95, 1.42, 1.58, 3.06, 3.16, edge=.02)
    for s in (-1, 1):
        beam("oak_dark", (s * 4.97, -1.48, 2.63), (s * 4.97, 1.56, 3.07), .06, .17, edge=.012)
    antlers(0, -.93, 2.42)
    gear_disc("oak", (0, -.93, 2.17), .09, 9, .05)
    for x in (-3.0, 3.0):
        antlers(x, -.93, 2.45)
    # two racks with hides
    rack(-8.5, -5.9, -2.6, d)
    rack(-8.2, -6.2, -4.4, d)
    for y, wheres in ((-2.6, (0, 1, 2, 3)), (-4.4, (4, 5, 6))):
        found = boxes(name, "cover", lambda b: abs((b[3] + b[4]) / 2 - y) < .2 and b[1] < -5)
        for _, x0, x1, y0, y1, z0, z1 in found:
            hide((x0 + x1) / 2, y, z0, z1, d, (x1 - x0) * 1.2)
    # the butt: coiled straw on a stand, with its rings
    for x in (6.8, 8.0):
        beam("oak_dark", (x, 7.1, FOOT), (x, 7.1, 2.2), .13, edge=.018)
        beam("oak_dark", (x, 7.5, -.05), (x, 7.12, 1.5), .08, edge=.01)
    B("oak_dark", 6.65, 8.15, 7.05, 7.15, .55, .68, edge=.012)
    for i, r in enumerate((.74, .59, .44, .29, .14)):
        turn = turned(pi / 2)
        turn_part("straw", [(r - .15 if i < 4 else 0, -.02), (r - .14 if i < 4 else 0, .42), (r - .075 if i < 4 else .07, .5),
                            (r - .01, .42), (r, -.02)] if i < 4 else [(.14, -.02), (.12, .42), (0, .5)], (7.4, 7.02, 1.25), turn, 20)
    for r0, r1, surface, front in ((.34, .5, "linen", 6.5), (.18, .34, "leather", 6.49), (.0, .18, "linen", 6.48)):
        prof = [(r0, 0), (r1, 0), (r1, .03), (r0, .03)]
        turn_part(surface, prof if r0 else [(0, 0), (r1, 0), (r1, .03), (0, .03)], (7.4, front + .06, 1.3), turned(pi / 2), 20)
    turn_part("leather", [(0, 0), (.06, 0), (0, .03)], (7.4, 6.48, 1.3), turned(pi / 2), 8)
    for x, z, dx, dz in ((7.22, 1.45, -.05, .06), (7.52, 1.15, .1, -.04), (7.33, 1.22, -.08, -.08)):
        tip, end = V((x, 6.5, z)), V((x + dx, 5.95, z + dz))
        cyl("oak", tip, end, .009, 5)
        for a in (0, pi / 2):
            u = V((math.cos(a), 0, math.sin(a))) * .035
            mesh("linen", [end - u, end + u, end + V((0, .14, 0))], [(0, 1, 2), (2, 1, 0)], closed=False)
    log_pile(name, lambda b: b[1] > 6 and b[1] < 7.3 and b[4] - b[3] > 2, d, "oak_dark", "oak")
    fire(1.0, -5.4, d, "oak_dark")
    # a half log for a bench on two chocks
    cyl("oak", (-2.3, -6.4, .26), (-.1, -6.4, .26), .17, 9)
    B("oak", -2.28, -.12, -6.6, -6.2, .33, .42, edge=.02, grain=0)
    for x in (-2.0, -.4):
        B("oak_dark", x - .13, x + .13, -6.55, -6.25, FOOT, .2, edge=.02)
    # a bow and a quiver by the door post
    line("oak", curve((2.0, -.66, .22), (2.45, -.6, 1.0), (2.05, -.66, 1.8), n=12), .018, 0)
    line("linen", [(2.0, -.66, .22), (2.05, -.66, 1.8)], .004, 0)


# ------------------------------------------------------------------------------------------------ fishing hut

def fish(x, y, z, long, d):
    """A fish hung by its tail to dry."""
    s = long / .5
    turn = turned(0, 0, d.uniform(-.3, .3)) @ Matrix.Diagonal((1, .42, 1, 1))
    turn_part("iron_forged", [(0, -long), (.04 * s, -long * .94), (.085 * s, -long * .72), (.08 * s, -long * .5), (.045 * s, -long * .25), (.016, -long * .13), (0, -long * .12)],
              (x, y, z), turn, 8)
    for off, q in ((0.0, 1), (-long * .55, -1)):
        if q > 0:
            tri = [(x, z - long * .15), (x - .075 * s, z), (x, z - .045), (x + .075 * s, z)]
        else:
            tri = [(x + .06 * s, z - long * .42), (x + .14 * s, z - long * .6), (x + .06 * s, z - long * .62)]
        poly("iron_forged", tri, y - .006, y + .006)


def _boat(x, y, d):
    """A boat laid keel up on two chocks: planked strakes over pointed ends."""
    n = 10
    levels = [(.74, .0), (.72, .24), (.62, .48), (.42, .66), (.14, .76), (0, .78)]

    def point(i, q, side, out=0.0):
        t = i / n * 2 - 1
        w, z = levels[q]
        taper = max(0.0, 1 - abs(t) ** 2.6)
        long = 1.7 - z * .28
        return (x + side * (w * taper ** .75 + out), y + t * long, z * (.88 + .12 * taper) + .02 + abs(t) ** 4 * .02)
    for side in (-1, 1):
        for q in range(len(levels) - 1):
            pts = [point(i, q, side, .025) for i in range(n + 1)] + [point(i, q + 1, side) for i in range(n + 1)]
            k = n + 1
            pts += [point(i, q, side, -.02) for i in range(n + 1)]
            faces = [(i, i + 1, k + i + 1, k + i) for i in range(n)] + [(2 * k + i, 2 * k + i + 1, i + 1, i) for i in range(n)]
            if side < 0:
                faces = [f[::-1] for f in faces]
            mesh("oak" if q % 2 else "oak_dark", pts, faces, closed=False, grain=1)
        line("oak_dark", [point(i, 0, side, .035) for i in range(n + 1)], .035, 0)
    line("oak_dark", [(x, point(i, 5, 1)[1], point(i, 5, 1)[2] + .035) for i in range(n + 1)], .045, 1)
    for t in (-1.64, 1.64):
        beam("oak_dark", (x, y + t * 1.02, -.02), (x, y + t * .9, .86), .08, edge=.012)
    for t in (-.9, .9):
        B("oak_dark", x - .8, x + .8, y + t - .09, y + t + .09, FOOT, .09, edge=.02)


def place_fishing_hut():
    d = random.Random(71)
    name = "place_fishing_hut"
    # The deck on piles.
    _porch_floor(-3.2, 3.2, .5, 6.0, .3, d)
    for x in (-3.08, -1.05, 1.05, 3.08):
        for y in (.62, 3.3, 5.88):
            if y == 3.3 and abs(x) < 3:
                continue
            cyl("oak_dark", (x, y, FOOT), (x, y, .26), .11, 9)
    B("oak", -.7, .7, .2, .5, -.2, .14, edge=.015, grain=0)     # the step
    # The frame and boards of the walls.
    for x, y in ((-2.7, 1.5), (-2.7, 5.5), (2.7, 1.5), (2.7, 5.5), (-.9, 1.5), (.9, 1.5), (0, 5.5), (-2.7, 3.5), (2.7, 3.5)):
        beam("oak_dark", (x, y, .3), (x, y, 2.62), .2, edge=.02)
    for x0, x1 in ((-2.8, -.8), (.8, 2.8)):
        for z in (.3, 1.25, 2.42):
            B("oak_dark", x0 + .01, x1 - .01, 1.41, 1.59, z, z + (.16 if z != 1.25 else .1), edge=.012)
    for a, b in ((-2.8, 2.8),):
        for z in (.3, 1.25, 2.42):
            B("oak_dark", a + .01, b - .01, 5.41, 5.59, z, z + (.16 if z != 1.25 else .1), edge=.012)
    for s in (-1, 1):
        for z in (.3, 1.25, 2.42):
            B("oak_dark", s * 2.7 - .09, s * 2.7 + .09, 1.5, 5.5, z, z + (.16 if z != 1.25 else .1), edge=.012)
        side_boards("oak", 1.58, 5.42, .42, 2.45, s * 2.7, .09, d, .28)
    win = [(-2.05, -1.45, 1.35, 1.95), (1.45, 2.05, 1.35, 1.95)]
    boards("oak", -2.6, -1.0, .42, 2.45, 1.5, .09, d, .27, holes=win[:1])
    boards("oak", 1.0, 2.6, .42, 2.45, 1.5, .09, d, .27, holes=win[1:])
    boards("oak", -2.6, 2.6, .42, 2.45, 5.5, .09, d, .28)
    for x0, x1, z0, z1 in win:
        for a, b, c, e in ((x0 - .07, x0 + .01, z0 - .07, z1 + .07), (x1 - .01, x1 + .07, z0 - .07, z1 + .07),
                           (x0, x1, z0 - .07, z0 + .01), (x0, x1, z1 - .01, z1 + .07)):
            B("oak_dark", a, b, 1.39, 1.57, c, e, edge=.012)
        B("oak_dark", (x0 + x1) / 2 - .018, (x0 + x1) / 2 + .018, 1.47, 1.53, z0, z1)
        for s, x in ((-1, x0 - .28), (1, x1 + .28)):        # open shutters
            boards("oak_grey" if False else "oak", x - .2, x + .2, z0 - .04, z1 + .04, 1.37, .045, d, .13, .008)
            for z in (z0 + .06, z1 - .12):
                B("iron_forged", x - .19, x + .19, 1.33, 1.35, z, z + .05)
    # The door: posts, a pointed head above the opening, a gear.
    for s in (-1, 1):
        B("oak_dark", s * .86 - .065, s * .86 + .065, 1.35, 1.45, .3, 2.42, edge=.014)
        bent("oak_dark", curve((s * .84, 1.38, 1.85), (s * .74, 1.38, 2.36), (s * .06, 1.38, 2.55), n=8), .12, .08)
    B("oak_dark", -1.0, 1.0, 1.36, 1.62, 2.5, 2.66, edge=.018)
    gear_disc("oak_dark", (0, 1.34, 2.79), .12, 9, .05)
    # Ceiling beams, the roof of thatch, gables.
    for y in (2.5, 3.5, 4.5):
        B("oak_dark", -2.78, 2.78, y - .075, y + .075, 2.56, 2.7, edge=.012)
    eave, ridge, half = 2.6, 4.62, 3.5
    for s in (-1, 1):
        sl = Slope((s * half, .78, eave), (s * half, 6.25, eave), (0, .78, ridge), (0, 6.25, ridge))
        thatch(sl, d, 6, .15)
        for y in (.8, 6.23):
            beam("oak_dark", (s * (half + .04), y, eave - .03), (-s * .2, y, ridge + .3), .08, .18, edge=.014)
    cyl("thatch", (0, .83, ridge + .06), (0, 6.2, ridge + .06), .18, 10)
    for k in range(7):
        y = 1.2 + k * .77
        for s in (-1, 1):
            beam("oak_dark", (s * .36, y - .26, ridge - .03), (0, y, ridge + .27), .032, edge=0)
            beam("oak_dark", (s * .36, y + .26, ridge - .03), (0, y, ridge + .27), .032, edge=0)
    for y, s in ((1.5, -1), (5.5, 1)):
        n = 20
        w = 5.6 / n
        for i in range(n):
            a, b = -2.8 + i * w + .006, -2.8 + (i + 1) * w - .006
            top = lambda x: ridge - .1 - abs(x) / half * (ridge - eave)
            poly("oak", [(a, 2.6), (b, 2.6), (b, max(2.62, top(b))), (a, max(2.62, top(a)))], y - .04, y + .04, grain=2)
        yo = y + s * .08
        B("oak_dark", -1.55, 1.55, yo - .05, yo + .05, 3.45, 3.57, edge=.012)
        beam("oak_dark", (0, yo, 3.55), (0, yo, ridge - .1), .13, .09, edge=.012)
        for q in (-1, 1):
            bent("oak_dark", curve((q * 1.7, yo, 2.68), (q * 1.35, yo, 3.3), (0, yo, 3.45), n=8), .11, .08)
        turn_part("iron_forged", [(0, 0), (.17, 0), (.17, .03), (0, .03)], (0, y + s * .06, 3.02), turned(-s * pi / 2), 14)
        gear_disc("oak_dark", (0, yo + s * .02, 3.02), .22, 10, .03, (0, s, 0)) if False else line(
            "oak_dark", [(math.cos(i / 16 * math.tau) * .2, yo, 3.02 + math.sin(i / 16 * math.tau) * .2) for i in range(16)], .035, 0, True)
        beam("oak_dark", (-.2, yo, 3.02), (.2, yo, 3.02), .025, edge=0)
        beam("oak_dark", (0, yo, 2.82), (0, yo, 3.22), .025, edge=0)
    # Inside: a low cot, shelves on the walls, nets and floats hung under the beams.
    B("oak_dark", -2.55, -1.6, 3.4, 5.3, .3, .5, edge=.02)
    B("rope", -2.52, -1.63, 3.45, 5.25, .5, .6, edge=.04)
    cyl("rope", (-2.45, 5.0, .66), (-1.7, 5.0, .66), .11, 8)
    B("oak", 2.42, 2.64, 2.0, 4.8, 1.62, 1.67, edge=.008)
    for k in range(6):
        turn_part("oak_dark", [(0, 0), (.07, 0), (.09, .09), (.05, .17), (.06, .19), (0, .19)], (2.53, 2.2 + k * .45, 1.67), None, 8)
    for k in range(7):
        x = -2.2 + k * .2
        line("rope", curve((x, 2.5, 2.56), (x + .08, 3.0, 2.02), (x, 3.5, 2.56), n=8), .007, 0)
    for k in range(1, 5):
        z = 2.56 - .27 * math.sin(k / 5 * pi)
        line("rope", [(-2.2, 2.5 + k * .2, z), (-1.0, 2.5 + k * .2, z)], .006, 0)
    # A net hung on the east wall outside, with corks, and oars leaning.
    for k in range(9):
        y = 2.0 + k * .36
        line("rope", curve((2.82, y, 2.3), (2.86, y + .05, 1.5), (2.84, y + .02, .75 + .12 * math.sin(k * 1.7)), n=5), .007, 0)
    for k in range(5):
        z = 2.2 - k * .3
        line("rope", [(2.85, 1.95 + i * .36, z - .09 * (i % 2)) for i in range(10)], .007, 0)
    for k in range(9):
        turn_part("oak", [(0, -.05), (.05, 0), (0, .05)], (2.85, 2.0 + k * .36, 2.3), turned(pi / 2), 6)
    for y in (2.3, 2.75):
        cyl("oak", (-3.15, y, .3), (-2.83, y + .12, 2.45), .028, 6)
        poly("oak", [(y - .08, .32), (y + .08, .32), (y + .06, .85), (y - .06, .85)], -3.15, -3.11, "x")
    # Racks of drying fish.
    for y in (-1.8, -3.6):
        rack(3.5, 6.5, y, d)
        for _, x0, x1, y0, y1, z0, z1 in boxes(name, "cover", lambda b: abs((b[3] + b[4]) / 2 - y) < .2 and b[1] > 3):
            for dx in (-.11, .11):
                z = z0 + d.uniform(0, .1) + (.12 if dx > 0 else 0)
                x = (x0 + x1) / 2 + dx
                line("rope", [(x, y, 1.84), (x, y, z + .5)], .007, 0)
                fish(x, y, z + .5, .5, d)
    _boat(-5.4, -1.6, d)
    cask(4.2, 2.2, 0, .97, .64, d)
    cask(4.3, 3.1, 0, .72, .64, d)
    crate(-4.0, 2.6, 0, .75, d)
    for x, y in ((4.2, 2.2), (4.3, 3.1), (-4.0, 2.6)):
        B("stone_cut", x - .32, x + .32, y - .32, y + .32, FOOT, 0)
    # A coil of line and a basket by the door.
    for k, r in enumerate((.26, .2, .14)):
        line("rope", [(1.9 + r * math.cos(i / 14 * math.tau), .95 + r * math.sin(i / 14 * math.tau), .33 + k * .035) for i in range(14)], .022, 0, True)


# ------------------------------------------------------------------------------------------------ the camps

def _log_bench(a, b, r, d, wood="oak", dark="oak_dark"):
    a, b = V(a), V(b)
    log(a, b, r, d, dark, wood, 10)
    mid = (a + b) / 2
    way = (b - a).normalized()
    side = V((-way.y, way.x, 0))
    top = [a + way * .05, b - way * .05]
    hexa(wood, [top[0] - side * r * .8 + V((0, 0, r * .55)), top[1] - side * r * .8 + V((0, 0, r * .55)), top[1] + side * r * .8 + V((0, 0, r * .55)), top[0] + side * r * .8 + V((0, 0, r * .55))],
         [top[0] - side * r * .72 + V((0, 0, r * 1.02)), top[1] - side * r * .72 + V((0, 0, r * 1.02)), top[1] + side * r * .72 + V((0, 0, r * 1.02)), top[0] + side * r * .72 + V((0, 0, r * 1.02))], .012)
    for t in (.18, .82):
        p = a.lerp(b, t)
        stone(p.x, p.y, -.3, r * 2.1, r * 2.1, .3 + p.z - r * .6, d)
        B("stone_cut", p.x - r * .8, p.x + r * .8, p.y - r * .8, p.y + r * .8, FOOT, -.25)


def place_roadside_camp():
    d = random.Random(83)
    name = "place_roadside_camp"
    tent(-3.6, 3.4, d, "linen", trim="oak_dark", rope="rope", bed="rope")
    cart(4.4, 2.6, pi / 2, d)
    for x in (4.13, 4.67):
        for y in (1.8, 2.38, 2.96):
            cask(x, y, .815, .6, .48, d)
    line("rope", [(3.82, 2.1, 1.0), (4.13, 2.1, 1.44), (4.67, 2.1, 1.44), (4.98, 2.1, 1.0)], .014, 0)
    line("rope", [(3.82, 2.67, 1.0), (4.13, 2.67, 1.44), (4.67, 2.67, 1.44), (4.98, 2.67, 1.0)], .014, 0)
    fire(0, -3.4, d, "iron_forged", pot=True)
    _log_bench((-1.2, -5.4, .23), (1.2, -5.4, .23), .21, d)
    _log_bench((-2.4, -4.15, .23), (-2.4, -2.25, .23), .21, d)
    sack(2.6, -3.0, 0, .58, .4, .5, d)
    sack(3.2, -2.5, 0, .54, .38, .48, d)
    crate(-5.8, -1.2, 0, .75, d)
    B("stone_cut", -6.15, -5.45, -1.55, -.85, FOOT, 0)
    # A lantern on the tent's south pole, a tankard and a ladle left on the crate and bench.
    beam("iron_forged", (-3.6, 1.68, 1.82), (-3.6, 1.34, 1.9), .025, edge=0)
    _lantern(-3.6, 1.34, 1.55)
    for x, y, z in ((-5.95, -1.1, .73), (.6, -5.4, .45)):
        turn_part("oak_dark", [(0, 0), (.065, 0), (.055, .13), (.045, .13), (.045, .03), (0, .03)], (x, y, z), None, 10)
        line("iron_forged", [(x + .06, y, z + .03), (x + .11, y, z + .065), (x + .055, y, z + .11)], .01, 0)
    cyl("oak", (.95, -3.0, .24), (1.3, -2.55, .05), .018, 6)


def _lantern(x, y, z):
    """A four-sided lantern hung from its ring, pale horn panes."""
    for s in (-1, 1):
        for t in (-1, 1):
            B("iron_forged", x + s * .07 - .01, x + s * .07 + .01, y + t * .07 - .01, y + t * .07 + .01, z, z + .2)
    B("linen", x - .062, x + .062, y - .062, y + .062, z + .015, z + .19)
    B("iron_forged", x - .095, x + .095, y - .095, y + .095, z - .025, z + .012)
    turn_part("iron_forged", [(0, 0), (.14, 0), (0, .12)], (x, y, z + .195), turned(0, 0, pi / 4), 4)
    line("iron_forged", [(x + .04 * math.cos(i / 8 * math.tau), y, z + .33 + .04 * math.sin(i / 8 * math.tau)) for i in range(8)], .008, 0, True)


def place_raid_camp():
    d = random.Random(97)
    name = "place_raid_camp"
    tent(-4.6, 2.6, d, "leather", trim="oak_dark", rope="oak_dark", bed="bark")
    tent(4.4, 3.0, d, "leather", trim="oak_dark", rope="oak_dark", bed="bark")
    # patches on the hides
    for x, y in ((-4.6, 2.6), (4.4, 3.0)):
        for side in (-1, 1):
            for k in range(3):
                v, u = d.uniform(.2, .65), d.uniform(-1.1, 1.0)
                pts = [V((x + side * (1.72 * (1 - w) - .045), y + u + q, 2.0 * w + .08)) for q, w in ((0, v), (.42, v + .02), (.38, v + .17), (.03, v + .15))]
                mesh("oak_dark", pts, [(0, 1, 2, 3), (3, 2, 1, 0)], closed=False)
    # a rag of a banner on each tent, above head height
    for x, y, s in ((-4.6, 2.6, 1), (4.4, 3.0, -1)):
        cyl("oak_dark", (x, y - 1.7, 2.0), (x, y - 1.7, 3.35), .03, 6)
        sag_sheet("leather", lambda u, v: (x + s * u * .9, y - 1.7 + .09 * math.sin(u * 7), 3.25 - v * (.55 - .2 * u) - .08 * u * u), 6, 2, .01)
        turn_part("iron_forged", [(.028, 0), (.05, .03), (0, .2)], (x, y - 1.7, 3.33), None, 6)
    fire(0, -3.4, d, "iron_forged", pot=False)
    # a spit over the fire, with a pot hook
    for s in (-1, 1):
        cyl("iron_forged", (s * .7, -3.4, .2), (s * .7, -3.4, .9), .022, 6)
    cyl("iron_forged", (-.82, -3.4, .9), (.82, -3.4, .9), .016, 6)
    turn_part("iron_forged", [(0, .48), (.13, .5), (.18, .6), (.13, .72), (.14, .74), (.11, .74), (0, .68)], (0, -3.4, 0), None, 12)
    line("iron_forged", [(-.13, -3.4, .72), (0, -3.4, .89), (.13, -3.4, .72)], .01, 0)
    # the row of sharpened stakes, bound by a rail
    tops = []
    for _, x0, x1, y0, y1, z0, z1 in boxes(name, "timber", lambda b: b[3] > 5):
        x, y, high = (x0 + x1) / 2, (y0 + y1) / 2, z1
        r = .135
        lean = d.uniform(-.02, .02)
        cyl("bark", (x, y, FOOT), (x + lean, y, high - .34), r, 8, r * .95)
        turn_part("oak", [(r * .95, 0), (r * .62, .16), (0, .46)], (x + lean, y, high - .34), turned(0, 0, d.random()), 8)
        stone(x, y - .02, -.08, .34, .34, .16, d, "stone_cut", .05, .015)
        tops.append((x, y))
    tops.sort()
    for (ax, ay), (bx, by) in zip(tops, tops[1:]):
        for z in (.55, 1.05):
            beam("oak_dark", (ax, ay - .15, z), (bx, by - .15, z), .06, .09, edge=.008)
        for z in (.55, 1.05):
            peg((ax, ay - .185, z), (0, -1, 0), .025, "iron_forged")
    for x, y in ((-3.6, -1.4), (-4.4, -.8)):
        crate(x, y, 0, .75, d)
        B("stone_cut", x - .32, x + .32, y - .32, y + .32, FOOT, 0)
    cask(3.6, -1.2, 0, .97, .64, d)
    B("stone_cut", 3.28, 3.92, -1.52, -.88, FOOT, 0)
    # blades and an axe left on the crate
    beam("oak_dark", (-3.85, -1.55, .76), (-3.55, -1.3, .76), .035, edge=0)
    beam("iron_forged", (-3.55, -1.3, .76), (-3.25, -1.05, .755), .05, .012, edge=0)
    beam("oak_dark", (-4.6, -.95, .76), (-4.2, -.65, .76), .035, edge=0)
    poly("iron_forged", [(-4.28, -.64), (-4.12, -.78), (-4.04, -.66), (-4.14, -.56)], .745, .775, "z")


# ------------------------------------------------------------------------------------------------ beside the roads

def wayside_milestone():
    d = random.Random(5)
    B("stone_cut", -.22, .22, -.13, .13, FOOT, 0)
    stone(0, 0, -.06, .56, .34, .2, d, "stone_cut", .02, .025)
    body = [(-.23, .1), (.23, .1), (.22, .86), (.17, .9), (.17, .98), (.12, 1.06), (0, 1.14), (-.12, 1.06), (-.17, .98), (-.17, .9), (-.22, .86)]
    poly("stone_cut", body, -.13, .13, edge=.022)
    frame = [(-.15, .24), (-.15, .66), (-.1, .77), (0, .84), (.1, .77), (.15, .66), (.15, .24)]
    for s in (-1, 1):
        line("stone_cut", [(x, s * .134, z) for x, z in frame], .016, 1, True)
        gear_disc("stone_cut", (0, s * .14, .6), .085, 8, .02, (0, s, 0))
        for k, w in enumerate((.18, .12, .15)):
            B("oak_dark", -w / 2, w / 2, s * .131 - .003, s * .131 + .003, .45 - k * .07, .47 - k * .07)
    for k in range(9):
        a = k * .7
        stone(.3 * math.cos(a), .2 * math.sin(a), -.02, .11, .09, .07, d, "stone_cut", .02, 0)


def wayside_signpost():
    d = random.Random(7)
    for k in range(9):
        a = math.tau * k / 9
        stone(.22 * math.cos(a), .22 * math.sin(a), -.04, .2, .18, .17, d, "stone_cut", .04, .02)
    B("stone_cut", -.2, .2, -.2, .2, FOOT, .04)
    beam("oak_dark", (0, 0, 0), (0, 0, 2.7), .16, edge=.025)
    B("oak_dark", -.11, .11, -.11, .11, 2.66, 2.72, edge=.012)
    turn_part("oak_dark", [(.13, 0), (0, .17)], (0, 0, 2.72), turned(0, 0, pi / 4), 4)
    gear_disc("oak", (0, -.095, 1.55), .075, 8, .03)

    def arm(z, a, b):
        # a board with a pointed end, on the side that reaches further
        out = 1 if b > -a else -1
        x0, x1 = a, b
        tip = x1 if out > 0 else x0
        root = x0 if out > 0 else x1
        pts = [(root, z - .12), (tip - out * .17, z - .12), (tip, z), (tip - out * .17, z + .12), (root, z + .12)]
        poly("oak", pts, -.045, .045, edge=.012)
        inner = [(root + out * .1, z - .09), (tip - out * .19, z - .09), (tip - out * .05, z), (tip - out * .19, z + .09), (root + out * .1, z + .09)]
        for s in (-1, 1):
            line("oak_dark", [(x, s * .048, q) for x, q in inner], .008, 0, True)
            x = root + out * .22
            for k, w in enumerate((.09, .06, .11, .07, .1, .05)):
                if (tip - out * .28 - x) * out < w:
                    break
                B("oak_dark", min(x, x + out * w), max(x, x + out * w), s * .047 - .003, s * .047 + .003, z - .025, z + .03)
                x += out * (w + .035)
        B("iron_forged", -.095, .095, -.092, .092, z - .035, z + .035, edge=.006)
    arm(2.2, -.08, 1.2)
    arm(1.85, -1.1, .08)
    arm(2.5, -.9, .1)


def wayside_cross():
    d = random.Random(9)
    B("stone_cut", -.55, .55, -.55, .55, FOOT, -.02)
    for half, z0, z1 in ((.65, -.02, .3), (.45, .3, .6)):
        for turn in range(4):
            with placed(turn=turned(0, 0, turn * pi / 2)):
                B("stone_cut", -half, .02, -half, -half + .2, z0, z1 - .012, edge=.025)
                B("stone_cut", .035, half - .215, -half, -half + .2, z0, z1 - .012, edge=.025)
    B("stone_cut", -.45, .45, -.45, .45, .02, .28)
    B("stone_cut", -.25, .25, -.25, .25, .3, .59, edge=.03)
    turn_part("stone_cut", [(.25, .58), (.27, .66), (.2, .72), (.19, .8), (0, .8)], (0, 0, 0), turned(0, 0, pi / 4), 4)
    hexa("stone_cut", [(-.15, -.14, .7), (.15, -.14, .7), (.15, .14, .7), (-.15, .14, .7)],
         [(-.13, -.12, 2.86), (.13, -.12, 2.86), (.13, .12, 2.86), (-.13, .12, 2.86)], .025)
    B("stone_cut", -.6, .6, -.11, .11, 2.02, 2.29, edge=.03)
    for s in (-1, 1):       # pointed ends
        poly("stone_cut", [(s * .58, 1.99), (s * .66, 2.04), (s * .73, 2.155), (s * .66, 2.27), (s * .58, 2.32)][::s], -.125, .125, edge=.015)
    poly("stone_cut", [(-.17, 2.82), (.17, 2.82), (.15, 2.95), (0, 3.14), (-.15, 2.95)], -.135, .135, edge=.02)
    # the ring is a great gear about the crossing
    for i in range(32):
        a, b = math.tau * i / 32, math.tau * (i + 1) / 32
        out = .46 if i % 4 < 2 else .41
        pts = [(r * math.cos(t), y, 2.155 + r * math.sin(t)) for y in (-.065, .065) for r, t in ((.32, a), (out, a), (out, b), (.32, b))]
        mesh("stone_cut", pts, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])
    for s in (-1, 1):
        gear_disc("iron_forged", (0, s * .135, 2.155), .11, 9, .03, (0, s, 0))
        line("stone_cut", [(-.08, s * .148, .95), (-.08, s * .144, 1.6), (0, s * .14, 1.78), (.08, s * .144, 1.6), (.08, s * .148, .95)], .016, 1, True)


def wayside_broken_cart():
    d = random.Random(13)
    cart(0, 0, 0, d, shafts=False, broken=True)
    # the snapped shafts and what fell off
    for s, long in ((-1, .35), (1, .18)):
        beam("oak", (1.0, s * .42, .67), (1.2 + long, s * .42, .65), .085, edge=.016)
    beam("oak", (-.5, -1.05, .035), (.7, -1.0, .035), .12, .05, edge=.01)
    beam("oak", (1.25, .35, .02), (1.6, .9, .06), .09, edge=.016)
    cyl("oak", (.45, -.95, .03), (.85, -1.25, .05), .028, 6)
    for x in (-.2, .0):
        B("stone_cut", x - .12, x + .12, -.9, -.7, -.3, .02)


def wayside_load():
    d = random.Random(15)
    sacks("wayside_load", d)
    cask(-.9, .3, 0, .97, .64, d)
    B("stone_cut", -1.2, -.6, .02, .58, FOOT, 0)
    for x, y in ((0, 0), (.8, .1), (.35, .7)):
        B("oak_dark", x - .2, x + .2, y - .14, y + .14, FOOT, .02)


def wayside_timber():
    d = random.Random(17)
    log_pile("wayside_timber", None, d)
    for x in (-1.15, 1.15):
        B("oak_dark", x - .09, x + .09, -.86, .86, FOOT, .05, edge=.015)


def wayside_bench():
    d = random.Random(19)
    for x in (-.7, .7):
        B("stone_cut", x - .13, x + .13, -.2, .2, FOOT, .05)
        poly("stone_cut", [(-.22, 0), (.22, 0), (.19, .09), (.11, .16), (.11, .27), (.2, .34), (.22, .405), (-.22, .405), (-.2, .34), (-.11, .27), (-.11, .16), (-.19, .09)],
             x - .13, x + .13, "x", edge=.018)
    for k, y in enumerate((-.165, 0, .165)):
        B("oak", -1.0, 1.0, y - .078, y + .078, .405, .5, edge=.018, grain=0)
    for x in (-.7, .7):
        for y in (-.165, 0, .165):
            peg((x, y, .5), (0, 0, 1), .02, "oak_dark")
    B("oak_dark", -.55, .55, -.045, .045, .2, .29, edge=.012)
    # the lantern post
    pad(1.8, .2, .1, .36, d)
    beam("oak_dark", (1.8, .2, .05), (1.8, .2, 2.4), .17, edge=.028)
    turn_part("oak_dark", [(.14, 0), (0, .18)], (1.8, .2, 2.4), turned(0, 0, pi / 4), 4)
    line("iron_forged", curve((1.8, .12, 2.34), (1.8, -.1, 2.44), (1.8, -.24, 2.3), n=8), .018, 0)
    line("iron_forged", [(1.8, .11, 2.02), (1.8, -.16, 2.34)], .012, 0)
    _lantern(1.8, -.24, 1.93)
    gear_disc("oak", (1.8, .105, 1.35), .065, 8, .025)


PIECES = {f.__name__: f for f in (
    place_farmstead, place_windmill, place_charcoal_camp, place_hunting_lodge, place_fishing_hut, place_roadside_camp,
    place_raid_camp, wayside_milestone, wayside_signpost, wayside_cross, wayside_broken_cart, wayside_load,
    wayside_timber, wayside_bench)}

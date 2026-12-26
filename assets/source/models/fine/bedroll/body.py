"""The bedroll, 0.9 x 2 m and 0.2 m high, head to the north.

A leather ground sheet, stitched round and staked at its corners, carries a quilted straw pallet. On it lie a linen
pillow and a wool blanket with two woven stripes, its top turned down to show the lining. At the foot a second blanket
is rolled up and held by two buckled straps.
"""
import math
import random

from mathutils import Vector as V

from parts.shared import *

HEAD, FOOT, HALF = .992, -.992, .442        # the ground sheet
SHEET = .012                                # its top
BED_X, BED_Y0, BED_Y1, BED_TOP = .345, -.595, .945, .062
ROLL_Y, ROLL_R, ROLL_X = -.822, .088, .37
END = .72                                   # the angle at which the roll's loose end lies, towards the pillow and up


def skin(surface, rows, closed=False, ends=False, metres=1.0, grain=None):
    """A surface through rows of points, all rows equally long. Its picture follows the rows by their length.
    closed: each row is a ring. ends: flat lids on the first and last ring."""
    n, m = len(rows), len(rows[0])
    points = [p for row in rows for p in row]
    around = m if closed else m - 1
    faces = [(i * m + q, i * m + (q + 1) % m, (i + 1) * m + (q + 1) % m, (i + 1) * m + q)
             for i in range(n - 1) for q in range(around)]
    if ends:
        faces += [tuple(range(m - 1, -1, -1)), tuple(range((n - 1) * m, n * m))]
    mid = rows[n // 2]
    run = [0.0]
    for q in range(around):
        run.append(run[-1] + (V(mid[(q + 1) % m]) - V(mid[q])).length)
    along = [0.0]
    for i in range(n - 1):
        along.append(along[-1] + (V(rows[i + 1][m // 2]) - V(rows[i][m // 2])).length)
    mesh = raw(points, faces)
    layer = mesh.uv_layers.new(name="UVMap")
    du, dv, k = dice().random() * 5, dice().random() * 5, 0
    for i in range(n - 1):
        for q in range(around):
            for u, v in ((q, i), (q + 1, i), (q + 1, i + 1), (q, i + 1)):
                layer.data[k].uv = (run[u] * metres + du, along[v] * metres + dv)
                k += 1
    if ends:
        for i in (0, n - 1):
            ring = rows[i] if i else rows[i][::-1]
            for p in ring:
                layer.data[k].uv = (p[0] * metres + du, p[2] * metres + dv)
                k += 1
    return finish(mesh, surface, None, 0, uv=False)


def stitches(path, surface="linen", every=.030, long=.017, wide=.0045, lift=.0015, seed=1):
    """Short threads along a line of points that lie on the cloth."""
    d = random.Random(seed)
    path = [V(p) for p in path]
    left = every * .5
    for a, b in zip(path, path[1:]):
        way = b - a
        span = way.length
        if span < 1e-6:
            continue
        way /= span
        side = V((0, 0, 1)).cross(way).normalized()
        while left < span:
            c = a + way * left + V((0, 0, lift)) + side * d.uniform(-.0015, .0015)
            u, w = way * long / 2, side * wide / 2
            top = c + V((0, 0, .0025))
            skin(surface, [[c - u - w, top - u * .7, c - u + w], [c + u - w, top + u * .7, c + u + w]], ends=False)
            left += every
        left -= span


def cord(path, radius=.0075, surface="rope", closed=False):
    sweep(surface, path, circle(radius, 7), closed=closed)


def rounded(x0, x1, y0, y1, r, z, steps=6, side=10):
    """A rectangle with round corners, against the clock, as points. z: number or function of x, y."""
    out = []
    corners = ((x1 - r, y1 - r, 0), (x0 + r, y1 - r, pi / 2), (x0 + r, y0 + r, pi), (x1 - r, y0 + r, 3 * pi / 2))
    for k, (cx, cy, a0) in enumerate(corners):
        arc = [(cx + r * math.cos(a0 + pi / 2 * i / steps), cy + r * math.sin(a0 + pi / 2 * i / steps)) for i in range(steps + 1)]
        nx, ny, na = corners[(k + 1) % 4]
        first = (nx + r * math.cos(na), ny + r * math.sin(na))
        last = arc[-1]
        out += arc + [(last[0] + (first[0] - last[0]) * i / side, last[1] + (first[1] - last[1]) * i / side)
                      for i in range(1, side)]
    return [(x, y, z(x, y) if callable(z) else z) for x, y in out]


# ------------------------------------------------------------------------------------------------ ground sheet

def ground_sheet():
    d = random.Random(11)

    def ring(inset, z, wave):
        pts = rounded(-HALF + inset, HALF - inset, FOOT + inset, HEAD - inset, .075 - min(inset, .04), z, side=16)
        return [(x + wave * math.sin(y * 9.1 + 1), y + wave * math.sin(x * 11.3), h) for x, y, h in pts]
    rings = [ring(0, .001, .003), ring(.002, SHEET * .7, .003), ring(.012, SHEET, .003), ring(.05, SHEET * .85, .001),
             ring(.11, SHEET, 0), ring(.30, SHEET * .9, 0)]
    skin("leather", rings, closed=True)
    last = rings[-1]
    finish(raw(last, [tuple(range(len(last)))]), "leather", None, 0)
    seam = ring(.028, SHEET, .003)
    stitches(seam + seam[:1], every=.034, long=.020, wide=.006, lift=0, seed=2)
    # Stakes at the corners, each through a bronze eye with a loop of cord.
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * (HALF - .040), sy * (HEAD - .040)
            lathe("bronze", [(.014, SHEET - .002), (.027, SHEET - .001), (.025, SHEET + .006), (.014, SHEET + .006),
                             (.014, SHEET - .002)], (x, y, 0), sides=14)
            lean = V((sx * .010, sy * .012, 0))
            foot, head = V((x, y, 0)), V((x, y, .058)) + lean
            rod("oak_dark", foot, head, .0125, 9, edge=.003)
            lathe("oak_dark", [(.0125, 0), (.019, .004), (.017, .014), (0, .016)], head, sides=9)
            loop = [V((x, y, .030)) + lean * .5 + V((.017 * math.cos(a), .017 * math.sin(a), .003 * math.sin(a * 2)))
                    for a in (2 * pi * i / 12 for i in range(12))]
            cord(loop, .0045, closed=True)


# ------------------------------------------------------------------------------------------------ pallet

def soft(t, p=6):
    """1 in the middle, falling round to 0 at t = -1 and 1."""
    return max(0.0, 1 - abs(t) ** p) ** .42


QUILT = [(x, y) for i, y in enumerate((-.52, -.28, -.04, .20, .44, .68, .86)) for x in ((-.18, .02, .20) if i % 2 else (-.24, -.05, .14, .27))]


def bed_height(x, y):
    u, v = x / BED_X, (y - (BED_Y0 + BED_Y1) / 2) / ((BED_Y1 - BED_Y0) / 2)
    h = SHEET + (BED_TOP - SHEET) * soft(u, 8) * soft(v, 22)
    for qx, qy in QUILT:
        h -= .011 * math.exp(-((x - qx) ** 2 + (y - qy) ** 2) / .032 ** 2)
    return h + .0035 * math.sin(x * 23 + y * 7) * math.sin(y * 17 - x * 5)


def spread(n, hard=.55):
    """-1 .. 1, closer together near the ends."""
    return [math.sin(pi / 2 * t) * hard + t * (1 - hard) for t in (2 * i / n - 1 for i in range(n + 1))]


def pallet():
    cy, half = (BED_Y0 + BED_Y1) / 2, (BED_Y1 - BED_Y0) / 2
    xs = [BED_X * t for t in spread(26)]
    rows = [[(x, cy + half * t, bed_height(x, cy + half * t)) for x in xs] for t in spread(56)]
    skin("rope", rows)
    welt = rounded(-BED_X + .008, BED_X - .008, BED_Y0 + .008, BED_Y1 - .008, .045, SHEET + .022, side=14)
    cord(welt, .0085, "leather", closed=True)
    stitches([(x * 1.015, y, z + .006) for x, y, z in welt + welt[:1]], every=.045, lift=.001, seed=3)
    for i, (x, y) in enumerate(QUILT):        # tufts that hold the straw
        if y > .42 and abs(x) < .28 or y < .40:
            if y < .40:
                continue                      # under the blanket
        z = bed_height(x, y) + .004
        for a in (.5, -.9):
            way = V((math.cos(a), math.sin(a), 0)) * .014
            sweep("leather", [V((x, y, z)) - way, V((x, y, z + .004)), V((x, y, z)) + way], circle(.0032, 6))
    d = random.Random(9)                      # straw that works out at the seams
    for cx, y, sx in ((BED_X - .012, .50, 1), (-BED_X + .012, .80, -1), (BED_X - .012, .91, 1), (-BED_X + .012, .41, -1)):
        for _ in range(9):
            a = V((cx - sx * .01, y + d.uniform(-.035, .035), SHEET + d.uniform(.012, .030)))
            b = a + V((sx * d.uniform(.035, .075), d.uniform(-.035, .035), 0))
            b.z = SHEET + d.uniform(.002, .014)
            side = V((0, .0028, 0))
            finish(raw([a - side, a + side, b + V((0, 0, .001))], [(0, 1, 2) if sx > 0 else (2, 1, 0)]), "rope", None, 0)


# ------------------------------------------------------------------------------------------------ blanket

TOP_Y, LOW_Y = .345, -.665


def over(x, y):
    """The top of the spread blanket: on the pallet, then down over its sides to the sheet, in soft folds."""
    reach = abs(x) - (BED_X - .022)
    top = bed_height(min(BED_X - .09, max(-BED_X + .09, x)), min(.6, max(BED_Y0 + .10, y))) + .012
    wave = math.sin(y * 17 + (1 if x > 0 else 3.4) + math.sin(y * 6))
    if reach > 0:
        t = min(1, reach / .075)
        top += (SHEET + .009 - top) * t * t * (3 - 2 * t)
        top += max(0, wave) * .016 * math.sin(pi * min(1, reach / .10))
    top += .0065 * math.sin(x * 8 + y * 15) * math.sin(y * 5.3 - x * 11) + .003 * math.sin(x * 29 - y * 21)
    top += .012 * math.exp(-((x + .06) * .8 + (y + .16) - .0) ** 2 / .028 ** 2) * soft(x / .36, 4)    # one long crease
    t = min(1, max(0, (BED_Y0 + .012 - y) / .070))        # over the foot of the pallet, down to the sheet
    top += (SHEET + .009 - top) * t * t * (3 - 2 * t)
    return max(SHEET + .007, top)


def edge_x(y, side):
    return side * (.415 + .012 * math.sin(y * 8.5 + side * 2) + .006 * math.sin(y * 19 + side))


def cloth_row(y, lift=0.0, n=34):
    left, right = edge_x(y, -1), edge_x(y, 1)
    return [(x, y, over(x, y) + lift) for x in ((left + right) / 2 + (right - left) / 2 * t for t in spread(n, .25))]


def blanket():
    ys = [LOW_Y + (TOP_Y - LOW_Y) * i / 56 for i in range(57)]
    rows = [cloth_row(y) for y in ys]
    skin("wool", rows)
    # Its thickness, seen at the edges.
    for line in ([r[0] for r in rows], [r[-1] for r in rows], rows[0]):
        cord([(x, y, z - .004) for x, y, z in line], .0065, "wool")
    for side in (0, -1):
        stitches([(x * .962, y, over(x * .962, y)) for x, y, _ in (r[side] for r in rows)], "leather", .040, .022, .006, .001, 4 - side)
    for y0, wide in ((-.50, .085), (-.375, .032)):      # woven stripes
        band = [cloth_row(y0 + wide * i / 8, .0042, 48) for i in range(9)]
        skin("leather", band)
        for row in (band[0], band[-1]):
            stitches(row[1:-1], every=.034, long=.018, wide=.005, lift=.001, seed=int(wide * 1000))


def turned_down():
    """The top edge folded back: a band of linen with a round fold towards the pillow."""
    y0, y1, thick = .225, TOP_Y + .030, .022
    rows = []
    # up from under the band, over its free edge, along the top and round the fold at the head
    profile = [(y0, .001), (y0 - .004, thick * .55), (y0 + .008, thick)]
    profile += [(y0 + (y1 - .018 - y0) * i / 6, thick + .003 * math.sin(i * 1.7)) for i in range(1, 7)]
    profile += [(y1 - .018 + .020 * math.sin(a), thick * .5 + thick * .5 * math.cos(a))
                for a in (pi * i / 7 for i in range(1, 8))]
    for y, up in profile:
        left, right = edge_x(y, -1), edge_x(y, 1)
        rows.append([(x, y + .010 * math.sin(x * 7 + 1), over(x, min(y, TOP_Y)) + up)
                     for x in ((left + right) / 2 + (right - left) / 2 * t * 1.008 for t in spread(34, .25))])
    skin("linen", rows)
    for q in (0, -1):
        cord([(r[q][0], r[q][1], r[q][2] - .003) for r in rows], .006, "linen")
    stitches(rows[4][1:-1], "leather", .036, .020, .0055, .001, 6)


# ------------------------------------------------------------------------------------------------ pillow

def pillow():
    cx, cy, hx, hy, mid = 0.0, .705, .275, .175, BED_TOP + .013

    def top(x, y):
        u, v = (x - cx) / hx, (y - cy) / hy
        puff = soft(u, 4) * soft(v, 4)
        dent = .024 * math.exp(-(((x - cx) / .11) ** 2 + ((y - cy + .01) / .085) ** 2))
        return mid + .074 * puff - dent + .004 * math.sin(x * 31 + y * 11) * math.sin(y * 27) * puff

    def bottom(x, y):
        u, v = (x - cx) / hx, (y - cy) / hy
        return mid - .020 * soft(u, 4) * soft(v, 4)

    def outline(u, v):
        # the corners stick out a little, the sides are drawn in
        x = cx + hx * u * (1 - .07 * (1 - u * u) * 0 - .055 * (1 - v * v) * abs(u) ** 3)
        y = cy + hy * v * (1 - .075 * (1 - u * u) * abs(v) ** 3)
        return x, y
    us, vs = spread(30), spread(20)
    for height in (top, bottom):
        rows = []
        for v in vs:
            row = []
            for u in us:
                x, y = outline(u, v)
                row.append((x, y, height(cx + hx * u, cy + hy * v)))
            rows.append(row if height is top else row[::-1])
        skin("linen", rows)
    seam = [(*outline(u, -1), mid) for u in us] + [(*outline(1, v), mid) for v in vs[1:]]
    seam += [(*outline(u, 1), mid) for u in us[::-1][1:]] + [(*outline(-1, v), mid) for v in vs[::-1][1:-1]]
    cord(seam, .0065, "leather", closed=True)
    for y_v in (-.66, .66):       # a woven line near each long side
        line = [(*outline(u, y_v), top(cx + hx * u, cy + hy * y_v)) for u in spread(30)[2:-2]]
        stitches(line, "leather", .026, .017, .005, .0005, 7)


# ------------------------------------------------------------------------------------------------ the roll

def roll():
    """A blanket rolled from the inside out; at both ends its turns are seen."""
    zc = SHEET + ROLL_R - .002
    r0, turns, gap = .015, 4.4, .0028
    pitch = (ROLL_R - .001 - r0 + gap / 2) / (turns + .5)

    def spiral(t, x):
        """t in turns from the middle. The outer end comes to rest on top, towards the pillow."""
        a = 2 * pi * (t - turns) + END
        r = r0 + pitch * t - .009 * max(0.0, (t - turns + .25) / .25) ** 2
        swell = 1 + .022 * math.sin(a * 3 + x * 13) + .012 * math.sin(x * 29)
        z = r * math.sin(a) * swell
        return r * math.cos(a) * swell * 1.03, max(z, -ROLL_R + .004 + .003 * t)

    def outer(a):
        """How far out the cloth lies on the last turn at this angle, without the dip of its end."""
        best = 0.0
        for da in (-.10, 0, .10):
            t = turns - ((END - (a + da)) / (2 * pi)) % 1
            best = max(best, r0 + pitch * t + (pitch - gap) / 2)
        return best
    steps = int(turns * 26)
    section = []
    for i in range(steps + 1):              # outside, from the middle outwards
        section.append((turns * i / steps, .5))
    for i in range(steps, -1, -1):          # and back inside
        section.append((turns * i / steps, -.5))
    xs = [-ROLL_X, -ROLL_X + .006, -ROLL_X + .035] + [-ROLL_X + .035 + (2 * ROLL_X - .07) * i / 14 for i in range(1, 14)]
    xs += [ROLL_X - .035, ROLL_X - .006, ROLL_X]
    rows = []
    for k, x in enumerate(xs):
        thick = pitch - gap
        if k in (0, len(xs) - 1):
            thick *= .55
        ring = []
        for t, side in section:
            y, z = spiral(t, x)
            length = math.hypot(y, z) or 1
            off = side * thick * min(1, .35 + t) * (1 - .55 * max(0.0, (t - turns + .30) / .30) ** 1.5)
            jitter = .004 * math.sin(t * 9 + (x > 0) * 2) if abs(x) > ROLL_X - .02 else 0
            ring.append((x + (jitter if k else -abs(jitter)), ROLL_Y + y + y / length * off, zc + z + z / length * off))
        rows.append(ring)
    skin("wool", rows, closed=True, ends=True)
    for x in (-ROLL_X + .004, ROLL_X - .004):   # hem of the cloth, winding to the middle
        sweep("leather", [(x, ROLL_Y + spiral(t, x)[0], zc + spiral(t, x)[1]) for t in (turns * i / 110 for i in range(12, 111))],
              circle(.0030, 5))
    for x0 in (-.305, .275):                    # the woven stripe of this cloth
        band = []
        for i in range(int((turns - 1) / turns * steps), steps + 1):      # on the points of the cloth below
            t = turns * i / steps
            y, z = spiral(t, x0)
            length = math.hypot(y, z)
            r = length + (pitch - gap) / 2 * (1 - .55 * max(0.0, (t - turns + .30) / .30) ** 1.5) + .0022
            band.append([(x0 + .030 * j / 2, ROLL_Y + y / length * r, max(SHEET + .002, zc + z / length * r)) for j in range(3)])
        skin("leather", band)
    for x in (-.19, .19):
        strap(x, zc, outer)


def strap(x, zc, outer):
    wide, thick = .052, .007
    loop = []
    for i in range(48):
        a = 2 * pi * i / 48
        r = outer(a) * 1.02 + thick / 2
        loop.append(V((x, ROLL_Y + math.cos(a) * r * 1.03, zc + max(math.sin(a) * r, -ROLL_R + .002))))
    sweep("leather", loop, rect(wide, thick), closed=True)
    for edge in (-1, 1):
        line = [p + V((edge * wide * .33, (p.y - ROLL_Y) * .045, (p.z - zc) * .045)) for p in loop[1:24]]
        for a, b in zip(line, line[1:]):
            mid, way = (a + b) / 2, (b - a)
            out = V((0, mid.y - ROLL_Y, mid.z - zc)).normalized()
            u, w = way * .30, out.cross(way).normalized() * .0022
            skin("linen", [[mid - u - w, mid - u + out * .002, mid - u + w], [mid + u - w, mid + u + out * .002, mid + u + w]])
    # The buckle sits high on the side towards the pillow, the loose end hangs from it.
    a = math.radians(58)
    r = outer(a) * 1.02 + thick / 2
    out = V((0, math.cos(a), math.sin(a)))
    down = V((0, math.sin(a), -math.cos(a)))
    side = V((1, 0, 0))
    c = V((x, ROLL_Y, zc)) + out * (r + .007)
    frame = [c + side * sx * .037 + down * sy * .026 for sx, sy in ((-1, -1), (-.6, -1.15), (.6, -1.15), (1, -1), (1, 1), (.6, 1.15), (-.6, 1.15), (-1, 1))]
    sweep("bronze", frame, circle(.0058, 7), closed=True)
    rod("bronze", c - down * .027, c + down * .032 + out * .005, .0042, 7)
    tail = [V((x, ROLL_Y, zc)) + V((0, math.cos(t), math.sin(t))) * (outer(t) * 1.02 + thick / 2 + .006 + g)
            for t, g in ((a + .10, .006), (a - .10, .006), (a - .30, .001), (a - .52, .001), (a - .74, .001))]
    sweep("leather", tail, rect(wide * .72, thick * .8))
    end, before = tail[-1], tail[-2]
    way = (end - before).normalized()
    half = V((wide * .36, 0, 0))
    lid = way.cross(side).normalized() * thick * .4
    finish(raw([end - half - lid, end + half - lid, end + way * .022 - lid, end - half + lid, end + half + lid, end + way * .022 + lid],
               [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)]), "leather", None, 0)
    keeper = [V((x, ROLL_Y, zc)) + V((0, math.cos(t), math.sin(t))) * (outer(t) * 1.02 + thick / 2 + .011) for t in (a - .36, a - .50)]
    sweep("leather", keeper, rect(wide * .90, .006))


def make():
    ground_sheet()
    pallet()
    blanket()
    turned_down()
    pillow()
    roll()

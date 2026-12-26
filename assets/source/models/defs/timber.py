"""Stage 1 building pieces on a 4 m grid, one storey = 4 m: floor, stairs, wall, door, post, palisade.

Floors and stairs fill a cell, walls stand on its edges, posts on its corners. To meet without gaps or flicker:
- the foot of a wall or post reaches a little below its place, into the piece underneath;
- parts that cross lie at different depths, and the two ends of a wall have different heights, so that the tops
  of two walls that meet in a corner never lie in one plane;
- the head of a post stands 8 mm above the walls beside it;
- the lowest tread of the stairs lies just under the surface of a floor, the last step up is the upper floor.
"""
import math

import numpy as np

from kit.shapes import vec

SHADES = ((1, 1, 1), (.92, .94, .95), (.72, .72, .72), (1, .97, .86), (.84, .86, .87), (.94, .92, .88))


# --- helpers -------------------------------------------------------------------------------------
def soft(m, bevel, *size):
    """How far the kit rounds the edges of a box of this size, in metres."""
    b = min(.05, bevel * 2.2, min(size) * .24) if m.lod == 0 else 0
    return 0 if b < .014 else b


def sink(m):
    """How deep the foot of a wall or post reaches into the piece below; the round edge lifts it again."""
    return .058 if m.lod == 0 else .015


def through(m, x0, x1, w, h, y, z, strip="oak", bevel=.017, skip="", ends="xX", **kw):
    """Beam along x whose round edges run on to its very ends, so that two pieces in a row meet like one.
    ends = which of them get a flat cut."""
    b = soft(m, bevel, w, h, x1 - x0)
    if not b:
        return m.box((x1 - x0, w, h), ((x0 + x1) / 2, y, z), strip, along="x", bevel=0, skip=skip + "".join(e for e in "xX" if e not in ends), **kw)
    m.box((x1 - x0 + 2 * b, w, h), ((x0 + x1) / 2, y, z), strip, along="x", bevel=bevel, skip=skip + "xX", **kw)
    p, q = w / 2, h / 2
    cut = [(-p, -q + b), (-p + b, -q), (p - b, -q), (p, -q + b), (p, q - b), (p - b, q), (-p + b, q), (-p, q - b)]
    if "z" in skip:                     # the underside is left out and with it the lower edges
        cut = [(-p, -q + b), (p, -q + b)] + cut[4:]
    for e, x in (("x", x0), ("X", x1)):
        if e in ends:
            pts = [vec(x, y + u, z + v) for u, v in cut]
            m.face(pts if e == "X" else pts[::-1], "endgrain", (0, 1, 0), kw.get("tint", (1, 1, 1)), centre=True)


def shade(m, low=.0):
    """Tint of one board: fresh, grey or dark."""
    q = m.rand()
    return tuple(c * (1 - low) * (.88 + .12 * q[1]) for c in SHADES[int(q[0] * 5.99)])


def cuts(m, a, b, count, uneven=.45):
    """Edges of `count` boards of different width between a and b."""
    w = np.array([1 + uneven * (2 * m.rand()[0] - 1) for _ in range(count)])
    return [a] + list(a + (b - a) * np.cumsum(w / w.sum())[:-1]) + [b]


def inset(poly, c, keep=()):
    """The outline moved inwards by c, but not at the edges in `keep`."""
    out, n = [], len(poly)
    for i in range(n):
        p, a, b = (np.asarray(poly[k % n], float) for k in (i, i - 1, i + 1))
        d, e = p - a, b - p
        d, e = d / np.linalg.norm(d), e / np.linalg.norm(e)
        ca, cb = (0 if k % n in keep else c for k in (i - 1, i))
        cross = d[0] * e[1] - d[1] * e[0]
        if abs(cross) < .02:
            out.append(p + np.array((-e[1], e[0])) * min(ca, cb))
        else:                       # where the two moved edges meet
            out.append(p + (e * ca - d * cb) / cross)
    return out


def prism(m, poly, y0, y1, strip="oak", along=(0, 0, 1), tint=(1, 1, 1), c=.01, back=False, skip=()):
    """Flat piece with any convex outline in the xz plane, anticlockwise when seen from -y. c = worn front edge.
    skip = numbers of the edges whose side nobody sees."""
    c = c if m.lod == 0 else 0
    q, n = m.rand(), len(poly)
    sh, light = (q[4], q[5]), np.clip(np.asarray(tint) * 1.18, 0, 1)

    def at(p, y):
        return vec(p[0], y, p[1])
    for y, flip in ((y0, False), (y1, True)):
        if flip and not back:
            continue
        s = -1 if flip else 1
        inner = inset(poly, c, skip) if c else poly
        pts = [at(p, y) for p in inner]
        m.face(pts[::-1] if flip else pts, strip, along, tint, shift=sh)
        for i in range(n) if c else ():
            j = (i + 1) % n
            if i in skip:
                continue
            f = [at(poly[i], y + s * c), at(poly[j], y + s * c), at(inner[j], y), at(inner[i], y)]
            m.face(f[::-1] if flip else f, strip, along, light, shift=sh)
    for i in range(n):
        if i in skip:
            continue
        a, b, y = poly[i], poly[(i + 1) % n], y1 - (c if back else 0)
        m.face([at(a, y0 + c), at(a, y), at(b, y), at(b, y0 + c)], strip, along, np.asarray(tint) * .85, shift=sh)


def curve(x, hole, spring):
    """Height of a pointed arch above x."""
    return spring + math.sqrt(max(0, hole ** 2 - (abs(x) + hole / 2) ** 2))


def brace(m, a, b, w, h, y=.055, skip="xXY", **kw):
    """Slanting timber on a surface that looks to -y; a and b as (x, z)."""
    a, b = sorted((a, b))               # from left to right, so that its sides keep their names
    m.beam((a[0], -y, a[1]), (b[0], -y, b[1]), w, h, "oak", bevel=.01, skip=skip, **kw)


def bow(m, hole, spring, thick, y0, y1, n=6, strip="oak", tint=(1, 1, 1), c=.012, back=False, outside=True, faces_only=False):
    """Pointed arch of two bent timbers, each in n / 2 pieces."""
    inner, outer = m.arc(hole, spring, True, n), m.arc(hole + 2 * thick, spring, True, n)
    for i in range(len(inner) - 1):
        a, b, p, q = inner[i], inner[i + 1], outer[i + 1], outer[i]
        side = .93 if i < len(inner) // 2 else 1
        prism(m, [a, b, p, q], y0, y1, strip, (b[0] - a[0], 0, b[1] - a[1]), np.asarray(tint) * side, c, back,
              skip=range(4) if faces_only else (1, 3) if outside else (1, 2, 3))


def peg(m, x, y, z, r=.024):
    """Head of a wooden peg on a surface that looks to -y."""
    if m.near(1):
        m.tube((x, y + .005, z), (x, y - .014, z), r, r * .8, 5, "oak_dark", caps="far", tint=(.8, .74, .66))


TRUE = .999          # for upright timbers whose place is exact: the kit gives the others a foot that is wider


def leaning(m, x0, x1, half, z1, strip="oak", tint=(1, 1, 1), z0=0., w=.15, thin=.88, c=.016):
    """Upright post with a heavy foot whose head leans from x0 to x1. half = half its depth."""
    v, k = w / 2, thin if m.near(2) else 1
    prism(m, [(x0 - v, z0), (x0 + v, z0), (x1 + v * k, z1), (x1 - v * k, z1)], -half, half, strip, (x1 - x0, 0, z1 - z0), tint, c, True,
          skip=(0, 2))


def flush(m, at, r=.021):
    """Peg cut off level with a floor: one flat face."""
    m.face([vec(*at) + vec(r * math.cos(t * math.pi / 3), r * math.sin(t * math.pi / 3), 0) for t in range(6)],
           "endgrain", (1, m.rand()[1], 0), (.5, .42, .34), centre=True)


def gear(m, x, y, z, r, strip="iron", tint=(1, 1, 1), thick=.014, dark=True):
    """Flat gear with twelve teeth on a surface that looks to -y, the mark of the guild."""
    if not m.near(1):
        return

    def at(rr, a, yy):
        return vec(x + rr * math.sin(a), yy, z + rr * math.cos(a))
    y1, q = y - thick, m.rand()
    sh, step, r0 = (q[0], q[1]), math.pi / 12, r * .8
    m.face([at(r0, -(2 * i - 1) * step, y1) for i in range(12)], strip, (1, 0, 0), tint, shift=sh)
    for i in range(12):
        a, b, e = (2 * i - 1) * step, (2 * i + 1) * step, 2 * i * step
        t0, t1, u0, u1 = e - step * .55, e + step * .55, e - step * .4, e + step * .4
        m.face([at(r0, t0, y1), at(r0, t1, y1), at(r, u1, y1), at(r, u0, y1)], strip, (1, 0, 0), tint, shift=sh)
        for (ra, p), (rb, s) in (((r0, t0), (r, u0)), ((r, u0), (r, u1)), ((r, u1), (r0, t1))):
            m.face([at(ra, p, y1), at(rb, s, y1), at(rb, s, y), at(ra, p, y)], strip, (0, 1, 0), np.asarray(tint) * .8, shift=sh)
    if dark:                    # the hub: a dark ring with a bronze head in it
        m.face([at(r * .5, -i * math.pi / 4, y1 - .002) for i in range(8)], "rock", (1, 0, 0), (.25, .23, .22))
        m.tube((x, y1, z), (x, y1 - .014, z), r * .34, r * .24, 6, "bronze", caps="far")


# --- floor ---------------------------------------------------------------------------------------
def floor(m):
    if m.lod == 3:
        m.box((4, 4, .2), (0, 0, .1), "planks", along="x")
        return
    if m.lod == 2:
        for i in range(5):
            m.box((4, .8, .2), (0, -1.6 + .8 * i, .1), "planks", along="x", vary=.2,
                  skip="xX" + ("y" if i else "") + ("Y" if i < 4 else ""))
        return
    joists = (-1.93, -.67, .67, 1.93)
    rows = cuts(m, -2, 2, 13)
    for k, (a, b) in enumerate(zip(rows, rows[1:])):
        joint = {1: joists[1], 2: joists[2]}.get(k % 4 if k % 4 < 3 else 0)     # butt joints lie on a joist
        ends = [-2, joint, 2] if joint else [-2, 2]
        for x0, x1 in zip(ends, ends[1:]):
            low = .01 * m.rand()[0] if m.near(1) else 0
            edge = ("" if k == 0 else "y") + ("" if k == 12 else "Y")
            g = .006 if m.near(1) else 0        # half an open joint, but none at the edge of the piece
            xa, xb, ya, yb = x0 + g * (x0 > -2), x1 - g * (x1 < 2), a + g * (k > 0), b - g * (k < 12)
            hide = ""
            if m.lod == 0:              # no rounded edge at the rim, so that two floors lie together like one
                hide = "x" * (x0 == -2) + "X" * (x1 == 2) + "y" * (k == 0) + "Y" * (k == 12)
                e = soft(m, .0085, .06)
                xa, xb, ya, yb = xa - e * (x0 == -2), xb + e * (x1 == 2), ya - e * (k == 0), yb + e * (k == 12)
            m.box((xb - xa, yb - ya, .06), ((xa + xb) / 2, (ya + yb) / 2, .17 - low), "oak", along="x", bevel=.0085,
                  tint=shade(m, .3 * m.rand()[0]), vary=.12, skip=edge if m.lod else hide)
            for x in joists if m.near(1) else ():
                if not x0 <= x <= x1:
                    continue
                for px in ((x - .045, x + .045) if x == joint else (x,)):
                    if x0 < px < x1:        # flush pegs: one flat face each
                        w = m.rand()
                        flush(m, (px, (a + b) / 2 + (w[0] - .5) * .1, .202 - low))
    for z, d in ((.158, 1), (.156, -1)) if m.near(1) else ():       # darkness in the joints
        m.face([vec(-1.99, -1.99, z), vec(1.99, -1.99, z), vec(1.99, 1.99, z), vec(-1.99, 1.99, z)][::d], "rock", (1, 0, 0), (.2, .16, .13))
    for deg in range(0, 360, 90) if m.near(1) else ():     # the sawn ends all around
        with m.at((0, 0, 0), deg=deg):
            m.face([vec(-2, -2, .145), vec(2, -2, .145), vec(2, -2, .195), vec(-2, -2, .195)], "oak", (1, 0, 0), (.7, .65, .6))
    for x in joists:
        m.box((.14, 3.98, .153), (x, 0, .0735), "oak_dark", along="y", tint=(.9, .86, .8), skip="Z", bevel=.012 if abs(x) < 1 else 0)
    for y in (-1.93, 1.93):                 # rim, let into the joists
        m.box((3.98, .11, .15), (0, y, .072), "oak_dark", along="x", skip="Z", bevel=.012)


# --- wall ----------------------------------------------------------------------------------------
PLATE, SILL, RAIL = 3.76, .3, 1.42          # underside of the top beam, top of the foot beam, middle of the rail


def frame(m):
    """Foot, top and end posts of a wall or a door, the same in both so that they fit in a row."""
    with m.at((0, 0, (4 + PLATE) / 2 - .003), (0, 1, 0), .086):       # 6 mm lower in the east than in the west
        through(m, -2, 2, .19, 4 - PLATE, 0, 0, "oak_dark")
    for s in (-1, 1):
        top = 3.8
        leaning(m, s * 1.915, s * (1.885 if s < 0 else 1.868), .088, top, tint=(.86, .82, .76), w=.17)
        for f in (-1, 1) if m.near(1) else ():
            with m.at((0, 0, 0), deg=0 if f < 0 else 180):
                peg(m, (s if f < 0 else -s) * 1.88, -.095, 3.88)
                peg(m, s * 1.925, -.1, .15)


def boards(m, edges, low, high, thick=.045):
    """Upright boards between two heights; low, high = numbers or functions of x."""
    for a, b in zip(edges, edges[1:]):
        t = thick + (.01 * m.rand()[0] if m.near(1) else 0)
        z = [h(x) if callable(h) else h for h in (low, high) for x in (a, b)]
        prism(m, [(a, z[0]), (b, z[1]), (b, z[3]), (a, z[2])], -t, t, "oak", (0, 0, 1), shade(m, .06), .009, True,
              skip=(0, 2) if m.near(1) else (0, 1, 2, 3))


def wall(m):
    if m.lod == 3:
        m.box((4, .17, 4), (0, 0, 2), "planks", along="z", skip="z")
        return
    if m.lod == 2:
        for x in (-1, 1):
            m.box((2, .1, 4), (x, 0, 2), "planks", along="z", skip="xXzZ", vary=.12)
        for f in (0, 180):
            for s in (-1, 1):
                with m.at((0, 0, 0), deg=f), m.at((s * .9525, 0, 0)):
                    bow(m, 1.4, 2.28, .13, -.081, 0, 4, faces_only=True)
        for z, h in ((RAIL, .2), (3.88, .24)):
            m.box((4, .19, h), (0, 0, z), "oak_dark", along="x", skip="xXzZ" if z < 3 else "xXz")
        for x in (-1.925, 1.925):
            m.box((.15, .175, 4), (x, 0, 2), "oak", along="z", skip="xXzZ", taper=TRUE, tint=(.86, .82, .76))
        return
    boards(m, cuts(m, -2, 2, 16 if m.near(1) else 9), .2, 3.85)
    frame(m)
    through(m, -2, 2, .2, SILL + sink(m), 0, (SILL - sink(m)) / 2, "oak_dark", .018, "z")
    m.box((3.75, .182, .2), (0, 0, RAIL), "oak", along="x", bevel=.016, skip="xX", tint=(.92, .88, .82))
    leaning(m, .012, -.022, .085, 3.8, tint=(.8, .75, .69), z0=.2, w=.24, thin=.84)
    for f in (0, 180):
        with m.at((0, 0, 0), deg=f):
            for s in (-1, 1):
                # brace in the lower half, up to the middle post
                brace(m, (s * 1.80, .27), (s * .13, RAIL - .11), .05, .15, tint=(.88, .82, .75))
                with m.at((s * .9525, 0, 0)):
                    bow(m, 1.4, 2.28, .125, -.081, -.03, 8, tint=(1, .95, .88), outside=m.near(1))
                    for t in (-1, 1):       # straight feet of the arch
                        x = t * .7625
                        prism(m, [(x - .0625, 1.5), (x + .0625, 1.5), (x + .0625, 2.28), (x - .0625, 2.28)], -.081, -.03,
                              tint=(.86, .81, .74), c=.012, skip=(0, 2))
                        peg(m, x, -.081, 1.62, .02)
                    peg(m, 0, -.081, 3.57, .026)
                peg(m, s * 1.70, -.08, .37, .02)
                peg(m, s * .25, -.08, 1.23, .02)
                peg(m, s * 1.925, -.088, RAIL)
            if m.near(1):               # a heavy iron plate where rail and post cross
                m.box((.36, .012, .13), (0, -.092, RAIL), "iron", along="x", bevel=0, skip="Y")
            gear(m, 0, -.091, RAIL, .165)


# --- door ----------------------------------------------------------------------------------------
HOLE, SPRING, STEP = 1.56, 1.72, .23


def door(m):
    if m.lod == 3:
        m.box((4, .17, 4), (0, 0, 2), "planks", along="z", skip="zZ")
        m.box((1.7, .4, 3.0), (0, 0, 1.5), "oak_dark", along="z", skip="zZ", taper=TRUE)
        return
    r, side = HOLE / 2, HOLE / 2 + .12
    if m.lod == 2:
        for x, w, z0 in ((-1.42, 1.16, 0), (1.42, 1.16, 0), (0, 1.7, 2.7)):
            m.box((w, .1, 4 - z0), (x, 0, 2 + z0 / 2), "planks", along="z", skip="xXzZ", vary=.25)
        m.box((4, .19, .24), (0, 0, 3.88), "oak_dark", along="x", skip="z")
        for s in (-1, 1):
            m.box((.15, .176, 4), (s * 1.925, 0, 2), "oak", along="z", skip="xXzZ", taper=TRUE)
            m.box((.24, .4, SPRING), (s * (r + .12), -.08, SPRING / 2), "oak_dark", along="z", skip="zZ", taper=TRUE)
        bow(m, HOLE, SPRING, .24, -.27, .1, 4, "oak_dark", back=True, outside=False)
        prism(m, sorted_rect(0, .86, 0, 2.72), .02, .06, "planks", tint=(.8, .72, .64), back=True, skip=range(4))
        return
    frame(m)
    for s in (-1, 1):
        a, b = sorted((s * 2, s * side))
        boards(m, cuts(m, a, b, 4), .2, 3.85)
        w, x = 2 - r - .1, s * (2 + r + .1) / 2
        through(m, x - w / 2, x + w / 2, .2, SILL + sink(m), 0, (SILL - sink(m)) / 2, "oak_dark", .018, "z", "x" if s < 0 else "X")
        m.box((w - .1, .182, .2), (x - s * .02, 0, RAIL), "oak", along="x", bevel=.016, skip="xX", tint=(.92, .88, .82))
        # post of the doorway on a stone foot
        m.box((.24, .345, SPRING - .3), (s * (r + .12), -.0875, SPRING / 2 + .15), "oak_dark", along="z", bevel=.02, skip="zZ", taper=TRUE)
        m.box((.29, .385, .36 + sink(m)), (s * (r + .137), -.1, (.36 - sink(m)) / 2), "stone", along="x", bevel=.024, skip="z", tint=(.85, .82, .76))
        m.box((.27, .375, .11), (s * (r + .132), -.0925, SPRING - .02), "oak", along="x", bevel=.016, tint=(.9, .84, .76))
        for f in (0, 180):
            with m.at((0, 0, 0), deg=f):
                t = s if f == 0 else -s
                brace(m, (t * 1.82, .30), (t * 1.05, RAIL - .11), .05, .14, tint=(.88, .82, .75))
                brace(m, (t * 1.82, 2.65), (t * 1.0, 3.80), .05, .14, tint=(.88, .82, .75))
                peg(m, t * 1.925, -.088, RAIL)
                peg(m, t * 1.70, -.08, 2.82, .02)
                peg(m, t * 1.70, -.08, .49, .02)
    boards(m, cuts(m, -side, side, 6 if m.lod else 8), lambda x: curve(x, HOLE + .24, SPRING), 3.85)
    bow(m, HOLE, SPRING, .24, -.265, .094, 8 if m.near(1) else 6, "oak_dark", (.95, .9, .84), .018, True)
    if m.near(1):                           # a fine moulding on the arch
        bow(m, HOLE + .20, SPRING, .045, -.285, -.26, 8, "oak", (1, .92, .82), 0)
        for s in (-1, 1):
            for x, z in ((.90, 1.45), (.90, .56)):
                peg(m, s * x, -.26, z, .028)
    gear(m, 0, -.285, 3.21, .125, thick=.012)
    # threshold: as high as a floor, so that the leaf passes over it
    m.box((HOLE + .02, .39, STEP - .02 + sink(m)), (0, -.09, (STEP - .02 - sink(m)) / 2), "stone", along="x", bevel=.022, skip="xXz", tint=(.8, .77, .71))
    m.box((HOLE + .02, .13, .06), (0, .03, STEP + .005), "oak_dark", along="x", bevel=.012, skip="xXz")    # the leaf shuts against it
    leaf(m, r)


def leaf(m, r):
    """The door leaf lies behind the posts and covers their inner edge by OVER; it opens inwards (to the north)."""
    over, y0, y1 = .06, .104, .16
    w, hole = 2 * (r + over), HOLE + 2 * over
    with m.part("door", (-r - over, y1 + .012, STEP), last_lod=1, motion="open", axis="z", amplitude=95.0):
        f, b, z1 = y0 - y1 - .012, -.012, SPRING - STEP
        mid = w / 2
        edges = cuts(m, 0, w, 6 if m.near(1) else 4, .3)
        edges[len(edges) // 2] = mid                                  # the point of the arch lies on a joint
        for p, q in zip(edges, edges[1:]):
            # close steps where the arch is steep, so that the leaf covers the opening everywhere
            x = [q - (q - p) * t for t in ((0, .5, .85, 1) if p < .01 else (0, .15, .5, 1) if q > w - .01 else (0, .5, 1))]
            top = [(k, curve(k - mid, hole, z1)) for k in x]
            prism(m, [(p, 0), (q, 0)] + top, f + (.006 * m.rand()[0] if m.near(1) else 0), b, "oak",
                  tint=np.array((.80, .64, .5)) * (.72 + .38 * m.rand()[1]), c=.01, back=True)
        for z in (.34, 1.44):
            # ledge behind the boards, iron strap with the gear in front
            m.box((w - .16, .05, .17), (mid, .012, z), "oak_dark", along="x", bevel=.01, skip="y")
            x0, x1, hub = over + .02, w - .16, .40
            prism(m, [(x0, z - .06), (x1 - .10, z - .034), (x1, z), (x1 - .10, z + .034), (x0, z + .06)], f - .016, f + .008, "iron", (1, 0, 0), c=0,
                  skip=(4,))
            # the great gear of the hinge, thick as a thumb; it is the heart of the door
            if m.near(1):
                gear(m, hub, f + .004, z, .27, thick=.036, dark=False)
                gear(m, hub, f - .032, z, .15, "bronze", thick=.014, dark=False)
                m.tube((hub, f - .046, z), (hub, f - .075, z), .062, .035, 6, "iron", caps="far")
                for k in range(4):
                    a = math.pi * (k + .5) / 2
                    m.bolt((hub + .182 * math.cos(a), f - .032, z + .182 * math.sin(a)), (0, -1, 0), .017)
                for k in (.82, 1.28):
                    m.bolt((k, f - .016, z), (0, -1, 0), .02)
            else:
                m.face([vec(hub + .25 * math.cos(t), f - .03, z + .25 * math.sin(t)) for t in (math.pi / 4 * i for i in range(8))], "iron", (1, 0, 0))
            # pin of the hinge, and its strap across the ledge
            m.tube((0, 0, z - .12), (0, 0, z + .12), .03, sides=6, strip="iron")
            m.box((.72, .016, .09), (.36, .044, z), "iron", along="x", bevel=0, skip="y")
            for k in range(2 if m.near(1) else 0):
                m.bolt((.2 + k * .3, .048, z), (0, 1, 0), .019)
        m.beam((.12, .008, .40), (w - .14, .008, 1.38), .04, .13, "oak_dark", bevel=.008, skip="xXy")
        if m.near(1):                       # ring to pull, on both sides
            for y, d in ((f, -1), (b, 1)):
                x, z = w - .17, .93
                m.box((.075, .012, .13), (x, y + d * .005, z), "iron", bevel=0, along="z", skip="Y" if d < 0 else "y")
                m.bolt((x, y + d * .02, z + .02), (0, d, 0), .022)
                with m.at((x, y + d * .026, z - .035)):
                    m.ring(.042, .056, .012, 10, "iron", "y")


# --- post ----------------------------------------------------------------------------------------
def post(m):
    if m.lod == 3:
        m.box((.33, .33, 4), (0, 0, 2), "oak", along="z", skip="z", taper=TRUE)
        return
    if m.lod == 2:
        m.small = .1                            # foot and head make its outline
        m.box((.3, .3, 4), (0, 0, 2), "oak", along="z", skip="zZ", taper=TRUE)
        for z, h in ((.2, .4), (3.798, .42)):
            m.box((.39, .39, h), (0, 0, z), "oak_dark", along="z", skip="z" if z < 1 else "")
        return
    f = m.near(1)
    m.box((.4, .4, .42 + sink(m)), (0, 0, (.42 - sink(m)) / 2), "oak_dark", along="z", bevel=.025, skip="z")
    if f:
        m.box((.35, .35, .06), (0, 0, .45), "oak", along="x", bevel=.02, skip="zZ", tint=(.85, .8, .73))
    m.box((.31, .31, .57), (0, 0, .675), "oak", along="z", bevel=.014, skip="z")
    m.box((.31, .31, .62), (0, 0, 3.26), "oak", along="z", bevel=.014, skip="Z")
    # shaft with its corners cut off
    pts = [(-.15, -.085), (-.085, -.15), (.085, -.15), (.15, -.085), (.15, .085), (.085, .15), (-.085, .15), (-.15, .085)]
    if not f:
        pts = [(-.142, -.142), (.142, -.142), (.142, .142), (-.142, .142)]
    q = m.rand()
    for i in range(len(pts)):
        a, b = pts[i], pts[(i + 1) % len(pts)]
        m.face([vec(*a, .93), vec(*b, .93), vec(*b, 2.98), vec(*a, 2.98)], "oak", (0, 0, 1),
               (1, .95, .9) if i % 2 == 0 and f else (.88, .83, .77), shift=(q[4], (q[5] + .37 * i) % 1))
    for z in (1.02, 2.88):
        iron = [vec(a * 1.07, b * 1.07, z) for a, b in pts]             # a hoop that follows the cut corners
        up = vec(0, 0, .045)
        for i, a in enumerate(iron):
            b = iron[(i + 1) % len(iron)]
            m.face([a - up, b - up, b + up, a + up], "iron", b - a, shift=(.13 * i, .4))
        for d in (1, -1) if f else ():
            m.face([a + up * d for a in iron][::d], "iron", (1, 0, 0))
    # head: three steps outwards, with a small blind arch on every side
    m.box((.34, .34, .07), (0, 0, 3.55), "oak", along="x", bevel=.025, tint=(.85, .8, .73))
    m.box((.37, .37, .07), (0, 0, 3.62), "oak_dark", along="x", bevel=.025)
    m.box((.398, .398, .36), (0, 0, 3.828), "oak_dark", along="z", bevel=.025, skip="z", tint=(.95, .9, .84))
    for a in range(4):
        with m.at((0, 0, 0), deg=90 * a):
            if f:
                arc = m.arc(.15, 3.24, True, 6)
                m.face([vec(-.075, -.157, 3.06), vec(.075, -.157, 3.06)] + [vec(x, -.157, z) for x, z in arc[::-1]],
                       "oak_dark", (0, 0, 1), (.34, .28, .23))
                bow(m, .15, 3.24, .026, -.172, -.15, 6, "oak", (1, .92, .82), 0)
                for s in (-1, 1):
                    prism(m, sorted_rect(s * .088, .013, 3.03, 3.24), -.172, -.15, tint=(.95, .87, .78), c=0, skip=(2,))
                m.box((.23, .03, .035), (0, -.162, 3.03), "oak", along="x", bevel=0, skip="Y")
                peg(m, 0, -.199, 3.83, .028)
                for s in (-1, 1):
                    peg(m, s * .1, -.2, .2, .024)
                    m.bolt((s * .07, -.158, 1.02), (0, -1, 0), .016)


def sorted_rect(x, half, z0, z1):
    return [(x - half, z0), (x + half, z0), (x + half, z1), (x - half, z1)]


# --- stairs --------------------------------------------------------------------------------------
XS = 1.865                                      # outside of the side boards


def stairs(m):
    """Twenty steps of 20 x 20 cm, up to the north."""
    if m.lod == 3:
        for a, b, up in (((-2, .15), (2, 4), 1), ((-1.5, 0), (2, 3.5), -1)):
            p = [vec(-1.9, *a), vec(1.9, *a), vec(1.9, *b), vec(-1.9, *b)]
            m.face(p[::up], "planks", (1, 0, 0), (.9, .85, .8) if up > 0 else (.5, .45, .4))
        for s in (-1, 1):
            p = [vec(s * 1.9, -2, 0), vec(s * 1.9, -1.5, 0), vec(s * 1.9, 2, 3.5), vec(s * 1.9, 2, 4)]
            m.face(p[::s], "oak_dark", (0, 1, 1))
        m.box((3.6, .16, 3.4), (0, 1.86, 1.7), "oak_dark", along="z", skip="xXzZ", taper=TRUE, tint=(.6, .55, .5))
        return
    if m.lod == 2:
        for i in range(8):
            y, z = -2 + .5 * i, .5 * (i + 1)
            c = shade(m)
            m.face([vec(-2, y, z), vec(2, y, z), vec(2, y + .5, z), vec(-2, y + .5, z)], "oak", (1, 0, 0), c)
            m.face([vec(-2, y, z - .5), vec(2, y, z - .5), vec(2, y, z), vec(-2, y, z)], "oak_dark", (1, 0, 0), [v * .75 for v in c])
            for s in (-1, 1):
                p = [vec(s * XS, y, z - .5), vec(s * XS, y + .5, z), vec(s * XS, y, z)]
                m.face(p[::s], "oak_dark", (0, 1, 1))
        m.face([vec(XS, -1.6, 0), vec(-XS, -1.6, 0), vec(-XS, 2, 3.6), vec(XS, 2, 3.6)], "planks", (1, 0, 0), (.6, .55, .5))
        for s in (-1, 1):
            p = [vec(s * XS, -2, 0), vec(s * XS, -1.6, 0), vec(s * XS, 2, 3.6), vec(s * XS, 2, 4)]
            m.face(p[::s], "oak_dark", (0, 1, 1))
            for y, h in ((.15, 1.8), (1.86, 3.5)):
                m.box((.17, .17, h), (s * 1.76, y, h / 2), "oak", along="z", skip="zZ" + ("Yy" if y < 1 else ""))
        return
    f = m.near(1)
    for i in range(20):
        y, z = -2 + .2 * i, .2 * (i + 1) - (.02 if i == 0 else 0)
        ends = [-2, (m.rand()[0] - .5) * 2.4, 2] if f else [-2, 2]
        for a, b in zip(ends, ends[1:]):        # a tread of two boards, their edge worn unevenly
            back = .232 if i < 19 else .218      # the last one reaches under the edge of the upper floor
            out = .022 + .016 * m.rand()[1] if i else 0
            m.box((b - a, back + out, .062), ((a + b) / 2, y + (back - out) / 2, z - .031 - (.004 * m.rand()[2] if f and i < 19 else 0)),
                  "oak", along="x", bevel=.012 if i < 19 else 0, tint=shade(m), vary=.1, skip="Y" if i < 19 else "")
        if i:
            c = .62 + .2 * m.rand()[0]
            for yy, d, foot in ((y + .006, 1, .21), (y + .0325, -1, .275)):   # behind, it hides the end of the tread
                p = [vec(-XS + .002, yy, z - foot), vec(XS - .002, yy, z - foot), vec(XS - .002, yy, z - .055), vec(-XS + .002, yy, z - .055)]
                m.face(p[::d], "oak_dark", (1, 0, 0), (c, c * .95, c * .9), shift=(m.rand()[1], m.rand()[2]))
        for s in (-1, 1) if f else ():
            flush(m, (s * 1.81, y + .1, z + .002))
        for s in (-1, 1) if i else ():         # the notched top of the side boards
            for x, d in ((XS, 1), (XS - .1, -1)):
                p = [vec(s * x, y, .2 * i), vec(s * x, y + .2, .2 * i + .2), vec(s * x, y, .2 * i + .2)]
                if f or d > 0:
                    m.face(p[::s * d], "oak_dark", (0, 1, 1), (.9, .85, .78))
    slope = [(-1.97, 0), (-1.58, 0), (1.94, 3.52), (1.94, 3.94), (-1.97, .03)]
    with m.at((0, 0, 0), deg=90):               # now x = north and -y = east
        for s in (-1, 1):
            a, b = sorted((s * XS, s * (XS - .1)))
            prism(m, slope, a, b, "oak_dark", (1, 0, 1), (.9, .85, .78), 0, True, skip=(0, 3, 4))
    m.beam((0, -1.75, .10), (0, 1.86, 3.71), .16, .22, "oak_dark", bevel=0, skip="xXZ", tint=(.8, .75, .7))
    for s in (-1, 1):
        x = s * 1.77
        for y, h in ((.15, 1.88), (1.86, 3.60)):
            m.box((.155, .155, h), (x, y, h / 2), "oak", along="z", bevel=.014, skip="zZ", tint=(.88, .83, .77))
            m.band((.155, .155), (x, y, .3), .06, "z")
        with m.at((s * 1.77, 0, 0), deg=90 * s):         # arch in the side, -y = outwards
            with m.at((s * 1.005, 0, 0)):
                bow(m, 1.295, 1.2, .13, -.062, .058, 6 if f else 4, "oak", (.95, .88, .8), .012, f)
                gear(m, 0, -.062, 2.34, .1)
                for t in (-1, 1):       # corbels under its feet
                    m.box((.15, .135, .11), (t * .70, 0, 1.15), "oak_dark", along="x", bevel=.012 if f else 0, taper=1.1, skip="X" if t > 0 else "x")
            for y in (.15, 1.86):
                peg(m, s * y, -.0775, 1.1)
                peg(m, s * y, -.0775, 1.45 if y < 1 else 3.2)
    # great arch under the high end
    with m.at((0, 1.86, 0), deg=180):
        bow(m, 3.09, .5, .15, -.064, .064, 8 if f else 6, "oak", (.9, .84, .76), .014, True)
        for s in (-1, 1):
            m.box((.17, .15, .12), (s * 1.625, 0, .45), "oak_dark", along="x", bevel=.012 if f else 0)
        gear(m, 0, -.064, 3.19, .115)


# --- palisade ------------------------------------------------------------------------------------
def palisade(m):
    if m.lod == 3:
        m.box((4, .34, 3.7), (0, 0, 1.85), "oak_dark", along="z", skip="z", taper=TRUE)
        return
    if m.lod == 2:
        for i in range(8):
            x, h, c = -1.75 + .5 * i, 3.45 + .2 * m.rand()[0], shade(m, .1)
            for d, y in ((1, -.18), (-1, .18)):
                p = [vec(x - .25, y, 0), vec(x + .25, y, 0), vec(x + .25, y, h), vec(x, y * .1, h + .35), vec(x - .25, y, h)]
                m.face(p[::d], "oak_dark", (0, 0, 1), c)
        for z in (1.0, 2.7):
            m.box((4, .1, .2), (0, .24, z), "oak", along="x", skip="xXzyZ")
        return
    f, n = m.near(1), 10
    r = np.array([.19 + .045 * m.rand()[0] for _ in range(n)])
    r *= (4.012 + .035 * (n - 1)) / (2 * r.sum())       # neighbours cut into each other: no gaps
    x = -2.006 + .035
    for i in range(n):
        x += r[i] - .035
        q, c = m.rand(), shade(m, .08)
        y = (q[2] - .5) * .05
        h, tip = 3.72 + .28 * q[3], .42 + .14 * q[4]
        point = vec(x + (q[8] - .5) * .1, y + (q[9] - .5) * .1, h)
        log(m, x, y, r[i], r[i] * (1 if i in (0, n - 1) else .94), h - tip, point, 12 if f else 6, c)
        for t in range(2 if f else 0):                  # stubs of branches
            w = m.rand()
            a, z = -math.pi / 2 + (w[0] - .5) * 1.6 + math.pi * t, .95 + w[1] * 1.4
            d, o = vec(math.cos(a), math.sin(a), .5), vec(x, y, z)
            if abs(o[1] + d[1] * (r[i] + .035)) < .29 and w[2] > .35:
                m.tube(o + d * (r[i] - .03), o + d * (r[i] + .025), .045, .032, 5, "oak_dark", caps="far", tint=c)
        for z in (.72, 2.62) if f else ():              # iron hoops, one strap from log to log
            m.tube((x, y, z - .05), (x, y, z + .05), r[i] + .009, sides=12, strip="iron", caps=False, around=True)
            if i % 2 == 0:
                m.bolt((x, y - r[i] - .012, z), (0, -1, 0), .03)
        x += r[i]
    if f:
        gear(m, 0, -.262, 2.62, .15)
        m.box((.14, .06, .14), (0, -.232, 2.62), "iron", along="x", bevel=0, skip="Y")
    else:
        for z in (.72, 2.62):
            m.box((4, .02, .1), (0, -.215, z), "iron", along="x", skip="xXYzZ")
    for z in (1.02, 2.9):
        through(m, -2, 2, .12, .2, .238, z, "oak", .016, "y", tint=(.88, .83, .77))
        for i in range(5 if f else 0):
            m.tube((-1.7 + .85 * i, .29, z), (-1.7 + .85 * i, .314, z), .032, .026, 5, "oak_dark", caps="far", tint=(.75, .68, .6))
    m.beam((-1.8, .235, 1.1), (1.8, .235, 2.82), .09, .17, "oak", bevel=.012, skip="xXy", tint=(.78, .73, .67))


def log(m, x, y, r0, r1, top, tip, n, tint):
    """Upright log with an uneven edge where the axe began, and a point of pale, flat cuts."""
    q = m.rand() + m.rand()
    out = [vec(math.cos(2 * math.pi * i / n), math.sin(2 * math.pi * i / n), 0) for i in range(n)]
    low = [vec(x, y, 0) + d * r0 for d in out]
    high = [vec(x, y, top + ((q[i] - .5) * .13 if m.near(1) else 0)) + d * r1 for i, d in enumerate(out)]
    for i in range(n):
        j = (i + 1) % n
        m.face([low[i], low[j], high[j], high[i]], "oak_dark", (0, 0, 1), tint, normals=[out[i], out[j], out[j], out[i]],
               shift=(q[20], (q[21] + i * .37) % 1))
        c = np.asarray(tint) * (1.02 + .28 * q[i + 12])
        m.face([high[i], high[j], tip], "oak", (0, 0, 1), np.clip(c, 0, 1), shift=(q[22] + i * .13, q[23]))


def foundation_timber(m):
    """A deck of planks on four heavy beams and corner posts, one metre high."""
    if m.lod == 3:
        m.box((4, 4, 1), (0, 0, .5), "planks", along="x", skip="z")
        return
    for i in range(5 if m.lod < 2 else 1):
        w = .8 if m.lod < 2 else 4
        m.box((4, w, .14), (0, -2 + w * (i + .5), .93), "planks", along="x", vary=.2, skip="z")
    for s in (-1, 1):
        for z in (.14, .72):
            m.box((3.6, .2, .28), (0, s * 1.88, z), "oak", along="x", tint=shade(m, .1))
            m.box((.2, 3.6, .28), (s * 1.88, 0, z), "oak", along="y", tint=shade(m, .1))
        for t in (-1, 1):
            m.box((.32, .32, .86), (s * 1.84, t * 1.84, .43), "oak_dark", along="z", skip="zZ")
        m.box((3.5, .06, .9), (0, s * 1.72, .45), "oak_dark", along="x", skip="zZ", tint=(.6, .55, .5))
        m.box((.06, 3.5, .9), (s * 1.72, 0, .45), "oak_dark", along="y", skip="zZ", tint=(.6, .55, .5))


def foundation_stone(m):
    """Two courses of cut stone under a course of flags, one metre high."""
    if m.lod == 3:
        m.box((4, 4, 1), (0, 0, .5), "stone", skip="z")
        return
    n = 4 if m.lod < 2 else 2
    w = 4 / n
    for i in range(n):
        for j in range(n):
            m.box((w - .012, w - .012, .2), (-2 + w * (i + .5), -2 + w * (j + .5), .9), "stone", tint=shade(m, .05), skip="z")
    for z, turn in ((.2, 0), (.6, 1)):
        for k in range(n):
            t = shade(m, .15)
            a = -2 + w * (k + .5)
            # Four sides of one course; the corners belong to the north and south, then to east and west.
            for s in (-1, 1):
                if turn:
                    m.box((w - .012, .34, .388), (a, s * 1.83, z), "stone", tint=t, skip="z")
                    m.box((.34, (w if 0 < k < n - 1 else w - .34) - .012, .388), (s * 1.83, a + (.17 if k == 0 else -.17 if k == n - 1 else 0), z), "stone", tint=t, skip="z")
                else:
                    m.box((.34, w - .012, .388), (s * 1.83, a, z), "stone", tint=t, skip="z")
                    m.box(((w if 0 < k < n - 1 else w - .34) - .012, .34, .388), (a + (.17 if k == 0 else -.17 if k == n - 1 else 0), s * 1.83, z), "stone", tint=t, skip="z")


def low_steps(strip):
    """Four steps of 25 cm up to a foundation, rising to the north."""
    def make(m):
        if m.lod == 3:
            for y, h in ((-1, .5), (1, 1)):
                m.box((4, 2, h), (0, y, h / 2), strip, along="x", skip="z")
            return
        for i in range(4):
            y, h = -2 + i + .5, .25 * (i + 1)
            m.box((4, 1, .08), (0, y, h - .04), strip, along="x", skip="z", tint=shade(m, .05))
            m.box((3.9, .9, h - .08), (0, y + .04, (h - .08) / 2), strip, along="x", skip="zZ", tint=(.7, .68, .64))
    return make


MODELS = {
    "plank_floor": (floor, "plank_floor"),
    "timber_foundation": (foundation_timber, "timber_foundation"),
    "stone_foundation": (foundation_stone, "stone_foundation"),
    "timber_foundation_stairs": (low_steps("planks"), "timber_foundation_stairs"),
    "stone_foundation_stairs": (low_steps("stone"), "stone_foundation_stairs"),
    "timber_stairs": (stairs, "timber_stairs"),
    "timber_wall": (wall, "timber_wall"),
    "timber_door": (door, "timber_door"),
    "timber_post": (post, "timber_post"),
    "palisade": (palisade, "palisade"),
}

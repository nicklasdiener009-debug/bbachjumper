"""Walls, doors and gables a player builds houses from. Metres, x east, y north (the depth of a wall), z up.
Both sides of a wall are dressed alike. A piece is 4 m wide and its sides meet the next one flush.

Building blocks, for other walls (the belt walls of pieces.py among them):

    prism(surface, outline_xz, side, back, front, chamfer)   one board, beam or stone on the side -1 or 1
    both(surface, outline, front, chamfer, back=0)           the same on both sides
    timber_frame(rails=..., posts=...)                       sill, top plate and the two end posts
    boards(x0, x1, z0, z1, ...)                              planks with gaps, both sides, over a dark core
    pegs(points, front)                                      oak peg heads on both sides
    stone_frame(...), ashlar(...), quoins(), plinth(), cornice(), brick(x0, x1, z0, z1), arch_of_stones(...)

prism and all that rest on it are only noted down; call _make() once at the end of a piece.
"""
import math

import kit
from kit import Matrix, V, pointed
from mathutils.geometry import delaunay_2d_cdt

pi = math.pi

# Depths, as distances from the middle of the wall. Nothing reaches further than half the size in content.
FRAME, BRACE, RAIL, BOARD, CORE = .092, .089, .084, .060, .036      # CORE: where the backs of things set on boards lie
STONE, ARCH, BRICK = .100, .086, .060


# ------------------------------------------------------------------------------------------------ building blocks

def _ccw(line):
    """The outline without doubled points, counterclockwise in x, z."""
    out = [p for i, p in enumerate(line) if math.dist(p, line[i - 1]) > 1e-4]
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(out, out[1:] + out[:1]))
    return out if area > 0 else out[::-1]


def _inset(line, by):
    """A counterclockwise outline moved inwards."""
    out, n = [], len(line)
    for i in range(n):
        a, p, b = V(line[i - 1]), V(line[i]), V(line[(i + 1) % n])
        d0, d1 = (p - a).normalized(), (b - p).normalized()
        n0, n1 = V((-d0.y, d0.x)), V((-d1.y, d1.x))
        k = max(.35, 1 + n0.dot(n1))
        out.append(tuple(p + (n0 + n1) * (by / k)))
    return out


_todo = []      # the flat things of the piece being built, made at its end, see _make


def prism(surface, outline, side, back, front, c=.008, grain=None, sides=True, foot=None):
    """A flat thing with this outline in x, z on the side `side` of the wall, from the depth `back` to `front`, its
    front edges chamfered by c. No face at the back, and no front face where something nearer covers it.
    foot: only the chamfer, down to this depth, for things that close up to their neighbours there."""
    line = _ccw(outline)
    c = min(c, (front - back) * .8) if sides else 0
    if grain is None:
        xs, zs = [p[0] for p in line], [p[1] for p in line]
        grain = 0 if max(xs) - min(xs) > max(zs) - min(zs) else 2
    _todo.append(dict(surface=surface, line=line, side=side, back=back, front=front, c=c, grain=grain, sides=sides, foot=foot,
                      place=kit._state["place"].copy(), node=kit._state["node"]))


def _inside(p, ring):
    x, z, odd = p[0], p[1], False
    for (ax, az), (bx, bz) in zip(ring, ring[1:] + ring[:1]):
        if (az > z) != (bz > z) and x < ax + (bx - ax) * (z - az) / (bz - az):
            odd = not odd
    return odd


def _open_points(line, covers):
    """Points in the open, a grid and a row just outside every cover: with them no triangle has all its corners
    against a cover, which would leave it out of the game files."""
    lo = [min(p[i] for p in line) for i in (0, 1)]
    hi = [max(p[i] for p in line) for i in (0, 1)]
    found = [(lo[0] + .09 * i + .043, lo[1] + .09 * k + .041)
             for i in range(int((hi[0] - lo[0]) / .09)) for k in range(int((hi[1] - lo[1]) / .09))]
    for ring in covers:
        for a, b in zip(ring, ring[1:] + ring[:1]):
            long = math.dist(a, b)
            n = max(1, int(long / .065))
            out = ((b[1] - a[1]) / long * .022, (a[0] - b[0]) / long * .022)
            found += [(a[0] + (b[0] - a[0]) * (i + .5) / n + out[0], a[1] + (b[1] - a[1]) * (i + .5) / n + out[1]) for i in range(n)]
    edges = [(V(a), V(b)) for ring in (line, *covers) for a, b in zip(ring, ring[1:] + ring[:1])]

    def clear(p):       # a point all but on an edge makes slivers, which the thinning tears open
        return all((p - a - (b - a) * max(0.0, min(1.0, (p - a).dot(b - a) / max((b - a).length_squared, 1e-9)))).length > .009
                   for a, b in edges)
    kept = []
    for p in found:
        if _inside(p, line) and not any(_inside(p, ring) for ring in covers) and clear(V(p)) and all(math.dist(p, q) > .012 for q in kept):
            kept.append(p)
    return kept


def _open_part(line, covers):
    """Triangles of what of the outline no cover lies over. Game files leave out faces that lie shut, corner by
    corner, so a face that is only partly covered must be cut where the cover ends."""
    points, loops = [], []
    for ring in (line, *covers):
        loops.append(list(range(len(points), len(points) + len(ring))))
        points += [V((x, z)) for x, z in ring]
    if covers:
        points += [V(p) for p in _open_points(line, covers)]
    out = delaunay_2d_cdt(points, [], loops, 0, 1e-5)
    found, faces = [(p.x, p.y) for p in out[0]], []
    for f in out[2]:        # by its middle: the triangulation's own record goes wrong where covers share edges
        middle = [sum(found[i][k] for i in f) / 3 for k in (0, 1)]
        if _inside(middle, line) and not any(_inside(middle, ring) for ring in covers):
            faces.append(f)
    return found, faces


def _make():
    for t in _todo:
        line, side, n = t["line"], t["side"], len(t["line"])
        inner = _inset(line, t["c"]) if t["c"] > 0 else line
        lo = [min(p[i] for p in inner) for i in (0, 1)]
        hi = [max(p[i] for p in inner) for i in (0, 1)]
        covers = [_inset(o["line"], .008) for o in _todo if o["surface"] != "iron_forged" and o["side"] == side and o["node"] == t["node"] and o["front"] > t["front"] + .0015
                  and o["back"] < t["front"] - .0015 and all(min(p[i] for p in o["line"]) < hi[i] and max(p[i] for p in o["line"]) > lo[i] for i in (0, 1))]
        cap, tris = _open_part(inner, covers)
        points = [(x, side * t["front"], z) for x, z in cap]
        faces = [tuple(f) for f in tris]
        if t["sides"]:
            rings = [[(x, side * t["back"], z) for x, z in line], [(x, side * (t["front"] - t["c"]), z) for x, z in line]]
            if t["foot"] is not None:
                rings = [[(x, side * t["foot"], z) for x, z in line]]
            if t["c"] > 0:
                rings.append([(x, side * t["front"], z) for x, z in inner])
            base = len(points)
            points += [p for ring in rings for p in ring]
            for r in range(len(rings) - 1):
                faces += [(base + r * n + i, base + r * n + (i + 1) % n, base + (r + 1) * n + (i + 1) % n, base + (r + 1) * n + i)
                          for i in range(n)]
        if not faces:
            continue
        if side > 0:        # counterclockwise looks to -y
            faces = [f[::-1] for f in faces]
        kit._state["place"], kit._state["node"] = t["place"], t["node"]
        kit.finish(kit.raw(points, faces), t["surface"], None, 0, grain=t["grain"])
    kit._state["place"], kit._state["node"] = Matrix(), ""


def both(surface, outline, front, c=.008, back=0.0, grain=None):
    for side in (-1, 1):
        prism(surface, outline, side, back, front, c, grain)


def rect(x0, x1, z0, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


def clip(line, a, b, c):
    """What of an outline has a x + b z <= c."""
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


def quad(surface, outline, side, depth, grain=2):
    """One face without thickness: a filling."""
    prism(surface, outline, side, 0.0, depth, 0, grain, sides=False)


def boards(x0, x1, z0, z1, wide=.27, flat=False, under=(), surface="oak", front=BOARD):
    """Planks side by side (or one above the other), on both sides. Their chamfers meet in a V for the joint, so no
    light comes through. under: half planes (a, b, c) that cut them, see clip."""
    d = kit.dice()
    low, high = (z0, z1) if flat else (x0, x1)
    n = max(1, round((high - low) / wide))
    step = (high - low) / n
    for side in (-1, 1):
        for i in range(n):
            a, b = low + i * step, low + (i + 1) * step
            line = rect(x0, x1, a, b) if flat else rect(a, b, z0, z1)
            for plane in under:
                line = clip(line, *plane)
            if len(line) > 2:
                xs, zs = [p[0] for p in line], [p[1] for p in line]
                if max(xs) - min(xs) > .03 and max(zs) - min(zs) > .03:
                    prism(surface, line, side, .022, front + d.uniform(-.004, .002), .012, 0 if flat else 2, foot=front - .016)


def pegs(points, front=FRAME, radius=.024):
    """Heads of the oak pegs that lock the joints, on both sides."""
    for x, z in points:
        for side in (-1, 1):
            kit._repeat(("wallpeg", radius), lambda: kit.lathe("oak", [(radius, 0), (radius * .8, .006), (0, .008)], sides=6),
                        kit.at((x, side * (front - .001), z), kit.towards((0, side, 0), kit.dice().random())))


def nails(points, front, size=.022):
    for x, z in points:
        for side in (-1, 1):
            h = size / 2
            kit._repeat(("wallnail", size), lambda: kit.finish(kit.raw([(-h, -h, 0), (h, -h, 0), (h, h, 0), (-h, h, 0), (0, 0, h * .7)],
                                                                       [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)]), "iron_forged", None, 0),
                        kit.at((x, side * front, z), kit.towards((0, side, 0), .785)))


def cog(surface, x, z, radius, teeth, front, back=0.0, c=.006, hub=True):
    """A gear of wood, stone or iron set on a wall, both sides."""
    line = []
    for i in range(teeth):
        for f, r in ((-.32, .8), (-.2, 1.0), (.2, 1.0), (.32, .8)):
            a = 2 * pi * (i + f) / teeth
            line.append((x + r * radius * math.cos(a), z + r * radius * math.sin(a)))
    both(surface, line, front - .006, c, back)
    if hub:
        both(surface, [(x + .34 * radius * math.cos(2 * pi * i / 8), z + .34 * radius * math.sin(2 * pi * i / 8)) for i in range(8)],
             front, c, front - .008)


def curve(wide, spring, sharp, band, steps=10, foot=None):
    """The two sides of a pointed arch as outlines of width `band`, `wide` its outer width, on legs down to `foot`."""
    outer = pointed(wide, spring, steps, sharp)[:steps + 1]
    r = wide * sharp
    cx = r - wide / 2
    inner = []
    for i in range(steps + 1):
        a = math.acos(min(1.0, cx / (r - band))) * i / steps
        inner.append((cx - (r - band) * math.cos(a), spring + (r - band) * math.sin(a)))
    inner[-1] = (0, inner[-1][1])
    if foot is not None:
        outer = [(-wide / 2, foot)] + outer
        inner = [(-wide / 2 + band, foot)] + inner
    left = outer + inner[::-1]
    return left, [(-x, z) for x, z in left]


def shifted(line, dx=0.0, dz=0.0):
    return [(x + dx, z + dz) for x, z in line]


# ------------------------------------------------------------------------------------------------ timber

def timber_frame(sill=True):
    """End posts, sill and top plate. Posts of two neighbours make one stout post."""
    for s in (-1, 1):
        a, b = sorted((s * 2.0, s * 1.86))
        both("oak_dark", rect(a, b, 0, 4.0), FRAME, .014)
    both("oak_dark", rect(-1.86, 1.86, 3.80, 4.0), FRAME - .002, .016)
    if sill:
        both("oak_dark", rect(-1.86, 1.86, 0, .22), FRAME - .002, .022)


def _corner_irons():
    """A forged angle where the plate meets a post."""
    for s in (-1, 1):
        line = [(s * 1.97, 3.93), (s * 1.62, 3.93), (s * 1.62, 3.87), (s * 1.91, 3.87), (s * 1.91, 3.58), (s * 1.97, 3.58)]
        both("iron_forged", line, FRAME + .004, .002, FRAME - .006)
        nails([(s * 1.66, 3.90), (s * 1.94, 3.90), (s * 1.94, 3.63)], FRAME - .001)


def _great_arch():
    for side in curve(3.72, 1.02, .8, .15, 10, foot=.22):
        both("oak_dark", side, BRACE, .016, grain=2)
    pegs([(s * 1.785, z) for s in (-1, 1) for z in (.34, 1.09)], BRACE)


def _timber_wall(second):
    timber_frame()
    for s in (-1, 1):
        a, b = sorted((0, s * 1.86))
        both("oak_dark", rect(a, b, 1.02, 1.16), RAIL, .014)
    if second:
        boards(-1.86, 1.86, .22, 1.02, .2, flat=True)
        for s in (-1, 1):       # knees in the lower field
            for x in (-.93, .93):
                both("oak_dark", [(x + s * .06, .22), (x + s * .20, .22), (x + s * .80, 1.02), (x + s * .66, 1.02)], RAIL - .008, .012, grain=2)
    else:
        boards(-1.86, 1.86, .22, 1.02, .31)
        for x in (-.62, .62):
            both("oak_dark", rect(x - .055, x + .055, .22, 1.02), RAIL - .004, .012)
    boards(-1.86, 1.86, 1.16, 3.80, .265)
    _great_arch()
    _corner_irons()
    if second:      # a wheel under the point of the arch, on a king post
        both("oak_dark", rect(-.05, .05, 1.16, 2.74), RAIL - .006, .012)
        cog("oak_dark", 0, 3.02, .34, 12, BRACE, CORE)
        nails([(0, 3.02)], BRACE - .006, .05)
    else:
        cog("iron_forged", 0, 3.52, .13, 8, FRAME + .006, CORE, .004)
    pegs([(s * 1.93, z) for s in (-1, 1) for z in (.11, 1.09, 3.90)] + [(x, z) for x in (-1.72, -.09, .09, 1.72) for z in (3.90, .11)])


def timber_wall():
    _timber_wall(False)


def timber_wall_2():
    _timber_wall(True)


def _leaf(stone):
    """The door itself, hinged on the west: a node of its own that the game turns a quarter to the north."""
    d = kit.dice()
    with kit.moving("leaf", (-.57, 0, 0), motion="open", axis="z", amplitude=90.0):
        with kit.placed((.57, 0, 0)):
            n, c = 5, .594
            for i in range(n):
                a, b = -c + 2 * c * i / n, -c + 2 * c * (i + 1) / n
                for side in (-1, 1):
                    prism("oak", rect(a, b, .012, 2.494), side, 0, .030 + d.uniform(-.002, .001), .010, 2)
            heights = (.36, 1.30, 2.14) if stone else (.40, 2.08)
            for z in heights:       # strap hinges that end in a point, nailed
                line = [(-c, z - .045), (.18, z - .028), (.27, z - .065), (.45, z), (.27, z + .065), (.18, z + .028), (-c, z + .045)]
                both("iron_forged", line, .039, .003, .024)
                nails([(x, z) for x in (-.46, -.20, .06, .31)], .038)
                kit.rod("iron_forged", (-.57, 0, z - .07), (-.57, 0, z + .07), .030, 8, edge=0)
            if not stone:
                for z in (.16, 2.34):
                    nails([(x, z) for x in (-.47, 0, .47)], .030)
            z = 1.16
            both("iron_forged", [(.41, z - .06), (.49, z - .06), (.51, z + .04), (.45, z + .13), (.39, z + .04)], .040, .003, .024)
            ring = [(.45 + .072 * math.cos(2 * pi * i / 8), z - .045 + .072 * math.sin(2 * pi * i / 8)) for i in range(9)]
            for side in (-1, 1):
                kit.sweep("iron_forged", [(x, side * .043, zz) for x, zz in ring[:-1]], [(-.007, -.007), (.007, -.007), (.007, .007), (-.007, .007)], closed=True)
    for z in ((.36, 1.30, 2.14) if stone else (.40, 2.08)):     # the pins it turns on stay with the frame
        kit.rod("iron_forged", (-.57, 0, z - .11), (-.57, 0, z - .072), .026, 8, edge=0)
        kit.box("iron_forged", (.07, .05, .03), (-.605, 0, z - .095), edge=0)


def timber_belt_wall():
    """A wall a belt passes through: the way is 1.2 m wide from 0.6 to 2.2 m, lined with stout oak and iron corners,
    under the same rail and great pointed arch as its neighbours."""
    timber_frame()
    for s in (-1, 1):
        x0, x1 = sorted((s * .60, s * .76))          # the posts of the way
        both("oak_dark", rect(x0, x1, .22, 2.40), .14, .022)
        a, b = sorted((s * .76, s * 1.86))
        both("oak_dark", rect(a, b, 1.02, 1.16), RAIL, .014)
        boards(a, b, .22, 1.02, .275)
        boards(a, b, 1.16, 3.80, .275)
        both("oak_dark", [(s * 1.86, 1.72), (s * 1.86, 1.92), (s * .76, 2.90), (s * .76, 2.70)], RAIL - .008, .012, grain=2)
    both("oak_dark", rect(-.60, .60, .46, .60), .14, .018)          # the sill
    both("oak_dark", rect(-.84, .84, 2.20, 2.40), .15, .026)        # the lintel
    boards(-.60, .60, .22, .46, .2, flat=True)
    boards(-.76, .76, 2.40, 3.80, .253)
    for side in curve(1.46, 2.40, .8, .11, 8):
        both("oak_dark", side, BRACE, .014, grain=2)
    cog("iron_forged", 0, 2.86, .22, 10, FRAME + .006, CORE, .004)
    for s in (-1, 1):            # iron angles keep the way from being knocked about
        for z, up in ((.60, 1), (2.20, -1)):
            line = [(s * .60, z), (s * .72, z), (s * .72, z - up * .03), (s * .63, z - up * .03)]
            x0, x1 = sorted((s * .60, s * .66))
            both("iron_forged", rect(x0, x1, min(z, z + up * .24), max(z, z + up * .24)), .147, .003, .13)
            nails([(s * .63, z + up * .05), (s * .63, z + up * .19)], .147)
    _corner_irons()
    pegs([(s * .68, z) for s in (-1, 1) for z in (.31, 1.09, 2.30)] + [(s * 1.93, z) for s in (-1, 1) for z in (.11, 1.09, 3.90)])


def timber_door():
    timber_frame(sill=False)
    for s in (-1, 1):
        a, b = sorted((s * .80, s * 1.86))
        both("oak_dark", rect(a, b, 0, .22), FRAME - .002, .022)
        both("oak_dark", rect(a, b, 1.02, 1.16), RAIL, .014)
        boards(a, b, .22, 1.02, .53)
        boards(a, b, 1.16, 3.80, .36)
        x0, x1 = sorted((s * .60, s * .80))         # jambs, chamfered towards the way
        both("oak_dark", rect(x0, x1, 0, 2.50), .17, .030)
        both("oak_dark", rect(x0 - .012, x1 + .012, 0, .16), .19, .018)
        pegs([(s * .70, 2.61), (s * .70, .30)], .19)
        # A curved knee carries the end of the hood.
        knee = [(s * .80, 2.02), (s * .84, 2.34), (s * .92, 2.52), (s * 1.03, 2.66), (s * 1.03, 2.72), (s * .80, 2.72)]
        both("oak_dark", knee, .24, .014, .12, grain=2)
    boards(-.80, .80, 2.72, 3.80, .32)
    both("oak_dark", rect(-1.06, 1.06, 2.50, 2.72), .19, .026)
    for s in (-1, 1):       # the little pointed roof over the door
        roof = [(s * 1.14, 2.70), (s * 1.14, 2.80), (0, 3.46), (0, 3.35)]
        both("oak_dark", roof, .295, .018, .06, grain=0)
        for i in range(3):      # its boards, overlapping
            a, b = i / 3, (i + .95) / 3
            at = lambda t: (s * 1.17 * (1 - t), 2.805 + .675 * t)
            (x0, z0), (x1, z1) = at(a), at(b)
            both("oak", [(x0, z0 - .005), (x1, z1 - .005), (x1, z1 + .03), (x0, z0 + .042)], .30, .008, .06, grain=0)
    both("oak_dark", rect(-.045, .045, 3.26, 3.52), .30, .012, .06)
    cog("oak", 0, 2.99, .16, 8, .14, CORE)
    _great_arch()
    _corner_irons()
    pegs([(s * 1.93, z) for s in (-1, 1) for z in (.11, 1.09, 3.90)] + [(x, 3.90) for x in (-.09, .09)])
    _leaf(False)


# ------------------------------------------------------------------------------------------------ stone

def brick(x0, x1, z0, z1, depth=BRICK, under=()):
    """The filling of brickwork, both sides."""
    line = rect(x0, x1, z0, z1)
    for plane in under:
        line = clip(line, *plane)
    for side in (-1, 1):
        if len(line) > 2:
            quad("brick_laid", line, side, depth)


def ashlar(x0, x1, z0, z1, front, c=.018, back=0.0):
    """A dressed stone on both sides. The chamfers of neighbours meet in a V for the joint."""
    d = kit.dice()
    for side in (-1, 1):
        prism("stone_cut", rect(x0, x1, z0, z1), side, back, front - d.uniform(0, .003), c)


def run_of_stones(cuts, z0, z1, front, c=.018, back=0.0):
    """A course with joints at these places."""
    for a, b in zip(cuts, cuts[1:]):
        ashlar(a, b, z0, z1, front, c, back=back)


def quoins(z0, z1, n, front=.090, long=.30, short=.20, c=.018):
    """The dressed stones at both ends, long and short by turns: two neighbours make a pilaster."""
    h = (z1 - z0) / n
    for i in range(n):
        w = long if i % 2 == 0 else short
        for s in (-1, 1):
            a, b = sorted((s * 2.0, s * (2.0 - w)))
            ashlar(a, b, z0 + i * h, z0 + (i + 1) * h, front, c)


def plinth(cuts=(-2.0, -1.22, -.38, .45, 1.25, 2.0), high=.42):
    run_of_stones(cuts, 0, high, STONE, .034)


def cornice():
    run_of_stones((-2.0, -.95, .05, 1.08, 2.0), 3.74, 3.84, .082, .022)
    run_of_stones((-2.0, -1.45, -.45, .55, 1.50, 2.0), 3.84, 4.0, STONE, .030)


def arch_of_stones(x, wide, spring, sharp, band, foot, front=ARCH, stones=6, legs=3, c=.014, back=BRICK - .01, impost=True):
    """A pointed arch of single stones on legs, standing proud of a wall. wide: the outer width."""
    r = wide * sharp
    cx = r - wide / 2
    out_a, in_a = math.acos(cx / r), math.acos(min(1.0, cx / (r - band)))
    d = kit.dice()

    def at(radius, a, s):
        px = cx - radius * math.cos(a)
        return (x + s * min(px, 0), spring + radius * math.sin(a))
    for s in (1, -1):
        for i in range(stones):
            t0, t1 = i / stones, (i + 1) / stones
            line = [at(r, out_a * t0, s), at(r, out_a * t1, s), at(r - band, in_a * t1, s), at(r - band, in_a * t0, s)]
            if i == stones - 1:
                line = [(x, spring + math.sqrt(r * r - cx * cx)), line[0], line[3],
                        (x, spring + math.sqrt((r - band) ** 2 - cx * cx))]
                line = [line[1], line[0], line[3], line[2]]
            for side in (-1, 1):
                prism("stone_cut", line, side, back, front - d.uniform(0, .003), c)
        for j in range(legs):
            z0, z1 = foot + (spring - foot) * j / legs, foot + (spring - foot) * (j + 1) / legs
            a, b = sorted((x + s * -wide / 2, x + s * (-wide / 2 + band)))
            for side in (-1, 1):
                prism("stone_cut", rect(a, b, z0, z1), side, back, front - d.uniform(0, .003), c)
        if impost:
            a, b = sorted((x + s * (-wide / 2 - .045), x + s * (-wide / 2 + band + .045)))
            both("stone_cut", rect(a, b, spring - .065, spring + .045), front + .008, .016, back)


def anchor(x, z, size=.17, front=BRICK):
    """A forged wall anchor: a cross with split ends."""
    a, w = size, .022
    for line in ([(-w, -a), (w, -a), (w * .7, a), (-w * .7, a)], [(-a * .7, -w * .7), (a * .7, -w * .7), (a * .7, w * .7), (-a * .7, w * .7)]):
        both("iron_forged", shifted(line, x, z), front + (.016 if line[0][0] == -w else .012), .004, front - .002)
    nails([(x, z)], front + .016, .045)


def stone_frame(cuts=(-2.0, -1.22, -.38, .45, 1.25, 2.0)):
    plinth(cuts)
    quoins(.42, 3.74, 8)
    cornice()


def _stone_wall(second):
    stone_frame()
    brick(-1.82, 1.82, .42, 3.74)
    if not second:
        arch_of_stones(0, 3.20, 1.27, .86, .22, .42)
        for x in (-.55, .55):
            anchor(x, 1.55)
        anchor(0, 2.72)
        ashlar(-1.38, 0, .42, .60, .078, .020, back=.05)
        ashlar(0, 1.38, .42, .60, .078, .020, back=.05)
        cog("stone_cut", 0, 3.14, .21, 10, .078, BRICK - .01, .012)
        nails([(0, 3.14)], .077, .045)
    else:       # two narrow lights under one arch, and a wheel between their points
        arch_of_stones(0, 3.20, 1.27, .86, .20, .42, stones=6)
        for x in (-.68, .68):
            arch_of_stones(x, 1.20, 1.62, .9, .13, .62, front=.078, stones=4, legs=2, c=.012, impost=False)
        both("stone_cut", rect(-1.34, 1.34, .46, .62), .084, .022, BRICK - .01)
        cog("stone_cut", 0, 2.93, .30, 8, .082, BRICK - .01, .012)
        nails([(0, 2.93)], .076, .06)


def stone_belt_wall():
    """The workshop wall with its way for a belt: dressed jambs, long and short, a lintel of three stones and a relieving
    arch above with a wheel in it."""
    stone_frame()
    for s in (-1, 1):
        a, b = sorted((s * .60, s * 1.82))
        brick(a, b, .42, 3.74)
        h = (2.20 - .60) / 5
        for i in range(5):
            x0, x1 = sorted((s * .60, s * (.60 + (.34 if i % 2 == 0 else .22))))
            ashlar(x0, x1, .60 + i * h, .60 + (i + 1) * h, STONE)
    brick(-.60, .60, .42, .46)
    brick(-.60, .60, 2.20, 3.74)
    run_of_stones((-.98, 0, .98), .42, .60, .098, .024)
    run_of_stones((-.98, -.30, .30, .98), 2.20, 2.46, .098, .024)
    arch_of_stones(0, 1.62, 2.46, .82, .17, 2.46, stones=5, legs=0, impost=False)
    cog("stone_cut", 0, 2.86, .22, 10, .078, BRICK - .01, .012)
    nails([(0, 2.86)], .076, .045)
    for x in (-1.30, 1.30):
        anchor(x, 1.50)


def stone_wall():
    _stone_wall(False)


def stone_wall_2():
    _stone_wall(True)


def stone_door():
    quoins(.42, 3.74, 8)
    cornice()
    for s in (-1, 1):
        for a, b, cuts in ((.92, 2.0, (.92, 1.45, 2.0)),):
            cuts = tuple(sorted(s * v for v in cuts))
            run_of_stones(cuts, 0, .42, STONE, .034)
        a, b = sorted((s * .84, s * 1.82))
        brick(a, b, .42, 3.74)
        h = 2.50 / 6
        for i in range(6):      # the jambs, long and short by turns, deeper than the wall
            w = .33 if i % 2 == 0 else .25
            a, b = sorted((s * .60, s * (.60 + w)))
            ashlar(a, b, i * h, (i + 1) * h, .23 - .012 * (i % 2), .030)
        anchor(s * 1.22, 1.55, .14)
    brick(-.84, .84, 2.50, 3.74)
    for x0, x1, high in ((-.92, -.54, 2.84), (-.54, -.17, 2.84), (-.17, .17, 2.90), (.17, .54, 2.84), (.54, .92, 2.84)):
        lean = .11
        line = [(x0 * (1 - lean), 2.50), (x1 * (1 - lean), 2.50), (x1, high), (x0, high)]
        both("stone_cut", line, .25 if high < 2.88 else .27, .022)
    for s in (-1, 1):       # the pointed hood with its coping
        both("stone_cut", [(s * 1.10, 2.84), (s * 1.10, 2.93), (0, 3.56), (0, 3.43)], .295, .022, .05, grain=0)
        both("stone_cut", [(s * 1.14, 2.76), (s * 1.14, 2.93), (s * .94, 2.93), (s * .94, 2.76)], .30, .022, .05)
    for side in (-1, 1):
        prism("stone_cut", [(-.98, 2.85), (.98, 2.85), (0, 3.46)], side, BRICK - .01, .14, 0)
    both("stone_cut", rect(-.075, .075, 3.46, 3.66), .30, .03, .05)
    cog("stone_cut", 0, 3.11, .19, 10, .20, .13, .010)
    nails([(0, 3.11)], .199, .045)
    _leaf(True)


# The coping of the mortared wall, seen from its end: (y, z).
COPING = [(-.47, 4.42), (-.50, 4.45), (-.50, 4.56), (-.09, 4.94), (-.05, 5.0), (.05, 5.0), (.09, 4.94), (.50, 4.56), (.50, 4.45), (.47, 4.42)]


def brick_wall():
    """The mortared wall for defence, 1 m thick: a stepped plinth, a deep blind arch of two orders, iron ties,
    corbels and a saddle coping."""
    d = kit.dice()
    for cuts, z0, z1, front, c in (((-2.0, -.7, .65, 2.0), 0, .50, .50, .07),
                                   ((-2.0, -1.35, 0, 1.35, 2.0), .50, .90, .43, .05)):
        for a, b in zip(cuts, cuts[1:]):
            ashlar(a, b, z0, z1, front, c)
    brick(-2.0, 2.0, .90, 4.16, .31)
    for s in (-1, 1):       # end buttresses
        for i in range(4):
            h = 3.20 / 4
            w = .40 if i % 2 == 0 else .28
            a, b = sorted((s * 2.0, s * (2.0 - w)))
            ashlar(a, b, .90 + i * h, .90 + (i + 1) * h, .42, .035)
    arch_of_stones(0, 3.00, 2.08, .80, .24, .90, front=.44, stones=3, legs=2, c=.030, back=.30)
    arch_of_stones(0, 2.52, 2.08, .80, .17, .90, front=.375, stones=4, legs=1, c=.025, back=.30, impost=False)
    for z in (1.55, 2.62):      # iron ties across the niche
        both("iron_forged", rect(-1.06, 1.06, z - .045, z + .045), .333, .006, .30)
        for s in (-1, 1):
            both("iron_forged", [(s * .99, z - .13), (s * .99, z + .13), (s * .87, z)], .340, .006, .30)
        nails([(x, z) for x in (-.45,)], .332, .06)
        nails([(.45, z)], .332, .06)
    cog("stone_cut", 0, 3.45, .30, 8, .370, .30, .015)
    nails([(0, 3.45)], .368, .07)
    run_of_stones((-2.0, -.67, .67, 2.0), 4.10, 4.28, .40, .025)
    for i in range(4):      # corbels under the coping
        x = -1.41 + i * .94
        both("stone_cut", [(x - .085, 4.28), (x + .085, 4.28), (x + .085, 4.42), (x - .085, 4.42)], .465, .035, .36)
    brick(-2.0, 2.0, 4.28, 4.42, .38)
    for s in (-1, 1):
        a, b = sorted((s * 2.0, s * 1.88))
        both("stone_cut", rect(a, b, 4.28, 4.42), .465, .02, .0)
    # The coping: a ridged roof of long stones.
    profile = COPING
    cuts = (-2.0, -.67, .67, 2.0)
    for a, b in zip(cuts, cuts[1:]):
        a, b = a + (0 if a == -2.0 else .006), b - (0 if b == 2.0 else .006)
        n = len(profile)
        points = [(x, y, z) for x in (a, b) for y, z in profile]
        faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))]
        faces += [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
        mesh = kit.raw(points, faces)
        import bmesh
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        kit.finish(mesh, "stone_cut", None, .012, rounds=1, grain=0)


# ------------------------------------------------------------------------------------------------ gables

ROOT2 = math.sqrt(2)


def _planes(half, down):
    """Half planes under the roof line, `down` metres of height below it."""
    return ((-1, 1, 2 - down),) if half else ((-1, 1, 2 - down), (1, 1, 2 - down))


def _timber_gable(half):
    w = .15
    k = w * ROOT2
    under = _planes(half, k * .7)
    boards(-2.0 + k, 1.86 if half else 2.0 - k, .14, 3.9 if half else 1.9, .265, under=under)
    if half:
        both("oak_dark", [(-2, 0), (-2 + k, 0), (2, 4 - k), (2, 4)], FRAME, .014, grain=2)
        both("oak_dark", rect(-2 + k, 1.86, 0, .18), RAIL + .004, .016)
        both("oak_dark", [(1.86, 0), (2, 0), (2, 4 - k), (1.86, 4 - k - .14)], FRAME - .002, .014, grain=2)
        both("oak_dark", [(-.64, 1.14), (1.86, 1.14), (1.86, 1.27), (-.51, 1.27)], RAIL - .004, .012)
        for side in curve(1.54, 1.55, .92, .11, 7, foot=1.27):
            both("oak_dark", shifted(side, .98), RAIL + .004, .012, grain=2)
        both("oak_dark", rect(.14, .28, .18, 2.28 - k), RAIL, .012)
        cog("iron_forged", .98, 2.50, .12, 8, FRAME, CORE, .004)
        pegs([(1.93, z) for z in (.09, 1.20, 3.55)] + [(x, .09) for x in (-1.6, .21, 1.6)] + [(-1.0, .89), (0, 1.89), (1.0, 2.89)])
    else:
        for s in (-1, 1):
            both("oak_dark", [(s * 2, 0), (0, 2), (0, 2 - k), (s * (2 - k), 0)], FRAME, .014, grain=2)
        both("oak_dark", [(-2 + k, 0), (2 - k, 0), (2 - k - .16, .16), (-2 + k + .16, .16)], RAIL + .004, .016, grain=0)
        for side in curve(1.32, .40, 1.0, .11, 8, foot=.16):
            both("oak_dark", side, RAIL + .004, .012, grain=2)
        both("oak_dark", rect(-.065, .065, 1.44, 2 - k + .03), RAIL - .002, .012)
        for s in (-1, 1):
            both("oak_dark", [(s * .98, .16), (s * 1.11, .16), (s * 1.11, .89 - k), (s * .98, 1.02 - k)], RAIL, .012)
        cog("oak", 0, .80, .21, 10, RAIL, CORE)
        nails([(0, .80)], RAIL - .001, .045)
        pegs([(s * x, z) for s in (-1, 1) for x, z in ((1.0, .89), (1.65, .09), (.60, .09))] + [(0, 1.83)])


def _stone_gable(half):
    w = .14
    k = w * ROOT2
    under = _planes(half, k * .5)
    brick(-2.0 + k, 2.0 if half else 2.0 - k, .16, 4.0 if half else 2.0, under=under)

    def coping(a, b, s, n):
        """Stones along the slope, from the eaves a to the top b (both x of the roof line)."""
        for i in range(n):
            x0, x1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
            z = lambda x: x + 2 if half else 2 - abs(x)
            in0, in1 = max(x0 - k, -2.0 + k) if half else x0, x1
            x0g, x1g = x0, x1
            line = [(x0g, z(x0g)), (x1g, z(x1g)), (x1g, z(x1g) - k), (x0g, max(0, z(x0g) - k))]
            if i == 0:
                line = [(x0, 0), (x1g, z(x1g)), (x1g, z(x1g) - k), (x0 + s * k, 0)]
            both("stone_cut", line, STONE - kit.dice().uniform(0, .003), .022, grain=0)
    if half:
        coping(-2.0, 2.0, 1, 6)
        cuts = (-2.0 + k, -.9, .1, 1.05, 2.0)
        for a, b in zip(cuts, cuts[1:]):
            ashlar(a, b, 0, .18, .092, .024)
        for i in range(8):
            hi = 4.0 - k
            z0, z1 = .18 + (hi - .18) * i / 8, .18 + (hi - .18) * (i + 1) / 8
            ashlar(2.0 - (.24 if i % 2 == 0 else .16), 2.0, z0, z1, .090, .016)
        arch_of_stones(.92, 1.50, 1.45, .9, .16, .18, stones=5, legs=2, c=.012, impost=True)
        cog("stone_cut", .92, 2.00, .24, 10, .082, BRICK - .01, .010)
        anchor(-.45, .72, .12)
    else:
        for s in (1, -1):
            coping(-2.0 * s, 0, s, 3)
        cuts = (-2.0 + k, -.72, .08, .86, 2.0 - k)
        for a, b in zip(cuts, cuts[1:]):
            ashlar(a, b, 0, .18, .092, .024)
        arch_of_stones(0, 1.36, .42, .95, .15, .18, stones=5, legs=1, c=.012, impost=True)
        cog("stone_cut", 0, .80, .22, 10, .082, BRICK - .01, .010)
        both("stone_cut", [(-.10, 1.74), (0, 1.62), (.10, 1.74), (0, 1.99)], STONE, .02)
        for s in (-1, 1):
            anchor(s * 1.02, .44, .11)


def timber_gable():
    _timber_gable(False)


def timber_gable_half():
    _timber_gable(True)


def stone_gable():
    _stone_gable(False)


def stone_gable_half():
    _stone_gable(True)


def _slab(d, outline, deep):
    """A closed slab with this outline in x, z, `deep` to both sides, for the far levels."""
    line = _ccw(outline)
    more = dict(reach=.3, deep=1.0)
    d.face(*((x, -deep, z) for x, z in line), **more)
    d.face(*((x, deep, z) for x, z in line[::-1]), **more)
    for a, b in zip(line, line[1:] + line[:1]):
        d.face((a[0], -deep, a[1]), (a[0], deep, a[1]), (b[0], deep, b[1]), (b[0], -deep, b[1]), **more)


def _backing(name):
    """What closes a piece far off, behind everything that shows: [(node, outline, depth to both sides)]."""
    deep = .040 if name.startswith("timber") else .052
    wide = 1.999
    if name.endswith("_door"):
        return [("", rect(-wide, -.601, .001, 3.999), deep), ("", rect(.601, wide, .001, 3.999), deep),
                ("", rect(-.601, .601, 2.501, 3.999), deep), ("leaf", rect(-.58, .58, .016, 2.49), .012)]
    if name.endswith("_gable_half"):
        return [("", [(-1.99, .001), (wide, .001), (wide, 3.99)], deep)]
    if name.endswith("_gable"):
        return [("", [(-1.99, .001), (1.99, .001), (0, 1.99)], deep)]
    if name == "brick_wall":
        ends = [("", rect(min(s * wide, s * 1.75), max(s * wide, s * 1.75), .9, 4.42), .40) for s in (-1, 1)]
        return [("", rect(-wide, wide, .001, .50), .46), ("", rect(-wide, wide, .50, .90), .40),
                ("", rect(-wide, wide, .90, 4.42), .29)] + ends
    return [("", rect(-wide, wide, .001, 3.999), deep)]


def _relief(d, t, sides):
    """One board, beam or stone for a further level: its front, and its edges down to the slab."""
    line, side, y = t["line"], t["side"], t["side"] * t["front"]
    cap, tris = _open_part(line, [])
    faces = [f[::-1] if side > 0 else tuple(f) for f in tris]
    d.add([(x, y, z) for x, z in cap], faces, [[(k, [cap[i] for i in f]) for k, f in enumerate(faces)]], reach=.02, deep=.3)
    if not sides:
        return
    low, run = side * min(t["back"], .03), 0.0
    for a, b in zip(line, line[1:] + line[:1]):
        long = math.dist(a, b)
        points = [(a[0], low, a[1]), (b[0], low, b[1]), (b[0], y, b[1]), (a[0], y, a[1])]
        uv = [(run, 0), (run + long, 0), (run + long, abs(y - low)), (run, abs(y - low))]
        faces = [(0, 1, 2), (0, 2, 3)] if side < 0 else [(2, 1, 0), (3, 2, 0)]
        d.add(points, faces, [[(k, [uv[i] for i in f]) for k, f in enumerate(faces)]], reach=.02, deep=.3)
        run += long


def _far(name):
    """The further levels, drawn here: thinning the parts by themselves may leave a hole where one is left out. A
    closed slab with what stands proud of it in front. pieces.py builds each piece in a process of its own and asks
    for the levels after the build, so this only reaches the piece being built."""
    from parts import auto_far
    made = list(_todo)

    def draw(d):
        for node, outline, deep in _backing(name):
            d.node = node
            _slab(d, outline, deep)
            if d.level < 3:
                for t in made:
                    wide = max(max(p[i] for p in t["line"]) - min(p[i] for p in t["line"]) for i in (0, 1))
                    if t["node"] == node and t["sides"] and t["front"] > deep + .025 and (d.level == 1 or wide > .45):
                        if (node, t["side"], id(t)) not in drawn:
                            drawn.add((node, t["side"], id(t)))
                            _relief(d, t, d.level == 1)
        d.node = ""
        drawn.clear()
        if name == "brick_wall":
            ring = [COPING[i] for i in (0, 2, 3, 6, 7, 9)]
            for (y0, z0), (y1, z1) in zip(ring, ring[1:] + ring[:1]):
                d.face((-1.999, y0, z0), (1.999, y0, z0), (1.999, y1, z1), (-1.999, y1, z1), reach=.05, deep=.3)
            d.face(*((-1.999, y, z) for y, z in ring), reach=.05, deep=.3)
            d.face(*((1.999, y, z) for y, z in ring[::-1]), reach=.05, deep=.3)
    drawn = set()
    auto_far.levels = lambda *masses: {1: (draw, 0, 1, 0), 2: (draw, 0, 1, 0), 3: (draw, 0, 1, 0)}


def _whole(build):
    def make():
        _todo.clear()
        build()
        _make()
        _far(build.__name__)
    return make


FINER = {"brick_wall": 1.6, "stone_wall_2": 1.4}

PIECES = {f.__name__: _whole(f) for f in (timber_wall, timber_wall_2, stone_wall, stone_wall_2, brick_wall, timber_door, stone_door,
                                  timber_gable, timber_gable_half, stone_gable, stone_gable_half,
                                  timber_belt_wall, stone_belt_wall)}

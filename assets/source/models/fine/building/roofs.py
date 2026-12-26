"""The roofs (shingle and tile, slope and ridge) and the timber palisade.

A roof slope rises to the north at 45 degrees from y -2, z 0. Places on it are (x, s, h): s metres up the slope from
the eave, h metres out of it. Courses and rafters are spaced so that they go on in the piece beside and above.
"""
import math
import random
import sys

from kit import V, X90, at, box, finish, pi, raw, turned

R2 = math.sqrt(2)
COURSES = 4.5           # per metre of rise: an even number on a slope of 4 m, so that the joints go on alternating above it


def _keep_size():
    """pieces.fit squeezes and re-centres whatever reaches over its size in content/data. A roof's eave and tiles do,
    by a few centimetres, and would then no longer join the piece beside and above: so it is switched off here."""
    main = sys.modules.get("__main__")
    if main is not None and hasattr(main, "fit"):
        main.fit = lambda name: None


def mesh(surface, points, faces, place=None, edge=0, grain=1, coarse=True):
    """A part of its own from points and faces, seen from the side its corners run round to the left."""
    thing = finish(raw(points, faces), surface, place, edge, rounds=1, grain=grain)
    if not edge:
        thing.data.shade_flat()
    if coarse:          # small and flat: no points in between
        thing["coarse"] = True
    return thing


def slope():
    return at((0, -2, .06), turned(pi / 4))


def prism(surface, x0, x1, section, edge=.008, place=None, coarse=False):
    """A timber along x with this section [(y, z)], counterclockwise seen from the east."""
    n = len(section)
    points = [(x, y, z) for x in (x0, x1) for y, z in section]
    faces = [(i, i + n, (i + 1) % n + n, (i + 1) % n)[::-1] for i in range(n)]
    faces += [tuple(range(n))[::-1], tuple(range(n, 2 * n))]
    return mesh(surface, points, faces, place, edge, grain=1, coarse=coarse)


def slab(surface, outline, low, high, plane, place=None, edge=0, faces_out=(True, False)):
    """A board with this outline [(a, b)], counterclockwise, between low and high of the third direction.
    plane: (a, b, c) -> point. faces_out: whether the low and the high face are drawn."""
    n = len(outline)
    points = [plane(a, b, c) for c in (low, high) for a, b in outline]
    faces = [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    if faces_out[0]:
        faces.append(tuple(range(n))[::-1])
    if faces_out[1]:
        faces.append(tuple(range(n, 2 * n)))
    thing = mesh(surface, points, faces, place, edge)
    import bmesh
    shape = bmesh.new()
    shape.from_mesh(thing.data)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    # An open shape may be turned inside out as a whole: its first side must look away from its middle.
    middle = sum((v.co for v in shape.verts), V()) / len(shape.verts)
    if sum(f.normal.dot(f.calc_center_median() - middle) for f in shape.faces) < 0:
        bmesh.ops.reverse_faces(shape, faces=shape.faces)
    shape.to_mesh(thing.data)
    shape.free()
    return thing


def peg(place, direction, size=.024, surface="oak"):
    """Head of a peg: eight corners, a little proud of the timber."""
    z = V(direction).normalized()
    turn = z.to_track_quat("Z", "Y").to_matrix().to_4x4()
    points = [(size * math.cos(pi / 4 * i), size * math.sin(pi / 4 * i), .006) for i in range(8)]
    mesh(surface, points, [tuple(range(8))], at(place, turn))


# ------------------------------------------------------------------------------------------------ roof skin

def lap(surface, outline, lo, hi, butt, under=False, sides=True):
    """One shingle or tile, outline [(x, s)] counterclockwise from above: thick at its butt, lying flat at its head."""
    top = [(x, s, .013 + (butt - .013) * min(1, max(0, (hi - s) / (hi - lo)))) for x, s in outline]
    foot = [(x, s, .007 if s > hi - .01 else .016) for x, s in outline]
    n = len(outline)
    faces = [tuple(range(n))]
    faces += [(n + i, n + (i + 1) % n, (i + 1) % n, i) for i in range(n)
              if not (outline[i][1] > hi - .01 and outline[(i + 1) % n][1] > hi - .01)
              and (sides or abs(outline[i][0] - outline[(i + 1) % n][0]) > 1e-6)]
    if under:       # the lowest row is seen from below
        faces.append(tuple(range(n, 2 * n))[::-1])
    mesh(surface, top + foot, faces, slope())


def courses(rise, tile, d, sides=True):
    """The covering of one slope that rises `rise` metres."""
    long = rise * R2
    n = round(rise * COURSES)
    e = long / n
    for c in range(n):
        odd = c % 2
        lo = -.02 if c == 0 else c * e - .015
        hi = long + .012 if c == n - 1 else (c + 1) * e + .05
        # the two halves at the sides make one with those of the next piece: both ends alike in height and length
        edge_lo, edge_butt = lo, .050
        if tile:
            wide = 4 / 14
            cuts = [-2.0] + [-2 + wide * (i + (.5 if odd else 0)) for i in range(0 if odd else 1, 14)] + [2.0]
        else:       # split shingles of uneven width, the same at both sides of the piece
            cuts = [-2.0, -1.87] if odd else [-2.0]
            stop = 1.87 if odd else 2.0
            count = 14 if odd else 15
            widths = [d.uniform(.75, 1.3) for _ in range(count)]
            scale = (stop - cuts[-1]) / sum(widths)
            for w in widths:
                cuts.append(cuts[-1] + w * scale)
            cuts[-1] = stop
            if odd:
                cuts.append(2.0)
        for i, (a, b) in enumerate(zip(cuts, cuts[1:])):
            side = odd and (i == 0 or i == len(cuts) - 2)
            at_lo = edge_lo if side else lo + (0 if c == 0 else d.uniform(-.008, .008) if tile else d.uniform(-.035, .02))
            butt = edge_butt if side else d.uniform(.044, .052) if tile else d.uniform(.042, .060)
            g = .004 if tile else .005
            left = a if a <= -2 + 1e-6 else a + g
            right = b if b >= 2 - 1e-6 else b - g
            if tile:        # beaver tails that end in a point
                middle, down = (a + b) / 2, .095
                if side and a <= -2 + 1e-6:
                    outline = [(a, at_lo), (right, at_lo + down), (right, hi), (a, hi)]
                elif side:
                    outline = [(left, at_lo + down), (b, at_lo), (b, hi), (left, hi)]
                else:
                    outline = [(left, at_lo + down), (middle, at_lo), (right, at_lo + down), (right, hi), (left, hi)]
                lap("tile_clay", outline, at_lo, hi, butt, c == 0, sides)
            else:
                lean = 0 if side else d.uniform(-.008, .008)
                lap("oak_dark", [(left, at_lo + lean), (right, at_lo - lean), (right, hi), (left, hi)], at_lo, hi, butt, c == 0)


def closing(rise, tile):
    """Under the covering: a sheet against daylight, boards with chamfered joints below, the sides closed."""
    long = rise * R2
    skin = "tile_clay" if tile else "oak_dark"
    mesh(skin, [(-2, -.02, .006), (2, -.02, .006), (2, long + .006, .006), (-2, long + .006, .006)], [(0, 1, 2, 3)], slope(), grain=0)
    count = round(rise * 3.5)
    wide = (long + .02) / count
    for i in range(count):
        a, b = -.02 + wide * i, -.02 + wide * (i + 1)
        low, joint = -.014, .001
        run = [(a, joint), (a + .022, low), (b - .022, low), (b, joint)]
        points = [(x, s, h) for x in (-2, 2) for s, h in run]
        mesh("oak", points, [(q, q + 1, q + 5, q + 4) for q in range(3)], slope(), grain=0)
    for s, x in ((-1, -2.0), (1, 2.0)):
        points = [(x, -.02, -.014), (x, long - .014, -.014), (x, long + .006, .006), (x, -.02, .006)]
        mesh("oak", points, [(0, 1, 2, 3) if s > 0 else (3, 2, 1, 0)], slope())


RAFTERS = ((-2.0, -1.925), (-1.07, -.93), (-.07, .07), (.93, 1.07), (1.925, 2.0))


def frame(rise):
    """Rafters, their feet cut level on the wall and their heads plumb, and the board along the eave."""
    long = rise * R2
    top, low = -.012, -.17
    for x0, x1 in RAFTERS:
        # (s, h): level cut at z 0, plumb cut where the piece ends
        section = [(-low - .085, low), (long + low, low), (long + top, top), (-top - .085, top)]
        prism("oak_dark", x0, x1, section, .009, slope())
    prism("oak_dark", -2, 2, [(-2.0, 0), (-1.945, 0), (-1.945, .05), (-1.962, .085), (-2.0, .085)], .006)


def brace(surface, curve, wide, low, high, plane):
    """A curved timber along the points of `curve` [(a, b)], `wide` in that plane, from low to high."""
    left, right = [], []
    for i, p in enumerate(curve):
        d = (V(curve[min(i + 1, len(curve) - 1)]) - V(curve[max(i - 1, 0)])).normalized()
        left.append((p[0] - d.y * wide / 2, p[1] + d.x * wide / 2))
        right.append((p[0] + d.y * wide / 2, p[1] - d.x * wide / 2))
    for i in range(len(curve) - 1):
        quad = [right[i], right[i + 1], left[i + 1], left[i]]
        points = [plane(a, b, c) for c in (low, high) for a, b in quad]
        faces = [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (2, 6, 7, 3)]
        if i == 0:
            faces.append((0, 3, 7, 4))
        if i == len(curve) - 2:
            faces.append((1, 5, 6, 2))
        thing = mesh(surface, points, faces)
        import bmesh
        shape = bmesh.new()
        shape.from_mesh(thing.data)
        bmesh.ops.remove_doubles(shape, verts=shape.verts, dist=1e-6)
        middle = sum((v.co for v in shape.verts), V()) / len(shape.verts)
        wrong = [f for f in shape.faces if f.normal.dot(f.calc_center_median() - middle) < 0]
        bmesh.ops.reverse_faces(shape, faces=wrong)
        shape.to_mesh(thing.data)
        shape.free()


def bezier(a, b, c, d, n=6):
    out = []
    for i in range(n + 1):
        t = i / n
        u = 1 - t
        out.append(tuple(u ** 3 * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t ** 3 * d[k] for k in range(2)))
    return out


def wind_braces(long):
    """A purlin under the middle of the slope and, below it, a pointed arch of two curved braces in every bay."""
    mid = long / 2
    prism("oak_dark", -2, 2, [(mid - .085, -.33), (mid + .085, -.33), (mid + .085, -.17), (mid - .085, -.17)], .014, slope())

    def plane(x, s, h):
        return slope() @ V((x, s, h))
    for left, right in zip(RAFTERS, RAFTERS[1:]):
        a, b = left[1] - .012, right[0] + .012
        m = (a + b) / 2
        for foot, side in ((a, 1), (b, -1)):
            curve = bezier((foot, mid - .92), (foot + side * .015, mid - .52), (m - side * .24, mid - .19), (m, mid - .04), 5)
            brace("oak_dark", curve, .085, -.155, -.075, plane)
            peg(plane(m - side * .08, mid - .14, -.156), slope().to_3x3() @ V((0, 0, -1)))


# ------------------------------------------------------------------------------------------------ the roof pieces

def roof(tile, seed):
    def make():
        _keep_size()
        d = random.Random(seed)
        courses(4, tile, d)
        closing(4, tile)
        frame(4)
        wind_braces(4 * R2)
        # the head of the slope, closed for a roof that ends there
        mesh("oak", [(2, 2, 3.82), (-2, 2, 3.82), (-2, 2, 4.075), (2, 2, 4.075)], [(0, 1, 2, 3)], grain=0)
    return make


def trusses():
    """Under a ridge: the ridge beam, and on three lines a collar, a king post and a pointed arch below."""
    prism("oak_dark", -2, 2, [(-.085, 1.62), (.085, 1.62), (.085, 1.79), (0, 1.855), (-.085, 1.79)], .012)
    for x0, x1 in (RAFTERS[0], RAFTERS[2], RAFTERS[4]):
        x0, x1 = x0 + (.006 if x0 > -2 else 0), x1 - (.006 if x1 < 2 else 0)
        prism("oak_dark", x0, x1, [(-.70, 1.13), (.70, 1.13), (.56, 1.28), (-.56, 1.28)], .012)
        prism("oak_dark", x0, x1, [(-.065, 1.28), (.065, 1.28), (.065, 1.63), (-.065, 1.63)], .010)

        def plane(y, z, x):
            return V((x, y, z))
        for side in (-1, 1):
            curve = bezier((side * .96, .83), (side * .68, 1.11), (side * .24, 1.01), (0, 1.14), 5)
            brace("oak_dark", curve, .09, x0 + .012, x1 - .012, plane)
            face = x0 if x0 > -2 else x1
            for way in ((-1, 1) if -2 < x0 and x1 < 2 else (1 if x0 <= -2 else -1,)):
                px = (x1 if way > 0 else x0)
                peg((px, side * .50, 1.205), (way, 0, 0))
                peg((px, 0, 1.56), (way, 0, 0))


def shingle_cap():
    """Two boards along the ridge with a turned roll on their joint, held by iron bands."""
    long = 2 * R2
    for turn in (0, pi):
        place = turned(0, 0, turn) @ slope()
        for x0, x1 in ((-2, -.003), (.003, 2)):
            section = [(long - .21, .040), (long + .040, .040), (long + .060, .062), (long - .21, .062)]
            prism("oak_dark", x0, x1, section, .006, place, coarse=True)
        for x in (-1.5, -.5, .5, 1.5):
            points = [(x - .028, long - .215, .065), (x + .028, long - .215, .065), (x + .028, long + .062, .065), (x - .028, long + .062, .065)]
            mesh("iron_forged", points, [(0, 1, 2, 3)], place)
            peg(place @ V((x, long - .17, .066)), place.to_3x3() @ V((0, 0, 1)), .018, "iron_forged")

    def ring(y, z, r):
        return [(y + r * math.cos(pi / 4 * i + pi / 8), z + r * math.sin(pi / 4 * i + pi / 8)) for i in range(8)]
    prism("oak_dark", -2, 2, ring(0, 2.135, .045), 0, coarse=True)
    for x in (-1.5, -.5, .5, 1.5):
        prism("iron_forged", x - .03, x + .03, ring(0, 2.135, .051), 0, coarse=True)


def tile_cap():
    """Half round ridge tiles, each over the next, each with a small pointed crest."""
    count, segs = 10, 6
    wide = 4 / count
    zc = 2.035
    angles = [math.radians(-22 + 224 * q / segs) for q in range(segs + 1)]

    def ring(x, r):
        return [(x, -r * math.cos(a), zc + r * math.sin(a)) for a in angles]
    for i in range(count):
        x0, x1 = -2 + wide * i, -2 + wide * (i + 1)
        thin, thick = .104, .128
        points = ring(x0, thin) + ring(x1 - .05, thin + .010) + ring(x1 - .05, thick) + ring(x1, thick - .004) + ring(x1, thin - .004)
        k = segs + 1
        faces = [(j * k + q, (j + 1) * k + q, (j + 1) * k + q + 1, j * k + q + 1) for j in range(4) for q in range(segs)]
        thing = mesh("tile_clay", points, faces, grain=0)
        if thing.data.polygons[segs // 2].normal.z < 0:
            thing.data.flip_normals()
        x = x1 - .025
        outline = [(-.028, zc + .105), (.028, zc + .105), (.046, zc + .140), (0, zc + .190), (-.046, zc + .140)]
        slab("tile_clay", [(a, b) for a, b in outline], x - .016, x + .016, lambda a, b, c: (c, a, b), faces_out=(True, True))
    for x, way, r in ((-2, -1, .104), (2, 1, .124)):
        points = ring(x, r) + [(x, 0, zc - .06)]
        fan = [(q, q + 1, segs + 1) for q in range(segs)]
        mesh("tile_clay", points, [f if way < 0 else f[::-1] for f in fan])


def ridge(tile, seed):
    def make():
        _keep_size()
        d = random.Random(seed)
        for turn in (0, pi):
            from kit import placed
            with placed(turn=turned(0, 0, turn)):
                courses(2, tile, d, sides=not tile)
                closing(2, tile)
                frame(2)
        from kit import placed
        with placed((0, 0, -.08 if tile else -.04)):       # it stays under what content lets stand there
            (tile_cap if tile else shingle_cap)()
    return make


# ------------------------------------------------------------------------------------------------ the palisade

SIDES = 10


def stake(x, high, d):
    """A peeled log with its point adzed to facets."""
    r = 1 / 6
    deep = r * d.uniform(.98, 1.08)

    def ring(z, f, dy=0, jag=0, turn=0):
        out = []
        for j in range(SIDES):
            a = 2 * pi * j / SIDES + turn
            out.append((x + r * f * math.cos(a), dy + deep * f * math.sin(a), z + (jag if j % 2 else -jag) + (d.uniform(-.018, .018) if jag else 0)))
        return out
    neck = high - .44
    y = d.uniform(-.012, .012)
    low, mid = ring(0, 1.0), ring(d.uniform(1.4, 2.0), 1.0, y)
    shoulder = ring(neck, .995, y / 2, .045)
    faces = [(k * SIDES + j, k * SIDES + (j + 1) % SIDES, (k + 1) * SIDES + (j + 1) % SIDES, (k + 1) * SIDES + j)
             for k in range(2) for j in range(SIDES)]
    thing = mesh("oak", low + mid + shoulder, faces, grain=2)
    _round_uv(thing, x, r)
    tip = (x + d.uniform(-.025, .025), d.uniform(-.025, .025), high)
    half = ring(high - .2, .56, y / 4)
    points = shoulder + half + [tip]
    faces = [(j, (j + 1) % SIDES, SIDES + (j + 1) % SIDES, SIDES + j) for j in range(SIDES)]
    faces += [(SIDES + j, SIDES + (j + 1) % SIDES, 2 * SIDES) for j in range(SIDES)]
    thing = mesh("oak", points, faces, grain=2)
    _round_uv(thing, x, r)


def _round_uv(thing, x, r):
    """The grain runs up round the log without a jump between its sides."""
    layer = thing.data.uv_layers.active
    shift = random.Random(int(x * 1000)).random() * 5
    for face in thing.data.polygons:
        angles = []
        for loop in face.loop_indices:
            p = thing.data.vertices[thing.data.loops[loop].vertex_index].co
            angles.append(math.atan2(p.y, p.x - x))
        for loop, a in zip(face.loop_indices, angles):
            if max(angles) - min(angles) > pi and a < 0:
                a += 2 * pi
            z = thing.data.vertices[thing.data.loops[loop].vertex_index].co.z
            layer.data[loop].uv = (a * r + shift, z + shift)


def rail(z, y0, y1, high):
    """A squared rail whose ends meet the next piece's."""
    c = .022
    h = high / 2
    section = [(y0 + c, z - h), (y1 - c, z - h), (y1, z - h + c), (y1, z + h - c), (y1 - c, z + h), (y0 + c, z + h), (y0, z + h - c), (y0, z - h + c)]
    prism("oak_dark", -2, 2, section, 0, coarse=True)


def palisade(second):
    def make():
        _keep_size()
        d = random.Random(41 if second else 17)
        for i in range(12):
            stake(-2 + (2 * i + 1) / 6, d.uniform(3.74, 3.99), d)
        low, high = .72, 2.78
        for z in (low, high):
            rail(z, -.262, -.158, .21)         # inside
            rail(z, .158, .262, .21)           # outside
            for i in range(12):
                x = -2 + (2 * i + 1) / 6
                peg((x, -.263, z), (0, -1, 0), .03, "oak")
                peg((x, .263, z), (0, 1, 0), .03, "oak")
            for x in (-1.667 + 1 / 6, -.5, .5, 1.667 - 1 / 6):     # iron bands round the rails, between the pegs
                for s in (-1, 1):
                    front, back = s * .270, s * .150
                    points = [(x - .033, back, z - .118), (x + .033, back, z - .118), (x + .033, front, z - .118), (x - .033, front, z - .118),
                              (x - .033, front, z + .118), (x + .033, front, z + .118), (x + .033, back, z + .118), (x - .033, back, z + .118)]
                    faces = [(0, 1, 2, 3), (3, 2, 5, 4), (4, 5, 6, 7)]
                    mesh("iron_forged", points, faces if s > 0 else [f[::-1] for f in faces])
                    for q in (-.062, .062):
                        peg((x, s * .272, z + q), (0, s, 0), .017, "iron_forged")

        def plane(x, z, y):
            return V((x, y, z))
        # The inside is braced with pointed arches: one wide, or two narrow in the second kind.
        for middle, half in (((-1.0, .84), (1.0, .84)) if second else ((0, 1.55),)):
            top = high - .10
            foot = low + .10
            for side in (-1, 1):
                x = middle + side * half
                curve = bezier((x, foot), (x, foot + (top - foot) * .58), (middle + side * half * .52, top - (top - foot) * .14), (middle, top), 8)
                brace("oak_dark", curve, .135, -.232, -.160, plane)
                peg((x - side * .004, -.233, foot + .12), (0, -1, 0), .028, "oak")
            peg((middle, -.233, top - .11), (0, -1, 0), .028, "oak")
        # Outside, a low sill that keeps the feet together.
        rail(.14, .150, .285, .24)
    return make


PIECES = {
    "shingle_roof": roof(False, 3), "shingle_ridge": ridge(False, 5),
    "tile_roof": roof(True, 7), "tile_ridge": ridge(True, 9),
    "palisade": palisade(False), "palisade_2": palisade(True),
}

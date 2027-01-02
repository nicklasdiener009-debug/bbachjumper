"""What buildings share: roofs of clay tile, slate, oak shingle and thatch, posts, arched braces, trusses, gables, filled
frames, floors, and the goods and lamps that stand about in them.

Heights are metres above the floor. A roof has its ridge along x; turn it with `placed`. Everything keeps to few triangles:
a tile has 4 to 7, and the tiles of a slope lie in ten groups with a piece number each, so that they differ in shade.

    gable_roof("tile", long=10, span=6, eaves=3.2, pitch=48)
    hip_roof("slate", long=6, span=6, eaves=4, pitch=50)
    cover("shingle", plane, outline, holes)             one slope of any outline
    thatch(long=12, span=8, eaves=2.6, pitch=50, hip=.4, brows=[(x, side, width, lift)])
"""
from parts.shared import *

GROUPS = 10
# surface, width, what shows of the length, thickness, shape of the lower end, how unevenly they lie, colour of the wood below
KINDS = {
    "tile": dict(surface="tile_clay", wide=.215, show=.200, thick=.017, end="point", uneven=.004),
    "slate": dict(surface="slate", wide=.235, show=.175, thick=.010, end="cut", uneven=.0025),
    "shingle": dict(surface="oak_dark", wide=.165, show=.215, thick=.017, end="flat", uneven=.013),
    "green": dict(surface="oak_green", wide=.165, show=.215, thick=.017, end="flat", uneven=.013),
}


def coarse(thing):
    """Tells make.py not to divide the flat faces of this part: its corners lie close enough for the shade."""
    thing["coarse"] = True
    return thing


def sheet(surface, points, faces, places=None, uv=None, edge=0, **more):
    """Any faces as one part. uv: for each face the places of its corners in metres."""
    mesh = raw(points, faces)
    if uv is None:
        return finish(mesh, surface, None, edge, **more)
    layer = mesh.uv_layers.new(name="UVMap")
    k = 0
    for corners in uv:
        for c in corners:
            layer.data[k].uv = c
            k += 1
    return finish(mesh, surface, None, edge, uv=False, **more)


# ------------------------------------------------------------------------------------------------ roofs

def holed(shape, holes):
    """The parts of a flat convex shape outside some convex holes, all turning left."""
    shapes = [shape]
    for hole in holes:
        out = []
        for piece in shapes:
            rest = piece
            for a, b in zip(hole, hole[1:] + hole[:1]):        # what lies outside this side of the hole, the rest goes on
                n = V((b[1] - a[1], a[0] - b[0])).normalized() * 50
                d = (V(b) - V(a)).normalized() * 50
                m = V(a)
                away = [tuple(m + d), tuple(m - d), tuple(m - d + n), tuple(m + d + n)]
                away = away if area(away) > 0 else away[::-1]
                keep = [tuple(m - d), tuple(m + d), tuple(m + d - n), tuple(m - d - n)]
                keep = keep if area(keep) > 0 else keep[::-1]
                off = clipped(rest, away)
                if off and area(off) > 1e-4:
                    out.append(off)
                rest = clipped(rest, keep)
                if not rest or area(rest) < 1e-4:
                    break
        shapes = out
    return shapes


def cover(kind, plane, outline, holes=(), most=None, seed=1):
    """Tiles, slates or shingles on a slope. plane: a matrix whose x runs along the eave, y up the slope, z out of the roof;
    the boards of the roof end at its z 0. outline: convex, turning left, in x and y. holes: convex ones for chimneys and
    dormers. most: how many triangles this slope may have; the tiles grow a little to keep to it."""
    k = dict(KINDS[kind])
    d = random.Random(seed)
    if most:
        each = {"point": 7, "cut": 6, "flat": 4}[k["end"]]
        need = area(outline) / (k["wide"] * k["show"]) * each
        if need > most and k["end"] != "flat":
            k["end"], need = "flat", need * 4 / each
        if need > most:
            grow = math.sqrt(need / most)
            k["wide"], k["show"] = k["wide"] * grow, k["show"] * grow
    x0, x1 = min(p[0] for p in outline), max(p[0] for p in outline)
    y0, y1 = min(p[1] for p in outline), max(p[1] for p in outline)
    n = max(1, round((x1 - x0) / k["wide"]))
    wide, rows = (x1 - x0) / n, max(1, round((y1 - y0) / k["show"]))
    show, thick = (y1 - y0) / rows, k["thick"]
    groups = [([], [], []) for _ in range(GROUPS)]
    tip_ = {"point": .30 * wide, "cut": .16 * wide, "flat": 0}[k["end"]]
    for r in range(rows):
        for i in range(-1, n + 1):
            a = x0 + (i + (.5 if r % 2 else 0)) * wide
            b, low = a + wide, y0 + r * show + (d.uniform(-1, 1) * k["uneven"] if r else 0)
            high = y0 + (r + 1) * show + k["uneven"] + .012 + tip_
            if b <= x0 + 1e-6 or a >= x1 - 1e-6:
                continue
            g = .0016
            if k["end"] == "point":
                line = [(a + g, low + tip_), ((a + b) / 2, low), (b - g, low + tip_), (b - g, high), (a + g, high)]
            elif k["end"] == "cut":
                line = [(a + g, low + tip_), (a + g + tip_, low), (b - g - tip_, low), (b - g, low + tip_), (b - g, high), (a + g, high)]
            else:
                line = [(a + g, low), (b - g, low), (b - g, high), (a + g, high)]
            whole = clipped(line, outline)
            if not whole or area(whole) < 2e-4:
                continue
            up, lean, du, dv = d.uniform(0, .0035), d.uniform(-.0022, .0022), d.random() * 5, d.random() * 5
            points, faces, uvs = groups[d.randrange(GROUPS)]

            def top(x, y):
                return .004 + up + thick * (1 + .9 * (1 - (y - low) / (high - low))) + lean * (x - (a + b) / 2) / wide
            for shape in holed(whole, holes):
                at_, m = len(points), len(shape)
                points += [plane @ V((x, y, top(x, y))) for x, y in shape]
                faces.append(tuple(range(at_, at_ + m)))
                uvs.append([(x + du, y + dv) for x, y in shape])
                for q in range(m):                          # its thickness, only where it looks down or to the side at the edge
                    p, s = shape[q], shape[(q + 1) % m]
                    if s[0] - p[0] < .002:
                        continue
                    here = len(points)
                    points += [plane @ V((*p, top(*p))), plane @ V((*s, top(*s))), plane @ V((*s, top(*s) - thick)), plane @ V((*p, top(*p) - thick))]
                    faces.append((here + 3, here + 2, here + 1, here))
                    uvs.append([(p[0] + du, dv - thick), (s[0] + du, dv - thick), (s[0] + du, dv), (p[0] + du, dv)])
    for points, faces, uvs in groups:
        if faces:
            thing = coarse(sheet(k["surface"], points, faces, uv=uvs))
            thing.data.shade_flat()


def slope_plane(y, z, pitch, side=-1):
    """Plane of a slope that begins at (0, y, z) and rises towards +y (side -1: the south slope) or towards -y (side 1)."""
    t = math.radians(pitch)
    return at((0, y, z), turned(t)) if side < 0 else at((0, y, z), turned(0, 0, pi) @ turned(t))


BOARD, RAFTER = .022, .130      # boards under the tiles, height of a rafter


def under_roof(plane, outline, holes=(), step=.62, wide=.085, wood="oak", tails=.0, rafters=True):
    """Boards below the tiles and the rafters below these, all behind z 0 of the plane."""
    x0, x1 = min(p[0] for p in outline), max(p[0] for p in outline)
    y0, y1 = min(p[1] for p in outline), max(p[1] for p in outline)
    rows = max(1, round((y1 - y0) / .24))
    for r in range(rows):
        a, b = y0 + (y1 - y0) * r / rows, y0 + (y1 - y0) * (r + 1) / rows - .004
        strip = clipped([(x0, a), (x1, a), (x1, b), (x0, b)], outline)
        for shape in holed(strip, holes) if strip else ():
            if area(shape) > 1e-3:
                plate(wood, shape, BOARD, turn=plane @ at((0, 0, -BOARD / 2)), edge=0, grain=0)
    if rafters:
        n = max(1, round((x1 - x0 - wide) / step))
        for i in range(n + 1):
            x = x0 + wide / 2 + (x1 - x0 - wide) * i / n
            strip = clipped([(x - wide / 2, y0), (x + wide / 2, y0), (x + wide / 2, y1), (x - wide / 2, y1)], outline)
            for shape in holed(strip, holes) if strip else ():
                low, high = min(p[1] for p in shape), max(p[1] for p in shape)
                if high - low > .15:
                    with placed(turn=plane):
                        box(wood, (wide, high - low, RAFTER), (x, (low + high) / 2, -BOARD - RAFTER / 2), edge=.005, rounds=1, grain=1)


def half_round(surface, a, b, radius=.095, each=.34, thick=.014, spread=1.25, seed=3):
    """Ridge or hip tiles from a to b, each lying over the one before it."""
    a, b = V(a), V(b)
    count = max(1, round((b - a).length / each))
    way = (b - a) / count
    d = way.normalized()
    side = d.cross(V((0, 0, 1))).normalized()
    up = side.cross(d)
    dice_ = random.Random(seed)
    for i in range(count):
        p, q, r = a + way * i, a + way * (i + 1) + d * .035, radius * dice_.uniform(.985, 1.015)
        points = []
        for spot, big in ((p, r * .93), (q, r * 1.05)):
            for less in (0, thick):
                points += [spot + side * math.sin(t) * (big - less) + up * (math.cos(t) * (big - less) - radius * .35) for t in (spread * (j / 4 - 1) for j in range(9))]
        faces = [(j, j + 1, 19 + j, 18 + j) for j in range(8)]
        faces += [(18 + j, 19 + j, 28 + j, 27 + j) for j in range(8)] + [(j + 1, j, 9 + j, 10 + j) for j in range(8)]
        mesh = raw(points, faces)
        thing = finish(mesh, surface, None, 0)
        if mesh.polygons[4].normal.dot(up) < 0:
            mesh.flip_normals()
        coarse(thing)


def verge(x, span, eaves, pitch, over, wood="oak_dark", wide=.20, thick=.045, wind=True):
    """Bargeboards at a gable: two boards that meet in a pointed notch, carved in a hollow at the foot."""
    t = math.radians(pitch)
    s = 1 if x > 0 else -1
    foot, top = span / 2 + over * math.cos(t), 0
    rise = lambda y: eaves + (span / 2 - abs(y)) * math.tan(t)
    w = wide / math.cos(t)
    for side in (-1, 1):
        low = [(foot, rise(foot) + .02), (foot, rise(foot) - w * .55)]
        low += [(foot - .05 - .16 * math.sin(a), rise(foot) - w * .55 - .02 + .10 * (1 - math.cos(a)) - .02 * math.sin(2 * a)) for a in (pi / 2 * i / 4 for i in range(5))]
        line = low + [(foot - .24, rise(foot - .24) - w), (.0015, rise(0) - w * 1.12), (.0015, rise(0) + .02)]
        line = [(side * y, z) for y, z in line]
        shape = flat(line if area(line) > 0 else line[::-1])
        plate(wood, shape, thick, (x + s * thick / 2, 0, 0), SIDE, edge=.004, rounds=1, grain=1)
        for f in (.12, .42, .72, .95):
            y = side * foot * (1 - f)
            peg((x + s * thick, y, rise(y) - w * .5), (s, 0, 0), .013)


def gable_roof(kind, long, span, eaves, pitch, over=.40, ends=.35, holes=(), most=None, step=.62, wood="oak", rafters=True, seed=1, boards=True, bargeboards=True):
    """Ridge along x, both slopes, over: how far the slope goes on beyond the wall (along the slope), ends: beyond the
    gables. holes: [(side -1 south or 1 north, outline in x and metres up the slope from the wall)]. The top of the boards
    passes `eaves` right over the wall. Gives the height of the ridge."""
    t = math.radians(pitch)
    up = span / 2 / math.cos(t)
    x = long / 2 + ends
    for side in (-1, 1):
        plane = slope_plane(side * span / 2, eaves, pitch, side)
        outline = [(-x, -over), (x, -over), (x, up), (-x, up)]
        mine = [h if side < 0 else [(-p, q) for p, q in h][::-1] for s, h in holes if s == side]
        mine = [h if area(h) > 0 else h[::-1] for h in mine]
        cover(kind, plane, outline, mine, most and most // 2, seed + side)
        if boards:
            under_roof(plane, outline, mine, step, wood=wood, rafters=rafters)
    ridge = eaves + span / 2 * math.tan(t)
    k = KINDS[kind]
    if k["surface"].startswith("oak"):                      # two boards that close the ridge
        for side in (-1, 1):
            with placed(turn=slope_plane(side * span / 2, eaves, pitch, side)):
                box(k["surface"], (2 * x + .02, .17, .026), (0, up - .070, .052), edge=.004, rounds=1, grain=0)
    else:
        half_round(k["surface"] if kind != "slate" else "iron_cast", (-x, 0, ridge + .035), (x, 0, ridge + .035))
    if bargeboards:
        for s in (-1, 1):
            verge(s * x, span, eaves + .03, pitch, over)
    return ridge


def hip_roof(kind, long, span, eaves, pitch, over=.40, holes=(), most=None, step=.62, wood="oak", rafters=True, seed=1, top=0):
    """Four slopes of the same pitch. holes: [("s", "n", "e" or "w", outline)]. top: the roof stops this far below its ridge,
    for a lantern or a chimney. Gives the height of the ridge."""
    t = math.radians(pitch)
    up = span / 2 / math.cos(t) - top / math.sin(t)
    o = over * math.cos(t)
    cut = span / 2 - top / math.tan(t)                      # how far the hips have come in at the top
    for side, turn_, half in (("s", 0, long / 2), ("n", pi, long / 2), ("e", pi / 2, span / 2), ("w", -pi / 2, span / 2)):
        away = span / 2 if side in "sn" else long / 2
        with placed(turn=turned(0, 0, turn_)):
            plane = slope_plane(-away, eaves, pitch)
            outline = flat([(-half - o, -over), (half + o, -over), (half - cut, up), (cut - half, up)])
            mine = [h if area(h) > 0 else h[::-1] for s, h in holes if s == side]
            cover(kind, plane, outline, mine, most and most // 4, seed + len(side) + ord(side))
            under_roof(plane, outline, mine, step, wood=wood, rafters=rafters)
    ridge = eaves + (span / 2) * math.tan(t)
    z1, z0, surface = ridge - top + .03, eaves - over * math.sin(t) + .03, KINDS[kind]["surface"]
    surface = surface if kind != "slate" else "iron_cast"
    for sx in (-1, 1):
        for sy in (-1, 1):
            half_round(surface, (sx * (long / 2 + o), sy * (span / 2 + o), z0), (sx * (long / 2 - cut), sy * (span / 2 - cut), z1), spread=1.15)
    if long / 2 - cut > .1 and not top:
        half_round(surface, (-(long / 2 - cut), 0, z1), (long / 2 - cut, 0, z1))
    return ridge


def thatch(long, span, eaves, pitch, over=.45, ends=.35, thick=.30, hip=0.0, brows=(), grid=.24, seed=2, ridge=True, surface="thatch"):
    """A thatched roof, ridge along x: one thick coat of straw with a clean cut eave, soft over the ridge, on the ridge a second coat
    with a pointed edge, held by split hazel rods. Its underside passes `eaves` right over the walls. hip: 0 plain
    gables, 1 hips down to the eaves, between them half hips. brows: [(x, side, width, lift)], where the eave lifts over an
    opening. Gives the height of the ridge (top of the straw)."""
    t = math.radians(pitch)
    tan, x1, y1 = math.tan(t), long / 2 + ends, span / 2 + over * math.cos(t)
    rise = span / 2 * tan
    start = eaves + rise * (1 - hip) - over * math.sin(t) * (1 if hip >= .99 else 0)
    steep = tan * 1.12
    d = random.Random(seed)

    def soft(values, k):
        """The least of them, rounded where two are alike."""
        low = min(values)
        return low - k * math.log(sum(math.exp(-(v - low) / k) for v in values))

    def height(x, y, k=.085):
        planes = [eaves + (span / 2 - y) * tan, eaves + (span / 2 + y) * tan]
        if hip > 0:
            planes += [start + (x1 - x) * steep, start + (x1 + x) * steep]
        z = soft(planes, k)
        for bx, side, wide, lift in brows:
            u = (x - bx) / wide
            v = (side * y - span / 2 * .15) / (y1 - span / 2 * .15)
            if abs(u) < 1 and v > 0:
                z += lift * (.5 + .5 * math.cos(pi * u)) * v * v * (3 - 2 * v)
        return z
    nx, ny = max(4, round(2 * x1 / grid)), max(4, round(2 * y1 / grid))
    ny += ny % 2
    xs, ys = [-x1 + 2 * x1 * i / nx for i in range(nx + 1)], [-y1 + 2 * y1 * i / ny for i in range(ny + 1)]
    over_ = thick / math.cos(t)
    wave = [[d.uniform(-.012, .012) for _ in ys] for _ in xs]
    points, faces, uvs = [], [], []
    top = lambda i, j: height(xs[i], ys[j]) + over_ * (.94 if i in (0, nx) or j in (0, ny) else 1) + wave[i][j]
    for i in range(nx + 1):
        for j in range(ny + 1):
            points.append((xs[i], ys[j], top(i, j)))
    count = len(points)
    for i in range(nx + 1):
        for j in range(ny + 1):
            points.append((xs[i] * (1 - .05 / x1), ys[j] * (1 - .10 / y1), height(xs[i], ys[j])))
    cell = lambda i, j: i * (ny + 1) + j

    def places(line):
        """The straw runs down the slope."""
        p = [V(points[c]) for c in line]
        n = (p[1] - p[0]).cross(p[2] - p[0])
        if abs(n.x) > abs(n.y):
            return [(q.y, q.z / math.sin(math.atan(steep))) for q in p]
        return [(q.x, q.z / math.sin(t) if abs(n.z) < 50 * abs(n.y) else q.y) for q in p]
    for i in range(nx):
        for j in range(ny):
            line = (cell(i, j), cell(i + 1, j), cell(i + 1, j + 1), cell(i, j + 1))
            faces.append(line)
            uvs.append(places(line))
            low = tuple(c + count for c in line[::-1])
            faces.append(low)
            uvs.append(places(low))
    rim = [cell(i, 0) for i in range(nx + 1)] + [cell(nx, j) for j in range(1, ny + 1)] + [cell(i, ny) for i in range(nx - 1, -1, -1)] + [cell(0, j) for j in range(ny - 1, 0, -1)]
    run, edge = 0, []
    for a, b in zip(rim, rim[1:] + rim[:1]):
        long_ = math.dist(points[a], points[b])
        edge.append((a, b, a + count, b + count))
        faces.append((a + count, b + count, b, a))
        uvs.append([(run, 0), (run + long_, 0), (run + long_, thick * .6), (run, thick * .6)])
        run += long_
    coarse(sheet(surface, points, faces, uv=uvs))
    fringe(points, edge, surface, d)
    crest = max(p[2] for p in points)
    if ridge:
        inner = x1 - (crest - over_ - start) / steep if hip > 0 else x1
        cap(lambda x, y: height(x, y) + over_, min(x1, inner + .10) if hip else x1 + .012, tan, surface, d)
    return crest


def fringe(points, edge, surface, d, each=22):
    """Ends of straw that stand out of the cut edge, so that it isn't as sharp as a board."""
    out, faces = [], []
    middle = sum((V(p) for p in points), V()) / len(points)
    for a, b, c, e in edge:
        a, b, c, e = (V(points[q]) for q in (a, b, c, e))
        way = (b - a).cross(a - c).normalized()
        if way.dot(a - middle) < 0:
            way = -way
        for _ in range(max(1, round((b - a).length * each))):
            u, v = d.random(), d.random() ** .8
            p = (a.lerp(b, u)).lerp(c.lerp(e, u), v)
            tip_ = p + way * d.uniform(.015, .050) + V((d.uniform(-.012, .012), d.uniform(-.012, .012), -d.uniform(.012, .040)))
            side = (b - a).normalized() * d.uniform(.006, .013)
            k = len(out)
            out += [p - side, p + side, p + V((0, 0, .014)), tip_]
            faces += [(k, k + 1, k + 3), (k + 1, k + 2, k + 3), (k + 2, k, k + 3)]
    coarse(sheet(surface, out, faces, grain=2))


def cap(top, x1, tan, surface, d, down=.46, thick=.055, each=.42):
    """The second coat over the ridge: its lower edge is cut into pointed arches, hazel rods cross on it."""
    n = max(2, round(2 * x1 / each)) * 6
    rows = 5
    xs = [-x1 + 2 * x1 * i / n for i in range(n + 1)]
    lower = lambda i: down + .11 * (1 - abs((i % 6) / 3 - 1)) ** .62
    points, faces, uvs = [], [], []
    for i, x in enumerate(xs):
        for j in range(-rows, rows + 1):
            y = lower(i) * j / rows
            points.append((x, y, top(x, y) + thick))
        for j in (-rows, rows):
            y = lower(i) * j / rows
            points.append((x, y, top(x, y) - .03))
    w = 2 * rows + 3
    for i in range(n):
        for j in range(2 * rows):
            a = i * w + j
            line = (a, a + w, a + w + 1, a + 1)
            faces.append(line)
            uvs.append([(points[q][0], points[q][1] * math.sqrt(1 + tan * tan)) for q in line])
        for j, k in ((0, 2 * rows + 1), (2 * rows, 2 * rows + 2)):
            line = (i * w + k, i * w + w + k, i * w + w + j, i * w + j)
            line = line if j == 0 else line[::-1]
            faces.append(line)
            uvs.append([(points[q][0], points[q][2]) for q in line])
    for i in (0, n):                                        # the ends
        line = [i * w + j for j in range(2 * rows + 1)] + [i * w + 2 * rows + 2, i * w + 2 * rows + 1]
        line = line if i else line[::-1]
        faces.append(tuple(line))
        uvs.append([(points[q][1], points[q][2]) for q in line])
    coarse(sheet(surface, points, faces, uv=uvs))
    spot = lambda x, y: (x, y, top(x, y) + thick + .004)
    square = [(-.009, -.006), (.009, -.006), (.009, .006), (-.009, .006)]
    for side in (-1, 1):
        for y in (.12, .40):
            coarse(sweep("bark", [spot(-x1 + .03 + (2 * x1 - .06) * i / 24, side * (y + d.uniform(-.006, .006))) for i in range(25)], square))
        m = max(2, round(2 * x1 / each))
        for i in range(m):
            a, b = -x1 + .05 + (2 * x1 - .1) * i / m, -x1 + .05 + (2 * x1 - .1) * (i + 1) / m
            c = (a + b) / 2
            coarse(sweep("bark", [spot(a, side * .13), spot((a + c) / 2, side * .26), spot(c, side * .39), spot((b + c) / 2, side * .26), spot(b, side * .13)], square))


# ------------------------------------------------------------------------------------------------ frames

def post(x, y, z0, z1, wide=.22, deep=None, surface="oak", stone=.22, iron=True, chamfer=.018):
    """An oak post on a dressed stone, in an iron shoe. z0: the floor it stands on."""
    deep = deep or wide
    if stone:
        w, e = wide + .15, deep + .15
        ring = lambda k, z: [(x + sx * w / 2 * k, y + sy * e / 2 * k, z) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        rows = [ring(1, z0), ring(1, z0 + stone * .62), ring(.80, z0 + stone)]
        finish(raw([p for r in rows for p in r], [(3, 2, 1, 0), (8, 9, 10, 11)] + [(i * 4 + q, i * 4 + (q + 1) % 4, i * 4 + 4 + (q + 1) % 4, i * 4 + 4 + q) for i in range(2) for q in range(4)]),
               "stone_cut", None, .008, rounds=1, sharp=20)
    timber(surface, (x, y, z0 + stone), (x, y, z1), wide, deep, chamfer, min(.30, (z1 - z0) * .15))
    if iron:
        shoe(x, y, wide, deep, z0 + stone + .001, min(.17, wide * .8))


def tie(surface, a, b, wide=.16, high=.20, pegs=True, chamfer=.016):
    """A beam from a to b with pegs near its ends."""
    a, b = V(a), V(b)
    timber(surface, a, b, wide, high, chamfer, .22)
    if pegs:
        way = (b - a).normalized()
        side = way.cross(V((0, 0, 1))).normalized()
        for p in (a + way * .07, b - way * .07):
            for s in (-1, 1):
                for h in (-.035, .035):
                    peg(p + side * s * wide / 2 + V((0, 0, h)), side * s, .013)


def brace(corner, way, reach=.75, drop=.85, wide=.12, thick=.085, surface="oak"):
    """A curved brace that makes half a pointed arch with its twin across the opening. corner: where the face of the post meets the
    underside of the beam. way: (x, y), level, from the post along the beam."""
    way = V((way[0], way[1], 0)).normalized()
    line = quarter(reach - wide * .4, drop, 9)[0]
    outer = outward(line, wide)
    ring = [(x, z) for x, z in line] + [(reach + wide * .5, 0)] + [(max(0, x), min(0, z)) for x, z in outer[::-1]]
    turn = Matrix((way, V((0, 0, 1)), way.cross(V((0, 0, 1))))).transposed().to_4x4()
    ring = flat(ring)
    ring = ring if area(ring) > 0 else ring[::-1]
    thing = plate(surface, ring, thick, corner, turn, edge=.005, rounds=1, grain=1)
    side = way.cross(V((0, 0, 1)))
    low = min(line, key=lambda c: abs(c[1] + drop * .62))          # where its foot is wide enough for a peg
    for u, h in ((low[0] * .5, low[1]), (reach - .16, -.045)):
        for s in (-1, 1):
            peg(V(corner) + way * u + V((0, 0, h)) + side * s * thick / 2, side * s, .012)
    return thing


def truss(x, span, eaves, pitch, wood="oak", wide=.15, high=.20, king=True, arch=True, tie_=True):
    """A roof truss across y at x: tie beam, principals under the rafters, king post and arched braces. `eaves` as for the roof."""
    t = math.radians(pitch)
    under = (BOARD + RAFTER) / math.cos(t)
    top = eaves + span / 2 * math.tan(t) - under
    if tie_:
        tie(wood, (x, -span / 2 - .12, eaves - under - high / 2 + .05), (x, span / 2 + .12, eaves - under - high / 2 + .05), wide, high)
    z = eaves - under + .05
    for s in (-1, 1):
        a, b = V((x, s * (span / 2 - .02), z - .02)), V((x, s * .06, top - .10))
        beam(wood, a, b, wide * .8, high * .75, edge=.006, rounds=1)
    if king and tie_:
        timber(wood, (x, 0, z), (x, 0, top - .02), wide, wide, .014, .12)
        if arch:
            tall = top - z
            for s in (-1, 1):
                r = min(tall * .62, span * .24)
                line = [(s * (wide / 2 + r * (1 - math.cos(a))), z + tall * .16 + r * 1.05 * math.sin(a)) for a in (pi / 2 * i / 8 for i in range(9))]
                sweep(wood, [(x, y, h) for y, h in line if h < top - .1 - abs(y) * math.tan(t)], rect(wide * .55, .085), edge=.005, rounds=1)


def boards(outline, plane, thick=.032, each=.21, surface="oak", holes=(), upright=True, seed=4, cover_=False):
    """A flat wall of boards within a convex outline, with convex holes. plane: x along the wall, y up, z out of it; the front lies at z 0."""
    d = random.Random(seed)
    k = 0 if upright else 1
    a0, a1 = min(p[k] for p in outline), max(p[k] for p in outline)
    b0, b1 = min(p[1 - k] for p in outline) - .1, max(p[1 - k] for p in outline) + .1
    n = max(1, round((a1 - a0) / each))
    cuts = [a0] + [a0 + (a1 - a0) * (i + d.uniform(-.14, .14)) / n for i in range(1, n)] + [a1]
    for a, b in zip(cuts, cuts[1:]):
        strip = [(a + .0015, b0), (b - .0015, b0), (b - .0015, b1), (a + .0015, b1)] if upright else [(b0, a + .0015), (b1, a + .0015), (b1, b - .0015), (b0, b - .0015)]
        shape = clipped(strip, outline)
        if not shape:
            continue
        for piece in holed(shape, holes):
            if area(piece) > .002:
                plate(surface, piece, thick, turn=plane @ at((0, 0, -thick / 2 + d.uniform(-.003, 0))), edge=.0035, rounds=1, grain=1 if upright else 0)


def arch_hole(wide, low, spring, middle=0.0, sharp=1.0, steps=7, more=0.0):
    """A pointed opening as an outline that turns left."""
    line = pointed(wide, spring, steps, sharp)
    line = outward(line, more) if more else line
    w = wide / 2 + more
    return flat([(middle - w, low), (middle + w, low)] + [(middle + x, z) for x, z in line[::-1]])


def gable(x, span, eaves, pitch, face=1, low=None, surface="oak", holes=(), each=.21, thick=.032, frame=True):
    """The wall of boards under the end of a roof whose ridge runs along x, its outside at x. face 1 looks east, -1 west.
    low: where it begins, `eaves` minus a bit unless told. Coordinates of holes: y as seen from outside to the right, height."""
    t = math.radians(pitch)
    under = (BOARD + .02) / math.cos(t)
    low = eaves - .12 if low is None else low
    half = span / 2
    rise = lambda y: eaves - under + (half - abs(y)) * math.tan(t)
    outline = [(-half, low), (half, low), (half, max(low, rise(half))), (0, rise(0)), (-half, max(low, rise(half)))]
    plane = at((x, 0, 0), turned(0, 0, pi / 2 if face > 0 else -pi / 2) @ X90)
    boards(flat(outline), plane, thick, each, surface, holes)
    return plane


def filled(wide, high, plane, filling="brick_laid", wood="oak", posts=2, foot=0.0, arch=True, timber_=.16, deep=.20, holes=()):
    """A bay of a timber frame between two posts, filled with brick or lime plaster. plane: x along, y up, z out; its middle plane
    lies at z 0. arch: a pointed blind arch of oak in every field."""
    each = wide / posts
    if foot:
        with placed(turn=plane):
            n = max(1, round(wide / .75))
            for i in range(n):
                box("stone_cut", (wide / n - .004, foot, deep + .06), (-wide / 2 + wide * (i + .5) / n, foot / 2, 0), edge=.008, rounds=1, grain=0)
    outline = [(-wide / 2, foot), (wide / 2, foot), (wide / 2, high), (-wide / 2, high)]
    for piece in holed(outline, holes):
        plate(filling, piece, deep * .55, turn=plane, edge=0, grain=1)
    with placed(turn=plane):
        for i in range(1, posts):
            box(wood, (timber_, high - foot, deep), (-wide / 2 + each * i, (high + foot) / 2, 0), edge=.007, rounds=1, grain=1)
        if arch:
            for i in range(posts):
                m, w = -wide / 2 + each * (i + .5), each - timber_ - .02
                sharp = .80
                spring = max(foot, high - tip(w, 0, sharp) - .10)
                pointed_frame_flat(wood, w, foot, spring, .10, deep * .86, m, sharp)


def pointed_frame_flat(surface, wide, low, spring, band_, thick, middle, sharp=1.0):
    """Two curved timbers that lie in the plane x, y and meet in a point; the clear width is wide - 2 band_."""
    inner = pointed(wide - 2 * band_, spring, 8, sharp)
    outer = outward(inner, band_)
    half = len(inner) // 2
    for s in (-1, 1):
        a = [(-(wide / 2 - band_), low)] + inner[:half + 1]
        b = [(-wide / 2, low)] + [p for p in outer[:half + 1] if p[0] < -.002]
        crest = b[-1][1] + band_ * .15
        a[-1] = (-.0012, a[-1][1])
        shape = [(middle - s * x if s > 0 else middle + x, z) for x, z in a + [(-.0012, crest)] + b[::-1]]
        plate(surface, flat(shape if area(shape) > 0 else shape[::-1]), thick, edge=.006, rounds=1, grain=1)


def paving(x0, x1, y0, y1, top=.12, size=.95, surface="stone_cut", seed=5, border=.34):
    """A floor of dressed stone: a border of long stones, flagstones in half bond inside it. Its top lies at `top`."""
    d = random.Random(seed)
    slab = lambda a, b, c, e, less=0.0, high=top: box(surface, (b - a - .006, e - c - .006, high), ((a + b) / 2, (c + e) / 2, high / 2 - less), edge=.009, rounds=1, grain=0 if b - a > e - c else 1)
    for y in (y0, y1 - border):
        n = max(1, round((x1 - x0) / 1.25))
        for i in range(n):
            slab(x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1) / n, y, y + border, d.uniform(0, .003))
    for x in (x0, x1 - border):
        n = max(1, round((y1 - y0 - 2 * border) / 1.25))
        for i in range(n):
            a = y0 + border + (y1 - y0 - 2 * border) * i / n
            slab(x, x + border, a, a + (y1 - y0 - 2 * border) / n, d.uniform(0, .003))
    ax, bx, ay, by = x0 + border, x1 - border, y0 + border, y1 - border
    rows = max(1, round((by - ay) / (size * .72)))
    for r in range(rows):
        n = max(1, round((bx - ax) / size))
        shift = [ax] + [ax + (bx - ax) * (i + (.5 if r % 2 else 0) + d.uniform(-.06, .06)) / n for i in range(1 - r % 2, n)] + [bx]
        for a, b in zip(shift, shift[1:]):
            slab(a, b, ay + (by - ay) * r / rows, ay + (by - ay) * (r + 1) / rows, d.uniform(.002, .008))


def planks(x0, x1, y0, y1, top, thick=.045, each=.19, along="y", surface="oak", seed=6, nails=True):
    """A floor of planks on joists you add yourself."""
    d = random.Random(seed)
    wide = x1 - x0 if along == "y" else y1 - y0
    n = max(1, round(wide / each))
    for i in range(n):
        a, b = wide * i / n + .002, wide * (i + 1) / n - .002
        z = top - thick / 2 - d.uniform(0, .003)
        size = (b - a, y1 - y0, thick) if along == "y" else (x1 - x0, b - a, thick)
        m = (x0 + (a + b) / 2, (y0 + y1) / 2, z) if along == "y" else ((x0 + x1) / 2, y0 + (a + b) / 2, z)
        box(surface, size, m, edge=.004, rounds=1, grain=1 if along == "y" else 0)
        if nails:
            for s in (-1, 1):
                for q in (-.25, .25):
                    p = (m[0] + q * (b - a), (y0 + y1) / 2 + s * ((y1 - y0) / 2 - .06), z + thick / 2) if along == "y" else ((x0 + x1) / 2 + s * ((x1 - x0) / 2 - .06), m[1] + q * (b - a), z + thick / 2)
                    nail(p, (0, 0, 1), .013)


# ------------------------------------------------------------------------------------------------ goods and lamps

def sack(place, size=.55, turn=0.0, surface="linen", seed=1, lying=False):
    """A full sack, tied with rope. place: middle of its foot."""
    d = random.Random(seed)
    rows, sides = [(0, .30), (.03, .40), (.18, .47), (.42, .45), (.64, .34), (.76, .17), (.81, .085), (.86, .10), (.95, .17), (1.0, .19)], 14
    bulge = [d.uniform(-.05, .05) for _ in range(4)]
    points = []
    for z, r in rows:
        for q in range(sides):
            a = 2 * pi * q / sides
            k = 1 + (bulge[0] * math.sin(2 * a + 1) + bulge[1] * math.sin(3 * a + z * 4)) * (1 if z < .7 else .4) + (.16 * math.sin(7 * a) if z > .7 else .025 * math.sin(7 * a + z * 3))
            points.append((r * size * k * math.cos(a) * 1.08 + bulge[2] * z * size, r * size * k * math.sin(a) * .82 + bulge[3] * z * size, z * size * 1.25))
    n = len(rows)
    faces = [tuple(range(sides - 1, -1, -1))] + [(i * sides + q, i * sides + (q + 1) % sides, (i + 1) * sides + (q + 1) % sides, (i + 1) * sides + q) for i in range(n - 1) for q in range(sides)]
    faces.append(tuple(range((n - 1) * sides, n * sides)))
    with placed(place, turned(0, 0, turn) @ (turned(pi / 2 - .12) if lying else Matrix())):
        with placed((0, .36 * size if lying else 0, -.45 * size if lying else 0)):
            coarse(finish(raw(points, faces), surface, None, 0, grain=2))
            tie_ = [(bulge[2] * .8 * size + .098 * size * math.cos(a), bulge[3] * .8 * size + .080 * size * math.sin(a), 1.01 * size) for a in (2 * pi * i / 12 for i in range(12))]
            coarse(sweep("leather", tie_, .014 * size / .55, closed=True, round_=0))


def crate(place, size=(.70, .55, .50), turn=0.0, surface="oak", seed=1, lid=True):
    """A slatted crate with corner posts. place: middle of its foot."""
    w, d, h = size
    with placed(place, turned(0, 0, turn)):
        n = max(2, round(h / .16))
        for s in (-1, 1):
            for i in range(n):
                z = h * (i + .5) / n
                box(surface, (w - .004, .018, h / n - .008), (0, s * (d / 2 - .009), z), edge=.003, rounds=1, grain=0)
                box(surface, (.018, d - .040, h / n - .008), (s * (w / 2 - .009), 0, z), edge=.003, rounds=1, grain=1)
            for t in (-1, 1):
                box("oak_dark", (.050, .016, h), (s * (w / 2 - .025), t * (d / 2 + .008), h / 2), edge=.003, rounds=1, grain=2)
                nail((s * (w / 2 - .025), t * (d / 2 + .016), h * .25), (0, t, 0), .010)
                nail((s * (w / 2 - .025), t * (d / 2 + .016), h * .75), (0, t, 0), .010)
        if lid:
            m = max(2, round(d / .17))
            for i in range(m):
                box(surface, (w + .01, d / m - .005, .018), (0, -d / 2 + d * (i + .5) / m, h + .009), edge=.003, rounds=1, grain=0)
        else:
            box("oak_dark", (w - .04, d - .04, .02), (0, 0, .03), edge=0)


def barrel(place, radius=.29, high=.80, lying=None, surface="oak", staves=14):
    """A coopered barrel: staves, four hoops, sunken heads. place: middle of its foot, or of its underside when it lies.
    lying: the direction of its axis as an angle, or None."""
    turn = Matrix() if lying is None else turned(0, 0, lying) @ Y90
    middle = V((0, 0, 0)) if lying is None else turn @ V((-radius, 0, -high / 2))
    bulge = lambda z: radius * (1 - .17 * (2 * z / high - 1) ** 2)
    with placed(V(place) + (middle if lying is not None else V()), turn):
        zs = [0, high * .16, high * .5, high * .84, high]
        for i in range(staves):
            a, b = 2 * pi * i / staves + .008, 2 * pi * (i + 1) / staves - .008
            points = [(bulge(z) * math.cos(t), bulge(z) * math.sin(t), z) for z in zs for t in (a, (a + b) / 2, b)]
            faces = [(3 * k + q, 3 * k + q + 1, 3 * k + q + 4, 3 * k + q + 3) for k in range(4) for q in range(2)]
            inner = len(points)
            points += [((bulge(z) - .026) * math.cos(t), (bulge(z) - .026) * math.sin(t), z) for z in (0, high) for t in (a, b)]
            faces += [(inner, inner + 1, 2, 1, 0), (12, 13, 14, inner + 3, inner + 2)]
            coarse(finish(raw(points, faces), surface, None, 0, grain=2))
        for z in (high * .06, high * .27, high * .73, high * .94):
            r0, r1 = bulge(z - .02) + .004, bulge(z + .02) + .004
            coarse(lathe("iron_forged", [(r0 - .004, z - .020), (r0, z - .020), (r1, z + .020), (r1 - .004, z + .020)], sides=staves * 2))
        for z, up in ((.030, -1), (high - .030, 1)):
            disc = circle(bulge(z) - .024, staves)
            plate("oak_dark", disc, .02, (0, 0, z), edge=0, grain=0)


def basket(place, radius=.26, high=.34, surface="straw", rows=6, sides=16):
    """A woven basket: rows of osier round upright rods."""
    with placed(place):
        lathe(surface, [(0, .012), (radius * .74, .012), (radius * .97, high - .01), (radius * .93, high - .01), (radius * .72, .03), (0, .03)], sides=sides)
        for i in range(rows):
            z = .02 + (high - .03) * (i + .5) / rows
            r = radius * (.76 + .22 * z / high)
            line = [(math.cos(a) * (r + .006 * (-1) ** (q + i)), math.sin(a) * (r + .006 * (-1) ** (q + i)), z) for q, a in ((q, 2 * pi * q / (2 * sides)) for q in range(2 * sides))]
            coarse(sweep(surface, line, [(-.006, -high / rows * .42), (.006, -high / rows * .42), (.006, high / rows * .42), (-.006, high / rows * .42)], closed=True))
        coarse(lathe(surface, [(radius * .96, high - .015), (radius * 1.04, high - .008), (radius * 1.04, high + .012), (radius * .94, high + .012), (radius * .93, high - .012)], sides=sides))


def lantern(place, number=None, hang=.30, big=1.0):
    """A forged lantern of four pointed windows on a chain. place: the hook. With a number it gets the mark light_<number>."""
    x, y, z = place
    low = z - hang - .34 * big
    chain("iron_forged", (x, y, low + .34 * big), (x, y, z), .040, .0045)
    with placed((x, y, low)):
        w = .085 * big
        for sx in (-1, 1):
            for sy in (-1, 1):
                box("iron_forged", (.010, .010, .20 * big), (sx * w, sy * w, .115 * big), edge=.001, rounds=1)
        for h in (.010, .215):
            box("iron_forged", (2 * w + .026, 2 * w + .026, .012), (0, 0, h * big), edge=.002, rounds=1)
        for i in range(4):
            with placed(turn=turned(0, 0, pi / 2 * i)):
                pointed_frame("iron_forged", 2 * w - .012, .09 * big, .010, .006, (0, -w, .016 * big), X90, steps=5, edge=0)
        lathe("iron_forged", [(w * 1.42, .221 * big), (w * .8, .262 * big), (w * .34, .300 * big), (w * .22, .322 * big), (0, .325 * big)], sides=4, start=pi / 4, end=pi / 4 + 2 * pi)
        lathe("lime", [(0, .016 * big), (.020, .016 * big), (.020, .080 * big), (0, .083 * big)], sides=10)
        lathe("fire", [(0, .085 * big), (.009, .096 * big), (.010, .108 * big), (.004, .130 * big), (0, .142 * big)], sides=8)
    if number is not None:
        mark(f"light_{number}", (x, y, low + .11 * big))


# ------------------------------------------------------------------------------------------------ how full a store is

def fill_board(name, wide, high, rise, place, turn=None, surface="oak_dark", edge_="bronze", foot=.05):
    """The rising board of our stores: it hangs before the goods and goes up by `rise` as the store fills, so that they come
    into sight from the bottom up. place: middle of its lower edge when the store is empty. Behind it stands what
    it hides; above it leave `rise` metres free. x along the board, y up, front to z."""
    turn = turn if turn is not None else X90
    up = (turn @ V((0, 1, 0)))
    assert up.z > .99, "a fill board goes straight up"
    with moving(name, place, motion="level", axis="z", rise=round(rise, 4)):
        with placed(turn=turn):
            n = max(2, round(wide / .17))
            for i in range(n):
                a, b = -wide / 2 + wide * i / n + .001, -wide / 2 + wide * (i + 1) / n - .001
                box(surface, (b - a, high, .024), ((a + b) / 2, high / 2, 0), edge=.003, rounds=1, grain=1)
            for y in (foot, high - foot):
                box("iron_forged", (wide, .045, .007), (0, y, .0155), edge=.0015, rounds=1)
                for i in range(n):
                    nail((-wide / 2 + wide * (i + .5) / n, y, .019), (0, 0, 1), .012)
            box(edge_, (wide, .026, .034), (0, .012, 0), edge=.004, rounds=1)

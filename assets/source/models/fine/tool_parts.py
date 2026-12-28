"""What tools are put together from, docs/plan/TOOLS.md: every head, haft and binding as a part of its own. The game
puts them together in the hand, and the menus from the pictures that `tool_pictures.py` takes of them.

A tool lies in the x-y plane. Its haft comes up along y and ends in the eye of the head, which is at 0; blades look to
-x, and what a spade or a rod does lies above. All of one shape of haft fits all of its heads.

    HEADS[tool][head]()       in the material "metal", its ground edges in "edge"
    haft(shape, kind)
    binding(shape, kind)
"""
import math

import bpy
import bmesh
from mathutils import Matrix, Vector

import kit
from kit import V, box, circle, finish, lathe, pi, raw, rect, rod, sweep, turned, X90, Y90

METAL, EDGE = "metal", "edge"


# ------------------------------------------------------------------------------------------------ forged shapes

def loft(rings, surfaces=METAL, around=None, along=None, level=3, grain=None):
    """A skin over rings of equally many points, smooth like something that was hammered. `around` and `along` say how
    sharp the line of each ring and each point is, `surfaces` what each stretch between two rings is of."""
    count, long = len(rings[0]), len(rings)
    points = [V(p) for ring in rings for p in ring]
    faces = [(i * count + q, i * count + (q + 1) % count, (i + 1) * count + (q + 1) % count, (i + 1) * count + q)
             for i in range(long - 1) for q in range(count)]
    faces += [tuple(range(count - 1, -1, -1)), tuple(range((long - 1) * count, long * count))]
    mesh = raw(points, faces)
    names = [surfaces] * (long - 1) if isinstance(surfaces, str) else list(surfaces)
    kinds = list(dict.fromkeys(names))
    shape = bmesh.new()
    shape.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    sharp = shape.edges.layers.float.new("crease_edge")
    shape.verts.ensure_lookup_table()
    around, along = around or {}, along or {}
    for edge in shape.edges:
        a, b = sorted(v.index for v in edge.verts)
        if a // count == b // count:
            ring = a // count
            edge[sharp] = around.get(ring, around.get(ring - long, 0))
        else:
            edge[sharp] = along.get(a % count, 0) if isinstance(along, dict) else along
    shape.to_mesh(mesh)
    shape.free()
    thing = finish(mesh, METAL, edge=0, grain=grain)
    mesh.materials.clear()
    for kind in kinds:
        mesh.materials.append(bpy.data.materials.get(kind) or bpy.data.materials.new(kind))
    for i, face in enumerate(mesh.polygons):
        at = min(i // count, long - 2) if i < (long - 1) * count else (0 if i == (long - 1) * count else long - 2)
        face.material_index = kinds.index(names[at])
    soft = thing.modifiers.new("soft", "SUBSURF")
    soft.levels = soft.render_levels = level
    return thing


# Where the points of a blade's cut lie: how far up, and how thick there.
CUT = [(1, .45), (.82, .9), (.35, 1), (-.35, 1), (-.82, .9), (-1, .45)]


def blade(cuts, ground=1, **more):
    """cuts: (x, low, high, half as thick, how far the middle runs ahead). The last `ground` stretches are ground bright."""
    rings = []
    for x, low, high, thick, bow in cuts:
        half, mid = (high - low) / 2, (high + low) / 2
        side = [(x + bow * (1 - f * f), mid + f * half, z * thick) for f, z in CUT]
        rings.append(side + [(a, b, -c) for a, b, c in reversed(side)])
    of = [METAL] * (len(cuts) - 1 - ground) + [EDGE] * ground
    around = {len(cuts) - 1: 1, len(cuts) - 1 - ground: .9, 0: .6} if ground else {0: .6}
    along = {0: .55, 11: .55, 5: .55, 6: .55}
    return loft(rings, of, around, along, **more)


def arm(path, sizes, of=None, around=None, along=.5, corner=.72, **more):
    """A forged bar along a path in the plane: sizes are (half across the path, half as thick)."""
    path = [V((*p, 0)) for p in path]
    rings = []
    for i, (p, (h, t)) in enumerate(zip(path, sizes)):
        d = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        n = V((-d.y, d.x, 0))
        c = corner
        cut = [(1, c), (c, 1), (-c, 1), (-1, c), (-1, -c), (-c, -1), (c, -1), (1, -c)]
        rings.append([p + n * h * a + V((0, 0, t * b)) for a, b in cut])
    return loft(rings, of or METAL, around, {q: along for q in range(8)}, **more)


def eye(radius, low=-.036, high=.036, wide=1.32):
    """The part of a head that the haft goes through, with a collar below."""
    r = radius
    lathe(METAL, [(r * 1.02, low - .020), (r * 1.16, low - .019), (r * 1.18, low + .004), (r * wide, low + .010), (r * wide, high - .006),
                  (r * 1.16, high), (r * .98, high)], turn=turned(-pi / 2), sides=64, edge=.0012)


def pin(y, thick, size=.0042):
    """A rivet through the cheek of a head."""
    for s in (-1, 1):
        lathe(EDGE, [(0, -.001), (size * 1.25, 0), (size * 1.1, .0014), (size * .5, .0024), (0, .0026)], (0, y, s * thick),
              turned(0) if s > 0 else turned(pi), sides=24)


# ------------------------------------------------------------------------------------------------ heads

def felling():
    blade([(.047, -.027, .027, .0125, 0), (.040, -.031, .031, .0160, 0), (.020, -.035, .035, .0215, 0), (-.018, -.036, .036, .0215, 0),
           (-.038, -.032, .033, .0145, 0), (-.070, -.041, .040, .0102, -.002), (-.104, -.068, .053, .0072, -.008),
           (-.124, -.080, .060, .0052, -.012), (-.140, -.087, .065, .0003, -.015)])
    eye(.0165)
    pin(0, .0212)


def splitting():
    blade([(.086, -.026, .026, .0235, 0), (.080, -.031, .031, .0285, 0), (.058, -.031, .031, .0285, 0), (.042, -.027, .027, .0235, 0),
           (.022, -.034, .034, .0290, 0), (-.020, -.036, .036, .0300, 0), (-.052, -.037, .037, .0265, 0), (-.088, -.044, .042, .0185, -.003),
           (-.112, -.049, .046, .0110, -.006), (-.130, -.052, .049, .0004, -.008)])
    eye(.0175, -.036, .036, 1.5)
    for s in (-1, 1):       # ridges that throw the halves apart
        for y in (-.016, .016):
            arm([(-.036, y), (-.060, y * 1.05), (-.096, y * 1.15), (-.112, y * 1.2)], [(.0030, .0030), (.0046, .0052), (.0036, .0046), (.0008, .0010)],
                along=.2, corner=.8).matrix_world = Matrix.Translation((0, 0, s * .0232)) @ Matrix.Rotation(s * -.165, 4, "Y")


def hewing():
    blade([(.045, -.026, .026, .0130, 0), (.038, -.030, .030, .0165, 0), (.020, -.034, .034, .0215, 0), (-.018, -.034, .034, .0215, 0),
           (-.036, -.024, .026, .0140, 0), (-.054, -.030, .030, .0105, 0), (-.078, -.082, .062, .0080, 0), (-.100, -.118, .092, .0066, -.003),
           (-.126, -.132, .104, .0050, -.008), (-.146, -.138, .110, .0003, -.011)])
    eye(.0165)
    pin(0, .0212)


def notching():
    blade([(.018, -.030, .030, .0205, 0), (-.018, -.031, .031, .0205, 0), (-.038, -.022, .022, .0140, 0), (-.090, -.022, .022, .0110, 0),
           (-.140, -.026, .025, .0085, -.001), (-.176, -.030, .029, .0058, -.003), (-.196, -.033, .032, .0003, -.005)])
    arm([(.010, 0), (.040, .001), (.080, .002), (.118, -.001), (.146, -.007), (.160, -.012)],
        [(.024, .018), (.015, .013), (.0105, .0125), (.0078, .0135), (.0040, .0155), (.0004, .0170)], [METAL] * 4 + [EDGE], {4: .9, 5: 1})
    eye(.0165)
    pin(0, .0202)


def mining():
    left = [(-.018, .004), (-.050, .006), (-.110, .001), (-.170, -.014), (-.222, -.036), (-.250, -.051)]
    arm(left, [(.022, .0215), (.0165, .0170), (.0140, .0150), (.0110, .0165), (.0060, .0200), (.0004, .0225)], [METAL] * 4 + [EDGE], {4: .9, 5: 1})
    right = [(.018, .004), (.050, .006), (.110, .001), (.170, -.014), (.222, -.036), (.262, -.058)]
    arm(right, [(.022, .0215), (.0165, .0170), (.0135, .0140), (.0100, .0105), (.0060, .0062), (.0004, .0004)], [METAL] * 4 + [EDGE], {4: .8})
    arm([(-.030, .002), (-.016, .003), (.016, .003), (.030, .002)], [(.024, .020), (.028, .025), (.028, .025), (.024, .020)], around={0: .5, -1: .5})
    eye(.0175, -.030, .034, 1.25)
    pin(.003, .0245)


def breaking():
    arm([(.012, 0), (.034, 0), (.050, 0), (.098, 0), (.108, 0), (.126, 0), (.131, 0)],
        [(.027, .027), (.024, .024), (.027, .027), (.027, .027), (.033, .033), (.033, .033), (.029, .029)], [METAL] * 5 + [EDGE],
        {4: .5, 5: .6, 6: .8}, along=.75, corner=.60)
    arm([(-.012, 0), (-.040, 0), (-.080, -.002), (-.130, -.007), (-.168, -.014), (-.190, -.019)],
        [(.028, .027), (.0245, .0235), (.0215, .0225), (.0150, .0255), (.0080, .0285), (.0005, .0300)], [METAL] * 4 + [EDGE], {4: .9, 5: 1}, along=.65)
    arm([(-.026, 0), (-.014, 0), (.014, 0), (.026, 0)], [(.029, .028), (.033, .032), (.033, .032), (.029, .028)], around={0: .6, -1: .6})
    eye(.0185, -.034, .036, 1.3)
    pin(0, .0316)


def gad():
    arm([(-.012, 0), (-.044, 0), (-.110, 0), (-.200, -.001), (-.262, -.002), (-.312, -.003)],
        [(.019, .019), (.0142, .0142), (.0122, .0122), (.0094, .0094), (.0066, .0066), (.0004, .0004)], [METAL] * 4 + [EDGE], {4: .8}, along=.8, corner=.80)
    for x, r in ((-.050, .0205), (-.064, .0190), (-.150, .0142)):
        lathe(EDGE, [(r * .6, -.0035), (r, -.0025), (r, .0025), (r * .6, .0035)], (x, 0, 0), Y90, sides=48, edge=.0008)
    arm([(.012, 0), (.030, 0), (.044, 0), (.068, 0), (.074, 0)], [(.021, .021), (.0165, .0165), (.0205, .0205), (.0220, .0220), (.0190, .0190)],
        [METAL] * 3 + [EDGE], {2: .4, 3: .7, 4: .8}, along=.7, corner=.62)
    arm([(-.024, 0), (-.013, 0), (.013, 0), (.024, 0)], [(.022, .022), (.026, .025), (.026, .025), (.022, .022)], around={0: .6, -1: .6})
    eye(.0165, -.028, .030, 1.3)
    pin(0, .0246)


def feather():
    """Two thin leaves with a rib, for seams that a heavy pick would crush."""
    line = [(-.012, .004), (-.040, .012), (-.092, .016), (-.150, .004), (-.204, -.026), (-.240, -.058)]
    arm(line, [(.016, .0165), (.0092, .0105), (.0062, .0105), (.0050, .0170), (.0032, .0265), (.0003, .0180)], [METAL] * 3 + [EDGE] * 2, {3: .5, 5: 1}, along=.7)
    arm([(x, y + .0052) for x, y in line[1:5]], [(.0050, .0036), (.0046, .0034), (.0036, .0030), (.0010, .0012)], EDGE, along=.3)
    line = [(.012, .004), (.040, .012), (.096, .016), (.158, .002), (.216, -.034), (.258, -.076)]
    arm(line, [(.016, .0165), (.0092, .0100), (.0066, .0078), (.0052, .0058), (.0034, .0036), (.0003, .0003)], [METAL] * 4 + [EDGE], {4: .7}, along=.5)
    arm([(-.022, .002), (-.012, .003), (.012, .003), (.022, .002)], [(.018, .0165), (.0225, .0205), (.0225, .0205), (.018, .0165)], around={0: .6, -1: .6})
    eye(.0150, -.026, .028, 1.25)
    pin(.003, .0201)


def sheet(cuts, thick=.0016, hollow=.012, ground=1, lean=0.0):
    """The blade of a spade, from the socket out: (y, half as wide). Hollow across, and bent along."""
    across = (-1, -.72, -.3, .3, .72, 1)
    rings = []
    for y, wide in cuts:
        z = [hollow * (f * f - .5) * min(1, wide / .05) + lean * y * y for f in across]
        front = [(f * wide, y, h + thick) for f, h in zip(across, z)]
        rings.append(front + [(f * wide, y, h - thick) for f, h in reversed(list(zip(across, z)))])
    of = [METAL] * (len(cuts) - 1 - ground) + [EDGE] * ground
    return loft(rings, of, {0: .7, len(cuts) - 1: .8, len(cuts) - 1 - ground: .8}, {0: .8, 11: .8, 5: .8, 6: .8})


def socket(radius, up=.05, low=-.075):
    """What the haft of a spade or a fork sits in."""
    r = radius
    lathe(METAL, [(r * 1.02, low), (r * 1.20, low + .002), (r * 1.22, low + .010), (r * 1.14, low + .013), (r * 1.10, -.005), (r * .92, up * .6), (r * .42, up),
                  (0, up + .004)], turn=turned(-pi / 2), sides=56, edge=.0010)
    for y in (low + .026, -.012):
        lathe(EDGE, [(0, -.001), (.0040, 0), (.0034, .0016), (0, .0026)], (0, y, r * 1.115), sides=20)


def digging_head():
    sheet([(.036, .074), (.044, .094), (.075, .100), (.140, .102), (.195, .096), (.236, .080), (.268, .054), (.290, .024), (.299, .006)], ground=2, lean=-.10)
    arm([(0, -.02), (0, .05), (0, .110), (0, .165)], [(.0150, .0150), (.0110, .0100), (.0070, .0055), (.0012, .0012)], along=.2, corner=.9)
    for s in (-1, 1):       # where the foot stands
        arm([(s * .020, .037), (s * .050, .036), (s * .088, .037), (s * .100, .040)], [(.0044, .0044), (.0050, .0056), (.0050, .0056), (.0032, .0036)], along=.2)
    socket(.0170)


def slane():
    sheet([(.034, .036), (.042, .048), (.110, .050), (.200, .050), (.285, .049), (.318, .047)], hollow=.005, ground=1, lean=-.05)
    # the wing that cuts the second side of the brick at once
    rings = []
    for y, high in ((.128, .004), (.150, .034), (.210, .054), (.285, .060), (.318, .058)):
        z = -.05 * y * y
        rings.append([(.0485 + q, y, z + f * high) for q, f in ((-.0016, 0), (-.0016, .5), (-.0016, 1), (.0016, 1), (.0016, .5), (.0016, 0))])
    loft(rings, [METAL] * 3 + [EDGE], {0: .7, 3: .8, 4: .8}, {0: .7, 2: .8, 3: .8, 5: .7})
    arm([(0, -.02), (0, .05), (0, .120), (0, .200)], [(.0150, .0150), (.0100, .0095), (.0060, .0050), (.0010, .0010)], along=.2, corner=.9)
    for s in (-1, 1):
        arm([(s * .016, .035), (s * .030, .034), (s * .050, .037)], [(.0044, .0044), (.0050, .0054), (.0034, .0036)], along=.2)
    socket(.0170)


def riddle():
    """A scoop with a floor of wire: what is dug falls through, and what is worth keeping stays on it."""
    # half as wide, how high the wall stands and how far the floor has come down, from the haft to the lip
    rows = [(.036, .046, .060, 0), (.050, .078, .058, -.002), (.090, .098, .050, -.006), (.150, .104, .036, -.012), (.210, .103, .020, -.018),
            (.262, .100, .006, -.024)]
    floor = lambda y: -.024 * max(0, (y - .036) / .226) ** 1.2
    for s in (-1, 1):
        rings = []
        for y, wide, high, z in rows:
            line = [(-.0016, 0), (-.0010, .5), (-.0016, 1), (.0016, 1), (.0022, .5), (.0016, 0)]
            rings.append([(s * (wide + q + .006 * f), y, z + high * f) for q, f in line])
        loft(rings, METAL, {0: .8, -1: .8}, {0: .7, 2: .6, 3: .6, 5: .7})
        rim = smooth([(s * (wide + .006), y, z + high) for y, wide, high, z in rows], 8)
        sweep(METAL, rim, .0034, round_=2)
        foot = smooth([(s * wide, y, z) for y, wide, high, z in rows], 8)
        sweep(METAL, foot, .0040, round_=2)
        for y, wide, high, z in rows[2:5]:
            lathe(EDGE, [(0, 0), (.0042, 0), (.0034, .0016), (0, .0026)], (s * (wide + .0042), y, z + high * .5), turned(0, s * pi / 2), sides=20)
    back = [(-.046, .036, 0), (-.030, .030, 0), (0, .028, 0), (.030, .030, 0), (.046, .036, 0)]
    rings = [[(x * 1.02, y - .0016, 0), (x * 1.06, y - .0016, .030), (x * 1.13, y - .0016, .060), (x * 1.13, y + .0016, .060), (x * 1.06, y + .0016, .030),
              (x * 1.02, y + .0016, 0)] for x, y, _ in back]
    loft(rings, METAL, {0: .6, -1: .6}, {0: .7, 2: .6, 3: .6, 5: .7})
    sweep(METAL, smooth([(x * 1.13, y, .060) for x, y, _ in back], 6), .0034, round_=2)
    # the lip that goes into the ground
    lip = [[(x, y, floor(.262) + z) for x, y, z in ((x_, .250, -.0022), (x_, .272, -.0022), (x_, .300 - .10 * x_ * x_ / .1, -.0012), (x_, .300 - .10 * x_ * x_ / .1, -.0006),
            (x_, .272, .0022), (x_, .250, .0022))] for x_ in (-.101, -.07, -.03, .03, .07, .101)]
    thing = loft(lip, METAL, {0: .8, -1: .8}, {0: .8, 1: .3, 2: 1, 3: 1, 4: .3, 5: .8})
    thing.data.materials.append(bpy.data.materials.get(EDGE) or bpy.data.materials.new(EDGE))
    for i, face in enumerate(thing.data.polygons):
        if i < 5 * 6 and i % 6 in (1, 2, 3):
            face.material_index = 1
    sides_ = smooth([(wide, y, 0) for y, wide, _, _ in rows], 12)
    half = lambda y: min(sides_, key=lambda p: abs(p[1] - y))[0]
    gap = .0155
    for k in range(int(.206 / gap)):
        y = .050 + gap * k
        count = max(8, int(2 * half(y) / gap * 6))
        sweep(EDGE, [(x, y, floor(y) + .0013 * math.cos(pi * x / gap + pi * k)) for x in (-half(y) + 2 * half(y) * i / count for i in range(count + 1))], .00125, round_=1)
    for k in range(-6, 7):
        x = gap * k
        low = next((p[1] for p in sides_ if p[0] >= abs(x)), .05)
        line = [low + (.256 - low) * i / 90 for i in range(91)]
        sweep(EDGE, [(x, y, floor(y) - .0013 * math.cos(pi * (y - .050) / gap + pi * k)) for y in line], .00125, round_=1)
    for s in (-1, 1):       # two straps carry it
        arm([(s * .004, -.020), (s * .014, .018), (s * .040, .060), (s * .060, .120), (s * .064, .180)],
            [(.0075, .0050), (.0060, .0036), (.0050, .0026), (.0040, .0022), (.0010, .0012)], along=.4).location.z = -.006
    socket(.0170, .030)


def crescent(path, widths, thick=.0024, inside=1, ground=.42, level=2):
    """A curved blade: thick at its back, ground along the inside of the curve."""
    path = [V((*p, 0)) for p in path]
    rings = []
    for i, (p, w) in enumerate(zip(path, widths)):
        d = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        n = V((-d.y, d.x, 0)) * inside
        t = thick * min(1, w / .010)
        line = [(-.50, .7), (-.40, 1), (-.12, .55), (.5 - ground, .5)]
        front = [p + n * w * a + V((0, 0, t * b)) for a, b in line]
        rings.append(front + [p + n * w * .5] + [V((q.x, q.y, -q.z)) for q in reversed(front)])
    thing = loft(rings, METAL, {0: .6, len(path) - 1: 1}, {4: 1, 3: .85, 5: .85, 0: .4, 8: .4}, level=level)
    mesh = thing.data
    mesh.materials.append(bpy.data.materials.get(EDGE) or bpy.data.materials.new(EDGE))
    for i, face in enumerate(mesh.polygons):
        if i < (len(rings) - 1) * 9 and i % 9 in (3, 4):
            face.material_index = 1
    return thing


def ferrule(radius, low=-.040):
    r = radius
    lathe(METAL, [(r * 1.00, low), (r * 1.14, low + .001), (r * 1.16, low + .006), (r * 1.08, low + .009), (r * 1.06, -.010), (r * 1.14, -.007), (r * 1.12, -.001),
                  (r * .60, .004), (0, .005)], turn=turned(-pi / 2), sides=56, edge=.0008)


def reaping_head():
    r, c = .138, V((-.128, .100, 0))
    turn = [math.radians(-26 + 232 * i / 26) for i in range(27)]
    path = [(.004, -.004), (.007, .018)] + [(c.x + r * math.cos(a), c.y + r * math.sin(a)) for a in turn[1:]]
    wide = [.0130, .0150] + [.0170 + .0130 * math.sin(pi * min(1, i / 17)) ** .8 if i < 9 else .0300 * (1 - ((i - 8) / 18.5) ** 2.2) + .0010 for i in range(1, 27)]
    crescent(path, wide, inside=1)
    arm([(.002, -.020), (.003, -.004), (.006, .014), (.008, .030)], [(.0070, .0062), (.0066, .0056), (.0058, .0040), (.0030, .0020)], along=.3)
    ferrule(.0158)


def scythe():
    path = [(.020 - .600 * t, .010 + .046 * math.sin(pi * t * .82) - .118 * t ** 2.2) for t in (i / 24 for i in range(25))]
    wide = [.020 + .026 * min(1, i / 3) if i < 4 else .046 * (1 - ((i - 3) / 21.4) ** 2.6) + .0010 for i in range(25)]
    crescent(path, wide, thick=.0030, inside=1, ground=.30)
    arm([(.030, .000), (.022, .010), (-.050, .034), (-.150, .044)], [(.0070, .0062), (.0062, .0056), (.0040, .0042), (.0010, .0016)], along=.3)
    for y in (-.046, -.018):    # the ring and the wedge that hold it to the snath
        lathe(METAL, [(.0185, -.006), (.0222, -.005), (.0222, .005), (.0185, .006)], (0, y, 0), X90, sides=56, edge=.0010)
    arm([(.022, -.056), (.022, -.030), (.024, .002)], [(.0045, .0052), (.0050, .0056), (.0050, .0052)], EDGE, along=.6)
    ferrule(.0178, -.012)


def herding():
    """A short broad blade that parts skin and fleece, with a hook at its back that opens without cutting deep."""
    rows = [(.000, -.0090, .0085, .0026), (.020, -.0130, .0095, .0026), (.050, -.0270, .0110, .0025), (.085, -.0360, .0120, .0024),
            (.120, -.0360, .0105, .0022), (.150, -.0270, .0040, .0019), (.172, -.0130, -.0040, .0014), (.182, -.0072, -.0062, .0004)]
    rings = []
    for y, left, right, thick in rows:
        mid = left + (right - left) * .42
        front = [(right, y, thick * .7), (right - .002, y, thick), (mid, y, thick * .75)]
        rings.append(front + [(left, y, 0)] + [(a, b, -c) for a, b, c in reversed(front)])
    thing = loft(rings, METAL, {0: .6}, {3: 1, 2: .85, 4: .85, 0: .5, 6: .5})
    thing.data.materials.append(bpy.data.materials.get(EDGE) or bpy.data.materials.new(EDGE))
    for i, face in enumerate(thing.data.polygons):
        if i < 7 * 7 and i % 7 in (2, 3):
            face.material_index = 1
    crescent([(.006, .094), (.020, .102), (.031, .117), (.034, .134), (.028, .150), (.018, .157)], [.012, .0115, .0105, .0095, .0070, .0012], .0022, inside=1, ground=.45)
    ferrule(.0158)
    lathe(EDGE, [(0, -.0040), (.0036, -.0038), (.0036, .0038), (0, .0040)], (0, .014, 0), sides=24)


def gleaning():
    """A comb with a bow behind it: seeds and berries stay, the stalk goes through."""
    bow = [(.092 * math.sin(a), .058 - .020 * math.cos(a) * 1.0, 0) for a in (-1.35 + 2.7 * i / 20 for i in range(21))]
    sweep(METAL, bow, rect(.0075, .0105), edge=.0014)
    for i in range(15):
        a = -1.24 + 2.48 * i / 14
        x, y = .092 * math.sin(a), .058 - .020 * math.cos(a)
        long = .108 - .020 * abs(a) ** 2 / 1.5
        path = [(x * (1 + .10 * t), y + long * t, .024 * t * t) for t in (k / 8 for k in range(9))]
        rings = []
        for k, (px, py, pz) in enumerate(path):
            q = .0027 * (1 - .82 * (k / 8) ** 1.6)
            rings.append([(px + q * math.cos(b), py, pz + q * math.sin(b)) for b in (2 * pi * n / 8 for n in range(8))])
        loft(rings, [METAL] * 5 + [EDGE] * 3, {}, {}, level=1)
    for s in (-1, 1):
        sweep(METAL, [(0, .000, 0), (s * .010, .014, 0), (s * .036, .028, 0), (s * .062, .046, 0)], .0048)
    sweep(EDGE, [(x * .93, y + .012, .0075) for x, y, _ in bow[1:-1]], .0016)
    ferrule(.0158)


def forked():
    """It sings by itself where the ground answers."""
    gap = .026
    bend = [(-gap * math.cos(a), .074 - gap * math.sin(a) * 1.05, 0) for a in (pi * i / 20 for i in range(21))]
    tines = [(-gap * .86, .300, 0), (-gap, .20, 0), (-gap, .12, 0)] + bend + [(gap, .12, 0), (gap, .20, 0), (gap * .86, .300, 0)]
    sweep(METAL, tines, rect(.0088, .0130), edge=.0022)
    lathe(METAL, [(.0092, -.004), (.0066, .010), (.0056, .030), (.0088, .046), (.0060, .052), (0, .053)], turn=turned(-pi / 2), sides=40, edge=.0006)
    for s in (-1, 1):
        lathe(EDGE, [(0, -.010), (.0088, -.008), (.0108, 0), (.0088, .008), (0, .010)], (s * gap * .86, .304, 0), X90, sides=36, edge=.0006)
    coil([(0, .008 + .026 * t, 0) for t in (0, 1)], .0072, .0011, 11, EDGE)
    ferrule(.0158)


def needle():
    """A needle that swings in a ring with marks."""
    middle, r = V((0, .150, 0)), .096
    ring = [middle + V((r * math.cos(a), r * math.sin(a), 0)) for a in (2 * pi * i / 96 for i in range(96))]
    sweep(METAL, ring, rect(.0070, .0120), closed=True, edge=.0016)
    for i in range(36):
        a = 2 * pi * i / 36
        far = .018 if i % 9 == 0 else .010 if i % 3 == 0 else .006
        away = V((math.cos(a), math.sin(a), 0))
        rod(EDGE, middle + away * (r - .002), middle + away * (r - far), .0010 if i % 3 else .0015, sides=10, edge=0)
    way = math.radians(63)
    d = V((math.cos(way), math.sin(way), 0))
    line = [middle + d * s for s in (-.086, -.070, -.030, 0, .040, .090, .128)]
    arm([p[:2] for p in line], [(.0110, .0022), (.0075, .0026), (.0045, .0030), (.0066, .0034), (.0058, .0030), (.0034, .0022), (.0003, .0003)],
        [METAL] * 3 + [EDGE] * 3, {0: 1, 3: .5}, along=.8, corner=.3)
    rod(METAL, middle - V((r, 0, .0085)), middle + V((r, 0, -.0085)), .0024)
    lathe(EDGE, [(0, -.012), (.0060, -.011), (.0078, 0), (.0060, .008), (.0022, .011), (0, .013)], middle, sides=36, edge=.0005)
    lathe(METAL, [(.0098, -.004), (.0062, .010), (.0054, .034), (.0092, .046), (.0060, .055), (0, .057)], turn=turned(-pi / 2), sides=40, edge=.0006)
    ferrule(.0158)


def pendulum():
    """A bob on a chain that hangs from a crook."""
    crook = [(0, -.004, 0), (0, .10, 0), (0, .20, 0), (-.006, .238, 0), (-.026, .266, 0), (-.054, .276, 0), (-.082, .266, 0), (-.096, .244, 0)]
    fine = smooth(crook, 8)
    rings = []
    for i, p in enumerate(fine):
        t = i / (len(fine) - 1)
        q = .0078 * (1 - .52 * t)
        d = (V(fine[min(i + 1, len(fine) - 1)]) - V(fine[max(i - 1, 0)])).normalized()
        n = V((-d.y, d.x, 0))
        rings.append([V(p) + n * q * math.cos(b) + V((0, 0, q * math.sin(b))) for b in (2 * pi * k / 10 for k in range(10))])
    loft(rings, METAL, level=1)
    lathe(EDGE, [(0, -.007), (.0060, -.005), (.0072, 0), (.0060, .005), (0, .007)], (-.097, .241, 0), X90, sides=30)
    kit.chain(EDGE, (-.097, .234, 0), (-.097, .150, 0), .0135, .0013)
    lathe(METAL, [(0, .064), (.0040, .082), (.0170, .108), (.0205, .122), (.0185, .134), (.0090, .142), (.0050, .149), (0, .151)], (-.097, 0, 0), turned(-pi / 2),
          sides=60, edge=.0006)
    for y, r in ((.112, .0186), (.122, .0211)):
        lathe(EDGE, [(r - .002, -.0014), (r, -.0010), (r, .0010), (r - .002, .0014)], (-.097, y, 0), X90, sides=60, edge=.0003)
    coil([(0, .040, 0), (0, .066, 0)], .0076, .0011, 11, EDGE)
    ferrule(.0158)


def bell():
    """A small bell in a stirrup: what lies deep answers low."""
    wide = .066
    stirrup = [(0, -.004, 0), (0, .030, 0), (-.020, .048, 0), (-wide * .92, .070, 0), (-wide, .110, 0), (-wide, .190, 0), (-wide * .93, .226, 0)]
    for s in (-1, 1):
        sweep(METAL, smooth([(x * -s, y, z) for x, y, z in stirrup], 7), rect(.0076, .0110), edge=.0018)
    rod(EDGE, (-wide * 1.04, .212, 0), (wide * 1.04, .212, 0), .0038)
    for s in (-1, 1):
        lathe(EDGE, [(0, 0), (.0072, 0), (.0072, .006), (.0040, .009), (0, .010)], (s * wide * 1.02, .212, 0), Y90 if s > 0 else turned(0, -pi / 2), sides=30, edge=.0005)
    out = [(.0060, .204), (.0140, .199), (.0225, .184), (.0265, .160), (.0300, .136), (.0370, .112), (.0455, .100), (.0470, .096), (.0440, .094)]
    inner = [(.0390, .100), (.0290, .130), (.0240, .160), (.0190, .182), (0, .192)]
    lathe(METAL, [(0, .206), *out, *inner], turn=turned(-pi / 2), sides=80, edge=.0005)
    for y, r in ((.116, .0360), (.186, .0220)):
        lathe(EDGE, [(r - .001, -.0018), (r + .0012, -.0010), (r + .0012, .0010), (r - .001, .0018)], (0, y, 0), X90, sides=80, edge=.0003)
    rod(METAL, (0, .19, 0), (0, .092, 0), .0022)
    lathe(EDGE, [(0, -.011), (.0072, -.007), (.0092, 0), (.0072, .006), (0, .010)], (0, .084, 0), X90, sides=36)
    lathe(METAL, [(0, -.004), (.0090, -.003), (.0090, .010), (.0050, .014), (0, .014)], (0, .204, 0), X90, sides=36, edge=.0006)
    ferrule(.0158)


HEADS = {
    "axe": {"felling": felling, "splitting": splitting, "hewing": hewing, "notching": notching},
    "pick": {"mining": mining, "breaking": breaking, "gad": gad, "feather": feather},
    "spade": {"digging_head": digging_head, "slane": slane, "riddle": riddle},
    "sickle": {"reaping_head": reaping_head, "scythe": scythe, "herding": herding, "gleaning": gleaning},
    "rod": {"forked": forked, "needle": needle, "pendulum": pendulum, "bell": bell},
}


def shape_of(tool, head):
    """A scythe has a haft of its own."""
    return "scythe" if head == "scythe" else tool


# ------------------------------------------------------------------------------------------------ hafts

def smooth(points, steps):
    """A line through all of these points, with so many steps from one to the next."""
    p = [V(q) for q in points]
    p = [p[0] * 2 - p[1], *p, p[-1] * 2 - p[-2]]
    out = []
    for i in range(1, len(p) - 2):
        a, b, c, d = p[i - 1:i + 3]
        for k in range(steps):
            t = k / steps
            out.append(.5 * ((2 * b) + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return [q[:] for q in [*out, p[-2]]]


# From the top to the end of the grip: x, y, half as wide in the plane, half as thick.
LINES = {
    "axe": [(0, .046, .0150, .0118), (0, 0, .0152, .0122), (.001, -.10, .0138, .0112), (.004, -.22, .0140, .0112), (.006, -.34, .0146, .0116),
            (.000, -.44, .0148, .0118), (-.010, -.505, .0172, .0130), (-.017, -.535, .0214, .0140), (-.020, -.550, .0190, .0126)],
    "pick": [(0, .046, .0190, .0168), (0, .010, .0172, .0150), (0, -.06, .0148, .0128), (0, -.20, .0142, .0122), (0, -.40, .0146, .0126), (0, -.52, .0150, .0130),
             (0, -.575, .0178, .0150), (0, -.592, .0160, .0136)],
    "spade": [(0, -.012, .0160, .0160), (0, -.09, .0168, .0168), (0, -.20, .0154, .0154), (0, -.34, .0152, .0152), (0, -.435, .0146, .0146), (0, -.470, .0130, .0130)],
    "sickle": [(0, -.004, .0148, .0148), (0, -.036, .0154, .0154), (.001, -.062, .0186, .0176), (.002, -.092, .0194, .0184), (.001, -.122, .0168, .0160),
               (-.001, -.142, .0176, .0168), (-.002, -.158, .0212, .0202), (-.002, -.168, .0180, .0172)],
    "scythe": [(0, .004, .0168, .0160), (.000, -.08, .0174, .0166), (.018, -.24, .0168, .0160), (.030, -.40, .0166, .0158), (.018, -.56, .0166, .0158),
               (-.010, -.70, .0170, .0162), (-.022, -.80, .0184, .0176), (-.024, -.822, .0160, .0150)],
    "rod": [(0, -.004, .0148, .0148), (0, -.040, .0152, .0152), (0, -.070, .0174, .0174), (0, -.105, .0168, .0168), (0, -.150, .0146, .0146), (0, -.182, .0160, .0160),
            (0, -.196, .0190, .0190), (0, -.208, .0160, .0160)],
}
# Where the hands hold it, from the top of the binding to its end.
GRIPS = {"axe": (-.330, -.470), "pick": (-.360, -.510), "spade": (-.170, -.300), "sickle": (-.048, -.132), "scythe": (-.330, -.450), "rod": (-.054, -.146)}


def fine_line(shape, steps=10):
    """The line of a haft with its width at every step."""
    line = LINES[shape]
    path = smooth([(x, y, 0) for x, y, _, _ in line], steps)
    size = smooth([(a, b, 0) for _, _, a, b in line], steps)
    return [(V(p), s[0], s[1]) for p, s in zip(path, size)]


def turned_skin(shape, surface, cut, thinner=1.0, sides=48, level=1, steps=10, cap=True):
    """cut(share of the way, turn round the line) gives how far out the skin lies there, 1 for the plain oval."""
    line = fine_line(shape, steps)
    if cap:             # it ends round
        p, a, b = line[-1]
        d = (line[-1][0] - line[-2][0]).normalized()
        line += [(p + d * .0035, a * .80, b * .80), (p + d * .0058, a * .45, b * .45), (p + d * .0066, a * .12, b * .12)]
    points, run = [], [0.0]
    for i, (p, a, b) in enumerate(line):
        d = (line[min(i + 1, len(line) - 1)][0] - line[max(i - 1, 0)][0]).normalized()
        n = V((-d.y, d.x, 0))
        if i:
            run.append(run[-1] + (p - line[i - 1][0]).length)
        t = i / (len(line) - 1)
        # As thick as any other where the hand is, so that every grip fits it.
        held = window(-p.y, -GRIPS[shape][0] - .012, -GRIPS[shape][1] + .012, .012)
        for q in range(sides):
            w = 2 * pi * q / sides
            far = (thinner + (.98 - thinner) * held) * cut(t, w)
            points.append(p + n * a * far * math.cos(w) + V((0, 0, b * far * math.sin(w))))
    long = len(line)
    faces = [(i * sides + q, i * sides + (q + 1) % sides, (i + 1) * sides + (q + 1) % sides, (i + 1) * sides + q) for i in range(long - 1) for q in range(sides)]
    faces += [tuple(range(sides - 1, -1, -1)), tuple(range((long - 1) * sides, long * sides))]
    mesh = raw(points, faces)
    shape_ = bmesh.new()
    shape_.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape_, faces=shape_.faces)
    shape_.to_mesh(mesh)
    shape_.free()
    layer = mesh.uv_layers.new(name="UVMap")
    round_ = 2 * pi * line[len(line) // 2][1]
    for face in mesh.polygons:
        for loop in face.loop_indices:
            v = mesh.loops[loop].vertex_index
            i, q = divmod(v, sides)
            others = [mesh.loops[k].vertex_index % sides for k in face.loop_indices]
            q = sides if q == 0 and max(others) == sides - 1 and len(others) == 4 else q
            layer.data[loop].uv = (round_ * q / sides, run[i])
    thing = finish(mesh, surface, edge=0, uv=False)
    if level:
        soft = thing.modifiers.new("soft", "SUBSURF")
        soft.levels = soft.render_levels = level
    return thing


def along(shape, y):
    """The place on a haft at this height, the way it runs there, and how thick it is."""
    line = fine_line(shape, 16)
    i = min(range(1, len(line) - 1), key=lambda k: abs(line[k][0].y - y))
    return line[i][0], (line[i + 1][0] - line[i - 1][0]).normalized(), max(line[i][1], line[i][2])


def ring_on(shape, y, surface, out=1.12, wide=.006, soft=.0008):
    p, d, r = along(shape, y)
    turn = V((0, 0, 1)).rotation_difference(d).to_matrix().to_4x4()
    lathe(surface, [(r * .8, -wide / 2), (r * out, -wide / 2 + .0006), (r * out, wide / 2 - .0006), (r * .8, wide / 2)], p, turn, sides=48, edge=soft)


def fittings(shape, wood, metal):
    """What a haft has beside its stick: the crutch of a spade, the pegs of a snath, a wedge."""
    if shape == "spade":
        rod(wood, (-.062, -.492, 0), (.062, -.492, 0), .0148, sides=40, edge=.005)
        lathe(metal, [(.0128, -.040), (.0162, -.038), (.0162, -.010), (.0186, -.004), (.0186, .012), (.0128, .014)], (0, -.492, 0), turned(pi / 2), sides=48, edge=.001)
        for s in (-1, 1):
            lathe(metal, [(.0100, -.004), (.0162, -.003), (.0162, .003), (.0100, .004)], (s * .054, -.492, 0), Y90, sides=48, edge=.0008)
    elif shape == "scythe":
        for y, s in ((-.300, 1), (-.590, 1)):
            p, d, r = along(shape, y)
            ring_on(shape, y, metal, 1.22, .020, .0015)
            way = V((-s, .18, 0)).normalized()
            rod(wood, p + way * r * .8, p + way * (r + .030), .0085, sides=30, edge=.002)
            lathe(wood, [(.0086, 0), (.0118, .010), (.0128, .040), (.0112, .068), (.0130, .078), (.0110, .086), (0, .088)], p + way * (r + .014),
                  V((0, 0, 1)).rotation_difference(way).to_matrix().to_4x4(), sides=36)
    elif shape in ("axe", "pick") and wood.startswith("wood"):
        box(metal, (.0036, .0030, .0170), (0, .0465, 0), edge=.0006)


def haft(shape, kind):
    plain = lambda t, w: 1
    metal = {"iron": "haft_metal", "steel": "haft_metal", "brass": "haft_metal"}.get(kind, "fitting")
    if kind in ("oak", "birch", "pine"):
        facets = {"oak": 0, "birch": 8, "pine": 0}[kind]
        # birch keeps the flats of the drawknife, pine is a round stick
        cut = (lambda t, w: 1 - .030 * (1 - abs(math.cos(w * facets / 2)))) if facets else plain
        turned_skin(shape, "wood", cut, .94 if kind == "pine" else 1)
        fittings(shape, "wood", metal)
    elif kind == "carved":
        turned_skin(shape, "wood", lambda t, w: 1 + (.055 * math.cos(5 * w + t * 46) - .055) * window(t, .16, .86), sides=80, steps=24)
        fittings(shape, "wood", metal)
        for y in ends(shape, .13, .89):
            ring_on(shape, y, metal, 1.10, .007)
    elif kind == "iron":
        # a square bar, twisted where the smith had time
        def cut(t, w):
            q = w + 9.0 * max(0, min(1, (t - .30) / .34))
            return .82 / max(abs(math.cos(q)), abs(math.sin(q))) ** .82
        turned_skin(shape, metal, cut, .80, sides=64, steps=24)
        fittings(shape, metal, metal)
    elif kind == "steel":
        turned_skin(shape, metal, lambda t, w: 1 - (.045 * abs(math.sin(w * 9 + t * 70)) if .56 < t < .84 else 0), .84, sides=108, steps=30, level=0)
        fittings(shape, metal, metal)
        for y in ends(shape, .55, .85, .97):
            ring_on(shape, y, metal, .98, .005)
    elif kind == "brass":
        turned_skin(shape, metal, plain, .88)
        fittings(shape, metal, metal)
        for y in ends(shape, .10, .13, .50, .53, .93, .96):
            ring_on(shape, y, metal, 1.02, .0045, .0012)


def window(t, a, b, soft=.03):
    return max(0, min(1, (t - a) / soft, (b - t) / soft))


def ends(shape, *shares):
    top, low = LINES[shape][0][1], LINES[shape][-1][1]
    return [top + (low - top) * s for s in shares]


# ------------------------------------------------------------------------------------------------ bindings

def winding(shape, turns, out, start=0, per_turn=40, backwards=False, a=None, b=None):
    """A line that runs round the grip of a haft, `out` above its skin."""
    top, low = a or GRIPS[shape][0], b or GRIPS[shape][1]
    line = [one for one in fine_line(shape, 40) if low - .002 <= one[0].y <= top + .002]
    count, path = int(turns * per_turn), []
    for k in range(count + 1):
        s = k / count * (len(line) - 1)
        i = min(int(s), len(line) - 2)
        f = s - i
        (p, w, h), (q, w2, h2) = line[i], line[i + 1]
        d = (q - p).normalized()
        n = V((-d.y, d.x, 0))
        angle = (start + 2 * pi * turns * k / count) * (-1 if backwards else 1)
        path.append(p.lerp(q, f) + n * (w + (w2 - w) * f + out) * math.cos(angle) + V((0, 0, (h + (h2 - h) * f + out) * math.sin(angle))))
    return path


def coil(line, radius, wire, turns, surface):
    """A wire round a straight piece."""
    a, b = V(line[0]), V(line[1])
    d = (b - a).normalized()
    n = d.cross(V((0, 0, 1))).normalized()
    m = d.cross(n)
    count = turns * 24
    sweep(surface, [a.lerp(b, i / count) + n * radius * math.cos(2 * pi * i / 24) + m * radius * math.sin(2 * pi * i / 24) for i in range(count + 1)], wire, round_=0)


def ribbon(surface, path, shape, wide, thick, lift=0.0):
    """A flat strip that lies on the haft. One of its edges lies on the turn before."""
    line = fine_line(shape, 40)
    points, sides = [], [(-.5, 0), (-.46, 1), (.46, 1), (.5, 0)]
    for i, p in enumerate(path):
        near = min(line, key=lambda one: (one[0] - p).length_squared)[0]
        out = (p - near).normalized()
        d = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
        out = (out - d * out.dot(d)).normalized()
        across = d.cross(out)
        points += [p + across * wide * s + out * (thick * t + lift * (s + .5)) for s, t in sides]
    count = len(sides)
    faces = [(i * count + q, i * count + (q + 1) % count, (i + 1) * count + (q + 1) % count, (i + 1) * count + q) for i in range(len(path) - 1) for q in range(count)]
    faces += [tuple(range(count - 1, -1, -1)), tuple(range((len(path) - 1) * count, len(path) * count))]
    mesh = raw(points, faces)
    shape_ = bmesh.new()
    shape_.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape_, faces=shape_.faces)
    shape_.to_mesh(mesh)
    shape_.free()
    layer = mesh.uv_layers.new(name="UVMap")
    run = [0.0]
    for i in range(1, len(path)):
        run.append(run[-1] + (path[i] - path[i - 1]).length)
    for face in mesh.polygons:
        for loop in face.loop_indices:
            i, q = divmod(mesh.loops[loop].vertex_index, count)
            layer.data[loop].uv = (sides[q][0] * wide, run[i])
    return finish(mesh, surface, edge=0, uv=False)


def strands(path, surface, radius, many, twist):
    """A rope: some strands laid round a common line."""
    for s in range(many):
        line, away = [], None
        for i, p in enumerate(path):
            d = (path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]).normalized()
            away = (away - d * away.dot(d)).normalized() if away else d.orthogonal().normalized()
            other = d.cross(away)
            a = twist * i + 2 * pi * s / many
            line.append(p + (away * math.cos(a) + other * math.sin(a)) * radius * .52)
        sweep(surface, line, radius * .60, round_=1)


def binding(shape, kind):
    top, low = GRIPS[shape]
    long = top - low
    if kind == "rope":
        turns = max(5, round(long / .0088))
        strands(winding(shape, turns, .0036, per_turn=36), "rope", .0040, 3, .42)
    elif kind == "leather":
        turns = max(4, round(long / .0180))
        ribbon("leather", winding(shape, turns, .0006, per_turn=44), shape, .0215, .0020, .0016)
        for y in (top, low):
            ring_on(shape, y, "leather", 1.17, .0065, .0014)
    elif kind == "linen":
        turns = max(4, round(long / .0150))
        ribbon("linen", winding(shape, turns, .0004, per_turn=44), shape, .0230, .0012, .0011)
        ribbon("linen", winding(shape, 1.6, .0028, start=1.1, per_turn=60, a=low + long * .20, b=low + long * .10), shape, .0110, .0014, 0)
    elif kind == "wool":
        turns = max(4, round(long / .0112))
        strands(winding(shape, turns, .0046, per_turn=36), "wool", .0056, 2, .30)
    elif kind == "silk":
        ribbon("silk_under", winding(shape, max(5, round(long / .0125)), .0003, per_turn=40), shape, .0138, .0008, .0004)
        turns = max(2.5, round(long / .030) + .5)
        for back in (False, True):
            for start in (0, pi):
                ribbon("silk", winding(shape, turns, .0012 + .0012 * back, start=start, per_turn=60, backwards=back), shape, .0068, .0014, 0)
        for y in (top, low):
            ring_on(shape, y, "silk", 1.20, .0080, .0020)
    elif kind == "silver":
        sweep("silver", winding(shape, max(16, round(long / .0027)), .0011, per_turn=30), .00125, round_=0)
        for y in (top + .002, low - .002):
            ring_on(shape, y, "silver", 1.18, .0062, .0016)
    elif kind == "sky":
        turns = max(6, round(long / .0090))
        for start in (0, pi * .42):
            sweep("sky", winding(shape, turns, .0014, start=start, per_turn=36), .0017, round_=1)
        for back in (False, True):
            sweep("sky", winding(shape, 2, .0040 + .0008 * back, start=.6, per_turn=80, backwards=back), .0012, round_=1)
        for y in (top + .003, low - .003):
            ring_on(shape, y, "sky", 1.24, .0075, .0020)

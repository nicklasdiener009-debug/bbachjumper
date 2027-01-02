"""Fire and water: the brick firebox with its three pointed doors, the copper boiler on it, the coal's way in, and the
feed tank.

Coal drops from the belt's nose into a chute that slides it through the southern door onto a stepped grate. Water rises
from the pipe into a tank on oak legs, where a float shuts it off, and runs down into the boiler by its own weight.
"""
from parts import pipe_leg
from power.common import PIPE_R, belt_in, pipe, pipe_end

from parts.works import lumps

from .shapes import *
from .way import COAL

Y = -7.95                               # middle of fire, boiler and flue
WALL, INNER, TOP = 1.75, 1.40, 2.35
DOOR, SILL, SPRING = .78, .45, 1.02     # the fire doors: width, sill, where the arch begins
TANK = (-3.60, -8.85)
SOOT = [((0, Y - 1.9, 1.7), .8, .9), ((1.4, Y - 1.3, 1.7), .8, .9), ((-1.4, Y - 1.3, 1.7), .8, .9), ((0, Y - 1.4, .7), 1.3, .8)]
SIDES = (0, math.radians(52), -math.radians(52))
# the boiler's outline: a haystack, waisted above the fire
SHELL = [(1.46, 2.47), (1.50, 2.52), (1.57, 2.66), (1.615, 2.90), (1.625, 3.15), (1.60, 3.45), (1.545, 3.72), (1.45, 3.99), (1.32, 4.24), (1.15, 4.48), (.95, 4.70), (.72, 4.88), (.48, 5.00), (.24, 5.06)]


def make():
    firebox()
    fire()
    for a in SIDES:
        door(a)
    boiler()
    fittings()
    coal_way()
    tank()
    floor()
    lean()
    mark("fire_1", (0, Y - 1.25, 1.25))
    mark("fire_2", (.4, Y - .2, 1.30))


def floor():
    """Flagstones under the boiler house, up to the ring of the fire."""
    flags(-2.45, 2.70, -10.95, -5.55, lambda x, y: math.hypot(x, y - Y) > .9)


def facing(a, out=0.0, z=0.0):
    """x to the right as seen from outside, z up; -y looks away from the fire."""
    return at((0, Y, z), turned(0, 0, a)) @ at((0, -out, 0))


def firebox():
    with placed((0, Y, 0)):
        n = 14
        for i in range(n):
            lathe("stone_cut", [(1.30, 0), (1.98, 0), (1.98, .15), (1.90, .23), (1.30, .23), (1.30, 0)], sides=4, edge=.010, rounds=1, sharp=50, start=2 * pi * (i + .5) / n + .002, end=2 * pi * (i + 1.5) / n - .002)
        wall = lathe("brick_laid", [(INNER, .23), (WALL, .23), (WALL, TOP), (INNER, TOP), (INNER, .23)], sides=52)
        tools = []
        for a in SIDES:
            tools.append(plate("brick_laid", arch_outline(DOOR + .06, SILL - .02, SPRING, 1.0, 8), 1.2, tuple(turned(0, 0, a) @ V((0, -1.6, 0))), turned(0, 0, a) @ FRONT, edge=0))
        cut(wall, *tools)
        for i in range(n):              # moulded ring under the boiler
            lathe("stone_cut", [(1.36, TOP), (WALL + .02, TOP), (WALL + .12, TOP + .09), (WALL + .12, TOP + .16), (WALL + .06, TOP + .20), (1.52, TOP + .20), (1.44, TOP + .10), (1.36, TOP)], sides=4, edge=.007, rounds=1, sharp=50, start=2 * pi * i / n + .002, end=2 * pi * (i + 1) / n - .002)
        for z in (2.02,):
            lathe("iron_forged", [(WALL, z - .04), (WALL + .014, z - .038), (WALL + .014, z + .038), (WALL, z + .04)], sides=64)
            for a in (.6, 2.55):
                box("iron_forged", (.05, .12, .10), (WALL * math.cos(a) + .02 * math.cos(a), WALL * math.sin(a), z), turned(0, 0, a), edge=.004, rounds=1)
        # the flue to the stack: a brick vault
        vault = [(.50, 0), (.50, 1.35)] + [(.50 * math.cos(t), 1.35 + .50 * math.sin(t)) for t in (pi * i / 12 for i in range(1, 12))] + [(-.50, 1.35), (-.50, 0)]
        plate("brick_laid", vault, 1.36, (2.20, 0, 0), SIDE, edge=0, grain=1)
        for x in (1.86, 2.70):
            ring = [(p * 1.12, q + (.06 if q > 1.3 else 0)) for p, q in vault]
            plate("stone_cut", ring, .14, (x, 0, 0), SIDE, edge=.012, rounds=1)


def lump(place, size, surface, kind):
    """A piece of coal: a ball with flat breaks."""
    def build():
        mesh, shape, rnd = bpy.data.meshes.new("part"), bmesh.new(), random.Random(kind)
        bmesh.ops.create_icosphere(shape, subdivisions=1, radius=1)
        cuts = [(V((rnd.gauss(0, 1), rnd.gauss(0, 1), rnd.gauss(0, 1))).normalized(), rnd.uniform(.55, .85)) for _ in range(8)]
        for v in shape.verts:
            for n, d in cuts:
                v.co -= n * max(0, v.co.dot(n) - d)
        shape.to_mesh(mesh)
        shape.free()
        return finish(mesh, surface, edge=0, sharp=20)
    d = dice()
    kit._repeat(("coal", surface, kind), build, at(place, turned(d.random() * 6, d.random() * 6, d.random() * 6)) @ Matrix.Diagonal((size, size * d.uniform(.7, 1), size * d.uniform(.6, .9), 1)))


def fire():
    """A bed that glows, coals on it; in the south it comes down in steps."""
    d = dice()
    with placed((0, Y, 0)):
        lathe("fire", [(INNER, .74), (.9, .86), (0, .92)], sides=40)
        lathe("slate", [(INNER, .24), (INNER, .74)][::-1], sides=40)
        for i in range(96):
            r, a = (INNER - .08) * math.sqrt((i + .5) / 96), i * 2.39996
            lump((r * math.cos(a), r * math.sin(a), .90 - .10 * r), d.uniform(.055, .088), d.choice(("fire", "hot_red", "slate", "slate", "slate")), d.randrange(5))
        for k in range(5):
            box("iron_forged", (.72, .16, .03), (0, -1.66 + .09 * k, .47 + .065 * k), edge=.004, rounds=1)
        for i in range(18):
            y = d.uniform(-1.72, -1.30)
            lump((d.uniform(-.32, .32), y, .54 + (y + 1.72) * .75), d.uniform(.05, .08), "slate" if y < -1.55 else d.choice(("slate", "hot_red", "fire")), d.randrange(5))


def door(a):
    """A dressed stone frame, a cast one in it, and beside it the leaf, swung open on its two straps."""
    middle = a == 0
    with placed(facing(a, 1.68).translation, turned(0, 0, a)):
        high = SPRING - SILL
        foot = (0, 0, SILL)
        pointed_stones("stone_cut", DOOR + .10, SPRING, .20, .34, stones=5, edge=.008)
        for q in (-1, 1):
            for k in range(2):
                box("stone_cut", (.22 if k else .30, .34, high / 2 - .006), (q * (DOOR / 2 + .05 + (.11 if k else .15)), 0, SILL + high * (k + .5) / 2), edge=.009, rounds=1)
        box("stone_cut", (1.42, .46, SILL - .235), (0, -.03, .235 + (SILL - .235) / 2), edge=.010, rounds=1)
        pointed_frame("iron_cast", DOOR, SPRING - SILL, .052, .06, (0, -.15, SILL), FRONT, steps=9, edge=.006, rounds=1)
        if not middle:
            for i in range(5):              # bars across the sill keep the coals in
                box("iron_cast", (DOOR + .02, .030, .030), (0, -.03, SILL + .03 + .055 * i), edge=.005, rounds=1)
            hinge = V((-DOOR / 2 - .045, -.195, SILL))
            with placed(hinge, turned(0, 0, -math.radians(112))):
                leaf(DOOR)


def leaf(wide):
    """x runs from the hinge to the free side, the outside looks to -y."""
    line = [(x + wide / 2, z) for x, z in arch_outline(wide - .02, .01, SPRING - SILL, 1.0, 9)]
    slots = [[(x + wide / 2 + p, z) for x, z in arch_outline(.075, .16, .40, 1.0, 5)] for p in (-.17, 0, .17)]
    plate("iron_cast", line, .026, turn=FRONT, holes=slots, edge=.005, rounds=1)
    ring_ = [(x + wide / 2, -.013, z) for x, z in arch_outline(wide - .07, .035, SPRING - SILL, .97, 7)]
    sweep("iron_forged", ring_, rect(.012, .035), closed=True, edge=.003, rounds=1)
    for z in (.10, SPRING - SILL - .02):
        strap = [(-.03, -.022), (.42, -.016), (.50, -.030), (.56, 0), (.50, .030), (.42, .016), (-.03, .022)]
        plate("iron_forged", strap, .012, (0, -.022, z), FRONT, edge=.002, rounds=1)
        rod("iron_forged", (-.03, -.01, z - .045), (-.03, -.01, z + .045), .018, 12, edge=0)
        for x in (.09, .25, .39):
            stud((x, -.028, z), towards((0, -1, 0)), .013)
    ring_of("iron_forged", .035, .024, -.008, .008, (wide - .10, -.045, .30), FRONT, 16)


def around(z):
    """Radius of the shell at height z."""
    for (r0, z0), (r1, z1) in zip(SHELL, SHELL[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return SHELL[-1][0]


def boiler():
    with placed((0, Y, 0)):
        lathe("copper_old", SHELL + [(.0, 5.07)], sides=48)
        lathe("iron_forged", [(1.44, 2.46), (0, 2.60)], sides=32)
        n = 10
        for z in (2.62, 3.30, 4.12, 4.74):          # riveted courses
            r, r2 = around(z), around(z + .07)
            lathe("copper_old", [(r, z - .008), (r + .010, z), (r2 + .010, z + .07), (r2, z + .078)], sides=72)
            count = round(2 * pi * r / .125)
            slope = towards((1, 0, (r - r2) / .07))
            for i in range(count):
                a = 2 * pi * i / count
                spot = turned(0, 0, a)
                m = spot @ at(((r + r2) / 2 + .010, 0, z + .035), slope)
                stud(m.translation, m.to_3x3().to_4x4(), .017, "bronze")
        for i in range(n):                          # upright straps
            a = 2 * pi * (i + .5) / n
            line = [(turned(0, 0, a) @ V((r + .008, 0, z))) for r, z in SHELL[1:-1]]
            for p, q in zip(line, line[1:]):
                pass
            flat_bar(line, a)
            for z in (2.82, 2.98, 3.14, 3.50, 3.66, 3.82, 3.98, 4.30, 4.46, 4.62):
                r, r2 = around(z - .02), around(z + .02)
                m = turned(0, 0, a) @ at((around(z) + .014, 0, z), towards((1, 0, (r - r2) / .04)))
                stud(m.translation, m.to_3x3().to_4x4(), .017)


def flat_bar(line, a):
    """Flat iron up the shell, bent with it."""
    side = V((-math.sin(a), math.cos(a), 0))
    rings = []
    for i, p in enumerate(line):
        way = (line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)]).normalized()
        out = side.cross(way)
        wide = .040 - .014 * max(0, (p.z - 4.2) / .8)
        rings.append([p + side * wide - out * .004, p + side * wide + out * .008, p - side * wide + out * .008, p - side * wide - out * .004])
    drive_loft("iron_forged", rings)


def drive_loft(surface, rings):
    n = len(rings[0])
    mesh = raw([p for r in rings for p in r], [tuple(range(n)), tuple(range(n * len(rings) - 1, n * len(rings) - n - 1, -1))] + [(k * n + q, k * n + (q + 1) % n, k * n + n + (q + 1) % n, k * n + n + q) for k in range(len(rings) - 1) for q in range(n)])
    shape = bmesh.new()
    shape.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.to_mesh(mesh)
    shape.free()
    finish(mesh, surface, edge=.0025, rounds=1, grain=2)


def fittings():
    with placed((0, Y, 0)):
        # the turret where the steam gathers; the pipe of engine.py stands on it
        lathe("bronze", [(.36, 4.99), (.36, 5.05), (.30, 5.07), (.235, 5.10), (.225, 5.30), (.26, 5.33), (.26, 5.39), (.115, 5.39)], sides=36)
        for i in range(10):
            a = 2 * pi * i / 10
            drive.nut((.33 * math.cos(a), .33 * math.sin(a), 5.06), None, .030)
        # safety valve: a weight on a long lever holds it down
        a = math.radians(200)
        with placed((.80 * math.cos(a), .80 * math.sin(a), 4.80), turned(0, 0, a)):
            lathe("bronze", [(.13, -.02), (.13, .06), (.085, .08), (.075, .26), (.10, .28), (.10, .32), (.05, .33), (.05, .36), (.015, .37), (.015, .46), (0, .46)], sides=24)
            sweep("iron_forged", [(-.17, 0, .10), (-.17, 0, .50)], rect(.035, .022), edge=.003, rounds=1)
            sweep("iron_forged", [(-.10, 0, .10), (-.17, 0, .14)], rect(.035, .022), edge=.003, rounds=1)
            timber("iron_forged", (-.20, 0, .47), (.72, 0, .47), .018, .034, .002, .05)
            rod("iron_forged", (.62, 0, .47), (.62, 0, .36), .008, 8, edge=0)
            lathe("bronze", [(0, .12), (.05, .13), (.095, .18), (.10, .24), (.08, .30), (.03, .34), (.02, .37), (0, .37)], (.62, 0, 0), sides=24)
        # man hole in the south-east
        a = math.radians(-58)
        z = 3.82
        r = around(z)
        m = turned(0, 0, a) @ at((r + .005, 0, z), towards((1, 0, .42)))
        with placed(m.translation, m.to_3x3().to_4x4()):
            lathe("iron_cast", [(.235, -.06), (.235, .030), (.215, .040), (.17, .040), (.15, .055), (0, .065)], sides=32)
            for i in range(8):
                stud((.20 * math.cos(pi / 4 * i), .20 * math.sin(pi / 4 * i), .040), None, .022, "bronze")
            sweep("iron_forged", bent([(-.08, 0, .055), (-.08, 0, .11), (.08, 0, .11), (.08, 0, .055)], .03, 4), circle(.012, 8))
        # two cocks to try the height of the water
        for z, off in ((3.0, -.16), (3.42, .16)):
            a = math.radians(-112) + off * .4
            d = V((math.cos(a), math.sin(a), 0))
            p = d * around(z) + UP * z
            rod("bronze", p, p + d * .16, .022, 12, edge=0)
            lathe("bronze", [(0, -.055), (.020, -.055), (.034, -.02), (.034, .03), (.018, .045), (.014, .07), (0, .07)], p + d * .15, sides=12)
            box("bronze", (.12, .020, .014), p + d * .15 + UP * .075, turned(0, 0, a + .8), edge=.003, rounds=1)


def coal_way():
    """Belt, chute and the coal that slides down it."""
    long, end = 1.65, -10.35
    belt_in(12, long)
    top, low = V((0, -10.12, .78)), V((0, -9.42, .50))
    way = (low - top).normalized()
    up = V((1, 0, 0)).cross(way)
    up = up if up.z > 0 else -up
    turn = fit((1, 0, 0), way, V((1, 0, 0)).cross(way))
    wide, deep = .37, .012
    with placed(top, turn):
        long_ = (low - top).length
        s_ = 1 if (turn @ V((0, 0, 1))).z > 0 else -1
        plate("iron_forged", [(-wide - .13, -.02), (wide + .13, -.02), (wide, .30), (wide - .02, long_), (-wide + .02, long_), (-wide, .30)], deep, edge=.002, rounds=1)
        for i in range(16):
            y = dice().uniform(.02, long_ - .05)
            lump((dice().uniform(-.30, .30) * (1 - .2 * y), y, s_ * .045), dice().uniform(.04, .065), "slate", dice().randrange(5))
    for k, x in enumerate((-.17, 0, .16)):  # and the coal that goes in
        lumps(f"coal{k + 1}", 5, lambda u, x=x: (COAL(u)[0] + V((x, 0, 0)), *COAL(u)[1:]), .075, "slate", 3 + k)
    for q in (-1, 1):                       # its cheeks
        a = [V((q * .50, top.y - .02, .78)), V((q * .37, top.y + .30, .665)), V((q * .35, low.y, .50))]
        b = [V((q * .53, top.y - .02, 1.02)), V((q * .40, top.y + .30, .95)), V((q * .36, low.y - .16, .82))]
        side = V((q * .010, 0, 0))
        points = [p for c in (a, b) for p in c] + [p + side for c in (a, b) for p in c]
        faces = [(0, 1, 4, 3), (1, 2, 5, 4), (6, 9, 10, 7), (7, 10, 11, 8), (0, 6, 7, 1), (1, 7, 8, 2), (3, 4, 10, 9), (4, 5, 11, 10), (0, 3, 9, 6), (2, 8, 11, 5)]
        mesh = raw(points, faces)
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        finish(mesh, "iron_forged", edge=.002, rounds=1)
        sweep("iron_forged", [p + side * .5 for p in b], circle(.013, 8))
        # a forged leg
        sweep("iron_forged", bent([(q * .505, top.y + .03, .80), (q * .505, top.y + .03, .30), (q * .56, top.y + .03, .012)], .1, 4), rect(.030, .022), edge=.003, rounds=1)
        box("iron_forged", (.10, .08, .012), (q * .57, top.y + .03, .006), edge=.002, rounds=1)
    rod("iron_forged", (-.505, top.y + .03, .34), (.505, top.y + .03, .34), .011, 8, edge=0)
    sweep("iron_forged", [(-.505, top.y + .03, .755), (.505, top.y + .03, .755)], rect(.022, .030), edge=.003, rounds=1)


def tank():
    x, y = TANK
    r, low, high = .74, 4.42, 5.52
    pipe_end((-2.5, -12, 2.5), (0, -1, 0))
    rise, slim, y0 = -9.72, .105, -10.92        # behind the last joint the pipe goes on slimmer
    pipe([(-2.5, -11.86, 2.5), (-2.5, y0, 2.5)], rings=[((-2.5, -11.62, 2.5), (0, 1, 0))])
    lathe("bronze", [(PIPE_R - .01, -.05), (PIPE_R + .018, -.05), (PIPE_R + .020, 0), (PIPE_R + .010, .03), (.150, .13), (slim + .012, .19), (slim + .012, .25), (slim - .004, .26)], (-2.5, y0, 2.5), towards((0, 1, 0)), 40)
    pipe([(-2.5, y0 + .2, 2.5), (-2.5, rise, 2.5), (x, rise, 2.5), (x, rise, 5.76), (x, -9.24, 5.76), (x, -9.24, 5.42)], slim, .22,
         rings=[((-2.72, rise, 2.5), (1, 0, 0)), ((x, rise, 2.84), UP), ((x, rise, 4.15), UP), ((x, rise, 5.42), UP)], sides=24)
    sweep("iron_forged", [(x, rise + .10, 4.15), (x, y - .58, 4.15)], rect(.04, .05), edge=.003, rounds=1)
    with placed((-2.5, -11.25, 0)):
        pipe_leg.make()
    for q in (-1, 1):                       # frame of four oak posts with pointed braces
        for p in (-1, 1):
            foot, head = V((x + q * .66, y + p * .58, .16)), V((x + q * .56, y + p * .50, low - .34))
            stack("stone_cut", [(0, 0), (0, .10), (.03, .16)], .34, .34, (foot.x, foot.y, 0), edge=.008)
            timber("oak", foot, head, .135, .135, .018, .16)
        for z, k in ((low - .27, 0), (2.05, 1)):
            t = (z - .16) / (low - .5)
            wx, wy = .66 - .10 * t, .58 - .08 * t
            timber("oak", (x + q * wx, y - wy - .16 * (1 - k), z), (x + q * wx, y + wy + .16 * (1 - k), z), .12 - .03 * k, .14, .012, .10)
            timber("oak", (x - wx - (.0 if k else -.05), y + q * wy, z - .02), (x + wx - (.0 if k else .05), y + q * wy, z - .02), .10 - .02 * k, .13, .012, .10)
        for p in (-1, 1):
            bracket("iron_forged", .42, .62, .026, .030, (x + q * .505, y + p * .515, low - .36), fit((-q, 0, 0), UP, (0, q, 0)), edge=.003)
            bracket("iron_forged", .36, .62, .026, .030, (x + q * .575, y + p * .445, low - .36), fit((0, -p, 0), UP, (-p, 0, 0)), edge=.003)
    n = 5
    for i in range(n):
        box("oak", (1.52, 1.40 / n - .010, .045), (x, y - .70 + 1.40 * (i + .5) / n, low - .175), edge=.004, rounds=1)
    with placed((x, y, 0)):
        lathe("copper_old", [(.0, low - .15), (r - .05, low - .15), (r - .01, low - .13), (r, low - .09), (r, high - .03), (r + .022, high - .02), (r + .022, high), (r - .012, high), (r - .012, low), (0, low)], sides=56)
        lathe("liquid", [(r - .013, high - .20), (0, high - .20)], sides=32)
        for z in (low + .02, low + .50, high - .10):
            lathe("iron_forged", [(r, z - .030), (r + .012, z - .028), (r + .012, z + .028), (r, z + .030)], sides=56)
            for i in range(20):
                a = 2 * pi * i / 20
                stud(((r + .012) * math.cos(a), (r + .012) * math.sin(a), z), towards((math.cos(a), math.sin(a), 0)), .012, "bronze")
        # the float on its arm shuts the water off
        rod("bronze", (.0, -.22, high - .10), (.18, .30, high - .13), .010, 8, edge=0)
        lathe("copper", [(.12 * math.sin(q), -.12 * math.cos(q)) for q in (pi * i / 10 for i in range(11))], (.20, .36, high - .15), sides=20)
        lathe("bronze", [(.20, -.07), (.215, -.07), (.215, .0), (.20, .0)], (0, -.37, high - .10), sides=28)
        # brass scale outside: how deep the water stands
        a = math.radians(-120)
        with placed((0, 0, 0), turned(0, 0, a + pi / 2)):
            plate("brass", [(-.045, low + .06), (.045, low + .06), (.045, high - .20), (0, high - .13), (-.045, high - .20)], .010, (0, -r - .018, 0), FRONT, edge=.002, rounds=1)
            for i in range(9):
                box("iron_forged", (.05 if i % 4 else .075, .004, .008), (0, -r - .024, low + .12 + .085 * i), edge=0)
    # feed pipe: down, and level into the boiler
    p = V((x + .40, y + .22, 0))
    z = 3.18
    into = V((-math.sqrt(1.60 ** 2 - (p.y - Y) ** 2) + .02, p.y, z))
    sweep("copper_old", bent([p + UP * (low - .12), p + UP * z, into], .20, 8), circle(.062, 20))
    for q, way in ((p + UP * 3.75, UP), (V((-2.50, p.y, z)), V((1, 0, 0))), (into - V((.05, 0, 0)), V((1, 0, 0)))):
        lathe("bronze", [(.06, -.022), (.10, -.022), (.10, .022), (.06, .022)], q, towards(way), 20)
    # a cock in it
    c = V((-2.16, p.y, z))
    lathe("bronze", [(0, -.10), (.055, -.10), (.075, -.05), (.075, .06), (.045, .10), (.030, .16), (0, .16)], c, sides=20)
    box("iron_forged", (.03, .26, .022), c + UP * .165, edge=.004, rounds=1)

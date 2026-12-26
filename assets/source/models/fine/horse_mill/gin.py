"""What turns with the horse: the upright post in its stone footstep, the crown wheel with its 96 wooden cogs, the long
sweep and the light pole that leads the horse.

The horse pulls at the end of the sweep. Two twisted drag rods take the pull straight up to the rim of the crown wheel, so
the post only has to stand upright. Eight arms carry the rim, each with a rib from the post, like the ribs of a vault.
"""
from hearth import drive
from hearth import frame as smith
from horse_mill.sizes import *
from parts.shared import *

UP = V((0, 0, 1))
HALF = .165                                     # half the post, over its flats
ARM = (2.355, 2.470)                            # the arms lie under the rim
STEP = 2 * pi / COGS
SHIFT = pi + STEP / 2                           # beside the line to the pinion stands a cog on each side
ARMS = pi + STEP * round((SWEEP_AT + pi / 8 - pi) / STEP)       # the arms lie between two cogs
ROOT, TIP = 1.60, 1.045                         # height of the sweep's middle line at the post and at its hook
RODS = 2.22                                     # where the drag rods hold the sweep


def eight_sided(half, sides=8):
    return circle(half / math.cos(pi / sides), sides, start=pi / sides)


def post():
    low, high = .66, 2.70
    rows = [(low, .125), (low + .03, .150), (low + .10, HALF - .002), (low + .11, HALF), (high - .07, HALF), (high - .06, HALF - .006), (high, .130)]
    smith.loft("oak", [[(x, y, z) for x, y in eight_sided(r)] for z, r in rows], edge=.003, grain=2)
    for z, h in ((.80, .050), (1.42, .042), (1.79, .042), (2.27, .050), (2.61, .060)):         # shrunk hoops
        plate("iron_forged", eight_sided(HALF + .009), h, (0, 0, z), holes=[eight_sided(HALF - .001)], edge=.002, rounds=1)
    lathe("steel", [(0, .500), (.036, .505), (.042, .515), (.042, .640), (.095, .645), (.100, .652), (.100, .662), (0, .662)], sides=28)
    lathe("iron_forged", [(0, high), (.105, high), (.105, high + .012), (.062, high + .018), (.058, high + .040), (.039, high + .046), (.039, 2.985), (.030, 2.995), (0, 2.995)], sides=28)


def rib(way):
    """A curved strut of oak from the post up to an arm."""
    reach, drop, band = 1.02, .56, .058
    line = quarter(reach, drop, 12)[0]
    out = outward(line, band)
    top = -.001
    shape = flat([(max(x, 0), z) for x, z in out if x <= 0 or z <= top] + [(reach, top)] + [(x + band * .9, z - band * .55) for x, z in line[::-1] if z - band * .55 > -drop and x + band * .9 < reach + .06])
    with placed((0, 0, 0), turned(0, 0, way)):
        plate("oak", shape if area(shape) > 0 else shape[::-1], .058, (HALF - .001, 0, ARM[0]), FRONT, edge=.004, rounds=1, grain=0)
        for s in (-1, 1):
            peg((HALF + .034, s * .029, ARM[0] - .47), (0, s, 0), .010, .005)
            peg((HALF + .82, s * .029, ARM[0] - .030), (0, s, 0), .010, .005)


def wheel():
    mid, high = sum(ARM) / 2, ARM[1] - ARM[0]
    for i in range(8):
        way = ARMS + pi / 4 * i
        with placed((0, 0, 0), turned(0, 0, way)):
            timber("oak", (HALF - .004, 0, mid), (RIM[1] - .012, 0, mid), .085, high, .014, .22)
            for r in (1.845, 1.955):            # bolts that hold the rim on the arm
                drive.bolt((r, 0, FELLOE[1]), None, .024)
                drive.nut((r, 0, ARM[0]), towards((0, 0, -1)), .022)
            drive.bolt((.265, 0, ARM[1] + .010), None, .022)
        rib(way)
        # between two arms a pointed arch, lying: it keeps the rim round
        with placed((0, 0, 0), turned(0, 0, way + pi / 8 - pi / 2)):
            wide, band = .730, .052
            spring = RIM[0] + .012 - tip(wide + 2 * band, 0)
            line = pointed(wide, spring, 10)
            foot = lambda x: (abs(x) + .047 / math.cos(pi / 8)) / math.tan(pi / 8)       # the side of the arm there
            inner = line
            outer = outward(line, band)
            a, b = (-(wide / 2), foot(wide / 2)), (-(wide / 2 + band), foot(wide / 2 + band))
            shape = [b] + [p for p in outer if p[1] > b[1]] + [(-b[0], b[1]), (-a[0], a[1])] + [p for p in inner[::-1] if p[1] > a[1]] + [a]
            plate("oak_dark", flat(shape)[::-1], .062, (0, 0, ARM[1] - .036), edge=.004, rounds=1, grain=1)
    # a forged ring over the arms at the post
    plate("iron_forged", circle(.330, 48), .010, (0, 0, ARM[1] + .005), holes=[eight_sided(HALF - .001)], edge=.002, rounds=1)
    # two bands of bronze on the rim, before and behind the cogs: they draw the wheel's round from far off
    for r0, r1 in ((RIM[0] + .006, RIM[0] + .062), (RIM[1] - .062, RIM[1] - .006)):
        lathe("bronze", [(r0, FELLOE[1] - .004), (r0, FELLOE[1] + .006), (r1, FELLOE[1] + .006), (r1, FELLOE[1] - .004)][::-1], sides=96, edge=0)
    # the rim: two layers of eight felloes, their joints beside each other
    half = (FELLOE[1] - FELLOE[0]) / 2
    for layer, surface in ((0, "oak"), (1, "oak")):
        for i in range(8):
            a = ARMS + pi / 4 * (i + .5 * layer)
            g = .0012
            r0, r1 = RIM[0] + .008 * layer, RIM[1] - .008 * layer
            ring = [(r1 * math.cos(q), r1 * math.sin(q)) for q in (a + g + (pi / 4 - 2 * g) * j / 12 for j in range(13))]
            ring += [(r0 * math.cos(q), r0 * math.sin(q)) for q in (a + pi / 4 - g - (pi / 4 - 2 * g) * j / 12 for j in range(13))]
            plate(surface, ring, half - .001, (0, 0, FELLOE[0] + half * (layer + .5)), edge=.004, rounds=1, grain=1)
            for q in (.05, pi / 4 - .05):       # forged pins beside each joint
                for r in (RIM[0] + .045, RIM[1] - .045):
                    drive.nail((r * math.cos(a + q), r * math.sin(a + q), FELLOE[1 if layer else 0]), None if layer else towards((0, 0, -1)), .020)
    for r, s in ((RIM[1], 1), (RIM[0], -1)):    # iron tyres on both layers' joint
        lathe("iron_forged", [(r, FELLOE[0] + .018), (r + s * .005, FELLOE[0] + .018), (r + s * .005, FELLOE[0] + .056), (r, FELLOE[0] + .056)][::s], sides=96)


def cogs():
    wide = .054
    flank = [(.031, FELLOE[1] - .002), (.031, PITCH - .004), (.0285, PITCH + .012), (.0215, PITCH + .026), (.012, COG_TOP), (-.012, COG_TOP), (-.0215, PITCH + .026), (-.0285, PITCH + .012), (-.031, PITCH - .004), (-.031, FELLOE[1] - .002)]

    def one():
        n = len(flank)
        points = [(-wide, y, z) for y, z in flank] + [(wide, y, z) for y, z in flank]
        mesh = raw(points, [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))] + [(q, (q + 1) % n, (q + 1) % n + n, q + n) for q in range(n - 1)])
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        return finish(mesh, "oak_dark", None, .003, rounds=1, grain=2)
    places = [turned(0, 0, SHIFT + STEP * i) @ at((CROWN, 0, 0)) for i in range(COGS)]
    many(one, places)
    # their tails below the rim, each with its pin
    many(lambda: box("oak_dark", (.050, .026, .036), edge=.004, rounds=1), [p @ at((0, 0, FELLOE[0] - .015)) for p in places])


def section(wide, high, c):
    return smith.eight(wide, high, c)


def sweep_():
    """The long beam: thick where it goes through the post, drawn slim to the hook."""
    line = lambda r: ROOT + (TIP - ROOT) * r / SWEEP
    with placed((0, 0, 0), turned(0, 0, SWEEP_AT)):
        rows = [(-.44, .100, .120, .006), (-.41, .118, .138, .006), (HALF + .06, .120, .180, .006), (HALF + .16, .120, .182, .024)]
        rows += [(r, .120 - .034 * t, .182 - .078 * t, .024 - .008 * t) for t in (i / 8 for i in range(1, 8)) for r in (HALF + .16 + (SWEEP - .30 - HALF) * t,)]
        rows += [(SWEEP - .13, .084, .100, .005), (SWEEP + .02, .080, .096, .005)]
        smith.loft("oak", [[(r, x, line(r) + z) for x, z in section(w, h, c)] for r, w, h, c in rows], edge=.0025, grain=0)
        smith.key((-.245, 0, line(-.245)), (0, 0, -1), (1, 0, 0), .27, .040, .016)
        tilt = turned(0, math.atan2(ROOT - TIP, SWEEP), 0)
        for r, w, h, thick, wide in ((HALF + .10, .120, .181, .007, .045), (RODS, .1015, .139, .008, .060), (SWEEP - .10, .084, .100, .006, .035), (SWEEP - .005, .081, .097, .007, .045)):
            with placed((r, 0, line(r)), tilt):
                plate("iron_forged", rect(h + 2 * thick, w + 2 * thick), wide, (0, 0, 0), Y90, holes=[rect(h - .002, w - .002)], edge=.002, rounds=1)
        # drag rods and stay
        spot = V((RODS, 0, line(RODS) + .080))
        for s in (-1, 1):
            a = s * .30
            end = V((1.90 * math.cos(a), 1.90 * math.sin(a), FELLOE[0] - .040))
            start = spot + V((0, s * .066, -.045))
            way = (end - start).normalized()
            for p, q in ((start, start + way * .16), (end, end - way * .16)):       # flat eyes at both ends
                smith.loft("iron_forged", [[V(p) + V((0, 1, 0)) * y + V((1, 0, 0)) * x for x, y in rect(*k)] for p, k in ((p, (.040, .010)), (p.lerp(q, .5), (.034, .011)), (q, (.019, .019)))], edge=.001)
            smith.twisted("iron_forged", start + way * .155, end - way * .155, .0185, 3.0)
            drive.nut(start + V((0, s * .006, 0)), towards((0, s, 0)), .024)
            box("iron_forged", (.090, .110, .010), (end.x, end.y, FELLOE[0] - .005), turned(0, 0, a), edge=.002, rounds=1)
            for t in (-1, 1):                   # a forged fork under the rim
                box("iron_forged", (.052, .008, .058), end + V((0, t * .010, .006)), edge=.002, rounds=1)
                drive.nail((end.x, end.y + t * .040, FELLOE[0] - .010), towards((0, 0, -1)), .018)
            drive.nut(end + V((0, .014, -.004)), towards((0, 1, 0)), .020)
        top = V((HALF + .012, 0, 2.27))
        for s in (-1, 1):
            sweep("iron_forged", [top + V((.004, s * .016, 0)), top + V((.05, s * .013, -.035)), spot + V((-.10, s * .013, .050)), spot + V((-.030, s * .013, .012))], rect(.007, .024), edge=.001, rounds=1)
        for t in (.25, .5, .75):                # rivets through the double stay
            p = (top + V((.05, 0, -.035))).lerp(spot + V((-.10, 0, .050)), t)
            for s in (-1, 1):
                drive.rivet(p + V((0, s * .0165, 0)), towards((0, s, 0)), .010)
        drive.nut(top + V((.012, .022, -.006)), towards((0, 1, 0)), .020)
        box("iron_forged", (.050, .062, .050), top + V((-.006, 0, 0)), edge=.004, rounds=1)
        for s in (-1, 1):
            box("iron_forged", (.052, .008, .064), spot + V((-.036, s * .022, .012)), edge=.002, rounds=1)


def lead_pole():
    """An ash pole that goes before the horse; the lead hangs from its end."""
    way = STAND - math.atan2(1.62, 2.50)
    with placed((0, 0, 0), turned(0, 0, way)):
        a, b = V((HALF + .02, 0, 1.79)), V((2.98, 0, 1.63))
        sweep("oak", [a.lerp(b, i / 8) for i in range(9)], .024, round_=1)
        tube("iron_forged", a.lerp(b, .0), a.lerp(b, .055), .031, .023, 16, .002)
        plate("iron_forged", [(-.085, -.020), (.085, -.020), (.100, 0), (.085, .020), (-.085, .020), (-.100, 0)], .010, (HALF + .014, 0, 1.79), SIDE @ turned(0, 0, pi / 2), edge=.002, rounds=1)
        for s in (-1, 1):
            drive.nail((HALF + .019, 0, 1.79 + s * .066), towards((1, 0, 0)), .018)
        tube("iron_forged", a.lerp(b, .96), a.lerp(b, 1.004), .028, .020, 16, .002)
        sweep("iron_forged", [b + V((.022 + .022 * math.cos(t), 0, -.004 + .022 * math.sin(t))) for t in (2 * pi * i / 14 for i in range(14))], .0045, closed=True, round_=0)
        rod("iron_forged", (HALF + .010, 0, 2.27), a.lerp(b, .46) + UP * .026, .0075, 8, edge=0)
        with placed(a.lerp(b, .46)):
            lathe("iron_forged", [(.023, -.016), (.030, -.016), (.030, .016), (.023, .016)], turn=towards(b - a), sides=16)


def make():
    with moving("sweep", spin="z", ratio=RATIO):
        post()
        wheel()
        cogs()
        sweep_()
        lead_pole()

"""An open copper vat hangs in a round furnace of brick. What is to be rendered comes on the belt from the south, a chain of
buckets lifts it over the rim, two pipes pour in water and tar. A paddle of oak goes round slowly and pushes the thick broth
through a mouth in the north, down a chute to the belt; what stays liquid leaves by the pipe beside it. A copper hood on four
posts takes up the vapour and the smoke of the fire.

The drive shaft ends on either side of the furnace: the western end turns a standing shaft and, under the hood, the great
crown wheel of the paddle, the eastern one drives the chain by a leather belt. The ways of all goods are in way.py.
"""
import random

from parts.house import brace, post, tie
from parts.machine import *
from parts.works import *
from power.common import bearing, pipe, pipe_end
from rendering_vat.way import *

HEAD = 4.72                         # underside of the beams that carry the hood
CROWN = 4.42                        # the great wheel of the paddle
PX, PY = 2.40, (-1.62, 2.20)        # the posts
UPRIGHT = -2.27                     # x of the standing shaft
MODULE, GREAT, SMALL = .065, 54, 16 # 27 * .065 + 8 * .065 = 2.275


def make():
    furnace()
    vat()
    paddle()
    house()
    hood()
    drive_()
    buckets()
    pipes()
    chute()
    lever(2.35, -2.95, 0)
    belt_in("belt_in_1", 0, -3.5, .45)
    belt_out("belt_out_1", 0, 3.5, .75)
    mark("slot_drive", (-2.6, 0, SHAFT))
    mark("slot_mount", (2.5, -1.75, 2.2))
    mark("slot_key_part", (2.4, -2.95, 1.2))
    mark("port_belt_in_1", (0, -3.5, 1.0))
    mark("way_in_1_1", (0, -3.02, 1.0), wait=True)
    mark("way_in_1_2", (0, CHAIN_Y - REACH - .12, 1.1))
    mark("port_belt_out_1", (0, 3.5, 1.0))
    mark("way_out_1_1", MOUTH + V((0, 0, .03)))
    mark("way_out_1_2", LIP)
    # brick, stone, oak, iron, copper, bronze, liquid, earth; fire and coals are drawn by their own rules
    same(iron_cast="iron_forged", steel="iron_forged", oak_dark="oak", cobble="stone_cut", slate="stone_cut", leather="oak")


def furnace():
    with placed((0, Y, 0)):
        lathe("stone_cut", [(1.84, 0), (1.84, .22), (1.72, .32), (1.5, .32)], sides=48, edge=.02)
        doors = (-pi / 2 - .72, -pi / 2 + .72)
        open_ = lambda a, z: z < 1.14 and any(abs(math.remainder(a - q, 2 * pi)) < .30 for q in doors)
        round_wall("brick_laid", lambda t: (1.70 - .03 * t, .30 + 1.42 * t), 9, 34, deep=.30, edge=.012, leave=open_)
        lathe("slate", [(0, .31), (1.5, .31)], sides=32)
        for q in doors:
            with placed((1.64 * math.cos(q), 1.64 * math.sin(q), .30), turned(0, 0, q + pi / 2)):
                pointed_stones("stone_cut", .84, .46, .17, .34, (0, 0, 0), sharp=.9, stones=4)
                for s in (-1, 1):
                    box("stone_cut", (.17, .34, .46), (s * .505, 0, .23), edge=.015)
                for x in (-.27, -.09, .09, .27):
                    rod("iron_forged", (x, -.05, .04), (x, -.05, .92), .018, 8)
                beam("iron_forged", (-.42, -.05, .30), (.42, -.05, .30), .05, .03, edge=.006)
        lathe("fire", [(1.15, .32), (.95, .55), (.6, .75), (0, .84)], sides=24)
        d = random.Random(4)
        for i in range(46):
            a, r = i * 2.39996, 1.18 * math.sqrt((i + .5) / 46)
            with placed((r * math.cos(a), r * math.sin(a), .40 + .44 * (1 - (r / 1.2) ** 2)), turned(d.random() * 6, d.random() * 6, 0)):
                stone(.085 + .05 * d.random(), "coals", i % 4)
        tube("iron_forged", (0, 0, 1.415), (0, 0, 1.505), 1.725, 1.69, 64, .006)
        tube("stone_cut", (0, 0, 1.70), (0, 0, 1.84), 1.80, 1.45, 48, .025)
    mark("fire_1", (-.9, Y - .95, .75))
    mark("light_1", (.9, Y - 1.2, .8))


def vat():
    with placed((0, Y, 0)):
        w = WIDE
        lathe("copper", [(0, 1.02), (.7, 1.08), (1.15, 1.32), (1.42, 1.72), (w - .05, 2.15), (w, 2.55), (w, RIM - .05), (w + .06, RIM), (w + .03, RIM + .03), (w - .03, RIM + .01),
                         (w - .05, RIM - .07), (w - .05, 2.55), (w - .10, 2.18), (1.30, 1.72), (0, 1.3)], sides=72, edge=.004)
        for z, r in ((2.02, w - .09), (2.60, w)):
            lathe("iron_forged", [(r - .01, z - .07), (r + .035, z - .065), (r + .035, z + .065), (r - .01, z + .07)], sides=64, edge=.006)
            for k in range(28):
                a = 2 * pi * k / 28
                rivet(((r + .035) * math.cos(a), (r + .035) * math.sin(a), z), towards((math.cos(a), math.sin(a), 0)), .030, "bronze")
        tube("bronze", (0, 0, RIM - .02), (0, 0, RIM + .045), w + .065, w - .045, 72, .014)
        # the broth: a skin with slow swirls, drawn by the paddle
        rings, sides, d = 12, 64, random.Random(9)
        points, faces = [(0, 0, FILL - .02)], []
        for r in range(1, rings + 1):
            for k in range(sides):
                a = 2 * pi * k / sides + r * .16
                wave = .016 * math.sin(3 * (2 * pi * k / sides) + r * .9) + d.uniform(-.005, .005)
                q = (w - .055) * r / rings
                points.append((q * math.cos(a), q * math.sin(a), FILL + wave))
        faces += [(0, 1 + k, 1 + (k + 1) % sides) for k in range(sides)]
        for r in range(rings - 1):
            faces += [(1 + r * sides + k, 1 + (r + 1) * sides + k, 1 + (r + 1) * sides + (k + 1) % sides, 1 + r * sides + (k + 1) % sides) for k in range(sides)]
        finish(raw(points, faces), "liquid", edge=0)
        for i in range(9):
            a, q = i * 2.4 + .5, .45 + .95 * ((i * .37) % 1)
            size = .09 + .07 * ((i * .61) % 1)
            with moving(f"blister_{i + 1}", (q * math.cos(a), q * math.sin(a), FILL - .01), blister=i % 4, phase=(i * .29) % 1):
                lathe("liquid", [(size * math.cos(b), size * .8 * math.sin(b)) for b in (pi / 2 * k / 6 for k in range(7))], sides=16)
    mark("steam_1", (.3, Y + .2, FILL + .15), size=1.3)
    mark("steam_2", (-.5, Y - .3, FILL + .15), size=1.0)


def paddle():
    with moving("paddle", (0, Y, 0), spin="z", ratio=PADDLE):
        rod("iron_forged", (0, 0, 1.45), (0, 0, CROWN + .25), .075, 20)
        gear("iron_cast", GREAT, MODULE, .15, (0, 0, CROWN), spokes=6, bore=.075, hub=.26, phase=pi / GREAT)
        lathe("bronze", [(.076, 3.02), (.17, 3.02), (.20, 3.10), (.20, 3.34), (.17, 3.42), (.076, 3.42)], sides=28, edge=.008)
        for k in range(3):
            with placed(turn=turned(0, 0, 2 * pi * k / 3)):
                long = 1.44
                timber("oak", (.10, 0, 3.22), (long, 0, 3.22), .15, .17, .02, .10)
                for x in (.42, .88, 1.34):          # boards that stand in the broth, each a little turned
                    with placed((x, 0, 0), turned(0, 0, .45)):
                        box("oak", (.30, .05, 1.20 if x < 1.2 else 1.02), (0, 0, 2.62 if x < 1.2 else 2.71), edge=.012)
                        for z in (2.95, 3.14):
                            box("iron_forged", (.32, .07, .04), (0, 0, z), edge=.006)
                sweep("iron_forged", [(.10, 0, 4.02), (.50, 0, 3.86), (1.10, 0, 3.46), (long - .05, 0, 3.31)], rect(.05, .03), edge=.005)


def house():
    for x in (-PX, PX):
        for y in PY:
            post(x, y, 0, HEAD, .26, stone=.26)
            box("bronze", (.30, .30, .10), (x, y, HEAD - .06), edge=.015)
        tie("oak", (x, PY[0] - .30, HEAD + .13), (x, PY[1] + .30, HEAD + .13), .24, .26)
        for y, s in ((PY[0], 1), (PY[1], -1)):
            brace((x, y + s * .13, HEAD), (0, s, 0), .85, .95, .15, .12)
    for y in PY:
        tie("oak", (-PX - .30, y, HEAD + .15), (PX + .30, y, HEAD + .15), .24, .26)
        for s in (-1, 1):
            brace((s * (PX - .13), y, HEAD), (-s, 0, 0), .95, .80, .15, .12)
            box("bronze", (.04, .30, .32), (s * (PX + .31), y, HEAD + .15), edge=.01)
    # the cross beams with the bearing of the paddle
    for y in (Y - .24, Y + .24):
        timber("oak", (-PX, y, HEAD + .14), (PX, y, HEAD + .14), .18, .24, .016, .2)
    box("iron_cast", (.42, .72, .09), (0, Y, HEAD - .02), edge=.015)
    small_bearing((0, Y, HEAD - .09), (0, 0, 1), bore=.078, size=3.6, h=.07)


def hood():
    """Eight sides of copper under the roof line, a lantern of iron on top."""
    with placed((0, Y + .04, 0)):
        low, n = HEAD + .28, 8
        prof = [(2.18, low), (2.20, low + .10), (1.72, low + .42), (1.10, low + .86), (.62, low + 1.28), (.46, low + 1.55)]
        lathe("copper", prof + [(r - .03, z - .02) for r, z in prof[::-1]] + prof[:1], turn=turned(0, 0, pi / n), sides=n, edge=.006)
        lathe("bronze", [(2.17, low - .03), (2.26, low - .02), (2.26, low + .09), (2.17, low + .12)], turn=turned(0, 0, pi / n), sides=n, edge=.01)
        for k in range(n):                      # rolls over the seams
            a = pi / n + 2 * pi * k / n
            sweep("iron_forged", [(r * math.cos(a), r * math.sin(a), z + .012) for r, z in prof[1:]], .028, round_=1)
        lathe("iron_forged", [(.40, low + 1.50), (.50, low + 1.50), (.50, low + 1.60), (.40, low + 1.60), (.40, low + 1.50)], sides=32, edge=.01)
        for k in range(6):
            a = 2 * pi * k / 6
            beam("iron_forged", (.44 * math.cos(a), .44 * math.sin(a), low + 1.58), (.44 * math.cos(a), .44 * math.sin(a), low + 1.80), .05, edge=.006)
        lathe("copper", [(0, low + 1.78), (.62, low + 1.76), (.60, low + 1.80), (.22, low + 1.94), (0, low + 1.97)], sides=32, edge=.004)
    mark("smoke_1", (0, Y, 6.75))
    # the smoke of the fire goes up a pipe in the north-east into the hood
    pipe([(1.15, Y + 1.15, 1.35), (1.55, Y + 1.50, 1.45), (1.55, Y + 1.50, HEAD + .22), (1.05, Y + 1.02, HEAD + .95)], radius=.15, bend=.3, surface="iron_forged",
         rings=(((1.55, Y + 1.50, 2.2), (0, 0, 1)), ((1.55, Y + 1.50, 3.6), (0, 0, 1))))


def drive_():
    x = UPRIGHT
    with moving("main_shaft_west", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (-2.96, 0, 0), (x - .22, 0, 0), .0465, 16)
        bevel("bronze", 12, 24, .035, (x, 0, 0), (-1, 0, 0), (0, 0, 1), bore=.045)
        coupling(-1, 3.0)
    stand(-2.78, 0, braced=False)
    # gear on gear: the great wheel turns PADDLE, the small one as many times more as it has fewer teeth
    with moving("standing_shaft", (x, 0, 0), spin="z", ratio=-.5):
        rod("iron_forged", (0, 0, .32), (0, 0, CROWN + .16), .06, 16)
        bevel("iron_cast", 24, 12, .035, (0, 0, SHAFT), (0, 0, 1), (-1, 0, 0), gap=True, bore=.06)
    box("stone_cut", (.44, .44, .22), (x, 0, .11), edge=.03)
    footstep((x, 0, .34))
    with moving("counter_wheel", (x, 0, CROWN), spin="z", ratio=-PADDLE * GREAT / SMALL):
        gear("bronze", SMALL, MODULE, .19, spokes=0, bore=.06, hub=.16)
    for z in (2.35, 3.9):
        small_bearing((x, 0, z), (0, 0, 1), bore=.062, size=2.4, h=.07)
        beam("iron_forged", (x - .08, 0, z), (-PX - .02, 0, z), .09, .07, edge=.01)
    beam("oak", (-PX - .10, 0, 2.2), (-PX - .10, 0, HEAD + .02), .16, edge=.016)
    # the east end: a pulley, its belt and the wheel of the chain
    px, r0, r1 = 2.20, .17, .17 / CHAIN
    with moving("main_shaft_east", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (px - .14, 0, 0), (2.96, 0, 0), .0465, 16)
        lathe("oak", [(0, -.10), (r0 + .01, -.10), (r0 + .01, -.085), (r0 - .006, -.075), (r0, 0), (r0 - .006, .075), (r0 + .01, .085), (r0 + .01, .10), (0, .10)], (px, 0, 0), Y90, sides=32, edge=.004)
        coupling(1, 3.0)
    stand(2.62, 0, braced=False)
    with moving("chain_shaft", (0, CHAIN_Y, HIGH), spin="x", ratio=-CHAIN):
        rod("iron_forged", (-.50, 0, 0), (px + .16, 0, 0), .05, 16)
        lathe("iron_forged", [(r1 - .05, -.10), (r1 + .012, -.10), (r1 + .012, -.085), (r1 - .004, -.075), (r1, 0), (r1 - .004, .075), (r1 + .012, .085), (r1 + .012, .10), (r1 - .05, .10), (r1 - .05, -.10)], (px, 0, 0), Y90, sides=48, edge=.004)
        for k in range(5):
            a = 2 * pi * k / 5
            beam("iron_forged", (px, .05 * math.cos(a), .05 * math.sin(a)), (px, (r1 - .04) * math.cos(a), (r1 - .04) * math.sin(a)), .07, .035, edge=.006)
        for s in (-.20, .20):
            gear("iron_cast", 12, .042, .05, (s, 0, 0), Y90, spokes=0, bore=.05, hub=.10)
    a, b = V((px, 0, SHAFT)), V((px, CHAIN_Y, HIGH))
    way = (b - a).normalized()
    side, long = V((0, -way.z, way.y)), (b - a).length
    lean = math.asin((r1 - r0) / long)
    for s in (-1, 1):
        n = side * s * math.cos(lean) - way * math.sin(lean)
        p, q = a + n * (r0 + .005), b + n * (r1 + .005)
        solid("leather", [[m + V((-.07, 0, 0)), m + V((.07, 0, 0)), m + V((.07, 0, 0)) + n * .01, m + V((-.07, 0, 0)) + n * .01] for m in (p, q)], sharp=30)
    for centre, r, flip in ((a, r0, -1), (b, r1, 1)):       # and round the two pulleys
        first = math.atan2((side * math.cos(lean) - way * math.sin(lean)).z, (side * math.cos(lean) - way * math.sin(lean)).y)
        last = math.atan2((-side * math.cos(lean) - way * math.sin(lean)).z, (-side * math.cos(lean) - way * math.sin(lean)).y)
        middle = math.atan2(way.z * flip, way.y * flip)
        d0, d1 = math.remainder(first - middle, 2 * pi), math.remainder(last - middle, 2 * pi)
        ring = []
        for i in range(17):
            t = middle + d0 + (d1 - d0) * i / 16
            n = V((0, math.cos(t), math.sin(t)))
            ring.append([centre + n * (r + .005) + V((-.07, 0, 0)), centre + n * (r + .005) + V((.07, 0, 0)), centre + n * (r + .015) + V((.07, 0, 0)), centre + n * (r + .015) + V((-.07, 0, 0))])
        solid("leather", ring, sharp=40)


def buckets():
    """Eight buckets of bronze on two chains, between posts of oak."""
    for s in (-1, 1):
        x = s * .47
        timber("oak", (x, CHAIN_Y, .22), (x, CHAIN_Y, HIGH + .30), .13, .20, .014, .2)
        box("stone_cut", (.30, .40, .22), (x, CHAIN_Y, .11), edge=.02)
        bearing((x, CHAIN_Y, HIGH), "x", .05, .17, .12)
        rod("iron_forged", (x, CHAIN_Y, HIGH + .1), (x, PY[0], HEAD + .10), .028, 10)
        for sy in (-1, 1):                  # the chains themselves
            chain("iron_forged", (s * .20, CHAIN_Y + sy * REACH, LOW), (s * .20, CHAIN_Y + sy * REACH, HIGH), .11, .013)
    timber("oak", (-.54, CHAIN_Y, HIGH + .36), (.54, CHAIN_Y, HIGH + .36), .22, .12, .012, .1)
    beam("oak", (.47, CHAIN_Y, 2.9), (PX, PY[0], 2.9), .12, .14, edge=.014)
    rod("iron_forged", (-.5, CHAIN_Y, LOW), (.5, CHAIN_Y, LOW), .04, 12)
    for s in (-.20, .20):
        lathe("iron_cast", [(0, -.03), (.235, -.03), (.235, .03), (0, .03)], (s, CHAIN_Y, LOW), Y90, sides=24, edge=.006)
    box("oak", (.92, .95, .07), (0, CHAIN_Y, .20), edge=.01)        # a tray for what falls
    for k in range(BUCKETS):
        u = k / BUCKETS
        place, lean = bucket(u)
        with moving(f"bucket_{k + 1}", place, turned(lean), stream="bucket", phase=u):
            shape = [(0, -.11), (-.16, -.09), (-.27, .13), (-.25, .13), (-.15, -.07), (-.02, -.085), (-.02, .16), (0, .16)]
            plate("bronze", shape, .34, (0, 0, 0), SIDE, edge=.004)
            for s in (-1, 1):
                plate("bronze", [(0, -.11), (0, .16), (-.26, .13), (-.155, -.09)], .014, (s * .175, 0, 0), SIDE, edge=.003)
            beam("iron_forged", (-.23, .005, .02), (.23, .005, .02), .035, .03, edge=.004)
        with moving(f"load_{k + 1}", WAYS["load"][0](u)[0], stream="load", phase=u):
            for i, (dx, dy) in enumerate(((-.085, 0), (.075, .02), (0, -.03))):
                with placed((dx, dy, .02 * i)):
                    stone(.085, "cobble", k * 3 + i)
    # the apron that leads over the rim
    trough([(0, -1.58, 3.34), (0, -1.28, 3.16), (0, -.98, 2.98)], .52, .16, .035, "oak")
    for s in (-1, 1):
        rod("iron_forged", (s * .30, -1.40, 3.14), (s * .30, -1.34, 2.66), .022, 8)


def pipes():
    # water from the south-west, tar from the south; both end in a bent spout over the rim
    pipe_end((-2.5, -3.5, 2.5), (0, -1, 0))
    pipe([(-2.5, -3.36, 2.5), (-2.5, -2.55, 2.5), (-1.72, -1.60, 2.5), (-1.72, -1.60, 3.55), (-.95, -.62, 3.55), (-.95, -.62, 3.28)], bend=.26,
         rings=(((-2.5, -3.0, 2.5), (0, 1, 0)), ((-1.72, -1.60, 3.05), (0, 0, 1))))
    pipe_end((1.0, -3.5, 2.5), (0, -1, 0))
    pipe([(1.0, -3.36, 2.5), (1.0, -1.72, 2.5), (1.0, -1.72, 3.55), (.86, -.72, 3.55), (.86, -.72, 3.28)], bend=.26, surface="iron_forged",
         rings=(((1.0, -2.6, 2.5), (0, 1, 0)), ((1.0, -1.72, 3.05), (0, 0, 1))))
    for x, y in ((-2.5, -2.72), (1.0, -2.62)):
        beam("oak", (x, y, .12), (x, y, 2.33), .15, edge=.016)
        box("stone_cut", (.32, .32, .16), (x, y, .08), edge=.02)
        box("bronze", (.19, .19, .07), (x, y, 2.28), edge=.01)
    with while_runs("water_pours"):
        for x, y in ((-.95, -.62), (.86, -.72)):
            falling([(x, y, 3.30), (x, y, 3.0), (x, y + .01, FILL)], .20, .13, int(x * 7) + 9, across=(1, 0, 0), folds=4)
    # what is thin leaves through a strainer in the wall of the vat
    a = V((-1.5, 3.5, 2.5))
    pipe_end(a, (0, 1, 0))
    pipe([a + V((0, -.14, 0)), (-1.5, 2.55, 2.5), (-.98, Y + 1.10, 2.5)], bend=.35, rings=(((-1.5, 2.9, 2.5), (0, 1, 0)),))
    beam("oak", (-1.5, 2.95, .12), (-1.5, 2.95, 2.33), .15, edge=.016)
    box("stone_cut", (.32, .32, .16), (-1.5, 2.95, .08), edge=.02)


def chute():
    """The mouth in the north with a slide that stands half open, and the chute to the belt."""
    with placed((0, Y + WIDE - .02, 0)):
        for s in (-1, 1):
            beam("iron_cast", (s * .34, .02, 1.84), (s * .34, .02, 3.04), .09, .10, edge=.012)
        beam("iron_cast", (-.40, .02, 3.06), (.40, .02, 3.06), .12, .10, edge=.012)
        box("iron_cast", (.76, .18, .08), (0, .04, 1.86), edge=.012)
        box("iron_forged", (.60, .03, .62), (0, .06, 2.60), edge=.006)
        rod("steel", (0, .06, 2.9), (0, .06, 3.30), .022, 10)
        gear("bronze", 16, .020, .035, (0, .06, 3.30), spokes=4, bore=.022)
        box("earth", (.58, .05, .32), (0, .02, 2.10), edge=.01)
    trough([MOUTH, MOUTH.lerp(LIP, .5), LIP], .56, .20, .045)
    for s in (-1, 1):
        beam("oak", (s * .36, 2.44, 0), (s * .36, 2.44, 1.33), .10, edge=.012)
    with while_runs("broth_on_chute"):
        a, b = MOUTH + V((0, -.10, .06)), LIP + V((0, 0, .03))
        falling([a, a.lerp(b, .33), a.lerp(b, .66), b], .48, .05, 31, "earth", across=(1, 0, 0), folds=5)
    lumps("out", 6, WAYS["out"][0], .10, "earth", 5)

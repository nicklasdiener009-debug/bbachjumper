"""Ore lies deep and under water. A skip of oak staves, bound in iron, hangs on two ropes over the pit: it dips, comes up
full and streaming, tips over the hopper high in the frame and goes back. The eastern shaft turns the drum by a long chain,
the western one rocks the beam of a pump, whose rod draws the water out of the pit into the pipe to the north. The water
stands close under the skip; bronze marks on the wall of the pit show how close. The numbers stand in way.py.
"""
import random

from deep_shaft import way
from deep_shaft.way import *
from parts.house import half_round, hip_roof
from parts.machine import *
from parts.works import *
from power.common import bearing, pipe, pipe_end

HEAD = 14.2
RINGS = (5.28, 8.7, 11.7)
PX, PY = 1.50, 1.45                             # half of the open pit
FLOOR = 5.55                                    # the two long beams that carry the drum and the hopper


def leg(sx, sy, z):
    t = (z - .5) / (HEAD - .5)
    return V((sx * (3.70 - 2.40 * t), (-3.70 + 2.10 * t) if sy < 0 else (3.10 - 2.40 * t), z))


def make():
    pit()
    headframe()
    winding()
    skip()
    lumps_()
    hopper()
    pump()
    lever(2.3, -4.55)
    belt_out("belt_out_1", 0, 5.0, 1.05)
    mark("slot_drive", (4.2, 0, SHAFT))
    mark("slot_mount", (2.7, -3.0, 4.4))
    mark("slot_key_part", (1.9, -2.1, 1.8))
    mark("dust_1", (0, 1.0, 6.4), size=1.4)
    mark("port_belt_out_1", (0, 5.0, 1.0))
    mark("way_out_1_1", tuple(HOPPER[1]))
    mark("way_out_1_2", tuple(HOPPER[2]))
    same(steel="iron_forged", iron_cast="iron_forged", oak_dark="oak", cobble="stone_cut")


def pit():
    box("stone_cut", (2 * PX + 1.9, 2 * PY + 1.9, .14), (0, SKIP_Y, .07), edge=.03)
    for s in (-1, 1):                                       # high walls at the sides and behind, a low one in front
        flat_wall("stone_cut", 2 * PY + 1.0, 1.36, .50, .34, .72, (s * (PX + .25), SKIP_Y, .14), turned(0, 0, s * pi / 2))
        box("stone_cut", (.62, 2 * PY + 1.14, .14), (s * (PX + .25), SKIP_Y, 1.57), edge=.03)
    flat_wall("stone_cut", 2 * PX, 1.36, .50, .34, .72, (0, SKIP_Y + PY + .25, .14), turned(0, 0, pi))
    box("stone_cut", (2 * PX - .13, .62, .14), (0, SKIP_Y + PY + .25, 1.57), edge=.03)
    flat_wall("stone_cut", 2 * PX, .84, .50, .28, .72, (0, SKIP_Y - PY - .25, .14))
    box("stone_cut", (2 * PX - .02, .62, .12), (0, SKIP_Y - PY - .25, 1.04), edge=.03)
    with moving("water", (0, 0, WATER)):
        box("liquid", (2 * PX + .04, 2 * PY + .04, .05), (0, SKIP_Y, -.025), edge=0)
    # marks that tell how high the water stands
    for x in (-1.22, 1.22):
        box("bronze", (.14, .03, 1.00), (x, SKIP_Y + PY - .02, 1.02), edge=.006)
        for i in range(5):
            box("iron_forged", (.22 if i % 2 else .30, .035, .035), (x, SKIP_Y + PY - .04, .62 + .20 * i), edge=.006)
    for s in (-1, 1):                                       # a rail on the side walls
        ends = [SKIP_Y - 1.75, SKIP_Y, SKIP_Y + 1.75]
        for y in ends:
            rod("iron_forged", (s * (PX + .38), y, 1.6), (s * (PX + .38), y, 2.45), .035, 10)
            lathe("bronze", [(0, 0), (.06, .03), (.05, .09), (0, .12)], (s * (PX + .38), y, 2.44), sides=12)
        for z in (2.05, 2.38):
            rod("iron_forged", (s * (PX + .38), ends[0], z), (s * (PX + .38), ends[-1], z), .022, 8)


def headframe():
    for sx in (-1, 1):
        for sy in (-1, 1):
            p = leg(sx, sy, .5)
            box("stone_cut", (1.00, 1.00, .30), (p.x, p.y, .15), edge=.04)
            box("stone_cut", (.78, .78, .26), (p.x, p.y, .42), edge=.03)
            timber("oak", p, leg(sx, sy, HEAD + .2), .42, .42, .04, .4)
            for z in (.95, 4.6, 8.1, 11.2):                 # iron straps
                a = leg(sx, sy, z)
                box("iron_forged", (.46, .46, .10), a, edge=.01)
    for k, z in enumerate(RINGS):
        for s in (-1, 1):
            timber("oak", leg(-1, s, z), leg(1, s, z), .26, .26, .025, .3)
            timber("oak", leg(s, -1, z), leg(s, 1, z), .26, .26, .025, .3)
            for q in (-1, 1):
                out = V((0, s, 0))
                bolt(leg(q, s, z) + out * .22, towards(out), .08, "bronze")
                bolt(leg(q, s, z) + V((q * .22, 0, 0)), towards((q, 0, 0)), .08, "bronze")
    for z0, z1 in ((RINGS[0], RINGS[1]), (RINGS[1], RINGS[2]), (RINGS[2], HEAD)):       # crossed braces above, open below
        for s in (-1, 1):
            a, b = z0 + .25, z1 - .25
            beam("oak", leg(s, -1, a), leg(s, 1, b), .13, .15, edge=.012)
            beam("oak", leg(s, 1, a) + V((s * -.14, 0, 0)), leg(s, -1, b) + V((s * -.14, 0, 0)), .13, .15, edge=.012)
            if z0 > RINGS[0]:
                beam("oak", leg(-1, s, a), leg(1, s, b), .13, .15, edge=.012) if s > 0 else None
    for s in (-1, 1):                                       # pointed braces in the open storey
        for q in (-1, 1):
            timber("oak", leg(q, s, 3.7), leg(q * .46, s, RINGS[0] - .08) * 1 + V((0, 0, 0)), .17, .20, .018, .1)
            a, b = leg(q, s, 3.7), leg(q, s, RINGS[0] - .08)
            timber("oak", a, V((b.x, b.y - s * 1.35, b.z)), .17, .20, .018, .1)
    for s in (-1, 1):                                       # two long beams carry the winch and the hopper
        timber("oak", (s * 1.95, -4.55, FLOOR), (s * 1.95, 2.62, FLOOR), .28, .28, .025, .3)
        timber("oak", (s * 1.95, -4.15, FLOOR - .10), tuple(leg(s * .72, -1, 4.1)), .17, .20, .018, .1)
        box("bronze", (.32, .05, .32), (s * 1.95, -4.56, FLOOR), edge=.012)
    # the guides of the skip
    for s in (-1, 1):
        timber("oak", (s * 1.16, SKIP_Y, .5), (s * 1.16, SKIP_Y, 12.1), .16, .20, .016, .1)
        for z, x in ((FLOOR, 1.95), (RINGS[1], leg(1, 1, RINGS[1]).x), (RINGS[2], leg(1, 1, RINGS[2]).x)):
            if x > 1.35:
                beam("oak", (s * 1.16, SKIP_Y, z), (s * x, SKIP_Y, z), .18, edge=.015)
    for s in (-1, 1):                                       # the head
        timber("oak", leg(-1.35, s, HEAD), leg(1.35, s, HEAD), .30, .30, .03, .3)
        timber("oak", (s * 1.34, -2.35, HEAD + .28), (s * 1.34, 1.45, HEAD + .28), .28, .28, .03, .3)
        for y in (-2.05, 1.15):
            beam("oak", (s * 1.34, y, HEAD + .4), (s * 1.34, y, 15.1), .20, edge=.02)
    with placed((0, -.45, 0)):
        hip_roof("tile", 3.0, 3.5, 15.1, 52, over=.45, most=7000)
    lathe("bronze", [(r, h) for r, h in ((0, 0), (.13, .02), (.06, .22), (.15, .40), (.05, .58), (0, .95))], (0, -.45, 17.30), sides=20)


def rope_line(r, x):
    """The rope from the drum to the wheel, which it meets on the south side."""
    a, b = V((x, DRUM_Y, DRUM_Z)), V((x, WHEEL_Y, WHEEL_Z))
    to = (b - a).normalized()
    out = V((0, -to.z, to.y))
    return a + out * r, b + out * WHEEL_R


def winding():
    with moving("rope_wheel", (0, WHEEL_Y, WHEEL_Z), radius=WHEEL_R):
        for x in (-.45, .45):
            for q in (-.06, .06):
                tube("iron_forged", (x + q - .02, 0, 0), (x + q + .02, 0, 0), WHEEL_R + .05, WHEEL_R - .10, 64, .008)
            tube("bronze", (x - .05, 0, 0), (x + .05, 0, 0), WHEEL_R - .015, WHEEL_R - .11, 64, .004)
            for i in range(8):
                a = 2 * pi * i / 8
                beam("oak", (x, .10 * math.cos(a), .10 * math.sin(a)), (x, (WHEEL_R - .08) * math.cos(a), (WHEEL_R - .08) * math.sin(a)), .09, .08, edge=.012)
            lathe("bronze", [(0, -.13), (.17, -.13), (.19, 0), (.17, .13), (0, .13)], (x, 0, 0), Y90, sides=24)
        rod("iron_forged", (-1.45, 0, 0), (1.45, 0, 0), .08, 16)
    for s in (-1, 1):
        bearing((s * 1.34, WHEEL_Y, WHEEL_Z), "x", .08, .26, .17)
        beam("oak", (s * 1.34, WHEEL_Y - .75, WHEEL_Z - .30), (s * 1.34, 1.0, WHEEL_Z - .30), .24, .26, edge=.02)
    # the drum turns with the ropes, the chain wheel beside it all the time: a claw between them takes hold
    with moving("drum", (0, DRUM_Y, DRUM_Z), radius=DRUM_R):
        rod("oak", (-1.15, 0, 0), (1.15, 0, 0), DRUM_R - .05, 40)
        for x in (-1.18, 0, 1.18):
            tube("iron_forged", (x - .04, 0, 0), (x + .04, 0, 0), DRUM_R + .17, DRUM_R - .10, 56, .01)
            for i in range(10):
                a = 2 * pi * i / 10
                rivet((x + (.04 if x >= 0 else -.04), (DRUM_R + .10) * math.cos(a), (DRUM_R + .10) * math.sin(a)), towards((1 if x >= 0 else -1, 0, 0)), .026)
        for x in (-.45, .45):
            for k in range(8):
                tube("rope", (x - .31 + .076 * k, 0, 0), (x - .31 + .076 * k + .072, 0, 0), DRUM_R + .035, DRUM_R - .06, 48, .02)
        rod("iron_forged", (-2.15, 0, 0), (1.62, 0, 0), .09, 16)
        gear("bronze", 20, .036, .10, (1.36, 0, 0), Y90, spokes=0, bore=.09)
    for x in (-1.95, 1.95):
        bearing((x, DRUM_Y, DRUM_Z), "x", .09, .26, .35)
    for x in (-.45, .45):
        a, b = rope_line(DRUM_R + .03, x)
        rod("rope", a, b, .035, 10)
        with moving(f"rope_{'e' if x > 0 else 'w'}", (x, SKIP_Y, WHEEL_Z), turned(pi, 0, 0), rope=1, above=.62, length=1.0):
            rod("rope", (0, 0, 0), (0, 0, 1), .035, 10)
    # the chain from the eastern shaft
    lo, hi, r = V((2.30, 0, SHAFT)), V((2.30, DRUM_Y, DRUM_Z)), .27
    for name, at_, more in (("main_shaft_e", lo, True), ("chain_wheel", hi, False)):
        with moving(name, tuple(at_) if not more else (0, 0, SHAFT), spin="x", ratio=-1.0):
            x = 2.30 if more else 0
            gear("bronze", 18, .030, .07, (x, 0, 0), Y90, spokes=5, bore=.05)
            for q in (-.055, .055):
                tube("iron_forged", (x + q - .01, 0, 0), (x + q + .01, 0, 0), .25, .17, 40, .004)
            if more:
                rod("iron_forged", (2.10, 0, 0), (4.96, 0, 0), .0465, 16)
                coupling(1, 5.0)
            else:
                rod("iron_forged", (-.66, 0, 0), (.24, 0, 0), .07, 16)
                lathe("iron_forged", [(.07, -.10), (.20, -.10), (.20, .02), (.15, .06), (.07, .06)], (-.60, 0, 0), Y90, sides=24)
    to = (hi - lo).normalized()
    out = V((0, -to.z, to.y)) * r
    for s in (-1, 1):
        chain("iron_forged", lo + out * s, hi + out * s, .075, .012)
    for x in (2.62, 4.4):
        stand(x, 0, braced=True)


def skip(wet=True):
    """Built for its pivot at 0: bound oak staves, a bail of forged iron with shoes that run on the guides."""
    with moving("bail", (0, SKIP_Y, LOW), bail=1):
        for s in (-1, 1):
            beam("iron_forged", (s * .90, 0, -.12), (s * .90, 0, 1.25), .045, .14, edge=.008)
            lathe("bronze", [(0, 0), (.13, 0), (.11, .05), (.05, .08), (0, .08)], (s * .92, 0, 0), towards((s, 0, 0)), sides=20)
            for z in (.55, 1.25):
                box("bronze", (.10, .32, .20), (s * 1.01, 0, z), edge=.012)
            tube("iron_forged", (s * .45 - .03, 0, 1.55), (s * .45 + .03, 0, 1.55), .10, .05, 24, .004)
            box("iron_forged", (.10, .05, .20), (s * .45, 0, 1.38), edge=.01)
        beam("oak", (-.98, 0, 1.25), (.98, 0, 1.25), .24, .20, edge=.02)
        for s in (-1, 1):
            box("iron_forged", (.07, .27, .23), (s * .45, 0, 1.25), edge=.008)
    wide, deep, low, high = .80, .60, -.74, .62
    with moving("skip", (0, SKIP_Y, LOW), skip=1):
        n = 7
        for s in (-1, 1):                                   # staves, a little slanting
            for i in range(n):
                x = -wide + (i + .5) * 2 * wide / n
                beam("oak", (x * .92, s * deep * .84, low), (x, s * deep, high), 2 * wide / n - .010, .07, edge=.008)
            for i in range(5):
                y = -deep + (i + .5) * 2 * deep / 5
                beam("oak", (s * wide * .92, y * .84, low), (s * wide, y, high), .07, 2 * deep / 5 - .010, edge=.008)
        box("oak", (wide * 1.9, deep * 1.75, .09), (0, 0, low + .02), edge=.01)
        for z in (low + .10, -.06, high - .08):
            k = .92 + .08 * (z - low) / (high - low), .84 + .16 * (z - low) / (high - low)
            w, d = wide * k[0] + .045, deep * k[1] + .045
            for s in (-1, 1):
                box("iron_forged", (2 * w + .03, .025, .12), (0, s * d, z), edge=.006)
                box("iron_forged", (.025, 2 * d, .12), (s * w, 0, z), edge=.006)
                for i in range(4):
                    bolt((-.6 + .4 * i, s * (d + .012), z), towards((0, s, 0)), .05, "bronze")
        for s in (-1, 1):
            box("bronze", (.06, .34, .30), (s * .83, 0, 0), edge=.012)
    d = random.Random(4)
    with moving("load", (0, SKIP_Y, LOW), load=1):
        box("cobble", (1.44, 1.02, .30), (0, 0, .30), edge=.05)
        for i in range(34):
            x, y = d.uniform(-.60, .60), d.uniform(-.38, .38)
            with placed((x, y, .47 + .18 * (1 - (x / .7) ** 2) * (1 - (y / .5) ** 2)), turned(d.random() * 6, d.random() * 6, 0)):
                stone(d.uniform(.14, .22), "cobble", i % 6)
    if not wet:
        return
    with moving("drip", (0, SKIP_Y, LOW), turned(pi, 0, 0), drip=1):        # upside down, so that it shortens upwards
        for i in range(18):
            side, t = i % 4, d.uniform(-.9, .9)
            x, y = ((t * .78, .62), (t * .78, -.62), (.84, t * .55), (-.84, t * .55))[side]
            end = d.uniform(1.7, 2.9)
            falling([(x, y, d.uniform(.1, .7)), (x, y, 1.2), (x, y, end)], d.uniform(.03, .11), .03, 60 + i, across=(1, 0, 0) if side < 2 else (0, 1, 0), folds=2)


def lumps_():
    d = random.Random(5)
    for k in range(20):
        with moving(f"lump_{k + 1}", placed_at(ore()(0)).translation, lump=(1 - .0042 * k) % 1):
            with placed((d.uniform(-.32, .32), d.uniform(-.1, .1), 0)):
                stone(d.uniform(.13, .20), "cobble", k % 6)


def hopper():
    a, b, c = HOPPER
    trough([a, b], 1.42, .34)
    trough([b + V((0, -.16, -.10)), b.lerp(c, .5) + V((0, .02, 0)), c], .72, .30)
    beam("oak", (-2.0, .62, FLOOR + .27), (2.0, .62, FLOOR + .27), .22, .24, edge=.02)
    for s in (-1, 1):                                       # wings that catch what flies, hangers, legs of the chute
        plate("oak", [(0, 0), (1.0, -.84), (1.0, -.30), (.0, .62)][::1], .05, (s * .78, .24, 6.60), SIDE, edge=.01)
        rod("iron_forged", (s * .82, 2.15, RINGS[0]), (s * .82, 2.15, 4.66), .03, 10)
        beam("oak", (s * .52, 3.72, 0), (s * .46, 3.62, 1.95), .15, edge=.015)
        box("stone_cut", (.34, .34, .18), (s * .52, 3.72, .09), edge=.025)
    beam("iron_forged", (-.88, 2.15, 4.64), (.88, 2.15, 4.64), .07, edge=.01)
    beam("oak", (-.56, 3.62, 1.72), (.56, 3.62, 1.72), .13, edge=.015)


def pump():
    x = PUMP_X
    with moving("main_shaft_w", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (x - .16, 0, 0), (-4.96, 0, 0), .0465, 16)
        coupling(-1, 5.0)
        lathe("iron_forged", [(0, -.05), (.52, -.05), (.54, -.03), (.54, .03), (.52, .05), (0, .05)], (x - .21, 0, 0), Y90, sides=48)
        lathe("bronze", [(0, 0), (.13, 0), (.10, .05), (0, .07)], (x - .155, 0, 0), Y90, sides=20)
        rod("bronze", (x - .2, 0, CRANK), (x + .12, 0, CRANK), .055, 16)
    for q in (-3.15, -4.4):
        stand(q, 0, braced=True)
    y, z, _ = way.rod_(0)
    with moving("pump_rod", (x, y, z), pump_rod=1):
        long = PIVOT[1] - SHAFT
        beam("oak", (0, 0, .14), (0, 0, long - .14), .11, .15, edge=.02)
        for q in (0, long):
            tube("bronze", (-.07, 0, q), (.07, 0, q), .13, .055, 28, .006)
        for q in (.30, long - .30):
            box("iron_forged", (.13, .17, .22), (0, 0, q), edge=.008)
    with moving("pump_beam", (x, *PIVOT), pump_beam=1):
        outline = [(-ARM - .14, -.10), (0, -.24), (ARM + .14, -.10), (ARM + .14, .10), (0, .26), (-ARM - .14, .10)]
        for q in (-.13, .13):
            plate("oak", outline, .09, (q, 0, 0), SIDE, edge=.02)
            for e in (-ARM, 0, ARM):
                tube("bronze", (q * 1.34, e, 0), (q * 1.75, e, 0), .12 if e else .16, .04, 24, .005)
        for e in (-ARM, 0, ARM):
            rod("iron_forged", (-.26, e, 0), (.26, e, 0), .05, 14)
    with moving("plunger", (x, 2 * ARM, PIVOT[1]), plunger=1):
        rod("iron_forged", (0, 0, 0), (0, 0, -1.75), .045, 14)
        box("bronze", (.12, .14, .20), (0, 0, -.06), edge=.015)
    for s in (-1, 1):                                       # the post of the beam
        timber("oak", (x + s * .36, ARM, .34), (x + s * .30, ARM, PIVOT[1] + .28), .17, .30, .02, .2)
        box("bronze", (.06, .26, .30), (x + s * .30, ARM, PIVOT[1]), edge=.012)
    box("stone_cut", (1.10, .74, .36), (x, ARM, .18), edge=.04)
    beam("oak", (x - .34, ARM, 2.3), (x + .34, ARM, 2.3), .15, .18, edge=.015)
    y = 2 * ARM
    box("stone_cut", (.92, .92, .34), (x, y, .17), edge=.04)
    lathe("copper_old", [(0, .34), (.31, .34), (.31, 2.62), (.24, 2.74), (0, 2.74)], (x, y, 0), sides=40)
    for q in (.42, 1.45, 2.55):
        tube("bronze", (x, y, q - .05), (x, y, q + .05), .35, .29, 40, .008)
    lathe("bronze", [(.05, 2.72), (.16, 2.72), (.16, 2.82), (.09, 2.90), (.05, 2.90)], (x, y, 0), sides=28)
    pipe([(x, y + .2, 2.2), (x, 3.6, 2.2), (x, 3.6, 2.5), (x, 4.86, 2.5)], bend=.14, rings=(((x, 3.0, 2.2), (0, 1, 0)), ((x, 4.3, 2.5), (0, 1, 0))))
    pipe_end((x, 5.0, 2.5), (0, 1, 0))
    beam("oak", (x, 4.45, 0), (x, 4.45, 2.28), .16, edge=.016)
    box("stone_cut", (.36, .36, .18), (x, 4.45, .09), edge=.025)
    # it draws from the pit, through its back wall
    pipe([(x, y - .2, .62), (x, 1.9, .62), (-1.0, 1.9, .62), (-1.0, .6, .62)], bend=.28, rings=(((-1.5, 1.9, .62), (1, 0, 0)),))

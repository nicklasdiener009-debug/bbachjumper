"""The pattern loom, 9 x 14 x 9 m. A tall upright loom in a frame shaped like a lyre: two arms of dark oak with gilded edges
swell out and draw in again, and carry between them, high up, a drum of three sides. Each side bears one of the three
patterns: a wheel, a pointed arch, a star. The side that looks south is the one being woven, and the same figure stands on
the broad web below. When the loom goes on to its next recipe (`first`, `second`, `third`) the drum turns by a third.

Thread comes from the south on three belts. The outer two end at racks of bobbins, whose yarn climbs to the top beam; the
middle one ends at the great bobbin for the shuttle. The bobbins turn as they are drawn off. The cloth is wound on a small
roller behind the web, rolls on to the belt in the north, and the next roll begins.

Drive: the shaft runs behind the web. A crank disc near each end lifts a slotted crosshead, and both heads carry the comb
that beats the weft down. A 12 tooth pinion turns the cloth beam by a 72 tooth wheel. The shuttle runs to and fro above the
comb, led by a long pendulum hung under the drum.
"""
from blast_works.thrift import diet
from parts.machine import *
from parts.works import *

# near twins drawn as one surface
SAME = {"oak": "oak_dark", "leather": "oak_dark", "steel": "iron_forged"}

STATES = ("first", "second", "third")
BACK = 1.25             # y of the main shaft
CRANK = .12
CLOTH = (1.2, 1.5, 3.9)         # beam, foot of the figure, the fell of the web
TOP = 6.2               # the warp beam above
SHUTTLE, SWAY = 4.36, 1.9
ROLL = (.78, 1.33)                              # y, z of the roller the cloth is wound on
PIVOT = 6.55            # of the pendulum
DRUM = V((0, .45, 7.75))
MOD = 2 * math.hypot(BACK, SHAFT - CLOTH[0]) / 84


def spline(points, steps=8):
    """A smooth line through the points."""
    p = [V(points[0])] + [V(q) for q in points] + [V(points[-1])]
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for i in range(steps):
            t = i / steps
            out.append(b + (c - a) * t / 2 + (a - b * 2.5 + c * 2 - d / 2) * t * t + (-a / 2 + b * 1.5 - c * 1.5 + d / 2) * t ** 3)
    return out + [V(points[-1])]


def motif(kind, size, place=(0, 0, 0), turn=None):
    """One of the three figures, flat, standing in x, z and looking south."""
    with placed(place, turn):
        def flat_(surface, outline, holes=(), y=0.0):
            plate(surface, outline, .03, (0, y, 0), X90, holes=holes, edge=0)
        s = size
        if kind == 0:           # a wheel of twelve teeth
            teeth = [(q * s * math.cos(a), q * s * math.sin(a)) for i in range(12) for f, q in ((-.3, .72), (-.18, .9), (.18, .9), (.3, .72))
                     for a in (2 * pi * (i + f) / 12,)]
            flat_("gold", teeth, [circle(s * .52, 24)])
            for i in range(6):
                a = pi * i / 3
                flat_("gold", [(math.cos(a + d) * s * q, math.sin(a + d) * s * q) for d, q in ((-.3, .1), (-.07, .56), (.07, .56), (.3, .1))], y=-.004)
            flat_("enamel_blue", circle(s * .15, 24), y=-.02)
        elif kind == 1:         # a pointed arch with two lights
            for wide, x, low, spring in ((1.25, 0, -.9, -.1), (.5, -.3, -.75, -.25), (.5, .3, -.75, -.25)):
                with placed((x * s, -.004 * abs(x * 10), low * s)):
                    pointed_frame("enamel_blue", wide * s, (spring - low) * s, .11 * s, .03, turn=X90)
            with placed((0, -.01, .28 * s)):
                flat_("gold", circle(s * .22, 24), [circle(s * .13, 24)])
        else:                   # a star of eight rays
            star = [(q * s * math.cos(a), q * s * math.sin(a)) for i in range(16) for q, a in (((.95 if i % 4 == 0 else .72 if i % 2 == 0 else .3), pi * i / 8),)]
            flat_("leather", star)
            flat_("gold", circle(s * .26, 8), [circle(s * .15, 8)], y=-.02)


def lyre():
    for side in (-1, 1):
        line = spline([(side * x, .45, z) for x, z in ((3.70, .5), (3.80, 1.8), (4.20, 3.6), (4.12, 5.3), (3.52, 6.5), (3.15, 7.6), (3.50, 8.42), (3.98, 8.56), (4.18, 8.2), (3.86, 7.95))])
        sweep("oak_dark", line, [(-.17, -.24), (.17, -.24), (.24, 0), (.17, .24), (-.17, .24), (-.24, 0)], edge=.012)
        for y in (-.25, .25):
            sweep("gold", [p + V((0, y, 0)) for p in line], .026, round_=1)
        for p in (line[8], line[24], line[40]):                 # forged bands
            tube("iron_forged", p - V((0, 0, .09)), p + V((0, 0, .09)), .31, .2, 12)
        stack("stone_cut", [(0, 0), (0, .2), (.12, .34), (.12, .5), (.2, .62)], 1.15, 1.5, (side * 3.72, .45, 0))
        lathe("gold", [(0, -.2), (.14, -.14), (.2, 0), (.14, .14), (0, .2)], (side * 3.86, .45, 7.95), sides=24)
        # inner post carrying beams and shuttle rail
        stopped("oak_dark", .28, .28, 0, 6.6, place=(side * 2.95, .45, 0))
        for z in (1.2, 4.9, TOP, 6.6):
            end = 3.8 if z < 2 else 4.1 if z < 5.5 else 3.7 if z < 6.4 else 3.5
            beam("oak_dark", (side * 2.95, .45, z), (side * end, .45, z), .16, .18)
    beam("oak_dark", (-3.5, .45, 6.48), (3.5, .45, 6.48), .24, .28)
    for x in (-3.0, 3.0):
        beam("oak_dark", (x, .45, 6.7), (x, .45, 7.75), .2)
        tube("bronze", (x - .14, .45, 7.75), (x + .14, .45, 7.75), .22, .1, 20)


def web():
    low, foot, fell = CLOTH
    wide = 5.0
    box("paper", (wide, .03, fell - low - .22), (0, .0, (fell + low + .22) / 2))      # from the top of the cloth beam
    for x in (-2.4, 2.4):
        box("enamel_blue", (.14, .012, fell - 1.45), (x, -.022, (fell + 1.45) / 2))
    for z in (foot + .08, fell - .2):
        box("gold", (wide - .5, .012, .07), (0, -.022, z))
    for i, state in enumerate(STATES):
        with moving(f"web_figure_{i + 1}", state=state):
            for x, s in ((-1.45, .52), (0, .86), (1.45, .52)):
                motif(i, s, (x, -.035, (foot + fell) / 2))
    # warp
    for k in range(72):
        x = -2.46 + 4.92 * k / 71
        beam("paper", (x, 0, fell), (x, .02 * (-1) ** k + .08, TOP - .2), .012)
    rod("oak", (-2.75, .1, TOP), (2.75, .1, TOP), .2, 24)
    for x in (-2.66, 2.66):
        tube("iron_forged", (x - .05, .1, TOP), (x + .05, .1, TOP), .25, .18, 24)
    mark("way_work_1", (0, 0, 2.7))


def heddles():
    for i, z in enumerate((5.05, 5.5)):
        for x in (-2.75, 2.75):
            tube("bronze", (x, -.22, z), (x, .38, z), .07, .045, 12)
        with moving(f"heddle_{i + 1}", (0, -.12, z), slide="y", amount=.04, ratio=1.0, phase=.5 * i):
            box("oak", (5.3, .07, .1))
            for x in (-2.75, 2.75):
                rod("steel", (x, -.34, 0), (x, .34, 0), .04, 10)
            for k in range(24):
                x = -2.4 + 4.8 * (k + .5 * i) / 24
                sweep("bronze", [(x + .03 * math.cos(a), .04, -.11 + .045 * math.sin(a)) for a in (pi * q / 4 for q in range(8))], .007, closed=True, round_=0)


def comb():
    fell = CLOTH[2]
    for x in (-3.3, 3.3):
        for y in (-.42, .42):
            rod("iron_forged", (x, BACK + y, .1), (x, BACK + y, 3.2), .032, 10)
        for y in (-.42, .42):
            lathe("bronze", [(0, 3.18), (.07, 3.2), (0, 3.32)], (x, BACK + y, 0), sides=10)
    z0 = SHAFT + CRANK
    with moving("comb", (0, 0, z0), slide="z", amount=CRANK, ratio=1.0, phase=.25):
        up = fell + .1 - z0
        for x in (-3.3, 3.3):
            for h in (-.26, .26):
                box("iron_forged", (.07, .76, .05), (x, BACK, h))
            for y in (-.42, .42):
                tube("bronze", (x, BACK + y, -.32), (x, BACK + y, .32), .06, .034, 12)
            sweep("iron_forged", [(x, BACK, .28), (x, BACK, up - .5), (x, .55, up - .1), (x * .985, -.11, up), (x * .83, -.11, up)], .045, round_=1)
        box("oak_dark", (5.55, .12, .14), (0, -.11, up))
        for k in range(80):
            box("steel", (.014, .05, .16), (-2.45 + 4.9 * k / 79, -.08, up + .14), edge=0)
        box("gold", (5.55, .02, .035), (0, -.18, up))


def shuttle():
    z = SHUTTLE
    box("bronze", (5.6, .06, .06), (0, -.2, z - .15))
    for x in (-2.82, 2.82):
        beam("iron_forged", (x, -.2, z - .15), (x * 1.05, .4, z - .15), .06)
    with moving("shuttle", (0, -.2, z), slide="x", amount=SWAY, ratio=.5, phase=0):
        line = [(-.55, 0), (-.3, -.09), (.3, -.09), (.55, 0), (.3, .11), (-.3, .11)]
        plate("oak_dark", line, .13, (0, -.02, .0), X90, edge=.02)
        for x in (-.5, .5):
            lathe("steel", [(0, -.09), (.06, 0), (0, .09)], (x * 1.08, -.02, 0), Y90, 12)
        lathe("paper", [(0, -.2), (.055, -.18), (.055, .18), (0, .2)], (0, -.09, 0), Y90, 16)
        rod("gold", (0, -.08, .05), (0, -.08, .2), .03, 8)
    with moving("pendulum", (0, -.36, PIVOT), cycle=1):
        long = PIVOT - z - .14
        for x in (-.05, .05):
            beam("iron_forged", (x, -.02, 0), (x, -.02, -long - .5), .032, .05)
        for h in (0, -long + .42, -long - .5):
            box("iron_forged", (.15, .07, .06), (0, -.02, h))
        lathe("gold", [(.04, -.05), (.3, -.03), (.33, 0), (.3, .03), (.04, .05)], (0, -.07, -long * .45), X90, 32)
    rod("steel", (0, -.45, PIVOT), (0, .45, PIVOT), .04, 12)
    beam("oak_dark", (0, -.1, PIVOT), (0, .45, PIVOT), .14)


def drum():
    """The three sided drum: one node for each state, the chosen side south."""
    r, half = 1.05, 2.55
    for i, state in enumerate(STATES):
        with moving(f"drum_{i + 1}", DRUM, turned(-2 * pi * i / 3, 0, 0), state=state, runs="state", once=True):
            rod("steel", (-3.2, 0, 0), (3.2, 0, 0), .09, 16)
            corners = [(y, z) for y, z in ((-r / 2, r * .866), (-r / 2, -r * .866), (r, 0))]        # y, z
            for x in (-half, 0, half):
                plate("bronze", [(y, z) for y, z in corners], .12, (x, 0, 0), SIDE, holes=[[(y * .72, z * .72) for y, z in corners]], edge=.012)
                for k in range(3):
                    rod("bronze", (x, 0, 0), (x, corners[k][0] * .8, corners[k][1] * .8), .045, 8)
            for y, z in corners:
                rod("gold", (-half - .1, y, z), (half + .1, y, z), .06, 12)
            for k in range(3):
                with placed(turn=turned(2 * pi * k / 3, 0, 0)):
                    box("oak_dark", (half * 2 - .1, .06, r * 1.56), (0, -r / 2 + .05, 0))
                    for x, s in ((-1.6, .5), (0, .72), (1.6, .5)):
                        motif(k, s, (x, -r / 2 + .0, 0))
    # punched cards that hang from the drum behind, in a long loop
    loop = spline([(0, y, z) for y, z in ((.95, 8.82), (1.75, 8.2), (2.2, 5.0), (2.6, 3.3), (3.0, 4.6), (2.6, 7.4), (1.7, 7.75))], 8)
    for k, (a, b) in enumerate(zip(loop, loop[1:])):
        mid, way = (a + b) / 2, b - a
        card = box("paper", (1.5, .025, way.length * .82), mid, turned(math.atan2(-way.y, way.z), 0, 0), edge=.004)
        for x in (-.68, .68):
            box("iron_forged", (.04, .05, way.length * 1.05), mid + V((x, 0, 0)), turned(math.atan2(-way.y, way.z), 0, 0), edge=0)
    # crown: a pointed arch with a lamp over the drum
    beam("gold", (-3.0, .45, 7.75), (-3.55, .45, 8.45), .07)
    beam("gold", (3.0, .45, 7.75), (3.55, .45, 8.45), .07)


def drive():
    with placed((0, BACK, 0)):
        with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
            shaft(4.5, (-4.15, -2.4, 2.4, 4.15))
            for x in (-3.3, 3.3):
                lathe("iron_forged", [(0, -.05), (.23, -.05), (.23, .05), (0, .05)], (x, 0, CRANK), Y90, 28)
            gear("bronze", 12, MOD, .1, (2.66, 0, 0), Y90, spokes=0, bore=.045)
        for x in (-4.15, -2.4, 2.4, 4.15):
            stand(x, 0, braced=False)
    with moving("cloth_wheel", (2.82 - .16, 0, CLOTH[0]), spin="x", ratio=1 / 6):
        gear("bronze", 72, MOD, .08, turn=Y90, bore=.05)
    with moving("cloth_beam", (0, 0, CLOTH[0]), spin="x", ratio=1 / 6):     # turns with its wheel
        rod("oak", (-2.75, 0, 0), (2.75, 0, 0), .2, 24)
        for x in (-2.55, 2.55):
            tube("iron_forged", (x - .05, 0, 0), (x + .05, 0, 0), .25, .18, 24)


def bobbin(x, r, half, dark):
    """A bobbin on a rod along x: two cheeks of oak and the yarn between them."""
    surface = "enamel_blue" if dark else "paper"
    lathe(surface, [(0, -half), (r * .86, -half), (r, -half * .5), (r, half * .5), (r * .86, half), (0, half)], (x, 0, 0), Y90, 20)
    for k in range(4):                              # the windings
        tube(surface, (x - half * .8 + half * .45 * k, 0, 0), (x - half * .8 + half * .45 * k + half * .2, 0, 0), r * 1.03, r * .8, 20, 0)
    for s in (-1, 1):
        lathe("oak", [(0, -.014), (r * 1.18, -.014), (r * 1.18, .014), (0, .014)], (x + s * (half + .012), 0, 0), Y90, 20)


def rack(side):
    """Three rows of bobbins at the end of a thread belt, higher the further back; each row turns on its rod."""
    x, y = side * 3.0, -3.25
    for s in (-1, 1):
        a = x + s * .72
        timber("oak_dark", (a, y - .22, .16), (a, y + .22, 2.95), .11, .13, .014, .12)
        timber("oak_dark", (a, y + .62, .16), (a, y + .30, 2.2), .10, .11, .014, .12)
        box("stone_cut", (.30, 1.20, .16), (a, y + .2, .08), edge=.025)
        lathe("gold", [(0, 0), (.08, .02), (.05, .09), (0, .15)], (a, y + .225, 2.95), sides=12)
    timber("oak_dark", (x - .8, y + .2, 2.82), (x + .8, y + .2, 2.82), .09, .10, .012, .1)
    for row, z in enumerate((1.42, 1.98, 2.54)):
        at_y = y - .22 + .44 * (z - .16) / 2.79 - .17
        for s in (-1, 1):
            box("bronze", (.05, .24, .10), (x + s * .72, at_y + .08, z), edge=.01)
        with moving(f"bobbins_{'e' if side > 0 else 'w'}{row + 1}", (x, at_y, z), spin="x", ratio=-(.24 + .05 * row)):
            rod("iron_forged", (-.76, 0, 0), (.76, 0, 0), .022, 8)
            for k in range(4):
                bobbin(-.48 + .32 * k, .175, .115, (k + row) % 2)
        for k in range(4):
            sweep("paper", [(x - .48 + .32 * k, at_y - .05, z + .17), (side * (2.72 + .05 * k), -1.55 - .05 * row, 4.9), (side * (2.55 + .05 * k), -1.15, TOP + .2)], .009, round_=0)


def goods():
    for i, (x, long) in enumerate(((-3.0, 3.15), (0.0, 2.35), (3.0, 3.15))):
        belt_in(f"belt_in_{i + 1}", x, -7.0, long)
        with placed((x, -7.0 + long - .5, 0)):
            belt_trestle.make()
        mark(f"port_belt_in_{i + 1}", (x, -7.0, 1.0))
        mark(f"way_in_{i + 1}_1", (x, -7.0 + long - .65, 1.0), wait=True)
        mark(f"way_in_{i + 1}_2", (x, -7.0 + long, 1.02))
    for side in (-1, 1):
        rack(side)
    # the great bobbin for the weft, low enough to look over
    for s in (-1, 1):
        timber("oak_dark", (s * .62, -4.10, .14), (s * .46, -4.10, 1.40), .12, .14, .014, .12)
        box("stone_cut", (.34, .60, .14), (s * .62, -4.10, .07), edge=.025)
        box("bronze", (.06, .22, .20), (s * .46, -4.10, 1.34), edge=.012)
    beam("oak_dark", (-.58, -4.10, .42), (.58, -4.10, .42), .10, edge=.012)
    with moving("weft_bobbin", (0, -4.10, 1.34), spin="x", ratio=-.4):
        rod("iron_forged", (-.50, 0, 0), (.50, 0, 0), .03, 10)
        bobbin(0, .27, .30, True)
    sweep("paper", [(.1, -4.05, 1.60), (1.6, -2.4, 2.9), (2.82, -1.48, SHUTTLE - .1)], .010, round_=0)
    # the cloth goes under the shaft to the roller behind the loom
    w = .40
    solid("paper", [[(-w, y, z), (w, y, z), (w, y, z - .012), (-w, y, z - .012)][::-1] for y, z in ((-1.25, 1.00), (.10, .98), (.72, 1.03))], sharp=30)
    for s in (-1, 1):
        timber("oak_dark", (s * .58, .78, .0), (s * .58, .78, 1.52), .11, .13, .014, .12)
        box("bronze", (.06, .20, .16), (s * .55, .78, 1.33), edge=.012)
    for y in (-.45, .45):
        rod("iron_forged", (-.55, y, .95), (.55, y, .95), .035, 10)
        for s in (-1, 1):
            beam("iron_forged", (s * .55, y, 0), (s * .55, y, .98), .06, edge=.01)
    with moving("roll", (-.40, ROLL[0], ROLL[1]), Y90, roll=1):
        lathe("paper", [(0, 0), (.24, 0), (.27, .03), (.27, .77), (.24, .80), (0, .80)], sides=28)
        for z in (.14, .66):
            tube("enamel_blue", (0, 0, z - .05), (0, 0, z + .05), .276, .25, 28, .003)
        for z in (.235, .565):
            tube("gold", (0, 0, z - .015), (0, 0, z + .015), .276, .25, 28, .002)
    belt_out("belt_out_1", 0, 7.0, 5.75)
    for y in (1.55, 4.1):
        with placed((0, y, 0)):
            belt_trestle.make()
    mark("port_belt_out_1", (0, 7.0, 1.0))
    mark("way_out_1_1", (0, ROLL[0], 1.05))
    mark("way_out_1_2", (0, 1.6, 1.0))


def make():
    with placed((0, -BACK, 0)):
        with moving("states_mark", (3.72, .45, .66), states=" ".join(STATES)):
            lathe("bronze", [(0, 0), (.06, 0), (.04, .04), (0, .05)], sides=8)
        lyre()
        web()
        heddles()
        comb()
        shuttle()
        drum()
        drive()
    goods()
    mark("slot_drive", (-3.3, 0, SHAFT))
    mark("slot_mount", (3.0, -1.0, 4.9))
    mark("slot_key_part", (-3.72, -.8, 1.3))
    diet(SAME, small=.2, thin=.004, grid=.35)

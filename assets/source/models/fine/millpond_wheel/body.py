"""A pond of oak staves, bound in iron, stands high on stone arches. When the line runs short of force the sluice in its south
side opens and the water runs down a launder on to the top of a wheel; its toothed rim turns the drive shaft, which runs
through from the feed in the east to the drive in the west. When there is force to spare the same shaft fills the pond again.

How full the pond is shows in a tall slit on either side, on the scale beside it and by the float on its rod. Water that
runs is only there while the wheel works.
"""
from millpond_wheel.way import *
from parts.house import boards, brace, gable_roof, post, tie
from parts.machine import *
from parts.works import *
from power.common import bearing

WIDE = .86                              # half the width of the wheel
FLOOR, BRIM = 4.95, 7.15                # of the pond
SOUTH, NORTH, SIDE_X = -.62, 4.28, 1.80
LOW, RISE = 5.20, 1.60                  # the water: lowest, and how far it rises
GEAR = -1.08


def make():
    race()
    wheel()
    drive_()
    arches()
    pond()
    gauge()
    sluice()
    lever(1.62, .72, pi / 2, big=.9)
    mark("slot_drive", (-1.5, 0, SHAFT))
    mark("slot_mount", (1.9, 1.2, 2.4))
    mark("slot_key_part", (1.62, .72, 1.1))
    same(iron_cast="iron_forged", steel="iron_forged", oak_dark="oak", brass="bronze", slate="stone_cut")


def race():
    """The stone channel under the wheel, open to the south."""
    box("stone_cut", (3.9, 8.9, .14), (0, 0, .07), edge=.03)
    for s in (-1, 1):
        flat_wall("stone_cut", 4.0, .36, .34, .18, .66, (s * 1.16, -2.45, .14), turned(0, 0, -s * pi / 2))
        for i in range(5):
            box("stone_cut", (.42, .79, .07), (s * 1.16, -4.05 + .80 * i, .53), edge=.016)
    flat_wall("stone_cut", 2.0, .36, .30, .18, .66, (0, -.48, .14), turned(0, 0, pi))
    box("liquid", (2.0, 3.9, .03), (0, -2.52, .36), edge=0)


def wheel():
    with moving("wheel", (0, WY, WZ), spin="x", ratio=RATIO):
        rod("iron_forged", (-1.78, 0, 0), (1.78, 0, 0), .11, 20)
        for s in (-1, 1):
            x = s * WIDE
            tube("oak", (x - .06, 0, 0), (x + .06, 0, 0), R, R - .36, 72, .014)
            for r in (R + .012, R - .345):
                tube("iron_forged", (x - .068, 0, 0), (x + .068, 0, 0), r, r - .03, 72, .005)
            for k in range(8):
                a = 2 * pi * k / 8 + .1
                c, q = math.cos(a), math.sin(a)
                timber("oak", (x, .16 * c, .16 * q), (x, (R - .30) * c, (R - .30) * q), .15, .13, .016, .1)
                plate("bronze", circle(.10, 4), .016, (x + s * .066, (R - .18) * c, (R - .18) * q), turned(0, 0, pi / 2) @ X90 @ turned(0, 0, a), edge=.004)
                bolt((x + s * .074, (R - .18) * c, (R - .18) * q), towards((s, 0, 0)), .055, "iron_forged")
            lathe("bronze", [(.11, -.13), (.24, -.13), (.27, -.08), (.27, .08), (.24, .13), (.11, .13)], (x, 0, 0), Y90, sides=32, edge=.01)
        for k in range(BUCKETS):        # its top goes south: the buckets open against the way they go
            a = 2 * pi * k / BUCKETS
            p = lambda r, t: (-r * math.sin(a + t), r * math.cos(a + t))
            line = [p(R - .35, .02), p(R - .18, .035), p(R - .01, -.10)]
            back = [p(R - .01, -.082), p(R - .17, .055), p(R - .35, .04)]
            plate("oak", flat(line + back), 2 * WIDE - .12, (0, 0, 0), SIDE, edge=.004)
        tube("oak", (-WIDE + .06, 0, 0), (WIDE - .06, 0, 0), R - .34, R - .385, 48, .004)
        gear("iron_cast", GREAT, MODULE, .14, (GEAR, 0, 0), Y90, spokes=8, bore=.11, hub=.28)
    for s in (-1, 1):
        x = s * 1.53
        for i in range(5):
            w = .62 - .05 * i
            box("stone_cut", (.56, 2 * w, .386), (x, WY, .14 + .39 * i + .19), edge=.022)
        box("stone_cut", (.60, 1.02, .12), (x, WY, 2.15), edge=.02)
        bearing((x, WY, WZ), "x", .11, .34, .41)
    for k in range(FULL):
        with moving(f"bucket_water_{k + 1}", WAYS[f"water_{k}"][0](0)[0], stream=f"water_{k}", phase=0):
            plate("liquid", [(-.13, -.07), (.02, -.10), (.17, .05), (-.15, .05)], 2 * WIDE - .14, (0, 0, 0), SIDE, edge=0)


def drive_():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        shaft(2.0, (-1.60, 1.60), close=(-1.60,))
        gear("bronze", SMALL, MODULE, .18, (GEAR, 0, 0), Y90, spokes=5, bore=.046, hub=.16, phase=pi / SMALL)
        # the great flywheel between the walls of the race, whose rim is heavy
        tube("iron_cast", (.20, 0, 0), (.36, 0, 0), .84, .68, 56, .012)
        for k in range(6):
            a = 2 * pi * k / 6
            beam("iron_cast", (.28, .05 * math.cos(a), .05 * math.sin(a)), (.28, .72 * math.cos(a), .72 * math.sin(a)), .09, .05, edge=.01)
        lathe("iron_cast", [(.046, -.10), (.13, -.10), (.13, .10), (.046, .10)], (.28, 0, 0), Y90, sides=24, edge=.008)
    for x in (-1.60, 1.60):
        stand(x, 0, braced=True)


def arches():
    """Two walls of cut stone, each with a pointed arch through which one sees the pipe that fills the pond."""
    wide, spring, sharp = 1.90, 2.15, .85
    y = 2.50
    top = FLOOR - .30
    pier = (3.45 - wide) / 2
    for s in (-1, 1):
        for q in (-1, 1):
            flat_wall("stone_cut", pier, top - .14, .56, .32, .50, (s * 1.50, y + q * (wide + pier) / 2, .14), turned(0, 0, s * pi / 2))
        over = [(p, z) for p, z in outward(pointed(wide, spring, 14, sharp), .12)]      # the face above the arch
        plate("stone_cut", flat([(-wide / 2, spring)] + [(max(-wide / 2, min(wide / 2, p)), z) for p, z in over] + [(wide / 2, spring), (wide / 2, top - .14), (-wide / 2, top - .14)]),
              .55, (s * 1.50, y, .14), turned(0, 0, s * pi / 2) @ X90, edge=.01)
        pointed_stones("stone_cut", wide, spring, .30, .64, (s * 1.50, y, .14), turned(0, 0, s * pi / 2), sharp=sharp, stones=8)
        tip = spring + math.sqrt((wide * sharp) ** 2 - (wide * sharp - wide / 2) ** 2)          # the keystone
        plate("stone_cut", [(-.10, tip - .05), (.10, tip - .05), (.19, tip + .46), (-.19, tip + .46)], .72, (s * 1.50, y, .14), turned(0, 0, s * pi / 2) @ X90, edge=.02)
        for q in (-1, 1):
            box("stone_cut", (.74, .48, .30), (s * 1.50, y + q * (wide / 2 + .22), .29), edge=.03)
            box("stone_cut", (.72, .42, .14), (s * 1.50, y + q * (wide / 2 + .18), spring + .07), edge=.025)
        box("stone_cut", (.74, 3.62, .20), (s * 1.46, y, top + .05), edge=.03)
    # the pump that fills the pond: a cylinder of copper and its pipe
    lathe("stone_cut", [(0, .14), (.52, .14), (.52, .40), (.44, .48), (0, .48)], (0, y, 0), sides=8, edge=.02)
    lathe("copper_old", [(0, .48), (.34, .48), (.34, 1.55), (.28, 1.68), (.15, 1.76), (.15, FLOOR), (0, FLOOR)], (0, y, 0), sides=40)
    for z in (.62, 1.45, 2.6, 3.8):
        r = .34 if z < 1.6 else .15
        tube("bronze", (0, y, z - .04), (0, y, z + .04), r + .025, r - .01, 40, .006)
    # its rod and crank on the shaft
    with moving("pump_rod", (.28, .68, SHAFT), slide="z", amount=.16, ratio=1.0, phase=0.0):
        beam("iron_forged", (0, 0, 0), (-.02, y - .68 - .30, 0), .07, .10, edge=.01)
        rod("steel", (-.06, 0, 0), (.08, 0, 0), .05, 16)


def pond():
    for y in (SOUTH + .12, .75, 2.50, NORTH - .12):         # bearers across, and posts up the staves
        timber("oak", (-1.96, y, FLOOR - .13), (1.96, y, FLOOR - .13), .24, .26, .02, .2)
        for s in (-1, 1):
            timber("oak", (s * (SIDE_X + .07), y, FLOOR - .02), (s * (SIDE_X + .07), y, BRIM + .08), .20, .14, .016, .12)
            box("bronze", (.17, .23, .09), (s * (SIDE_X + .07), y, BRIM + .06), edge=.014)
    for s in (-1, 1):                                       # braces that carry its southern end
        timber("oak", (s * 1.50, .70, 3.75), (s * 1.50, SOUTH + .05, FLOOR - .28), .20, .20, .018, .1)
    rows, high = 8, (BRIM - FLOOR) / 8
    for i in range(rows):
        z = FLOOR + high * (i + .5)
        for s in (-1, 1):
            if not LOW - .02 < z < LOW + RISE + .1:
                box("oak", (.11, NORTH - SOUTH, high - .008), (s * SIDE_X, (NORTH + SOUTH) / 2, z), edge=.01)
            else:                                           # the slit of the gauge interrupts them
                a, b = 1.50, 1.74
                box("oak", (.11, a - SOUTH, high - .008), (s * SIDE_X, (SOUTH + a) / 2, z), edge=.01)
                box("oak", (.11, NORTH - b, high - .008), (s * SIDE_X, (NORTH + b) / 2, z), edge=.01)
        box("oak", (2 * SIDE_X - .11, .11, high - .008), (0, NORTH - .06, z), edge=.01)
        if z > FLOOR + 1.0:
            box("oak", (2 * SIDE_X - .11, .11, high - .008), (0, SOUTH + .06, z), edge=.01)
        else:
            for s in (-1, 1):
                box("oak", (SIDE_X - .72, .11, high - .008), (s * (SIDE_X + .66) / 2, SOUTH + .06, z), edge=.01)
    box("oak", (2 * SIDE_X, NORTH - SOUTH, .08), (0, (NORTH + SOUTH) / 2, FLOOR - .02), edge=.01)
    for s in (-1, 1):                                       # a skirt below, and a lining so that no light falls through the joints
        box("oak", (.06, NORTH - .74, .24), (s * (SIDE_X - .03), (NORTH + .74) / 2, FLOOR - .14), edge=.008)
        for a, b in ((SOUTH + .1, 1.50), (1.74, NORTH - .1)):
            box("oak_dark", (.02, b - a, BRIM - FLOOR - .04), (s * (SIDE_X - .066), (a + b) / 2, (BRIM + FLOOR) / 2), edge=0)
        box("oak_dark", (2 * SIDE_X - .14, .02, BRIM - FLOOR - .04), (0, NORTH - .125, (BRIM + FLOOR) / 2), edge=0) if s > 0 else \
            box("oak_dark", (2 * SIDE_X - .14, .02, BRIM - FLOOR - 1.05), (0, SOUTH + .125, (BRIM + FLOOR + 1.0) / 2), edge=0)
    for z in (FLOOR + .30, BRIM - .30):                     # iron bands
        for s in (-1, 1):
            for a, b in ((SOUTH - .02, 1.46), (1.78, NORTH + .02)):
                box("iron_forged", (.02, b - a, .09), (s * (SIDE_X + .062), (a + b) / 2, z), edge=.004)
        box("iron_forged", (2 * SIDE_X + .1, .02, .09), (0, NORTH + .006, z), edge=.004)
    for s in (-1, 1):                                       # the rim
        timber("oak", (s * SIDE_X, SOUTH - .06, BRIM + .04), (s * SIDE_X, NORTH + .06, BRIM + .04), .24, .09, .012, .1)
    for y in (SOUTH + .02, NORTH - .02):
        timber("oak", (-SIDE_X, y, BRIM + .04), (SIDE_X, y, BRIM + .04), .24, .09, .012, .1)
    with moving("water_top", (0, (NORTH + SOUTH) / 2, LOW), motion="level", axis="z", rise=RISE):
        box("liquid", (2 * SIDE_X - .13, NORTH - SOUTH - .26, .04), (0, 0, 0), edge=0)


def gauge():
    y = 1.62
    for s in (-1, 1):
        x = s * (SIDE_X + .07)
        pointed_frame("bronze", .24, RISE + .02, .055, .08, (x, y, LOW - .03), turned(0, 0, pi / 2) @ X90, sharp=.8, steps=6, edge=.008)
        for i in range(1, 4):
            beam("iron_forged", (x + s * .03, y - .15, LOW + RISE * i / 4), (x + s * .03, y + .15, LOW + RISE * i / 4), .025, .018, edge=.004)
        # the scale: marks of iron on a strip of bronze
        box("bronze", (.022, .12, RISE + .16), (x, y + .28, LOW + RISE / 2), edge=.006)
        for i in range(9):
            box("iron_forged", (.03, .11 if i % 4 == 0 else .06, .016), (x + s * .004, y + .28, LOW + RISE * i / 8), edge=.003)
    with moving("water_gauge", (0, y, LOW), motion="level", axis="z", rise=RISE):
        for s in (-1, 1):
            box("liquid", (.05, .26, RISE), (s * (SIDE_X - .10), 0, -RISE / 2), edge=0)
            plate("iron_forged", [(-.10, .05), (.02, 0), (-.10, -.05)], .02, (s * (SIDE_X + .095), .22, 0), turned(0, 0, pi / 2) @ X90, edge=.004)
    with moving("float", (0, 3.30, LOW + .04), motion="level", axis="z", rise=RISE):        # with a pennant of bronze, seen from afar
        lathe("copper_old", [(0, -.06), (.30, -.04), (.36, .04), (.30, .12), (.06, .16), (0, .16)], sides=32)
        rod("iron_forged", (0, 0, .14), (0, 0, 2.0), .025, 12)
        plate("bronze", [(0, 1.95), (.55, 1.80), (0, 1.62)], .02, (0, 0, 0), SIDE, edge=.004)
    tie("oak", (-SIDE_X, 3.30, BRIM + .12), (SIDE_X, 3.30, BRIM + .12), .14, .10, pegs=False)
    tube("iron_forged", (0, 3.30, BRIM + .06), (0, 3.30, BRIM + .19), .09, .03, 20, .006)


def sluice():
    """The gate hangs on a hinge in the south side: it stands open while the wheel works. Over it a small roof with the windlass."""
    y = SOUTH
    lip = V((0, WY + .55, WZ + R + .20))
    a = V((0, y + .02, FLOOR + .02))
    trough([a, a.lerp(lip, .5), lip], 1.34, .32, .06)
    for s in (-1, 1):
        beam("iron_forged", (s * .60, y + .08, FLOOR - .30), (s * .60, lip.y + .25, lip.z - .10), .07, .05, edge=.008)
        timber("oak", (s * .78, y - .07, FLOOR - .10), (s * .78, y - .07, BRIM + .75), .17, .17, .014, .12)
        timber("oak", (s * .78, y + 1.05, BRIM + .06), (s * .78, y + 1.05, BRIM + .75), .15, .15, .014, .1)
    with moving("gate", (0, y - .04, FLOOR + 1.04), motion="signal", axis="x", side=-1):
        for i in range(4):
            box("oak", (1.38, .07, .235), (0, 0, -.14 - .24 * i), edge=.01)
        for s in (-1, 1):
            box("iron_forged", (.08, .02, .98), (s * .46, -.045, -.50), edge=.005)
            for i in range(4):
                bolt((s * .46, -.055, -.14 - .24 * i), towards((0, -1, 0)), .04, "bronze")
        rod("iron_forged", (-.70, 0, 0), (.70, 0, 0), .035, 12)
    with placed((0, y + .49, 0)):
        gable_roof("tile", 1.86, 1.30, BRIM + .72, 42, .22, .16, step=.5, seed=8)
        for s in (-1, 1):
            tie("oak", (s * .78, -.66, BRIM + .70), (s * .78, .66, BRIM + .70), .14, .14, pegs=False)
    with placed((0, y - .07, BRIM + .38)):
        rod("oak", (-.70, 0, 0), (.70, 0, 0), .07, 16)
        gear("bronze", 24, .024, .05, (.94, 0, 0), Y90, spokes=6, bore=.03)
        rod("iron_forged", (.68, 0, 0), (1.0, 0, 0), .03, 12)
        for s in (-.3, .3):
            chain("iron_forged", (s, -.07, 0), (s, -.07, -.62), .07, .009)
    with while_runs("water_runs"):
        b = [a + V((0, .15, .20)), a.lerp(lip, .35) + V((0, 0, .17)), a.lerp(lip, .7) + V((0, 0, .15)), lip + V((0, 0, .12)),
             lip + V((0, -.20, .06)), lip + V((0, -.38, -.08)), lip + V((0, -.52, -.30))]
        falling(b, 1.18, .12, 5, across=(1, 0, 0), folds=9)
        for k, an in enumerate((1.75, 2.0, 2.25, 2.55)):        # what the lower buckets lose
            top = V((0, WY - R * math.sin(an), WZ + R * math.cos(an)))
            falling([top, top + V((0, -.05, -.10 - .1 * (top.z - .4))), V((0, top.y - .08, (top.z + .36) / 2)), V((0, top.y - .09, .36))], 1.45 - .12 * k, .05, 40 + k, across=(1, 0, 0), folds=9)

"""Four belts bring plates, wheels, spring barrels and bridges from the south. Two arms run along a long beam of oak: each
takes a part from its belts and sets it on the table, which turns a quarter after every part. The finished movement slides
out of the table to the belt in the north. While one kind of part is missing nothing goes on: the arms stand still and the
red flags beside the belts stand out level.

The main shaft runs along the back; two leather belts lift its turning to the shaft on the beam. The dial in the gable shows
how far the movement is. The numbers of the round stand in way.py.
"""
import random

from clockwork_assembler.way import *
from parts.house import gable_roof, paving
from parts.machine import *
from parts.works import *
from power.common import bearing

BEAM_Y, LOW, HIGH = -1.95, 4.35, 5.15           # the beam: its middle, its lower and upper side
OVER = 5.62                                     # height of the shaft on the beam
FRONT_Y = BEAM_Y - .30
DIAL_Z = 7.15


def make():
    table_()
    belts()
    gantry()
    for arm in ("west", "east"):
        carriage(arm)
    for name in PARTS:
        spot, _, _ = part(name, 0)
        with moving(f"part_{name}", tuple(spot), part=name):
            piece(name)
    drive_()
    gable()
    lever(-4.75, -7.7, 0, big=1.25)
    for x, s in ((-7.0, 1), (-2.5, 1), (2.5, -1), (7.0, -1)):
        flag(x + s * .82, -4.9, 2.1, f"signal_flag_{'abcd'[[-7.0, -2.5, 2.5, 7.0].index(x)]}", s)
    mark("slot_drive", (-7.6, 0, SHAFT))
    mark("slot_mount", (-4.6, -1.75, 3.2))
    mark("slot_key_part", (1.9, -.9, 1.5))
    same(steel="iron_forged", iron_cast="iron_forged", oak_dark="oak")


def belts():
    for i, x in enumerate((-7.0, -2.5, 2.5, 7.0)):
        long = 9.0 + LINE_Y + .50
        belt_in(f"belt_in_{i + 1}", x, -9.0, long)
        with placed((x, LINE_Y + .1, 0)):
            belt_trestle.make()
        with placed((x, -5.9, 0)):
            belt_trestle.make()
        mark(f"port_belt_in_{i + 1}", (x, -9.0, 1.0))
        mark(f"way_in_{i + 1}_1", (x, LINE_Y - .75, 1.0), wait=True)
        mark(f"way_in_{i + 1}_2", (x, LINE_Y, 1.0))
    belt_out("belt_out_1", 0, 9.0, 9.0 - SOUTH_END - .25)
    for y in (.45, 3.3, 6.1):
        with placed((0, y, 0)):
            belt_trestle.make()
    mark("port_belt_out_1", (0, 9.0, 1.0))
    mark("way_out_1_1", (0, SOUTH_END, 1.07))
    mark("way_out_1_2", (0, SOUTH_END + .5, 1.0))


def table_():
    paving(-4.0, 4.0, -5.3, .9, .10, .95)
    with placed((0, LINE_Y, 0)):
        round_wall("stone_cut", lambda t: (1.42 - .12 * math.sin(pi * t), .10 + .66 * t), 2, 14, deep=.34)
        lathe("stone_cut", [(1.1, .76), (1.56, .76), (1.56, .84), (1.48, .88), (0, .88)], sides=48)
    m, teeth = .05, 72
    r = m * teeth / 2
    with moving("table", (0, LINE_Y, 0), table=1.0):
        gear("bronze", teeth, m, .10, (0, 0, .95), spokes=0, bore=.2, hub=.5)
        lathe("iron_forged", [(0, 1.0), (1.66, 1.0), (1.66, 1.05), (1.62, TOP), (0, TOP)], sides=64)
        for q in (1.58, 1.10, .62):
            tube("bronze", (0, 0, TOP - .01), (0, 0, TOP + .018), q, q - .055, 72, .005)
        for k in range(4):                          # jaws that hold the movement, and the wheels between them
            a = pi / 4 + pi / 2 * k
            with placed(turn=turned(0, 0, a)):
                box("bronze", (.30, .16, .14), (.66, 0, TOP + .06), edge=.018)
                box("iron_forged", (.44, .08, .07), (.88, 0, TOP + .05), edge=.012)
                bolt((.66, 0, TOP + .13), None, .05, "iron_forged")
                gear("bronze", 20, .030, .045, (1.34, 0, TOP + .05), spokes=4, bore=.04)
                lathe("iron_forged", [(0, TOP), (.09, TOP), (.07, TOP + .10), (0, TOP + .13)], (1.34, 0, 0), sides=16)
            with placed(turn=turned(0, 0, a + pi / 4)):
                gear("bronze", 14, .030, .045, (1.34, 0, TOP + .05), spokes=0, bore=.03)
                for s in (-1, 1):                   # two rails that lead out between the jaws
                    box("iron_forged", (.95, .035, .05), (1.08, s * .50, TOP + .02), edge=.006) if k % 2 == 0 else None
    # the pinion that turns it, from the main shaft
    mate, a = 18, math.radians(52)
    far = m * (teeth + mate) / 2
    px, py = far * math.cos(a), LINE_Y + far * math.sin(a)
    with moving("table_pinion", (px, py, 0), table=-teeth / mate):
        gear("iron_forged", mate, m, .16, (0, 0, .95), spokes=0, bore=.04, hub=.2, phase=a + pi + pi / mate)
        rod("iron_forged", (0, 0, .2), (0, 0, 1.72), .055, 14)
        gear("iron_forged", 14, .045, .12, (0, 0, 1.5), spokes=0, bore=.05, hub=.16)
    box("stone_cut", (.44, .44, .22), (px, py, .11), edge=.03)
    for s in (-1, 1):                               # the smooth way from the table to the belt
        box("iron_forged", (.05, .50, .08), (s * .50, -.80, TOP + .0), edge=.008)
    box("iron_forged", (.96, .52, .03), (0, -.76, TOP - .025), edge=.006)
    for s in (-1, 1):
        beam("iron_forged", (s * .40, -.72, .10), (s * .40, -.72, TOP - .04), .06, edge=.01)


def gantry():
    for s in (-1, 1):
        x = s * 8.40
        box("stone_cut", (1.10, 1.30, .36), (x, BEAM_Y, .18), edge=.04)
        box("stone_cut", (.92, 1.10, .70), (x, BEAM_Y, .70), edge=.035)
        box("bronze", (.80, .94, .12), (x, BEAM_Y, 1.10), edge=.02)
        timber("oak", (x, BEAM_Y, 1.1), (x, BEAM_Y, HIGH + .25), .70, .78, .05, .45)
        box("bronze", (.80, .88, .34), (x, BEAM_Y, HIGH + .22), edge=.03)
        box("bronze", (.78, .86, .10), (x, BEAM_Y, LOW - .35), edge=.02)
        timber("oak", (x, BEAM_Y + .36, 4.05), (x, 2.30, .42), .34, .34, .035, .3)
        box("stone_cut", (.72, .72, .44), (x, 2.45, .22), edge=.04)
        arch(x - s * .34, -s, 1.9, 1.55)
        for z in (1.9, 2.9):
            for q in (-.2, .2):
                bolt((x + q, BEAM_Y - .40, z), towards((0, -1, 0)), .07, "bronze")
        px = s * 4.75                               # posts from behind, clear of the arms
        box("stone_cut", (.72, .62, .40), (px, BEAM_Y + .12, .20), edge=.04)
        timber("oak", (px, BEAM_Y + .12, .4), (px, BEAM_Y + .12, LOW), .40, .34, .035, .3)
        box("bronze", (.46, .40, .14), (px, BEAM_Y + .12, .50), edge=.015)
        box("bronze", (.46, .40, .14), (px, BEAM_Y + .12, LOW - .12), edge=.015)
        arch(px - .20, -1, 1.15, 1.0, .05)
        arch(px + .20, 1, 1.15, 1.0, .05)
    for z in (LOW + .20, HIGH - .20):
        timber("oak", (-8.1, BEAM_Y, z), (8.1, BEAM_Y, z), .50, .38, .03, .5)
    box("iron_forged", (16.1, .44, .03), (0, BEAM_Y, (LOW + HIGH) / 2), edge=.004)
    # the rail on top, the toothed rack in front and the scale below it
    box("iron_forged", (15.9, .12, .09), (0, BEAM_Y - .16, HIGH + .045), edge=.012)
    teeth_ = []
    step = .03 * pi
    n = int(15.6 / step)
    for k in range(n):
        x = -7.8 + k * step
        teeth_ += [(x, 0), (x + step * .18, .06), (x + step * .45, .06), (x + step * .63, 0)]
    plate("iron_forged", [(-7.8, -.09)] + [(7.8, -.09)] + teeth_[::-1], .07, (0, FRONT_Y + .02, LOW + .40), FRONT, edge=0)
    box("bronze", (15.0, .03, .16), (0, FRONT_Y + .035, LOW + .13), edge=.006)
    for k in range(61):
        box("iron_forged", (.02, .02, .13 if k % 5 == 0 else .07), (-7.35 + .245 * k, FRONT_Y + .018, LOW + .13), edge=0)
    for x in (-6.0, -3.4, 3.4, 6.0):
        for z in (HIGH - .12,):
            bolt((x, FRONT_Y + .05, z), towards((0, -1, 0)), .07, "bronze")


def arch(x, way, reach, drop, out=0.0):
    """Half a pointed arch of oak under the beam, from a post at x."""
    line = [(x + way * reach * (1 - math.cos(t)), LOW - drop * (1 - math.sin(t))) for t in (pi / 2 * i / 10 for i in range(11))]
    sweep("oak", [(a, BEAM_Y + out, b - .10) for a, b in line], rect(.26, .24), edge=.02)


def carriage(arm):
    x0 = across(arm, 0)
    y = LINE_Y
    with moving(f"arm_{arm}", (0, 0, 0), arm=arm):
        for s in (-1, 1):                           # two cheeks with the slide between them, hung on the rail by wheels
            box("iron_forged", (.10, .62, 1.05), (s * .46, y + .17, 4.78), edge=.02)
            box("bronze", (.13, .66, .12), (s * .46, y + .17, 4.34), edge=.015)
            box("bronze", (.13, .66, .12), (s * .46, y + .17, 5.26), edge=.015)
            beam("iron_forged", (s * .46, y + .30, 5.36), (s * .46, BEAM_Y - .06, 5.36), .10, .12, edge=.012)
            lathe("bronze", [(0, -.06), (.17, -.06), (.17, -.045), (.13, -.035), (.13, .035), (.17, .045), (.17, .06), (0, .06)], (s * .30, BEAM_Y - .16, HIGH + .22), X90, sides=28)
            rod("iron_forged", (s * .30, BEAM_Y - .30, HIGH + .22), (s * .30, BEAM_Y - .02, HIGH + .22), .04, 12)
        box("iron_forged", (1.02, .08, .60), (0, y - .16, 4.72), edge=.018)
        box("bronze", (1.06, .10, .10), (0, y - .165, 5.04), edge=.012)
        box("bronze", (1.06, .10, .10), (0, y - .165, 4.42), edge=.012)
        for a in (-.40, .40):
            for z in (4.55, 4.90):
                bolt((a, y - .205, z), towards((0, -1, 0)), .05, "bronze")
        box("oak", (.84, .36, .26), (0, y + .04, 5.42), edge=.02)
        box("bronze", (.16, .03, .34), (0, y - .21, 4.72), edge=.008)
    r = .30
    with moving(f"pinion_{arm}", (x0, FRONT_Y - .03, LOW + .46 + r), pinion=arm, radius=r):
        gear("bronze", 20, .03, .09, turn=X90, spokes=5, bore=.04)
        rod("iron_forged", (0, -.06, 0), (0, .05, 0), .045, 12)
    with moving(f"claw_{arm}", (x0, y, TOP + high(arm, 0)), claw=arm):
        timber("iron_forged", (0, .02, .62), (0, .02, 4.65), .17, .17, .02, .1)
        for z in (.9, 1.9, 2.9):
            box("bronze", (.20, .20, .07), (0, .02, z), edge=.01)
        lathe("bronze", [(0, .36), (.17, .36), (.24, .42), (.24, .54), (.15, .62), (.12, .70), (0, .70)], (0, 0, 0), sides=32)
        for k in range(3):                          # three fingers
            a = 2 * pi * k / 3 + .5
            c, s = math.cos(a), math.sin(a)
            sweep("iron_forged", [(c * .18, s * .18, .48), (c * .40, s * .40, .46), (c * .47, s * .47, .30), (c * .44, s * .44, .04), (c * .36, s * .36, .0)], rect(.05, .07), edge=.008)
            lathe("bronze", [(0, -.05), (.05, -.05), (.05, .05), (0, .05)], (c * .40, s * .40, .46), towards((-s, c, 0)), sides=14)


def piece(name):
    if name == "plate":
        plate("iron_forged", circle(.40, 28), .05, holes=[circle(.07, 12)] + [circle(.06, 10, (.30 * math.cos(a), .30 * math.sin(a))) for a in (.8, 2.36, 3.94, 5.5)], edge=.008)
        tube("bronze", (0, 0, .02), (0, 0, .035), .395, .36, 40, .003)
    elif name == "wheel":
        gear("bronze", 22, .0145, .05, spokes=4, bore=.03)
        rod("iron_forged", (0, 0, -.06), (0, 0, .09), .022, 10)
    elif name == "barrel":
        lathe("bronze", [(0, -.075), (.155, -.075), (.155, .055), (.14, .07), (.12, .07), (.12, .05), (0, .05)], sides=28)
        sweep("iron_forged", [((.03 + .0125 * t) * math.cos(t * 1.57), (.03 + .0125 * t) * math.sin(t * 1.57), .055) for t in range(8)], .008)
    else:
        plate("bronze", hull([(-.27, 0, .09), (0, .05, .13), (.27, 0, .09)]), .035, holes=[circle(.035, 10, (-.27, 0)), circle(.05, 12, (0, .05)), circle(.035, 10, (.27, 0))], edge=.006)
        for x in (-.27, .27):
            rod("iron_forged", (x, 0, -.13), (x, 0, .035), .032, 12)
        lathe("tile_clay", [(0, .0), (.05, .0), (.04, .03), (0, .04)], (0, .05, .0), sides=12)


def drive_():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        shaft(9.0, (-7.6, -4.6, -1.6, 1.6, 4.6, 7.6))
        for x in (-6.1, 6.1):
            pulley(x, .32, .20, 5)
        gear("iron_forged", 20, .045, .12, (2.05, 0, 0), Y90, spokes=5, bore=.05)
    for x in (-7.6, -4.6, -1.6, 1.6, 4.6, 7.6):
        stand(x, 0, braced=True)
    with moving("top_shaft", (0, BEAM_Y, OVER), spin="x", ratio=-.32 / .62):
        rod("iron_forged", (-7.9, 0, 0), (7.9, 0, 0), .065, 16)
        for x in (-6.1, 6.1):
            pulley(x, .62, .20, 6, .065)
        for x in (-2.3, 2.3):
            gear("bronze", 24, .035, .10, (x, 0, 0), Y90, spokes=5, bore=.06)
    for x in (-7.5, -5.3, -2.7, 2.7, 5.3, 7.5):
        bearing((x, BEAM_Y, OVER), "x", .065, .24, OVER - HIGH)
    for x in (-6.1, 6.1):
        strap((x, 0, SHAFT), .32, (x, BEAM_Y, OVER), .62, .18, .012)


def gable():
    """A small house on the middle of the beam for the dial, whose hand goes round once for every movement."""
    w, y0, y1, eaves = 1.62, -2.85, -1.05, 8.05
    for s in (-1, 1):
        for y in (y0 + .1, y1 - .1):
            timber("oak", (s * w, y, HIGH - .25), (s * w, y, eaves), .22, .22, .022, .2)
        timber("oak", (s * w, y0, eaves), (s * w, y1, eaves), .22, .22, .022, .2)
        timber("oak", (s * w, y0, HIGH + .02), (s * w, y1, HIGH + .02), .20, .22, .022, .2)
    for y in (y0 + .1, y1 - .1):
        timber("oak", (-w - .2, y, eaves - .02), (w + .2, y, eaves - .02), .20, .22, .022, .2)
    with placed((0, (y0 + y1) / 2, 0), turned(0, 0, pi / 2)):
        gable_roof("tile", y1 - y0, 2 * w + .2, eaves + .08, 44, .24, .22, step=.5, seed=8, most=3500)
    z, y = DIAL_Z - .25, y0 + .1
    with placed((0, y, z)):
        tube("bronze", (0, -.14, 0), (0, .10, 0), 1.34, 1.16, 64, .02)
        lathe("enamel_white", [(0, -.05), (1.18, -.05), (1.18, .05), (0, .05)], turn=X90, sides=64)
        for k in range(12):
            a = pi / 6 * k
            box("iron_forged", (.07 if k % 3 == 0 else .035, .02, .26 if k % 3 == 0 else .15), (.98 * math.sin(a), -.06, .98 * math.cos(a)), turned(0, a, 0), edge=.003)
        for k, (_, _, _, put, _, _) in enumerate(PARTS.values()):       # a red stud for every part that is set down
            a = 2 * pi * put
            lathe("tile_clay", [(0, 0), (.07, 0), (.05, .04), (0, .05)], (.74 * math.sin(a), -.05, .74 * math.cos(a)), FRONT, sides=16)
        for a in (.79, 2.36, 3.93, 5.50):
            beam("oak", (1.28 * math.sin(a), 0, 1.28 * math.cos(a)), (1.66 * math.sin(a), 0, 1.5 * math.cos(a)), .12, edge=.012)
    with moving("dial_hand", (0, y - .10, z), spin="y", ratio=1 / PERIOD):
        plate("iron_forged", [(-.05, -.34), (.05, -.34), (.03, .60), (.10, .68), (0, .98), (-.10, .68), (-.03, .60)], .025, turn=FRONT, edge=.004)
        lathe("bronze", [(0, -.03), (.11, -.03), (.09, .03), (0, .05)], turn=towards((0, -1, 0)), sides=24)

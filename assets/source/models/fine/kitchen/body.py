"""An open kitchen on a stone floor. The drive shaft runs through at the back of two copper pots: bevel wheels turn standing
shafts over them, and a pair of spur wheels carries each to the spoon that stirs, and a copper lid lifts when the pot boils over. Between them a cam on the shaft rocks a
beam that lets a stone weight sink onto the curd board. Behind the shaft stands the brick oven under its tiled roof. Goods
come by belt from the south, water by pipe to the western pot, and what is cooked leaves under two hoods in the north.
"""
import random

from parts.cam import *
from parts.house import brace, gable_roof, paving
from power.common import pipe, pipe_end

POTS = (-2.25, 2.25)            # x of the two pots and their standing shafts
POT_Y = -1.4
TOP = 3.15                      # height of the spur wheels
CAM, OUT = .22, .09


def make():
    floor()
    drive_()
    for n, x in zip(("w", "e"), POTS):
        pot(n, x)
    press()
    oven()
    water()
    goods()


def floor():
    paving(-4.45, 4.45, -3.0, 3.1, top=.04)


def drive_():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        shaft(4.5, (-4.265, -1.2, 1.2, 4.265), close=())
        for x in POTS:
            gear("iron_forged", 16, .048, .11, (x - .39, 0, 0), Y90, spokes=0, bore=.05, hub=.13)
        cam(0, CAM, OUT)
    for x in (-4.265, -1.2, 1.2, 4.265):
        stand(x, 0, braced=True)
    mark("port_drive", (-4.5, 0, SHAFT))
    mark("port_drive_2", (4.5, 0, SHAFT))


def pot(n, x):
    """The copper pot in its ring of bricks, the standing shaft over the main shaft and the spoon."""
    at = (x, POT_Y, 0)
    with placed(at):
        def leave(a, z):
            return z < .45 and abs(math.atan2(math.sin(a + pi / 2), math.cos(a + pi / 2))) < .42
        round_wall("brick_laid", lambda t: (.98 - .06 * t, .04 + .72 * t), 6, 26, deep=.2, edge=.008, leave=leave)
        lathe("fire", [(.45, .05), (.3, .24), (.14, .34), (0, .44)], sides=12)
        tube("iron_forged", (0, 0, .76), (0, 0, .84), .98, .80, 40, .012)
        lathe("copper", [(0, .50), (.45, .54), (.70, .72), (.80, 1.0), (.84, 1.36), (.91, 1.38), (.91, 1.44), (.80, 1.44), (.76, 1.04), (.66, .77), (.42, .61), (0, .58)], sides=48)
        for k in range(16):
            a = 2 * pi * k / 16
            nut((.85 * math.cos(a), .85 * math.sin(a), 1.30), None, .045)
        lathe("linen", [(0, 1.12), (.775, 1.12), (0, 1.125)], sides=32)
    mark("fire_%d" % (1 if x < 0 else 2), (x, POT_Y - .7, .3))
    mark("steam_%d" % (1 if x < 0 else 2), (x, POT_Y, 1.5))
    with moving("standing_" + n, (x, 0, 0), spin="z", ratio=-1.0):
        rod("iron_forged", (0, 0, SHAFT + .34), (0, 0, TOP + .16), .045, 12)
        gear("iron_forged", 16, .048, .11, (0, 0, SHAFT + .39), spokes=0, bore=.05, hub=.13)
        gear("iron_cast", 20, .07, .12, (0, 0, TOP), spokes=5, bore=.05, hub=.14)
    with moving("spoon_" + n, (x, POT_Y, 0), spin="z", ratio=1.0):
        rod("iron_forged", (0, 0, .98), (0, 0, TOP + .16), .045, 12)
        gear("iron_cast", 20, .07, .12, (0, 0, TOP), spokes=5, bore=.05, hub=.14, phase=.5)
        beam("oak", (-.55, 0, 1.02), (.55, 0, 1.02), .06, .07, edge=.012)
        for s in (-1, 1):
            beam("oak", (s * .55, 0, .86), (s * .55, 0, 1.3), .12, .05, edge=.014)
    # half the pot has a lid, hinged beside the spoon; a ball on its arm keeps it light
    with moving("lid_" + n, (x, POT_Y - .13, 1.50), lid=POTS.index(x)):
        line = [(.90 * math.cos(a), .90 * math.sin(a) + .10) for a in (pi + pi * i / 24 for i in range(25))]
        plate("copper", [(px, pz) for px, pz in line if pz < .0], .022, (0, 0, 0), edge=.005)
        for r, h in ((.72, .03), (.50, .055), (.28, .075)):      # it rises a little towards the handle
            plate("copper", [(r * math.cos(a), r * math.sin(a) * .8 - .06) for a in (pi + pi * i / 20 for i in range(21))], .03, (0, 0, h - .01), edge=.006)
        rod("iron_forged", (-.93, 0, 0), (.93, 0, 0), .022, 10)
        for s in (-1, 1):
            beam("iron_forged", (s * .30, 0, .02), (s * .30, -.62, .06), .05, .02, edge=.004)
        sweep("bronze", [(-.14, -.42, .08), (-.14, -.44, .20), (.14, -.44, .20), (.14, -.42, .08)], circle(.018, 8))
        beam("iron_forged", (.86, 0, 0), (.86, .46, .12), .045, .03, edge=.005)
        lathe("iron_cast", [(0, -.10), (.08, -.07), (.10, 0), (.08, .07), (0, .10)], (.86, .50, .13), sides=18)
    for s in (-1, 1):
        box("iron_forged", (.05, .09, .12), (x + s * .88, POT_Y - .13, 1.47), edge=.008)
    for y in (0, POT_Y):
        small_bearing((x, y, TOP - .22), (0, 0, 1), bore=.055, size=1.0, h=.14)
    for s in (-1, 1):
        beam("oak", (x + s * 1.12, .34, 0), (x + s * 1.12, .34, TOP - .2), .16, .16, edge=.018)
        beam("oak", (x + s * 1.12, .34, TOP - .3), (x + s * 1.12, POT_Y - .25, TOP - .3), .13, .16, edge=.016)
        box("stone_cut", (.3, .3, .14), (x + s * 1.12, .34, .07), edge=.014)
        brace((x + s * 1.12, .34, TOP - .3), (0, -1, 0), reach=.8, drop=.9)
    for y in (0, POT_Y):
        beam("oak", (x - 1.18, y, TOP - .3), (x + 1.18, y, TOP - .3), .14, .14, edge=.016)


def press():
    """The weight that sinks onto the curd, and the board with its gutter for the whey."""
    low = 1.14
    rocker("press", 0, CAM, OUT, -.95, 2.45, .95, low + .25)
    with moving("weight", (0, -1.9, low), pull=OUT):
        box("stone_cut", (.74, .74, .26), (0, 0, .13), edge=.03)
        for s in (-1, 1):
            box("iron_forged", (.78, .07, .03), (0, s * .2, .27), edge=.004)
        box("iron_forged", (.12, .12, .08), (0, 0, .30), edge=.008)
        box("oak", (.8, .8, .06), (0, 0, -.03), edge=.012)
    box("oak", (1.15, 1.1, .1), (0, -1.9, .76), edge=.016)
    for s in (-1, 1):
        for t in (-1, 1):
            beam("oak", (s * .48, -1.9 + t * .46, 0), (s * .48, -1.9 + t * .46, .72), .12, .12, edge=.014)
        box("oak", (.05, 1.1, .07), (s * .55, -1.9, .84), edge=.008)
    lathe("linen", [(0, .81), (.34, .81), (.36, .90), (.32, .99), (0, 1.0)], (0, -1.9, 0), sides=28)
    lathe("oak", [(0, .04), (.2, .04), (.24, .4), (.22, .4), (.19, .08), (0, .08)], (.82, -2.25, 0), sides=18)
    box("copper", (.34, .07, .025), (.66, -2.25, .73), turned(0, .25, 0), edge=.004)


def oven():
    """A vault of bricks on a stone base, its mouth to the south, under a tiled roof on four posts."""
    box("stone_cut", (2.6, 1.9, .5), (0, 2.1, .29), edge=.04)
    for k in range(9):
        a = pi * (k + .5) / 9
        box("brick_laid", (.46, 1.75, .26), (1.02 * math.cos(a), 2.1, .54 + 1.02 * math.sin(a)), turned(0, pi / 2 - a, 0), edge=.014, rounds=1)
    box("brick_laid", (2.0, .18, 1.0), (0, 2.92, 1.04), edge=.02)
    lathe("fire", [(.5, .55), (.32, .8), (.14, .98), (0, 1.14)], (0, 2.45, 0), sides=12)
    pointed_frame("iron_forged", 1.2, .85, .14, .2, (0, 1.22, .54), X90)
    box("oak", (1.4, .5, .06), (0, .92, .56), edge=.01)
    for i in range(3):
        lathe("brick_laid", [(0, .59), (.15, .59), (.17, .65), (.12, .70), (0, .73)], (-.42 + .42 * i, .92, 0), sides=14)
    for z in range(14):
        box("brick_laid", (.62 - .006 * z, .62 - .006 * z, .2), (0, 2.45, 1.7 + .21 * z), edge=.016, rounds=1)
    box("stone_cut", (.72, .72, .12), (0, 2.45, 4.7), edge=.016)
    mark("smoke_1", (0, 2.45, 4.85))
    mark("fire_3", (0, 2.3, .8))
    for x in (-1.6, 1.6):
        for y in (.95, 3.15):
            beam("oak", (x, y, 0), (x, y, 3.55), .18, .18, edge=.02)
            box("stone_cut", (.32, .32, .14), (x, y, .07), edge=.014)
        beam("oak", (x, .85, 3.5), (x, 3.25, 3.5), .16, .18, edge=.018)
    for y in (.95, 3.15):
        beam("oak", (-1.75, y, 3.6), (1.75, y, 3.6), .16, .18, edge=.018)
    with placed((0, 2.05, 0)):
        gable_roof("tile", 3.4, 2.4, 3.72, 40, over=.3, ends=.2, holes=[(1, [(-.42, .3), (.42, .3), (.42, 1.2), (-.42, 1.2)])], seed=4)


def water():
    pipe_end((-2.5, -4.5, 2.5), (0, -1, 0))
    mark("port_pipe_in_1", (-2.5, -4.5, 2.5))
    pipe([(-2.5, -4.36, 2.5), (-2.5, -2.05, 2.5), (-2.4, -1.95, 1.75)], radius=.085, bend=.3)
    beam("oak", (-2.68, -2.7, 0), (-2.68, -2.7, 2.45), .11, .11, edge=.012)
    box("oak", (.3, .14, .07), (-2.55, -2.7, 2.38), edge=.008)
    box("stone_cut", (.24, .24, .12), (-2.68, -2.7, .06), edge=.012)


def hood(x, y):
    """A tiled hood over the end of a belt, in which what arrives or leaves is changed."""
    for s in (-1, 1):
        box("oak", (.06, .72, .6), (x + s * .50, y, 1.33), edge=.01, rounds=1, grain=1)
        for t in (-1, 1):
            beam("oak", (x + s * .50, y + t * .32, 0), (x + s * .50, y + t * .32, 1.68), .09, .09, edge=.01)
    box("copper", (1.06, .84, .03), (x, y, 1.66), edge=.008)
    lathe("copper", [(.66, 1.67), (.34, 1.86), (.08, 1.98), (.05, 2.08), (0, 2.1)], (x, y, 0), sides=4, start=pi / 4)


def goods():
    for k, x in enumerate((-3.0, 0.0, 3.0)):
        belt_in(f"belt_in_{k + 1}", x, -4.5, 1.25)
        hood(x, -3.35)
        mark(f"port_belt_in_{k + 1}", (x, -4.5, 1.0))
        mark(f"way_in_{k + 1}_1", (x, -4.5, 1.0))
        mark(f"way_in_{k + 1}_2", (x, -3.3, 1.0))
    for k, x in enumerate((-2.5, 2.5)):
        belt_out(f"belt_out_{k + 1}", x, 4.5, 1.25)
        hood(x, 3.35)
        mark(f"port_belt_out_{k + 1}", (x, 4.5, 1.0))
        mark(f"way_out_{k + 1}_1", (x, 3.3, 1.0))
        mark(f"way_out_{k + 1}_2", (x, 4.5, 1.0))

"""Goose pen, 5 x 2 x 5 m. x east, y north, z up. A belt brings fodder from the south; it drops into a hopper, a short auger
carries it east into a long trough. In the north stands the goose house on staddle stones with six pointed doors and a
shingled roof under a little lantern; in the west a stone basin; at the south-east corner a bell on a forged arm."""
import math
import random

from mathutils import Vector as V

from farmfar.yard import bucket, straw_litter, wattle
from parts.house import *
from hearth.drive import bent
from parts.machine import belt_in

X0, X1, Y0, Y1 = -1.70, 1.70, 1.12, 2.22          # the house
FLOOR, EAVES, PITCH = .40, 1.04, 50


def fence():
    r = .55
    bend = lambda cx, cy, a: [(cx + r * math.cos(a + pi / 2 * i / 4), cy + r * math.sin(a + pi / 2 * i / 4)) for i in range(5)]
    w, e, s, n = -2.42, 2.42, -2.42, 2.42
    west = [(-.34, s)] + bend(w + r, s + r, -pi / 2)[::-1] + bend(w + r, n - r, pi / 2)[::-1]
    east = [(.34, s)] + bend(e - r, s + r, -pi / 2) + bend(e - r, n - r, 0)
    wattle([(-.34, s)] + bend(w + r, s + r, pi)[::-1] + bend(w + r, n - r, pi / 2)[::-1] + [(0, n)], seed=2)
    wattle([(.34, s)] + bend(e - r, s + r, -pi / 2) + bend(e - r, n - r, 0) + [(0, n)], seed=3)


def house():
    for x in (X0 + .10, -.57, .57, X1 - .10):
        for y in (Y0 + .12, Y1 - .12):
            lathe("stone_cut", [(.11, 0), (.085, .22), (.17, .25), (.18, .29), (.12, .34), (0, .34)], (x, y, 0), sides=14, edge=.006)
    for y in (Y0 + .05, Y1 - .05):
        beam("oak", (X0, y, FLOOR - .04), (X1, y, FLOOR - .04), .10, .10, edge=.006)
    planks(X0, X1, Y0, Y1, FLOOR + .04, .04, .17, "y")
    wide = (X1 - X0) / 6
    for i in range(6):                                       # six pointed doors in a row
        x = X0 + wide * (i + .5)
        with placed((0, Y0 + .03, 0), X90):
            pointed_frame_flat("oak", .30, FLOOR + .04, FLOOR + .28, .045, .05, x, .9)
        line = [(-.15, 0), (.15, 0)] + pointed(.30, .24, 8, .9)[::-1]
        plate("oak_dark", line, .02, (x, Y0 + .085, FLOOR + .045), X90, edge=.003)
        rivet((x + .09, Y0 + .072, FLOOR + .22), towards((0, -1, 0)), .012)
        beam("oak", (x - wide / 2, Y0 + .04, FLOOR + .04), (x - wide / 2, Y0 + .04, EAVES), .055, .06, edge=.004)
        fill = [(-wide / 2, .46), (wide / 2, .46), (wide / 2, EAVES - FLOOR), (-wide / 2, EAVES - FLOOR)]
        plate("oak", fill, .02, (x, Y0 + .075, FLOOR), X90, edge=.003)
    beam("oak", (X1, Y0 + .04, FLOOR), (X1, Y0 + .04, EAVES), .055, .06, edge=.004)
    for side, x in ((-1, X0), (1, X1)):
        planks_at = [Y0 + .05 + .17 * k for k in range(7)]
        for y in planks_at:
            box("oak", (.03, min(.165, Y1 - y), EAVES - FLOOR), (x - side * .015, y + .082, (FLOOR + EAVES) / 2), edge=.003, rounds=1, grain=2)
        with placed((0, (Y0 + Y1) / 2, 0), turned(0, 0, pi / 2)):
            pass
        gable_y = (Y0 + Y1) / 2
        half, t = (Y1 - Y0) / 2, math.tan(math.radians(PITCH))
        plate("oak", [(-half, 0), (half, 0), (0, half * t)], .03, (x - side * .015, gable_y, EAVES), turned(0, 0, pi / 2) @ X90, edge=.004)
    box("oak", (X1 - X0, .03, EAVES - FLOOR), (0, Y1 - .03, (FLOOR + EAVES) / 2), edge=.003, rounds=1, grain=0)
    with placed((0, (Y0 + Y1) / 2, 0)):
        ridge = gable_roof("shingle", X1 - X0, Y1 - Y0, EAVES, PITCH, over=.22, ends=.14, rafters=False, most=2600)
    y = (Y0 + Y1) / 2
    for dx in (-.09, .09):                                   # the dovecote's lantern
        for dy in (-.09, .09):
            beam("oak", (dx, y + dy, ridge - .10), (dx, y + dy, ridge + .10), .025, .025, edge=.002)
    lathe("oak_dark", [(.19, .10), (.20, .12), (.03, .24), (.0, .245)], (0, y, ridge), sides=4, start=pi / 4, end=pi / 4 + 2 * pi, edge=.003)
    lathe("bronze", [(0, .235), (.022, .255), (.008, .28), (0, .30)], (0, y, ridge), sides=10)
    ramp_y = Y0 - .28                                        # one ramp up to the doors
    beam("oak", (-.20, ramp_y - .30, .02), (-.20, Y0 + .02, FLOOR + .02), .05, .035, edge=.003)
    beam("oak", (.20, ramp_y - .30, .02), (.20, Y0 + .02, FLOOR + .02), .05, .035, edge=.003)
    for k in range(7):
        a = (k + .5) / 7
        y_, z = ramp_y - .30 + (Y0 - ramp_y + .30) * a, .03 + (FLOOR) * a
        box("oak", (.46, .06, .02), (0, y_, z + .02), edge=.002, rounds=1)


def feed():
    belt_in("belt_in_1", 0, -2.5, .85)
    # hopper under the end of the belt
    for s in (-1, 1):
        plate("oak", [(-.26, 0), (.26, 0), (.14, -.34), (-.14, -.34)][::-1], .028, (0, -1.50 + s * .22, .84), X90, edge=.004)
        plate("oak", [(-.22, .0), (.22, 0), (.20, -.34), (-.20, -.34)][::-1], .028, (s * .23, -1.50, .84), turned(0, 0, pi / 2) @ X90, edge=.004)
        for q in (-1, 1):
            beam("oak", (s * .26, -1.50 + q * .25, 0), (s * .24, -1.50 + q * .23, .86), .06, .06, edge=.005)
    y, z = -1.50, .46
    for s in (-1, 1):                                        # the auger's trough, falling to the east
        beam("oak", (0, y + s * .11, z - .04), (1.55, y + s * .11, z - .04), .025, .13, edge=.003)
    beam("oak", (0, y, z - .115), (1.55, y, z - .115), .22, .025, edge=.003)
    with moving("auger", (.72, y, z), spin="x", turns=-.5):
        rod("iron_forged", (-.76, 0, 0), (.80, 0, 0), .018, 10)
        points, faces = [], []
        for i in range(121):
            x, a = -.70 + 1.40 * i / 120, 2 * pi * 6 * i / 120
            for r in (.018, .080):
                points.append((x, r * math.cos(a), r * math.sin(a)))
        faces = [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(120)]
        coarse(sheet("iron_forged", points, faces))
        rod("iron_forged", (.80, 0, 0), (.80, 0, .13), .010, 8)
        rod("oak", (.79, 0, .13), (.92, 0, .13), .018, 10)
    for x in (.15, 1.45):
        for q in (-1, 1):
            beam("oak", (x, y + q * .14, 0), (x, y + q * .12, z), .05, .05, edge=.004)
    # the long feed trough, with grain in it
    for s in (-1, 1):
        beam("stone_cut", (.55, -.93 + s * .15, .14), (2.05, -.93 + s * .15, .14), .055, .20, edge=.008)
    for x in (.55, 2.05):
        box("stone_cut", (.07, .35, .22), (x, -.93, .14), edge=.008, rounds=1)
    with moving("feed", (1.30, -.93, .05), motion="level", axis="z", rise=.13):       # as much as there is
        box("straw", (1.42, .25, .07), (0, 0, .03), edge=.020, rounds=2)
        for k in range(40):
            lathe("straw", [(0, 0), (.022, .008), (0, .03)], (dice().uniform(-.66, .66), dice().uniform(-.10, .10), .060), turned(dice().uniform(-.6, .6)), sides=6)
    plate("oak", [(-.07, 0), (.07, 0), (.07, .50), (-.07, .50)], .02, (1.62, -1.40, .36), turned(math.radians(-118)), edge=.003)


def basin():
    x, y = -1.45, -.55
    lathe("stone_cut", [(.0, .0), (.40, 0), (.44, .06), (.52, .22), (.55, .28), (.55, .33), (.47, .335), (.45, .28), (.30, .13), (0, .11)], (x, y, 0), sides=24, edge=.008)
    lathe("liquid", [(0, .262), (.444, .262)], (x, y, 0), sides=24)
    for k in range(3):                                       # a pipe with a bronze spout from the west
        pass
    rod("iron_forged", (-2.36, y, .62), (-1.92, y, .62), .024, 12)
    beam("oak", (-2.34, y, 0), (-2.34, y, .72), .10, .10, edge=.006)
    lathe("bronze", [(.024, 0), (.040, .02), (.030, .055), (.020, .06)], (-1.93, y, .62), Y90, sides=14)
    rod("liquid", (-1.87, y, .60), (-1.82, y, .27), .008, 8)


def bell():
    x, y = 2.20, -2.20
    post(x, y, 0, 1.78, .12, stone=.14)
    sweep("iron_forged", bent([(x, y, 1.66), (x - .14, y + .14, 1.86), (x - .36, y + .36, 1.78)], .08, 6), circle(.016, 8))
    beam("iron_forged", (x, y, 1.45), (x - .22, y + .22, 1.79), .014, .024, edge=.002)
    px, py = x - .36, y + .36
    with moving("bell", (px, py, 1.76), turned(0, 0, -pi / 4), motion="open", axis="x", amplitude=35):
        rod("iron_forged", (0, 0, 0), (0, 0, -.06), .008, 8)
        lathe("bronze", [(.02, 0), (.055, -.015), (.068, -.06), (.085, -.13), (.11, -.165), (.10, -.172), (.075, -.13), (.058, -.065), (.042, -.028), (.012, -.02)], (0, 0, -.06), sides=22, edge=.002)
        lathe("iron_forged", [(0, -.19), (.022, -.175), (.022, -.165), (.005, -.14), (.005, -.03)], (0, 0, -.06), sides=10)
    sweep("oak", [(px + .05, py - .05, 1.55), (px + .10, py - .10, 1.0), (x - .08, y + .08, .70)], circle(.009, 6))


def life():
    straw_litter(-2.1, 2.1, -.4, 1.1, 900, seed=4)
    straw_litter(X0 - .4, X1 + .4, .9, Y1, 500, seed=9)
    bucket(.78, -.45)
    barrel((-.75, -1.90, 0), .22, .55)
    barrel((-1.20, -1.70, 0), .19, .48)
    crate((2.00, .25, 0), (.50, .42, .30), .2, seed=3, lid=False)
    straw_litter(1.80, 2.20, .10, .40, 120, z=.24, seed=12)
    basket((-2.0, .55, 0), .22, .28)
    d = random.Random(8)                                     # eggs in the basket and the crate, feathers on the ground
    for x, y, z in ((-2.0, .55, .24), (-1.93, .60, .23), (-2.05, .50, .23), (1.95, .25, .30), (2.07, .28, .29)):
        lathe("stone_cut", [(0, -.045), (.030, -.030), (.036, 0), (.024, .032), (0, .048)], (x, y, z), turned(d.uniform(1.2, 1.9), 0, d.random() * 6), sides=12)
    # a stool and a crook by the gate
    for k in range(3):
        a = 2 * pi * k / 3
        rod("oak", (.62 + .13 * math.cos(a), -1.95 + .13 * math.sin(a), 0), (.62 + .07 * math.cos(a), -1.95 + .07 * math.sin(a), .34), .018, 8)
    lathe("oak", [(0, 0), (.15, 0), (.155, .03), (.15, .045), (0, .045)], (.62, -1.95, .33), sides=18, edge=.003)
    sweep("oak", [(.50, -2.36, 0), (.52, -2.40, .95), (.58, -2.40, 1.12), (.66, -2.40, 1.10), (.68, -2.40, 1.02)], circle(.015, 8))


def make():
    fence()
    house()
    feed()
    basin()
    bell()
    life()

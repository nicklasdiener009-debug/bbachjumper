"""Kennel, 6 x 3 x 6 m. x east, y north, z up. Three stalls with pointed grilles in the north; a run between iron rails
before them; a belt from the south ends in a chute with a bronze flap that feeds three bowls; chains and collars on
hooks, carved hounds' heads at the ends of the ridge."""
import math
import random

from mathutils import Vector as V

from farmfar.yard import bucket, rails, straw_litter
from parts.house import *
from parts.machine import belt_in

X0, X1, Y0, Y1 = -2.75, 2.75, .85, 2.75
EAVES, PITCH, WALL = 1.66, 47, 1.30


def stalls():
    paving(X0 - .1, X1 + .1, Y0 - .2, Y1 + .1, top=.12, size=.6, seed=7)
    flat = lambda x, y, wide, turn: flat_wall("brick_laid", wide, WALL - .12, .18, .085, .25, (x, y, .12), turn)
    flat((X0 + X1) / 2, Y1, X1 - X0, turned())
    wide = (X1 - X0) / 3
    for i in range(4):
        x = X0 + wide * i
        flat(x, (Y0 + Y1) / 2, Y1 - Y0 - .2, turned(0, 0, pi / 2))
        post(x, Y0, .12, EAVES, .17, stone=.20)
        post(x, Y1, WALL, EAVES, .14, stone=0, iron=False)
        box("stone_cut", (.26, Y1 - Y0 - .2, .09), (x, (Y0 + Y1) / 2, WALL + .045), edge=.012, rounds=1)
    for y in (Y0, Y1):
        tie("oak", (X0 - .12, y, EAVES), (X1 + .12, y, EAVES), .13, .16)
    for i in range(3):
        x = X0 + wide * (i + .5)
        clear_ = wide - .17
        for s in (-1, 1):
            brace((x + s * clear_ / 2, Y0, EAVES - .08), (-s, 0), clear_ / 2, .50, .09, .07)
        with moving(f"grille_{i + 1}", (x, Y0 - .02, .14), motion="open", axis="z", rise=.55):
            half, spring = .52, .50
            for k in range(8):
                u = -half + 2 * half * k / 7
                top = spring + .30 * (1 - (abs(u) / half) ** 1.6)
                rod("iron_forged", (u, 0, 0), (u, 0, top), .013, 8)
                lathe("iron_forged", [(.013, 0), (.022, .02), (0, .07)], (u, 0, top), sides=4)
            for z in (.10, .45):
                beam("iron_forged", (-half - .02, 0, z), (half + .02, 0, z), .018, .045, edge=.003)
            rivet((.3, -.014, .45), towards((0, -1, 0)), .02, "bronze")
        for s in (-1, 1):                                   # the guides of the grille
            beam("iron_forged", (x + s * .57, Y0 - .02, .12), (x + s * .57, Y0 - .02, 1.55), .03, .05, edge=.003)
        straw_litter(x - .65, x + .65, Y0 + .1, Y1 - .15, 260, z=.12, seed=i)
        box("straw", (1.0, .75, .10), (x, Y1 - .55, .15), edge=.045, rounds=2)
    for x in (X0, X1):                                      # gable ends
        half, t = (Y1 - Y0) / 2, math.tan(math.radians(PITCH))
        plate("oak", [(-half, 0), (half, 0), (0, half * t)], .04, (x, (Y0 + Y1) / 2, EAVES + .08), turned(0, 0, pi / 2) @ X90, edge=.004)
    with placed((0, (Y0 + Y1) / 2, 0)):
        ridge = gable_roof("shingle", X1 - X0, Y1 - Y0, EAVES + .07, PITCH, over=.26, ends=.18, rafters=False, most=4500)
    for s in (-1, 1):                                       # a hound's head on each end of the ridge
        head = [(0, 0), (.14, .00), (.20, .07), (.30, .08), (.32, .13), (.22, .17), (.17, .24), (.14, .33), (.08, .26), (.02, .22), (-.02, .08)]
        plate("oak_dark", [(s * u, v) for u, v in head][::s], .06, (s * (X1 + .16), (Y0 + Y1) / 2, ridge + .02), X90, edge=.008)


def run():
    w, e, s = -2.9, 2.9, -2.9
    rails([(-.60, s), (w, s), (w, Y0 - .1)], .95)
    rails([(.60, s), (e, s), (e, Y0 - .1)], .95)
    for x in (-.60, .60, w, e):
        post(x, s, 0, 1.15, .11, stone=.12)
    straw_litter(w + .2, e - .2, s + .2, .5, 500, seed=21)


def feed():
    belt_in("belt_in_1", 0, -3.0, .85)
    # the chute falls from the end of the belt to a stone manger with three bowls
    y = -1.93
    beam("oak", (0, y - .20, .93), (0, -1.05, .52), .30, .03, edge=.003)
    for q in (-1, 1):
        beam("oak", (q * .15, y - .20, 1.00), (q * .15, -1.05, .59), .03, .14, edge=.003)
        beam("oak", (q * .19, -1.45, 0), (q * .17, -1.45, .68), .07, .07, edge=.005)
    with moving("flap", (0, -1.04, .66), motion="open", axis="x", amplitude=60):
        box("bronze", (.34, .02, .18), (0, 0, -.09), edge=.004, rounds=1)
        rod("iron_forged", (-.20, 0, 0), (.20, 0, 0), .012, 8)
    beam("stone_cut", (-1.75, -.72, .09), (1.75, -.72, .09), .44, .18, edge=.015)
    for x in (-1.2, 0, 1.2):
        lathe("iron_forged", [(0, .02), (.13, .02), (.17, .09), (.19, .10), (.18, .112), (.15, .105), (.115, .05), (0, .045)], (x, -.72, .18), sides=24)
        with moving(f"food_{x + 2:.0f}", (x, -.72, .20), motion="level", axis="z", rise=.065):      # as much as there is
            lathe("leather", [(0, .045), (.05, .042), (.105, .02), (.112, 0), (0, 0)], sides=20)
            for k in range(7):
                a = 2.4 * k
                lathe("leather", [(0, -.016), (.022, -.006), (.020, .010), (0, .018)], (.026 * math.sqrt(k) * math.cos(a), .026 * math.sqrt(k) * math.sin(a), .045), turned(k, 0, a), sides=8)
    for x, sgn in ((-.6, -1), (.6, 1)):
        beam("oak", (x, -.86, .42), (sgn * 1.75, -.86, .42), .05, .03, edge=.003)


def gear_on_the_wall():
    d = random.Random(4)
    for i, x in enumerate((-2.35, -1.95, 1.90, 2.32)):
        y = Y0 - .09
        rod("iron_forged", (x, y + .02, 1.52), (x, y - .06, 1.54), .010, 8)
        for k in range(14):                                 # a chain that hangs, and a collar on it
            lathe("iron_forged", [(.020, -.004), (.028, 0), (.020, .004)], (x + d.uniform(-.004, .004), y - .05, 1.50 - .040 * k), turned(pi / 2, 0, (k % 2) * pi / 2), sides=8)
        sweep("leather", [(x + .10 * math.cos(t), y - .05, .84 + .10 * math.sin(t)) for t in (2 * pi * q / 20 for q in range(20))], rect(.012, .045), closed=True)
        for q in range(5):
            a = pi + pi * q / 4
            lathe("bronze", [(.009, 0), (0, .035)], (x + .11 * math.cos(a), y - .05, .84 + .11 * math.sin(a)), towards((math.cos(a), 0, math.sin(a))), sides=6)


def life():
    bucket(1.85, -1.55)
    barrel((-2.45, -.10, 0), .24, .66)
    crate((2.40, -.15, 0), (.55, .45, .38), .15, seed=5)
    d = random.Random(9)
    for k in range(12):                                     # bones
        x, y, a = d.uniform(-2.4, 2.4), d.uniform(-2.5, .3), d.random() * 6
        e = V((math.cos(a), math.sin(a), 0)) * .09
        rod("stone_cut", V((x, y, .02)) - e, V((x, y, .02)) + e, .012, 8)
        for s in (-1, 1):
            lathe("stone_cut", [(0, -.02), (.022, -.01), (.022, .01), (0, .02)], V((x, y, .02)) + e * s, sides=8)
    lantern((-.86, Y0 - .24, 1.35), hang=.16)
    rod("iron_forged", (-.92, Y0, 1.55), (-.86, Y0 - .26, 1.57), .010, 8)


def make():
    stalls()
    run()
    feed()
    gear_on_the_wall()
    life()

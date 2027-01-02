"""Hedgeweaver, 2 x 2.5 x 2 m. x east, y north, z up; its front looks south. A hand loom that weaves one skin over the
workshop: a brass drum like a small water wheel on a shaft that comes in from the back, a row of wooden shuttles, a
bellows, an antler comb on an arm, a ratchet that visibly holds, and one lever. Moss hangs in its warp."""
import math
import random

from mathutils import Vector as V

from hedgeweaver.way import *
from parts.house import *

from hearth.drive import coupling, hull, small_bearing
from parts.machine import SHAFT
from parts.works import lever


def frame():
    for x in (-.80, .80):
        for y in (-.72, .72):
            box("stone_cut", (.30, .30, .14), (x, y, .07), edge=.02)
            beam("oak", (x, y, .14), (x, y, .92), .14, .14, edge=.016)
        beam("oak", (x, -.86, .92), (x, .86, .92), .14, .14, edge=.016)
        beam("oak", (x, -.72, .35), (x, .72, .35), .09, .11, edge=.01)
        beam("oak", (x, .55, .92), (x * .78, .55, 2.28), .13, .13, edge=.016)        # the posts that carry the comb's axle
        beam("oak", (x, -.05, .92), (x * .87, .52, 1.70), .09, .09, edge=.01)
        for z in (.86, .40):
            nut((x, -.79, z), towards((0, -1, 0)), .04)
    for y in (-.72, .72):
        beam("oak", (-.80, y, .55), (.80, y, .55), .09, .11, edge=.01)
    beam("oak", (-.72, .55, 2.34), (.72, .55, 2.34), .12, .12, edge=.016)
    for x in (-.62, .62):
        lathe("bronze", [(0, 0), (.06, 0), (.07, .05), (.03, .09), (.05, .14), (0, .18)], (x, .55, 2.38), sides=14)
        small_bearing((x * 1.02, COMB[1], COMB[2]), (1, 0, 0), bore=.035, size=.9, h=.05)
    for s in (-1, 1):                                   # iron shoes on the corners
        for y in (-.72, .72):
            box("iron_forged", (.17, .17, .05), (s * .80, y, .17), edge=.006)


def drum():
    x, y, z = HUB
    for s in (-.26, .26):
        beam("oak", (s * 1.9, y + s * .9, .92), (s * 1.9, y + s * .9, .93), .02, .02, edge=0)
    with moving("drum", HUB, spin="y", ratio=-1.0):
        rod("iron_forged", (0, -.42, 0), (0, .50, 0), .047, 12)
        for q in (-.17, .17):
            tube("brass", (0, q - .018, 0), (0, q + .018, 0), .52, .45, 48, .004)
            for k in range(6):
                a = 2 * pi * k / 6
                beam("bronze", (0, q, 0), (.47 * math.cos(a), q, .47 * math.sin(a)), .045, .03, edge=.004)
            lathe("bronze", [(0, -.04), (.11, -.04), (.09, .04), (0, .04)], (0, q, 0), Y90 @ turned(pi / 2), sides=24)
        for k in range(16):                              # the scoops between the rims
            a = 2 * pi * k / 16
            box("brass", (.13, .33, .014), (.485 * math.cos(a), 0, .485 * math.sin(a)), turned(0, -a - .55, 0), edge=.003)
    for yy in (-.02, .82):                               # the axle's bearings on two bearers
        pass
    for yy in (.12, .74):
        beam("oak", (-.86, yy, z - .17), (.86, yy, z - .17), .10, .12, edge=.012)
        small_bearing((0, yy, z), (0, 1, 0), bore=.05, size=1.0, h=.11)
    with moving("drive", (0, .92, SHAFT), spin="y", ratio=-1.0):
        with placed(turn=turned(0, 0, pi / 2)):
            coupling(1, .08)
    mark("port_drive", (0, 1.0, SHAFT))


def ratchet():
    x, y, z = HUB
    y = -.04
    with moving("ratchet_wheel", (0, y, z), spin="y", ratio=-1.0):
        line = []
        for k in range(TEETH):
            a, n = 2 * pi * k / TEETH, 2 * pi / TEETH
            line += [(OUTER * math.cos(a), OUTER * math.sin(a)), (ROOT * math.cos(a + .05), ROOT * math.sin(a + .05)), ((OUTER + ROOT) / 2 * math.cos(a + n * .55), (OUTER + ROOT) / 2 * math.sin(a + n * .55))]
        plate("iron_forged", line, .06, (0, 0, 0), X90, edge=.005)
        lathe("bronze", [(0, -.06), (.07, -.05), (.07, .05), (0, .06)], turn=towards((0, -1, 0)), sides=20)
    px, pz = PAWL
    beam("oak", (px + .10, y + .07, .92), (px + .10, y + .07, pz + .04), .07, .07, edge=.008)
    with moving("pawl", (px, y, pz), pawl=True):
        tx, tz = .125 - px, HUB[2] + .14 - pz
        plate("bronze", hull([(0, 0, .055), (tx, tz, .016)], 12), .055, (0, 0, 0), X90, edge=.005)
        rod("iron_forged", (0, -.06, 0), (0, .10, 0), .018, 10)
        lathe("iron_cast", [(0, -.04), (.04, -.025), (.045, 0), (.035, .03), (0, .04)], (.07, 0, .09), sides=14)
        rod("iron_forged", (0, 0, 0), (.07, 0, .09), .014, 8)


def shuttles():
    y, z = -.62, .98
    box("oak", (1.50, .34, .05), (0, y, z - .05), edge=.008, rounds=1)
    for q in (-.17, .17):
        box("bronze", (1.50, .025, .05), (0, y + q, z - .01), edge=.004)
    for n, col in enumerate(range(5)):
        x = -.52 + .26 * n
        with moving(f"shuttle_{n + 1}", (x, y, z), shuttle=n):
            lathe("oak", [(0, -.115), (.028, -.08), (.045, 0), (.028, .08), (0, .115)], (0, 0, .016), Y90, sides=14)
            lathe(("linen", "wool", "linen", "straw", "wool")[n], [(0, -.05), (.034, -.04), (.038, 0), (.034, .04), (0, .05)], (0, 0, .035), Y90, sides=12)
            for s in (-1, 1):
                lathe("brass", [(0, -.014), (.012, 0), (0, .022)], (s * .115, 0, .016), Y90 if s > 0 else Y90 @ turned(0, pi, 0), sides=10)
    d = random.Random(3)
    for i in range(15):                                  # the warp, up to the comb's beam
        x = -.63 + .09 * i
        rod("linen", (x, y + .17, z), (x * .92, .52, 2.28), .005, 5)
        if i % 2:
            for k in range(3):                           # moss already caught in it
                t = d.uniform(.25, .85)
                p = V((x, y + .17, z)).lerp(V((x * .92, .52, 2.28)), t)
                lathe("oak_green", [(0, -.035), (.028, -.012), (.022, .02), (0, .035)], p, turned(d.random(), d.random(), d.random() * 6), sides=7)


def comb_arm():
    with moving("comb", COMB, comb=True):
        rod("iron_forged", (-.68, 0, 0), (.68, 0, 0), .035, 12)
        for s in (-.42, .42):
            beam("oak", (s, 0, 0), (s * .9, -REACH * .55, .10), .06, .05, edge=.008)
            beam("oak", (s * .9, -REACH * .55, .10), (s * .8, -REACH, -.14), .055, .045, edge=.008)
        y, z = -REACH, -.16
        sweep("lime", [(-.52, y + .02, z + .05), (-.30, y - .01, z), (0, y - .02, z - .01), (.30, y - .01, z), (.52, y + .02, z + .05)], circle(.032, 10))
        for i in range(11):                              # the tines of antler, each a little bent
            x = -.40 + .08 * i
            long = .22 - .05 * abs(i - 5) / 5
            sweep("lime", [(x, y - .01, z), (x, y - .03, z - long * .55), (x + .004 * (i - 5), y - .01, z - long)], circle(.011, 8))
        for s in (-1, 1):
            sweep("lime", [(s * .50, y + .02, z + .04), (s * .62, y, z + .14), (s * .60, y - .03, z + .28)], circle(.022, 8))
            sweep("lime", [(s * .61, y, z + .13), (s * .72, y - .02, z + .18)], circle(.014, 8))


def bellows():
    x, y = -.62, -.12
    outline = [(-.17, -.34), (.17, -.34), (.20, .10), (.04, .38), (-.04, .38), (-.20, .10)]
    plate("oak", outline, .035, (x, y, .42), turned(0, 0, pi), edge=.006)
    box("oak", (.46, .70, .05), (x, y, .36), edge=.008)
    lathe("brass", [(.035, 0), (.02, .22), (.012, .22), (.012, 0)], (x, y - .42, .45), towards((0, -1, -.1)), sides=16)
    with moving("bellows", (x, y - .34, .455), bellows=True):
        plate("oak", [(px, py + .34) for px, py in outline], .035, (0, 0, .03), edge=.006)
        lathe("leather", [(0, 0), (.04, .01), (.045, .05), (0, .07)], (0, .42, .06), sides=12)
    for k in range(3):                                   # the folds of leather
        plate("leather", [(px * (1.0 - .04 * k), py * (1.0 - .04 * k)) for px, py in outline], .02, (x, y, .445 + .018 * k), turned(0, 0, pi), edge=.004)


def skein():
    """The first of the skin: strands that rise from the comb's beam, moss at their ends."""
    d = random.Random(11)
    for i in range(9):
        x = -.56 + .14 * i
        top = V((x * 1.2 + d.uniform(-.05, .05), .50 + d.uniform(-.25, .15), 2.41 + d.uniform(-.03, .04)))
        sweep("rope", [(x, .52, 2.30), V((x, .52, 2.30)).lerp(top, .5) + V((0, -.03, .02)), top], circle(.008, 6))
        lathe("oak_green", [(0, -.03), (.04, -.005), (.03, .022), (0, .035)], top, turned(d.random(), d.random(), 0), sides=8)


def make():
    paving(-.98, .98, -.98, .98, top=.05, size=.62, seed=21)
    frame()
    drum()
    ratchet()
    shuttles()
    comb_arm()
    bellows()
    skein()
    lever(.52, -.88, big=.55)

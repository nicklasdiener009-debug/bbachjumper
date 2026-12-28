"""Hull, fittings and oars. Its keel is where the rower stands. Bench, floor boards, rowlocks and the slanted axes of
the oars are those of `skiff` in unreal/Make/factory_parts/standin.py and of `OarAt` in FFPersonPose.cpp."""
import math
from math import pi

from kit import *  # noqa: F403
from parts.craft import Hull, coil, solid

# half width at the bottom and at the rail, height of both, place along the boat
HULL = Hull(((.3, .55, .1, .92, -1.9), (.4, .74, 0.0, .79, -.9), (.4, .78, 0.0, .77, .3), (.24, .56, .03, .85, 1.4),
             (.03, .06, .25, 1.12, 2.2)))
FLOOR, BENCH = .29, .62
PIN = (.76, .45, .97)
SLANT, OPENS = .40, .21
THICK = .028


def hull():
    stations = HULL.stations(30)
    HULL.strakes(5, THICK, stations)
    HULL.bottom(5, .045, stations)
    HULL.rail("oak_dark", .085, .06, stations, 1.012, .012)
    HULL.rail("oak", .045, .055, stations, .66, .05)          # the rubbing strake
    HULL.rail("oak_dark", .035, .05, stations, .93, -.045)         # inside, under the gunwale
    for up in (.18, .575):
        HULL.nails(up, THICK * 1.35, .23)
    for y in (-1.55, -1.1, -.65, -.2, .25, .7, 1.15, 1.6):
        for side in (-1, 1):
            path = [V((side * .03, y, float(HULL.curves[2](y)) + .04))] + [HULL.at(y, u, -.045, side) for u in (0, .12, .3, .55, .8, .97)]
            sweep("oak_dark", path, rect(.05, .05), round_=0, edge=.006)
    keel = [V((0, y, float(HULL.curves[2](y)) - .03)) for y in HULL.stations(24, -1.93, 2.19)]
    sweep("oak_dark", keel, rect(.09, .045), round_=0, edge=.008)
    # stem and sternpost
    stem = [V((0, 2.19, .22)), V((0, 2.23, .5)), V((0, 2.25, .85)), V((0, 2.24, 1.17))]
    sweep("oak_dark", stem, rect(.09, .085), round_=0, edge=.012)
    sweep("iron_forged", [p + V((0, .048, 0)) for p in stem], rect(.035, .012), round_=0, edge=.002)
    lathe("iron_forged", [(0, 1.17), (.055, 1.18), (.045, 1.22), (0, 1.235)], (0, 2.24, 0), sides=12)
    box("oak_dark", (.09, .07, .84), (0, -1.93, .53), edge=.012)
    transom()
    for up in (.25, .72):       # iron bands round the bow
        for side in (-1, 1):
            sweep("iron_forged", [HULL.at(y, up, THICK * 1.6, side) for y in (1.82, 1.96, 2.1, 2.19)], rect(.012, .05), round_=0, edge=.002)


def transom():
    for k in range(4):
        a, b = k / 4, (k + 1) / 4
        ring = [HULL.at(-1.9, a, 0, -1), HULL.at(-1.9, a, 0, 1), HULL.at(-1.9, b - .012, 0, 1), HULL.at(-1.9, b - .012, 0, -1)]
        solid("oak", [[(p.x, y, p.z) for p in ring] for y in (-1.915, -1.868)], edge=.005)
    box("oak_dark", (1.16, .085, .07), (0, -1.892, .93), edge=.012)
    for x in (-.32, .32):
        for z in (.34, .72):
            rivet((x, -1.918, z), turned(pi / 2), .018)
    ring_ = [(.07 * math.cos(2 * pi * i / 16), -1.945, .62 + .07 * math.sin(2 * pi * i / 16)) for i in range(16)]
    sweep("iron_forged", ring_, .012, closed=True, round_=0)


def boards():
    """What one stands on, the two benches and their knees."""
    for k in range(6):
        ys = HULL.stations(18, -1.84, 1.72)
        rings = []
        for y in ys:
            half = max(HULL.inside(y, FLOOR - .015) - .035, .03)
            a, b = -half + k * half / 3 + .006, -half + (k + 1) * half / 3 - .006
            rings.append([(a, y, FLOOR - .03), (b, y, FLOOR - .03), (b, y, FLOOR), (a, y, FLOOR)])
        solid("oak", rings, edge=.003)
    for y, half in ((-.15, .73), (1.05, .60)):
        half = min(half, HULL.inside(y, BENCH - .03) - .03)
        box("oak", (half * 2, .26, .05), (0, y, BENCH - .025), edge=.012, grain=0)
        box("oak_dark", (.07, .09, BENCH - FLOOR - .05), (0, y, (FLOOR + BENCH - .05) / 2), edge=.008)
        for side in (-1, 1):
            for off in (-.09, .09):
                rivet((side * (half - .07), y + off, BENCH), None, .013)
            beam("oak_dark", (side * (half - .02), y, BENCH + .1), (side * (half - .2), y, BENCH - .04), .06, .05)
    for side in (-1, 1):        # knees in the corners of the stern
        plate("oak_dark", [(side * .52, -1.86), (side * .52, -1.56), (side * .33, -1.86)], .05, (0, 0, .855))


def fittings():
    for side in (-1, 1):
        x, y = side * PIN[0], PIN[1]
        box("oak_dark", (.1, .26, .08), (x + side * .005, y, .815), edge=.015)
        box("iron_forged", (.07, .15, .022), (x, y, .865), edge=.004)
        rod("iron_forged", (x, y, .86), (x, y, .925), .022, 10)
        sweep("iron_forged", [(x, y - .062, 1.025), (x, y - .058, .955), (x, y - .035, .925), (x, y + .035, .925), (x, y + .058, .955),
                              (x, y + .062, 1.025)], .014, round_=0)
    coil((0, 1.55, FLOOR), .15, 3, .018)
    sweep("rope", [(0, 1.55, FLOOR + .06), (.06, 1.85, .62), (.05, 2.1, 1.0), (0, 2.19, 1.08)], .016, round_=0)
    ring_ = [(.06 * math.cos(2 * pi * i / 14), 2.3, 1.06 + .06 * math.sin(2 * pi * i / 14)) for i in range(14)]
    sweep("iron_forged", ring_, .011, closed=True, round_=0)


def oar(side):
    pin = V((side * PIN[0], PIN[1], PIN[2]))
    # The axis the oar goes round, and the oar as it lies at rest, at OPENS from it.
    axis = (-math.cos(SLANT), 0.0, side * math.sin(SLANT))
    with moving("oar_r" if side > 0 else "oar_l", tuple(pin), motion="wheel", axis=axis, turns=1.0):
        way = V((side * math.cos(SLANT + OPENS), 0, -math.sin(SLANT + OPENS)))
        up = V((side * math.sin(SLANT + OPENS), 0, math.cos(SLANT + OPENS)))
        north = V((0, 1, 0))
        line = lambda a, b, n: [way * (a + (b - a) * i / n) for i in range(n + 1)]
        sweep("oak", line(-.55, 1.27, 8), .026, round_=1)
        sweep("oak_dark", line(-.64, -.45, 2), .022, round_=1)      # the grip
        sweep("leather", line(-.11, .11, 3), .034, round_=1)
        for at_ in (-.45, -.12, .12):
            sweep("iron_forged", line(at_ - .012, at_ + .012, 1), .037 if abs(at_) < .2 else .029, round_=1)
        rings = []
        for far_, wide, thick in ((1.2, .026, .026), (1.32, .048, .018), (1.45, .075, .012), (1.58, .085, .01), (1.66, .08, .009),
                                  (1.68, .06, .007)):
            rings.append([way * far_ + up * -wide, way * far_ + north * -thick, way * far_ + up * wide, way * far_ + north * thick])
        solid("oak", rings, edge=.003, sharp=30)
        for s in (-1, 1):       # an iron tip strip on each face of the blade
            sweep("iron_forged", [way * 1.6 + up * (w * .9) + north * s * .011 for w in (-.085, 0, .085)], rect(.008, .03), round_=0)


def make():
    hull()
    boards()
    fittings()
    for side in (-1, 1):
        oar(side)
    for thing, _ in parts:
        thing["coarse"] = True

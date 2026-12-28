"""Hull, hold and deck fittings. Its bottom lies a fifth of a metre under the water; the hold's floor is where
BARGE_BED of crates/drawing/src/moving.rs lays the goods, .55 up."""
import math
from math import pi

from kit import *  # noqa: F403
from parts.craft import Hull, coil, solid

HULL = Hull(((1.0, 1.32, -.13, .8, -4.0), (1.1, 1.47, -.18, .75, -3.2), (1.1, 1.48, -.18, .73, 0.0), (1.1, 1.47, -.18, .74, 3.0),
             (.92, 1.37, -.16, .76, 3.9), (.52, .86, -.07, .8, 4.6), (.08, .15, .12, .86, 5.15)), .45)
DECK = .55
THICK = .045
AFT, FORE = -3.3, 3.55          # where the hold ends


def hull():
    stations = HULL.stations(44)
    HULL.strakes(4, THICK, stations, ("oak_dark", "oak_dark", "oak", "oak"))
    HULL.bottom(10, .06, stations)
    HULL.rail("oak_dark", .13, .08, stations, 1.015, -.005)
    HULL.rail("oak", .07, .11, stations, .66, .06)
    for up in (.12, .37, .87):
        HULL.nails(up, THICK * 1.4, .36, .017)
    for side in (-1, 1):        # iron bands where the bow begins and at the stern
        for y in (-3.75, 3.8, 4.5):
            path = [HULL.at(y, u, THICK * 2, side) for u in (0, .15, .4, .7, 1.0)]
            sweep("iron_forged", path, rect(.07, .016), round_=0, edge=.003)
    # stem and transom
    stem = [V((0, 5.1, .05)), V((0, 5.2, .4)), V((0, 5.22, .8)), V((0, 5.18, 1.04))]
    sweep("oak_dark", stem, rect(.17, .15), round_=0, edge=.02)
    sweep("iron_forged", [p + V((0, .082, 0)) for p in stem], rect(.06, .016), round_=0, edge=.003)
    for k in range(4):
        a, b = k / 4, (k + 1) / 4
        ring = [HULL.at(-4.0, a, .02, -1), HULL.at(-4.0, a, .02, 1), HULL.at(-4.0, b - .01, .02, 1), HULL.at(-4.0, b - .01, .02, -1)]
        solid("oak_dark" if k < 2 else "oak", [[(p.x, y, p.z) for p in ring] for y in (-4.02, -3.94)], edge=.008)
    box("oak_dark", (2.74, .13, .09), (0, -3.98, .81), edge=.018)
    for x in (-1.0, -.5, .5, 1.0):
        for z in (.05, .45, .7):
            rivet((x, -4.022, z), turned(pi / 2), .024)


def hold():
    """The floor of the hold, its battens, the ribs inside the sides and the two beams that end it."""
    planks = 12
    for k in range(planks):
        rings = []
        for y in HULL.stations(14, AFT, FORE):
            half = HULL.inside(y, DECK - .03) - .04
            a, b = -half + 2 * half * k / planks + .006, -half + 2 * half * (k + 1) / planks - .006
            rings.append([(a, y, DECK - .07), (b, y, DECK - .07), (b, y, DECK - .012), (a, y, DECK - .012)])
        solid("oak_grey", rings, edge=.005)
    for y in (-2.4, -.8, .8, 2.4):
        box("oak_dark", (2.6, .1, .016), (0, y, DECK - .008), edge=.004, grain=0)
        for x in (-1.2, -.4, .4, 1.2):
            rivet((x, y, DECK - .001), None, .015)
    for i in range(12):
        y = AFT + .35 + i * (FORE - AFT - .5) / 11
        for side in (-1, 1):
            path = [HULL.at(y, u, -.085, side) for u in (.55, .75, .99)]
            sweep("oak_dark", path, rect(.09, .075), round_=0, edge=.01)
    for y in (AFT, FORE):
        half = HULL.inside(y, .6) - .05
        box("oak_dark", (half * 2, .14, .22), (0, y, DECK + .02), edge=.02, grain=0)


def decks():
    """The steering deck aft and the small deck in the bow, a little above the hold."""
    for low, high, n in ((-3.93, AFT - .05, 5), (FORE + .06, 4.95, 9)):
        for k in range(n):
            a, b = low + (high - low) * k / n, low + (high - low) * (k + 1) / n
            h1, h2 = (max(HULL.inside(y, .66) - .06, .08) for y in (a + .006, b - .006))
            ring = [(-h1, a + .006), (h1, a + .006), (h2, b - .006), (-h2, b - .006)]
            solid("oak", [[(x, y, z) for x, y in ring] for z in (.6, .67)], edge=.006)
        for x in (-.6, .6):
            box("oak_dark", (.1, .1, .65), (x, low + .12 if low < 0 else low + .15, .28), edge=.012)


def bollard(x, y, z):
    for off in (-.11, .11):
        rod("oak_dark", (x, y + off, z - .05), (x, y + off, z + .24), .05, 14, edge=.01)
        lathe("iron_forged", [(0, 0), (.06, 0), (.062, .03), (.045, .05), (0, .055)], (x, y + off, z + .22), sides=14)
    rod("iron_forged", (x, y - .17, z + .14), (x, y + .17, z + .14), .022, 8)
    path = [(x + .065 * math.cos(a), y + .11 * math.sin(a), z + .11 + .012 * i / 8) for i in range(25) for a in (2 * pi * i / 10,)]
    sweep("rope", path, .016, round_=0)


def fittings():
    for side in (-1, 1):
        bollard(side * 1.05, -3.55, .67)
        bollard(side * .5, 4.15, .67)
        # a long pole laid on two crutches, to push off with
        for y in (-2.2, 1.9):
            sweep("iron_forged", [(side * 1.45, y, .78), (side * 1.45, y, .87), (side * 1.52, y, .9), (side * 1.52, y, .96)], .018, round_=0)
        sweep("oak", [(side * 1.48, -2.6 + .6 * i, .91) for i in range(10)], .032, round_=1)
        lathe("iron_forged", [(0, 0), (.04, 0), (.032, .12), (0, .2)], (side * 1.48, 2.8, .91), turned(-pi / 2), 10)
    coil((-.7, 3.9, .67), .21, 4, .024)
    coil((.55, -3.55, .67), .19, 3, .024)
    anchor()
    mast()
    helm()


def anchor():
    with placed((.45, 4.3, .71)):
        rod("iron_forged", (0, -.3, 0), (0, .25, 0), .032, 10)
        sweep("iron_forged", [(-.24, .1, 0), (-.16, .22, 0), (0, .27, 0), (.16, .22, 0), (.24, .1, 0)], .03, round_=0)
        for s in (-1, 1):
            plate("iron_forged", [(s * .24, .02), (s * .3, .13), (s * .18, .13)], .025)
        rod("oak_dark", (-.2, -.25, .03), (.2, -.25, .03), .032, 10)
        sweep("iron_forged", [(.055 * math.cos(2 * pi * i / 12), -.35 + .055 * math.sin(2 * pi * i / 12), 0) for i in range(12)],
              .012, closed=True, round_=0)


def mast():
    y = -3.6
    box("oak_dark", (.34, .34, .12), (0, y, .73), edge=.02)
    lathe("oak", [(0, .67), (.085, .67), (.065, 1.56), (0, 1.57)], (0, y, 0), sides=16)
    for z in (.86, 1.3):
        tube("iron_forged", (0, y, z), (0, y, z + .045), .092, .06, 16)
    lathe("bronze", [(0, 1.55), (.06, 1.56), (.035, 1.59), (.05, 1.63), (0, 1.68)], (0, y, 0), sides=14)
    beam("oak_dark", (-.42, y, 1.42), (.42, y, 1.42), .05)
    for side in (-1, 1):        # stays, and a lantern at each arm
        sweep("rope", [(0, y, 1.52), (side * 1.3, y - .25, .8)], .011, round_=0)
        x = side * .4
        rod("iron_forged", (x, y, 1.42), (x, y, 1.33), .008, 6)
        lathe("bronze", [(0, 1.34), (.065, 1.31), (.065, 1.29), (0, 1.29)], (x, y, 0), sides=12)
        lathe("fire", [(0, 1.29), (.046, 1.27), (.046, 1.19), (0, 1.18)], (x, y, 0), sides=12)
        lathe("bronze", [(0, 1.18), (.056, 1.18), (.035, 1.15), (0, 1.14)], (x, y, 0), sides=12)
        for i in range(4):
            a = pi / 4 + i * pi / 2
            rod("iron_forged", (x + .05 * math.cos(a), y + .05 * math.sin(a), 1.17), (x + .05 * math.cos(a), y + .05 * math.sin(a), 1.3), .006, 5)
    sweep("rope", [(0, y, 1.52), (0, y - .36, .84)], .011, round_=0)      # and one aft


def helm():
    """The rudder hangs behind the transom, its tiller reaches over it."""
    upright = Matrix(((0, 0, 1, 0), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))      # its x runs north, its y up
    plate("oak_dark", [(-4.04, .72), (-4.34, .72), (-4.4, .2), (-4.34, -.16), (-4.04, -.16)][::-1], .07, turn=upright, edge=.012)
    for z in (.1, .55):
        box("iron_forged", (.1, .22, .055), (0, -4.1, z), edge=.006)
    beam("oak_dark", (0, -4.1, .65), (0, -4.1, 1.0), .09)
    sweep("oak", [(0, -4.1, .97), (.34, -3.9, 1.04), (.55, -3.55, 1.08)], .036, round_=1)
    sweep("leather", [(.5, -3.633, 1.071), (.57, -3.517, 1.083)], .044, round_=1)


def make():
    hull()
    hold()
    decks()
    fittings()
    for thing, _ in parts:
        thing["coarse"] = True

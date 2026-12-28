"""Simple shapes of the skiff for greater distances, see ../far.py. Metres; x east, y north, z up."""
import math

from kit import V
from parts.craft import far_hull, quad
from skiff import body as b
from skiff.cover import COVER

SIZE, GRID, MARKS, INSIDE, POINTS = 512, .5, {}, {}, {}
HIDDEN = 1.01          # thin boards: nothing is left out as never seen, or slits open between them
OWN = OWN_2 = {"oar_l": 0, "oar_r": 0, "cover": 0}


def near(area, node, low, high, size):
    """How far the surface of a part may move in level 0."""
    if size < 1e-5:
        return None
    return .0015 if max(high - low) < .2 else .0025


def oars(d, sides, blade=True):
    for side in (-1, 1):
        d.node = "oar_r" if side > 0 else "oar_l"
        pin = V((side * b.PIN[0], b.PIN[1], b.PIN[2]))
        way = V((side * math.cos(b.SLANT + b.OPENS), 0, -math.sin(b.SLANT + b.OPENS)))
        up = V((side * math.sin(b.SLANT + b.OPENS), 0, math.cos(b.SLANT + b.OPENS)))
        d.bar([pin + way * -.62, pin + way * .3, pin + way * 1.28], .052, .052, (0, 1, 0), sides, ends=sides > 3, reach=.02)
        if blade:
            line = [pin + way * f + up * w for f, w in ((1.22, -.03), (1.68, -.085), (1.68, .085), (1.22, .03))]
            for s in (-1, 1):
                quad(d, [p + V((0, s * .012, 0)) for p in line], (0, s, 0), reach=.015)
    d.node = ""


def shell(d, count, ups, floor=b.FLOOR):
    far_hull(d, b.HULL, b.HULL.stations(count), ups, .045, floor)


def one(d):
    shell(d, 10, (0, .33, .66, 1.0))
    for y, half in ((-.15, .72), (1.05, .57)):
        d.box((-half, y - .13, b.BENCH - .05), (half, y + .13, b.BENCH), reach=.02)
    for side in (-1, 1):
        d.bar(b.HULL.line(1.01, .012, b.HULL.stations(10), side), .09, .065, (0, 0, 1), 4, reach=.03)
        d.box((side * .76 - .04, .39, .8), (side * .76 + .04, .51, 1.0), reach=.02)
    d.bar([(0, 2.19, .2), (0, 2.25, .8), (0, 2.24, 1.2)], .1, .09, (1, 0, 0), 4, ends=True, reach=.03)
    oars(d, 4)
    d.node = "cover"
    COVER.far(d, 6, 8)
    d.node = ""


def two(d):
    shell(d, 6, (0, .5, 1.0))
    for side in (-1, 1):
        d.bar(b.HULL.line(1.01, .012, b.HULL.stations(6), side), .09, .065, (0, 0, 1), 3, reach=.04)
    oars(d, 3)
    d.node = "cover"
    COVER.far(d, 4, 4)
    d.node = ""


def three(d):
    far_hull(d, b.HULL, [-1.9, -.9, .3, 1.4, 2.2], (0, .45, 1.0), .045, b.FLOOR, keel=False, inner=.08)
    d.node = "cover"
    COVER.far(d, 3, 2)
    d.node = ""


LEVELS = {1: (one, 4200, 1, .02), 2: (two, 900, 2, .05), 3: (three, 0, 1, 0)}

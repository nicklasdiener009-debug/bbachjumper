"""Simple shapes of the barge for greater distances, see ../far.py. Metres; x east, y north, z up."""
from boat import body as b
from boat.cover import COVER
from parts.craft import far_hull

SIZE, GRID, MARKS, INSIDE, POINTS = 1024, 1, {}, {}, {}
HIDDEN = 1.01          # thin boards: nothing is left out as never seen, or slits open between them
OWN = OWN_2 = {"cover": 0}


def near(area, node, low, high, size):
    """How far the surface of a part may move in level 0."""
    if size < 1e-5:
        return None
    return .002 if max(high - low) < .25 else .0035


def cover(d, nx, ny):
    d.node = "cover"
    COVER.far(d, nx, ny)
    d.node = ""


def one(d):
    far_hull(d, b.HULL, b.HULL.stations(18), (0, .25, .5, .75, 1.0), .06, b.DECK - .012)
    for side in (-1, 1):
        d.bar(b.HULL.line(1.015, -.005, b.HULL.stations(18), side), .14, .085, (0, 0, 1), 4, reach=.04)
    for low, high in ((-3.93, b.AFT - .05), (b.FORE + .06, 4.6)):
        h = b.HULL.inside(high if low > 0 else low, .66) - .06
        d.box((-h, low, .6), (h, high, .67), "d", reach=.03)
    d.bar([(0, -3.6, .67), (0, -3.6, 1.6)], .15, .15, (1, 0, 0), 6, ends=True, reach=.03)
    d.bar([(0, 5.1, .05), (0, 5.22, .6), (0, 5.18, 1.05)], .18, .16, (1, 0, 0), 4, ends=True, reach=.03)
    cover(d, 8, 20)


def two(d):
    far_hull(d, b.HULL, b.HULL.stations(9), (0, .5, 1.0), .05, b.DECK)
    for side in (-1, 1):
        d.bar(b.HULL.line(1.015, -.005, b.HULL.stations(9), side), .14, .085, (0, 0, 1), 3, reach=.05)
    d.bar([(0, -3.6, .6), (0, -3.6, 1.6)], .15, .15, (1, 0, 0), 4, reach=.04)
    cover(d, 4, 10)


def three(d):
    far_hull(d, b.HULL, [-4.0, -1.5, 1.5, 3.9, 5.15], (0, 1.0), .04, b.DECK, keel=False)
    cover(d, 3, 3)


LEVELS = {1: (one, 6000, 1, .02), 2: (two, 1400, 2, .05), 3: (three, 0, 1, 0)}

"""Simple shapes of the rail cart for greater distances, see ../far.py. Metres; x east, y north, z up."""
import math

from parts.craft import quad
from rail_cart import body as b
from rail_cart.cover import COVER

SIZE, GRID, MARKS, INSIDE, POINTS = 512, .5, {}, {}, {}
HIDDEN = 1.01          # thin boards: nothing is left out as never seen, or slits open between them
WHEELS = {f"wheel_{end}_{side}": (-1 if side == "l" else 1, -b.ENDS if end == "rear" else b.ENDS) for end in ("rear", "front") for side in "lr"}
OWN = OWN_2 = {**{name: 0 for name in WHEELS}, "cover": 0}


def near(area, node, low, high, size):
    """How far the surface of a part may move in level 0."""
    if size < 1e-5:
        return None
    return .0015 if max(high - low) < .2 else .0025


def ring(side, y, r, x, n):
    return [(side * b.ACROSS + x, y + r * math.cos(2 * math.pi * i / n), b.WHEEL + r * math.sin(2 * math.pi * i / n)) for i in range(n)]


def wheels(d, n, spokes):
    """spokes: the rim open with that many spokes, or else a full disc."""
    for name, (side, y) in WHEELS.items():
        d.node = name
        r = b.WHEEL
        for x, way in ((-.05, -1), (.05, 1)):
            if spokes:
                outer, inner = ring(side, y, r, x, n), ring(side, y, r - .1, x, n)
                for i in range(n):
                    j = (i + 1) % n
                    quad(d, [outer[i], outer[j], inner[j], inner[i]], (way, 0, 0), reach=.04)
                for i in range(spokes):
                    a = 2 * math.pi * (i + .5) / spokes
                    out, across = (math.cos(a), math.sin(a)), (-math.sin(a) * .033, math.cos(a) * .033)
                    p = [(side * b.ACROSS + x * .7, y + out[0] * q + s * across[0], b.WHEEL + out[1] * q + s * across[1])
                         for q, s in ((0, -1), (r - .08, -1), (r - .08, 1), (0, 1))]
                    quad(d, p, (way, 0, 0), reach=.03)
                quad(d, ring(side, y, .12, x * 1.8, 8), (way, 0, 0), reach=.03)
            else:
                quad(d, ring(side, y, r, x, n), (way, 0, 0), reach=.04)
        outer, other = ring(side, y, r, -.05, n), ring(side, y, r, .05, n)
        for i in range(n):
            j = (i + 1) % n
            mid = (0, outer[i][1] + outer[j][1] - 2 * y, outer[i][2] + outer[j][2] - 2 * b.WHEEL)
            quad(d, [outer[i], outer[j], other[j], other[i]], mid, reach=.04)
    d.node = ""


def cover(d, nx, ny):
    d.node = "cover"
    COVER.far(d, nx, ny)
    d.node = ""


def tub(d, thick=.06):
    """The box, open above, with its floor."""
    for side in (-1, 1):
        d.box((side * .69 - thick / 2, -1.52, b.FLOOR - .03), (side * .69 + thick / 2, 1.52, b.TOP), reach=.015, deep=.14)
        d.box((-.66, side * 1.49 - thick / 2, b.FLOOR - .03), (.66, side * 1.49 + thick / 2, b.TOP), "we", reach=.015, deep=.14)
    d.face((-.66, -1.46, b.FLOOR), (.66, -1.46, b.FLOOR), (.66, 1.46, b.FLOOR), (-.66, 1.46, b.FLOOR), reach=.02, deep=.1)


def one(d):
    tub(d)
    for side in (-1, 1):
        d.box((side * .39 - .07, -1.5, .76), (side * .39 + .07, 1.5, .96), reach=.03)
        d.box((-.65, side * 1.53 - .06, .76), (.65, side * 1.53 + .06, .96), reach=.03)
    wheels(d, 16, 8)
    cover(d, 6, 10)


def two(d):
    tub(d)
    d.box((-.46, -1.5, .76), (.46, 1.5, 1.0), reach=.04)
    wheels(d, 10, 0)
    cover(d, 4, 4)


def three(d):
    d.box((-.72, -1.52, .8), (.72, 1.52, b.TOP), "u", reach=.1, deep=.4)
    d.face((-.72, -1.52, b.TOP), (.72, -1.52, b.TOP), (.72, 1.52, b.TOP), (-.72, 1.52, b.TOP), reach=.015, deep=1.0)
    wheels(d, 6, 0)
    cover(d, 3, 2)


LEVELS = {1: (one, 4200, 1, .02), 2: (two, 900, 2, .05), 3: (three, 0, 1, 0)}

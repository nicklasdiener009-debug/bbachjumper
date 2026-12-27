"""The simple shapes of the yard for greater distances, see ../far.py: rims and floors of the beds and the water troughs. What
lies in the beds stays apart for each good, so that one can tell from afar what a yard makes."""
from parts.auto_far import near  # noqa: F401
from weathering_yard.body import FLOOR, HALF, MID, NORTH, RIM, SOUTH, STATES, TROUGH

SIZE, GRID, INSIDE, POINTS = 2048, 1.5, {}, {}
OWN = {f"goods_{name}": 850 for name in STATES[1:]}
OWN_2 = {f"goods_{name}": 165 for name in STATES[1:]}


class Marks(dict):
    def get(self, name, default=None):
        return name if name.startswith(("port_", "way_")) else default


MARKS = Marks()


def beds(d):
    for s in (-1, 1):
        x0, x1, y0, y1, w = s * MID - HALF, s * MID + HALF, SOUTH, NORTH, .325
        d.box((x0 - .1, y0 - .1, 0), (x1 + .1, y1 + .1, FLOOR + .015), "wensd", reach=.05, deep=.15)
        for low, high in (((x0 - w, y0 - w), (x0, y1 + w)), ((x1, y0 - w), (x1 + w, y1 + w)), ((x0, y0 - w), (x1, y0)), ((x0, y1), (x1, y1 + w))):
            d.box((*low, 0), (*high, RIM + .03), "d", reach=.05, deep=.2)


def far(d):
    beds(d)
    low, high = SOUTH - .10, NORTH - .10
    for s in (-1, 1):
        d.box((s * MID - .23, low, TROUGH - .02), (s * MID + .23, high, TROUGH + .26), reach=.05, deep=.4)
    d.box((-MID - .25, SOUTH - .56, TROUGH + .03), (MID + .25, SOUTH - .10, TROUGH + .31), reach=.05, deep=.4)
    d.box((-.14, .41, .3), (.14, .69, 4.72), "d", reach=.05, deep=.3)


LEVELS = {1: (beds, 9400, 1, .012), 2: (far, 1900, 2, .04), 3: (far, 0, 1, 0)}

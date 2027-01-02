"""One movement is set together in a round of 14 turns. u runs from 0 to 1 over that round. body.py builds from the same numbers."""
import math

from mathutils import Vector as V

pi = math.pi
PERIOD = 14
LINE_Y = -2.75                                  # the line the arms run along, over the middle of the table
TOP = 1.07                                      # of the table
LIFT = 1.05
#         where its belt ends, which arm, taken at, set down at, how far from the middle, height of its middle on the product
PARTS = {"plate": (-7.0, "west", .020, .155, 0.0, .035), "wheel": (2.5, "east", .135, .295, .20, .095),
         "barrel": (-2.5, "west", .275, .435, -.20, .115), "bridge": (7.0, "east", .415, .590, 0.0, .205)}
STOPS = {"west": [(0, -7), (.04, -7), (.135, 0), (.175, 0), (.245, -2.5), (.30, -2.5), (.41, -.20), (.455, -.20), (.60, -7), (1, -7)],
         "east": [(0, 2.5), (.16, 2.5), (.27, .20), (.315, .20), (.39, 7), (.44, 7), (.565, 0), (.61, 0), (.69, 2.5), (1, 2.5)]}
GONE, SOUTH_END = .80, -.55                     # the product has slid to the belt


def soft(a, b, u):
    t = min(1, max(0, (u - a) / (b - a)))
    return t * t * (3 - 2 * t)


def across(arm, u):
    """Where an arm stands along the beam."""
    stops = STOPS[arm]
    for (a, x0), (b, x1) in zip(stops, stops[1:]):
        if u <= b:
            return x0 + (x1 - x0) * soft(a, b, u)
    return stops[-1][1]


def high(arm, u):
    """How far its claw is lifted."""
    down = 0
    for _, who, take, put, _, _ in PARTS.values():
        if who == arm:
            for c in (take, put):
                down += soft(c - .022, c - .005, u) - soft(c + .005, c + .022, u)
    return LIFT * (1 - down)


def table(u):
    """The turn of the table: a quarter after each part."""
    return pi / 2 * sum(soft(c + .022, c + .065, u) for c in (.155, .295, .435, .590))


def part(name, u):
    """Place of a part's middle, its turn round z and whether it is to be seen."""
    x, arm, take, put, off, z = PARTS[name]
    if u < take - .03 or u >= GONE:
        return V((x, LINE_Y, TOP + z)), 0.0, 0.0
    if u < put:
        return V((across(arm, u) if u > take else x, LINE_Y, TOP + z + (high(arm, u) if u > take else 0))), 0.0, 1.0
    a = table(u) - table(put)
    out = (SOUTH_END - LINE_Y) * soft(.68, GONE, u)
    return V((off * math.cos(a), LINE_Y + off * math.sin(a) + out, TOP + z)), a, 1.0

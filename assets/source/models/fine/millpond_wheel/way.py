"""The wheel of the millpond in numbers, for body.py and moves.py. It is driven from above and its top goes south."""
import math

from mathutils import Vector as V

pi = math.pi
WY, WZ, R = -2.38, 2.62, 2.02                   # the wheel's axle and radius
BUCKETS, FULL = 24, 11                          # buckets, and how many of them hold water
MODULE = .0575
GREAT, SMALL = 68, 22                           # teeth; (68 + 22) / 2 * .0575 = 2.5875, the way from axle to drive shaft
RATIO = SMALL / GREAT
FIRST = .18                                     # angle from the top at which a bucket is filled


def load(k):
    def way(u):
        a = FIRST + 2 * pi * (k + u % 1) / BUCKETS
        return V((0, WY - (R - .17) * math.sin(a), WZ + (R - .17) * math.cos(a) - .02)), 0
    return way


WAYS = {f"water_{k}": (load(k), 1 / (BUCKETS * RATIO)) for k in range(FULL)}

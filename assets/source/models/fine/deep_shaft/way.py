"""How the skip, its ropes, the ore and the pump of the deep shaft go. body.py builds from the same numbers."""
import math

from mathutils import Vector as V

from parts.works import along, line

pi = math.pi
PERIOD = 10                                     # turns of the drive shaft for one skip of ore
SKIP_Y, LOW, TOP = -.50, 1.00, 7.60             # where it hangs, its pivot in the water and over the hopper
WHEEL_R, WHEEL_Z = .90, 13.5
WHEEL_Y = SKIP_Y - WHEEL_R
DRUM_Y, DRUM_Z, DRUM_R = -3.60, 6.05, .62
WATER = .78                                     # middle height of the water
TILT = 1.95
HOPPER = [V((0, .22, 6.35)), V((0, 2.90, 4.10)), V((0, 3.95, 1.17))]


def soft(a, b, u):
    t = min(1, max(0, (u - a) / (b - a)))
    return t * t * (3 - 2 * t)


def height(u):
    """Of the pivot: under water, up, over the hopper, down."""
    return LOW + (TOP - LOW) * (soft(.10, .50, u) - soft(.76, 1.0, u))


def tilt(u):
    return TILT * (soft(.53, .62, u) - soft(.69, .76, u))


def water(u):
    """Falls as the skip leaves with its load and the pump works, and climbs again until the next dip."""
    return WATER + .17 * math.cos(2 * pi * (u - .08))


BEGINS, ENDS = .575, .80                        # the ore on its way from the skip to the belt


def ore():
    """From the tilted skip over the hopper and down the chute, for u from 0 to 1 of BEGINS .. ENDS."""
    up = V((0, 0, .13))
    a, b, c = (p + up for p in HOPPER)
    start = V((0, SKIP_Y + .62, TOP - .42))
    return along([(.7, line(start, a.lerp(b, .22), .05, .5)), (1.5, line(a.lerp(b, .22), b, 0, 2)), (1.3, line(b, c, 0, 1.5)), (.5, line(c, c + V((0, .25, 0)), 0, .2))])


# the pump: a crank on the western shaft rocks a beam, the beam lifts the rod
PUMP_X, CRANK, ARM = -2.50, .36, 1.30
PIVOT = (ARM, 3.90)                             # y, z


def rocks(u):
    """Angle of the beam round x, the turn of the crank."""
    a = -2 * pi * u
    return a, -math.asin((CRANK * math.cos(a)) / ARM)


def rod_(u):
    """Foot and lean of the rod between the pin of the crank and the south end of the beam."""
    a, lean = rocks(u)
    y, z = -CRANK * math.sin(a), 1.5 + CRANK * math.cos(a)
    to_y, to_z = PIVOT[0] - ARM * math.cos(lean), PIVOT[1] - ARM * math.sin(lean)
    return y, z, math.atan2(-(to_y - y), to_z - z)

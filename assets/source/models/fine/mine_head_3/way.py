"""The large mine head: one heavy skip on guides, as in the deep shaft but dry, and a longer way for the ore. See deep_shaft/way.py."""
from deep_shaft.way import *

WHEEL_R, WHEEL_Z = 1.15, 14.9
WHEEL_Y = SKIP_Y - WHEEL_R
DRUM_Y, DRUM_Z, DRUM_R = -4.05, 2.35, 1.15
HOPPER = [V((0, .22, 6.35)), V((0, 1.95, 3.45)), V((0, 4.35, 1.17))]


def ore():
    up = V((0, 0, .13))
    a, b, c = (p + up for p in HOPPER)
    start = V((0, SKIP_Y + .62, TOP - .42))
    return along([(.6, line(start, a.lerp(b, .22), .05, .5)), (1.1, line(a.lerp(b, .22), b, 0, 2)), (1.6, line(b, c, 0, 2)), (.4, line(c, c + V((0, .25, 0)), 0, .2))])

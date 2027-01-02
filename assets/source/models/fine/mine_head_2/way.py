"""The two buckets of the winch mine head: one comes up full and tips while the other fills in the shaft."""
import math

from mathutils import Vector as V

from parts.works import along, line

pi = math.pi
PERIOD = 14
Y, LOW, HIGH = .85, 1.40, 5.35                  # where the buckets hang; the eye of their bail in the shaft and at the top
PIVOT = .85                                     # the bucket turns so far below the eye
X = {"west": -.75, "east": .75}
CHUTE = [V((0, 1.38, 3.80)), V((0, 2.52, 2.92)), V((0, 3.42, 1.17))]


def soft(a, b, u):
    t = min(1, max(0, (u - a) / (b - a)))
    return t * t * (3 - 2 * t)


def own(k, u):
    """The round as the bucket k sees it: the eastern one is half a round behind."""
    return (u + (.5 if k == "east" else 0)) % 1


def eye(k, u):
    u = own(k, u)
    return LOW + (HIGH - LOW) * (soft(.03, .47, u) - soft(.53 + .03, .97, u))


def tilt(k, u):
    u = own(k, u)
    return 1.25 * (soft(.45, .49, u) - soft(.525, .56, u))


def load(k, u):
    u = own(k, u)
    return soft(.0, .02, u) - soft(.475, .51, u)


START, END = .478, .66


def ore(k, side):
    up = V((0, 0, .12))
    a, b, c = (p + up for p in CHUTE)
    x = X[k] + side
    land = V((x * .9, a.y + .22, a.z - .16))
    return along([(.5, line((x, Y + .30, HIGH - PIVOT - .28), land, .12, .4)), (1.2, line(land, b, 0, 1.6)), (1.3, line(b, c, 0, 1.6)), (.4, line(c, c + V((0, .2, 0)), 0, .2))])

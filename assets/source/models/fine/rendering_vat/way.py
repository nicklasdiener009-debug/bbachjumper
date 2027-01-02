"""How the buckets, what they carry and what the paddle pushes out go through the rendering vat, for body.py and moves.py."""
import math

from mathutils import Vector as V

from parts.works import along, line

pi = math.pi
Y = .25                                         # middle of the vat
RIM, FILL, WIDE = 3.00, 2.74, 1.62              # of the vat: its edge, how full, half its width
PADDLE = .125                                   # turns for a turn of the shaft
CHAIN_Y, LOW, HIGH, REACH = -2.24, .78, 3.95, .26       # the chain of buckets: its two wheels and their radius
CHAIN = .44                                     # turns of its upper wheel
BUCKETS = 8
LONG = 2 * (HIGH - LOW) + 2 * pi * REACH
ROUND = LONG / (CHAIN * 2 * pi * REACH)         # turns of the shaft for a whole round of the chain
MOUTH, LIP = V((0, 1.80, 1.98)), V((0, 2.68, 1.14))     # the chute in the north


def loop(u, out=0.0):
    """The place of a link and how far it leans: up in the south, over the top, down in the north."""
    s = (u % 1) * LONG
    tall, bend = HIGH - LOW, pi * REACH
    r = REACH + out
    if s < tall:
        return V((0, CHAIN_Y - r, LOW + s)), 0
    s -= tall
    if s < bend:
        a = s / REACH
        return V((0, CHAIN_Y - r * math.cos(a), HIGH + r * math.sin(a))), -a
    s -= bend
    if s < tall:
        return V((0, CHAIN_Y + r, HIGH - s)), -pi
    a = (s - tall) / REACH
    return V((0, CHAIN_Y + r * math.cos(a), LOW - r * math.sin(a))), -pi - a


def bucket(u):
    return loop(u)


TIP = ((HIGH - LOW) + .55 * pi * REACH) / LONG           # where a bucket lets go


def load(u):
    """Out of the belt's end into a bucket, over the top, down the apron into the vat. In step with the buckets: it takes as
    long as they need for a round."""
    if u < TIP:
        place, lean = loop(u, .15)
        if u < .012:
            place.y -= .10 * (1 - u / .012)
        return place + V((0, 0, .02)), lean
    t = (u - TIP) / (1 - TIP)
    start = loop(TIP, .15)[0]
    for share, a, b in ((.16, start, V((0, -1.50, 3.36))), (.24, V((0, -1.50, 3.36)), V((0, -.98, 3.04))), (.10, V((0, -.98, 3.04)), V((0, -.80, FILL - .16)))):
        if t < share:
            return a.lerp(b, t / share), -2 * pi * t / share
        t -= share
    return V((0, -.80, FILL - .16)), 0


def out():
    up = V((0, 0, .08))
    legs = [(.5, line(MOUTH + V((0, -.45, .05)), MOUTH + up)), (2.2, line(MOUTH + up, LIP + up, 0, .6))]
    return along(legs), 2.7


WAYS = {"bucket": (bucket, ROUND), "load": (load, ROUND), "out": out()}

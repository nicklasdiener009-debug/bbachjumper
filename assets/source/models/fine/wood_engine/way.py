"""How the bellows, its board and the rod on the eccentric of the wood fire engine go; u is a turn of the shaft."""
import math

pi = math.pi
CENTRE_X = .62                                  # of fire and bellows
THROW, LONG, SHAFT_Z = .29, 2.12, 1.5           # of the eccentric, the rod, the shaft
ROD_X = -1.24
BASE, STEM = 1.74, 1.02                         # where the leather begins; from the board up to the cross beam
FOLDS = 5


def cross(u):
    """Height of the cross beam, and the lean of the rod; foot of the rod (y, z)."""
    a = -2 * pi * u
    y, z = -THROW * math.sin(a), SHAFT_Z + THROW * math.cos(a)
    return z + math.sqrt(LONG ** 2 - y * y), math.asin(y / LONG), (y, z)


def board(u):
    return cross(u)[0] - STEM


HIGHEST = SHAFT_Z + THROW + LONG - STEM

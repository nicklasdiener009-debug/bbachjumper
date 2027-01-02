"""How the Copper Kitchen moves, see ../moves.py. Everything repeats with each turn of the shaft, the lids every eight."""
import math

from mathutils import Matrix

from moves import Row
from parts.cam import cam_rows
from parts.machine import belt_moves

PERIOD = 1


def lid(u):
    """How far a lid is open: it trembles as the pot comes to the boil, is lifted, stands a while and falls shut."""
    if u < .30:
        return 0.0
    if u < .46:
        return .05 * abs(math.sin((u - .30) / .16 * 4 * math.pi)) * (u - .30) / .16
    if u < .56:
        v = (u - .46) / .10
        return v * v * (3 - 2 * v)
    return 1.0 if u < .84 else max(0.0, 1 - ((u - .84) / .07) ** 2)


def special(name, does, rest, film=True):
    if "lid" in does:
        return Row(name, 8, lambda u: (rest @ Matrix.Rotation(-math.radians(62) * lid((u + .5 * does["lid"]) % 1), 4, "X"), 1.0))
    return cam_rows(name, does, rest) or belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

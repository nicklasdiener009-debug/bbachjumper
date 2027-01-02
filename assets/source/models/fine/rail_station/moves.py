"""How the rail station moves: shafts and wheels by the drive shaft, the ends of the belts; the gantry runs along the
track and its trolley across it, once there and back in 24 turns. Twice in that time the points are set."""
import math

from mathutils import Matrix

from moves import Row
from parts.machine import belt_moves


THROW, BLADE = .09, 2.3


def over(u):
    """How far the points are over, 0 or 1 but for the moments in which they are set."""
    def step(a):
        v = min(max((u - a) / .035, 0), 1)
        return v * v * (3 - 2 * v)
    return step(.20) - step(.70)


def special(name, does, rest, film=True):
    if "blade" in does:             # one lies against its rail while the other stands off
        return Row(name, 24, lambda u: (rest @ Matrix.Rotation((over(u) - (does["blade"] < 0)) * THROW / BLADE, 4, "Z"), 1.0))
    if "slide" in does:
        return Row(name, 24, lambda u: (Matrix.Translation(((over(u) - .5) * THROW, 0, 0)) @ rest, 1.0))
    if "stand" in does:
        return Row(name, 24, lambda u: (rest @ Matrix.Rotation(math.pi / 2 * over(u), 4, "Z"), 1.0))
    if "gantry" in does:
        along, across = does["gantry"]

        def place(u):
            way = along * math.sin(2 * math.pi * u)
            out = Matrix.Translation((across * math.sin(4 * math.pi * u), way, 0)) @ rest
            if "roll" in does:                          # a wheel on the rail: it turns as far as it has come
                out = out @ Matrix.Rotation(-way / does["roll"], 4, "X")
            return out, 1.0
        return Row(name, 24, place)
    return belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

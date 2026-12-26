"""How the rail station moves: shafts and wheels by the drive shaft, the ends of the belts; the gantry runs along the
track and its trolley across it, once there and back in 24 turns."""
import math

from mathutils import Matrix

from moves import Row
from parts.machine import belt_moves


def special(name, does, rest, film=True):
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

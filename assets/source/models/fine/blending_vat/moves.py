"""The belt ends run, the vapour wheel on the lid turns, the pointer at the gauge rises with the game's `level`. In our
films it goes up and down once in 6 turns."""
import math

from mathutils import Matrix

from moves import Row
from parts.machine import belt_moves


def special(name, does, rest, film=True):
    if does.get("motion") == "level":
        if not film:
            return None
        part = lambda u: .5 - .5 * math.cos(2 * math.pi * u)
        return Row(name, 6, lambda u: (Matrix.Translation((0, 0, does["rise"] * part(u))) @ rest, 1.0))
    return belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

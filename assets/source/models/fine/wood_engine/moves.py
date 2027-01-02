"""The fire lifts the board of the bellows, the rod turns the wheel; the leather is drawn out and its hoops part evenly."""
from mathutils import Matrix

from moves import Row
from wood_engine.way import *


def special(name, does, rest, film=True):
    def row(place):
        return Row(name, 1, place)
    if "leather" in does:
        return row(lambda u: (rest, (board(u) - BASE) / (HIGHEST - BASE)))
    if "hoop" in does:
        return row(lambda u: (Matrix.Translation((CENTRE_X, 0, BASE + (board(u) - BASE) * does["hoop"])), 1.0))
    if name == "board":
        return row(lambda u: (Matrix.Translation((CENTRE_X, 0, board(u))), 1.0))
    if name == "rod":
        return row(lambda u: (Matrix.Translation((ROD_X, *cross(u)[2])) @ Matrix.Rotation(cross(u)[1], 4, "X"), 1.0))
    return None


def split(thing, film=True):
    return None

"""Shaft and wheels turn with the drive, the pawl clicks; the stone and the hand of the dial follow the game's `level`."""
from mathutils import Matrix

from moves import Row
from weight_tower.way import TEETH, lift


def special(name, does, rest, film=True):
    if "pawl" in does:          # once a tooth; the wheel makes half a turn in one of the drive
        return Row(name, 1, lambda u: (rest @ Matrix.Rotation(-lift(u * TEETH / 2), 4, "X"), 1.0))
    return None


def split(thing, film=True):
    return None

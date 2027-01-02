"""Oil drips into the three balls and pitch slides to the belt, see way.py; the pump and the wheels run by the shaft."""
from mathutils import Matrix

from fractionating_tower.way import WAYS, drop
from moves import Row
from parts.works import stream


def special(name, does, rest, film=True):
    if "drop" in does:
        fall = drop(does["drop"])

        def place(u):
            spot, size = fall(u)
            return Matrix.Translation(spot), size
        return Row(f"drop_{does['drop']}", 2, place, phase=does["phase"])
    return stream(name, does, WAYS, Row)


def split(thing, film=True):
    return None

"""The arms, the parts they carry, the table and the hand of the dial go by the laws in way.py."""
from mathutils import Matrix

from clockwork_assembler.way import *
from moves import Row, moved


def special(name, does, rest, film=True):
    def row(place):
        return Row(name, PERIOD, place)
    if "arm" in does:
        return row(lambda u: (Matrix.Translation((across(does["arm"], u), 0, 0)), 1.0))
    if "claw" in does:
        return row(lambda u: (Matrix.Translation((across(does["claw"], u), LINE_Y, TOP + high(does["claw"], u))), 1.0))
    if "pinion" in does:
        arm, r, z = does["pinion"], does["radius"], rest.translation.z
        return row(lambda u: (Matrix.Translation((across(arm, u), rest.translation.y, z)) @ Matrix.Rotation(across(arm, u) / r, 4, "Y"), 1.0))
    if "part" in does:
        def place(u):
            spot, turn, size = part(does["part"], u)
            return Matrix.Translation(spot) @ Matrix.Rotation(turn, 4, "Z"), size
        return row(place)
    if "table" in does:
        return row(lambda u: (moved(rest, axis="z", angle=table(u) * does["table"]), 1.0))
    return None


def split(thing, film=True):
    return None

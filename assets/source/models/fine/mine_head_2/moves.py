"""The winch turns one way and back: one bucket comes up as the other goes down. Rope paid out equals the turn of each wheel."""
from mathutils import Matrix

from mine_head_2.way import *
from moves import Row, moved


def at(x, y, z, angle=0.0):
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(angle, 4, "X")


def special(name, does, rest, film=True):
    k = name.split("_")[-1]
    if "hang" in does:
        return Row(name, PERIOD, lambda u: (rest, does["hang"] + eye(k, 0) - eye(k, u)))
    if "bail" in does:
        return Row(name, PERIOD, lambda u: (at(X[k], Y, eye(k, u)), 1.0))
    if "tips" in does:
        return Row(name, PERIOD, lambda u: (at(X[k], Y, eye(k, u) - PIVOT, -tilt(k, u)), 1.0))
    if "load" in does:
        return Row(name, PERIOD, lambda u: (at(X[k], Y, eye(k, u) - PIVOT, -tilt(k, u)), load(k, u)))
    if "lump" in does:
        k, way = does["lump"], ore(does["lump"], does["side"])

        def place(u):
            v = own(k, u)
            if not START < v < END:
                return Matrix.Translation(way(0)[0]), 0.0
            spot, roll = way((v - START) / (END - START))
            return at(*spot, roll), 1.0
        return Row(f"lump_{k}_{does['side']}", PERIOD, place, phase=does["phase"])
    if "sheave" in does:
        return Row(name, PERIOD, lambda u: (moved(rest, axis="x", angle=(eye(k, u) - eye(k, 0)) / does["sheave"]), 1.0))
    if "drum" in does:
        return Row(name, PERIOD, lambda u: (moved(rest, axis="x", angle=(eye("west", u) - LOW) / does["drum"]), 1.0))
    return None


def split(thing, film=True):
    return None

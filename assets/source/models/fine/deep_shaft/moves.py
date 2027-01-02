"""The skip dips, rises on its rope, tips and goes down again; the beam of the pump rocks. The laws stand in way.py."""
from mathutils import Matrix

from deep_shaft.way import *
from moves import Row

ORE = ore()


def at(x, y, z, angle=0.0):
    return Matrix.Translation((x, y, z)) @ Matrix.Rotation(angle, 4, "X")


def special(name, does, rest, film=True):
    def row(place):
        return Row(name, PERIOD, place)
    if name == "bail":
        return row(lambda u: (at(0, SKIP_Y, height(u)), 1.0))
    if name == "skip":
        return row(lambda u: (at(0, SKIP_Y, height(u), -tilt(u)), 1.0))
    if name == "load":                  # comes up out of the water with the skip and slides out of it
        return row(lambda u: (at(0, SKIP_Y, height(u), -tilt(u)), soft(.01, .08, u) - soft(.57, .63, u)))
    if name == "drip":
        # begins later in its row, because the model has it where its row begins, and it hangs far below the skip
        later = lambda u: (at(0, SKIP_Y, height(u)), soft(.13, .19, u) - soft(.26, .46, u))
        return Row(name, PERIOD, lambda u: later((u + .4) % 1), phase=.6)
    if "rope" in does:
        return row(lambda u: (rest, (WHEEL_Z - height(u) - does["above"]) / does["length"]))
    if name in ("drum", "rope_wheel"):
        r = does["radius"]
        return row(lambda u: (rest @ Matrix.Rotation((height(u) - LOW) / r, 4, "X"), 1.0))
    if name == "water":
        return row(lambda u: (at(0, 0, water(u)), 1.0))
    if "lump" in does:
        def place(u):
            if not BEGINS < u < ENDS:
                return Matrix.Translation(ORE(0)[0]), 0.0
            spot, roll = ORE((u - BEGINS) / (ENDS - BEGINS))
            return at(*spot, roll), 1.0
        return Row("lump", PERIOD, place, phase=does["lump"])
    if name == "pump_beam":
        return Row(name, 1, lambda u: (at(PUMP_X, *PIVOT, rocks(u)[1]), 1.0))
    if name == "pump_rod":
        return Row(name, 1, lambda u: (at(PUMP_X, *rod_(u)), 1.0))
    if name == "plunger":
        return Row(name, 1, lambda u: (at(PUMP_X, 2 * ARM, PIVOT[1] + ARM * math.sin(rocks(u)[1])), 1.0))
    return None


def split(thing, film=True):
    return None

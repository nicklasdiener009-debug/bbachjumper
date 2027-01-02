"""How the river dock moves: the shafts and the great treadwheel by the drive shaft, the ends of the belts; the crane's
jib swings from the boat to the quay and back once in 16 turns; the
floats ride on the stream and draw their lines taut."""
import math

from kit import at
from mathutils import Matrix

from moves import Row, moved
from parts.machine import belt_moves
from river_dock.way import float_at, rope


def special(name, does, rest, film=True):
    if "mooring" in does:
        n, half = does["mooring"], does["half"]
        if half == 2:
            return Row(name, 16, lambda u: (Matrix.Translation(float_at(n, u)), 1.0))
        return Row(name, 16, lambda u: (at(*rope(n, half, u)), 1.0))
    if "swing" in does:
        return Row(name, 16, lambda u: (moved(rest, axis="z", angle=math.radians(does["swing"]) * math.sin(2 * math.pi * u)), 1.0))
    return belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

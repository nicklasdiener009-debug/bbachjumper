"""Crank and wheels spin; beam, connecting rod and pump rod follow the crank pin, and oil gushes at each stroke."""
import math

from mathutils import Matrix

from moves import Row
from oil_well import sizes as s


def at(rest, y, z, angle):
    """The rest place moved so that its middle lies at y, z, turned by angle about x."""
    return Matrix.Translation((rest.translation.x, y, z)) @ Matrix.Rotation(angle, 4, "X") @ rest.to_3x3().to_4x4()


def special(name, does, rest, film=True):
    y0, z0 = s.pin(0)
    lean0 = math.atan2(s.PIVOT[2] + s.REAR * math.sin(s.beam(0)) - z0, s.PIVOT[1] + s.REAR * math.cos(s.beam(0)) - y0)
    if name == "beam":
        return Row(name, 3, lambda u: (at(rest, s.PIVOT[1], s.PIVOT[2], s.beam(u)), 1.0))
    if name == "pitman":
        def place(u):
            y, z = s.pin(u)
            t = s.beam(u)
            lean = math.atan2(s.PIVOT[2] + s.REAR * math.sin(t) - z, s.PIVOT[1] + s.REAR * math.cos(t) - y)
            return at(rest, y, z, lean - lean0), 1.0
        return Row(name, 3, place)
    if name == "pump_rod":
        return Row(name, 3, lambda u: (Matrix.Translation((0, 0, -s.HEAD * s.beam(u))) @ rest, 1.0))
    if name == "gush":              # oil comes while the rod goes up, and thins out to nothing while it sinks
        def pour(u):
            up = (s.beam(u - .01) - s.beam(u + .01)) * 12
            return rest, 1.0 if up > .08 else 0.0
        return Row(name, 3, pour)
    return None


def split(thing, film=True):
    return None

"""The buckets on their chain, what they carry, the blisters that swell and burst in the vat."""
from mathutils import Matrix

from moves import Row
from parts.works import stream
from rendering_vat.way import WAYS


def special(name, does, rest, film=True):
    if "blister" in does:
        def swell(u):
            # up slowly, gone at once
            high = (u / .8) ** .6 if u < .8 else max(0, 1 - (u - .8) / .05)
            return rest, max(high, 0)
        return Row("blister_" + name, 1.7 + .45 * does["blister"], swell, phase=does["phase"])
    return stream(name, does, WAYS, Row)


def split(thing, film=True):
    return None

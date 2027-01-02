"""How the Hedgeweaver moves: the drum and the ratchet by the shaft; the pawl clicks, the shuttles cross one after the
other, the comb rakes up and down and the bellows breathe."""
from mathutils import Matrix

from hedgeweaver.way import TEETH, bellows, comb, lift, shuttle
from moves import Row


def special(name, does, rest, film=True):
    if "pawl" in does:
        return Row(name, 1, lambda u: (rest @ Matrix.Rotation(-lift(u * TEETH), 4, "Y"), 1.0))
    if "shuttle" in does:
        return Row(name, 1, lambda u, n=does["shuttle"]: (Matrix.Translation((shuttle(n, u) - shuttle(n, 0), 0, 0)) @ rest, 1.0))
    if "comb" in does:
        return Row(name, 2, lambda u: (rest @ Matrix.Rotation(comb(u), 4, "X"), 1.0))
    if "bellows" in does:
        return Row(name, 1, lambda u: (rest @ Matrix.Rotation(bellows(u), 4, "X"), 1.0))
    return None


def split(thing, film=True):
    return None

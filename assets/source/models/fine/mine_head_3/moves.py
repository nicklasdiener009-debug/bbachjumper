"""The skip, its bail, the drum and the rope wheel go as in the deep shaft; rope and ore have their own lengths, see way.py."""
from deep_shaft import moves as deep
from mine_head_3.way import *
from moves import Row

ORE = ore()


def special(name, does, rest, film=True):
    if "rope" in does:
        return Row(name, PERIOD, lambda u: (rest, (WHEEL_Z - height(u) - does["above"]) / does["length"]))
    if "lump" in does:
        def place(u):
            if not BEGINS < u < ENDS:
                return deep.Matrix.Translation(ORE(0)[0]), 0.0
            spot, roll = ORE((u - BEGINS) / (ENDS - BEGINS))
            return deep.at(*spot, roll), 1.0
        return Row("lump", PERIOD, place, phase=does["lump"])
    return deep.special(name, does, rest, film)


def split(thing, film=True):
    return None

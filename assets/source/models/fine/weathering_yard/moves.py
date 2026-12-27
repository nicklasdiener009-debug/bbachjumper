"""The yard stands still but for the ends of its belts; what lies in its beds is shown by its states."""
from parts.machine import belt_moves

PERIOD = 1


def special(name, does, rest, film=True):
    return belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

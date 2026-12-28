"""Only the belt end moves."""
from parts.machine import belt_moves


def special(name, does, rest, film=True):
    return belt_moves(name, does, rest, film)


def split(thing, film=True):
    return None

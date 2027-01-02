"""Ore that tumbles and mud in the scoops go the ways in way.py; everything else turns as body.py says."""
from moves import Row
from ore_washer.way import WAYS
from parts.works import stream


def special(name, does, rest, film=True):
    return stream(name, does, WAYS, Row)


def split(thing, film=True):
    return None

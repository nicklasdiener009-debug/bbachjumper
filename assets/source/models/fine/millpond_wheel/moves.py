"""The water in the buckets goes down with them, one pitch at a time, and stays level; everything else as body.py says."""
from moves import Row
from millpond_wheel.way import WAYS
from parts.works import stream


def special(name, does, rest, film=True):
    return stream(name, does, WAYS, Row)


def split(thing, film=True):
    return None

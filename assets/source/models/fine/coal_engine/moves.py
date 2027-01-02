"""How the Coal Fire Engine moves, see ../moves.py. T counts turns of the drive shaft; the crank goes round once in two.

Nothing here is a guess: sizes.pose gives every joint from the crank's angle, so that each pin stays in its eye.
"""
from kit import at, turned
from moves import Row
from parts.works import placed_at
from power.running import common

from . import sizes as s
from .way import COAL, TURNS

SPOT = {                            # node: (joint it hangs from, angle it has there)
    "beam": (lambda p: s.PIVOT, lambda p: p["beam"]),
    "main_links": (lambda p: p["e"], lambda p: p["link"]),
    "back_links": (lambda p: p["b"], lambda p: p["link"]),
    "parallel_bars": (lambda p: p["p"], lambda p: p["bar"]),
    "radius_rods": (lambda p: s.FIX, lambda p: p["radius"]),
    "piston_rod": (lambda p: (s.CYL_Y, p["p"][1]), lambda p: 0),
    "connecting_rod": (lambda p: p["n"], lambda p: p["rod"]),
    "plug_link": (lambda p: p["g"], lambda p: p["plug_link"]),
    "plug_rod": (lambda p: p["plug"], lambda p: 0),
    "pump_link": (lambda p: p["q"], lambda p: p["pump_link"]),
    "pump_rod": (lambda p: p["pump"], lambda p: 0),
}


def place(name, u=0.0):
    """Where a node stands after the share u of a round. The areas build their parts at u 0 with the same function."""
    if name[:-1] in ("lever_", "valve_"):
        k, turn = int(name[-1]) - 1, s.lever(u)
        if name.startswith("lever"):
            return at((0, s.ARBOR_Y, s.ARBORS[k]), turned(-turn))
        return at((0, 0, s.ARBORS[k] + s.VALVE_ARM * s.math.sin(turn)))
    p = s.pose(u)
    joint, angle = (f(p) for f in SPOT[name])
    return at((0, *joint), turned(angle))


def special(name, does, rest, film=True):
    if "joint" in does:
        return Row(name, s.TURNS, lambda u: (place(name, u), 1.0))
    if str(does.get("stream", "")).startswith("coal"):
        x = (-.17, 0, .16)[int(does["stream"][-1]) - 1]
        return Row(does["stream"], TURNS, lambda u: (at((x, 0, 0)) @ placed_at(COAL(u)), 1.0), phase=does["phase"])
    return common(name, does, rest, film)


def split(thing, film=True):
    return None

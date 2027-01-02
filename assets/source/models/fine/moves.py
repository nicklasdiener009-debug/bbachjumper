"""How the parts of a machine move: for a film here, and as a table for the game.

T counts turns of the drive shaft. Every moving node has a place(T): a matrix in the model's own directions (x east,
y north, z up) and a stretch along its own z, 0 where it can't be seen. A machine's own movements stand in <machine>/moves.py:

    PERIOD              turns after which everything looks the same again
    special(name, does, rest, film) -> Row or None for the plain ones below. film: for a film here, not for the game
    split(thing, film)        -> [(new thing, Row)] in its place, for a chain that lies in one mesh, or None

Plain ones, from the extras of a node:
    spin="x" | "y" | "z", ratio            turned by ratio * T turns round its own axis
    slide= / stretch=, amount, ratio, phase     on a crank: amount * (sin(2 pi (ratio T + phase)) - sin(2 pi phase))

For the game a spin stays a spin, all others become rows of a table, see `table`.
"""
import importlib
import json
import math
import struct
from dataclasses import dataclass
from typing import Callable

import bpy
from mathutils import Matrix, Quaternion, Vector

pi = math.pi
STEPS = 1024        # points in a row of the table
AXES = {"x": (1, 0, 0), "y": (0, 1, 0), "z": (0, 0, 1)}


@dataclass
class Row:
    """place(u) for u from 0 to 1, which takes `turns` turns of the drive shaft. Nodes with the same key share a row
    of the table and differ in `phase`, the u at which they start."""
    key: str
    turns: float
    place: Callable
    phase: float = 0.0

    def at(self, T):
        return self.place((self.phase + T / self.turns) % 1)


def moved(rest, x=0.0, y=0.0, z=0.0, axis=None, angle=0.0):
    """The rest place, then a way and a turn (radians) seen from there."""
    out = rest @ Matrix.Translation((x, y, z))
    return out @ Matrix.Rotation(angle, 4, Vector(AXES[axis])) if axis else out


def plain(name, does, rest):
    if "ratio" not in does:
        return None
    ratio = does["ratio"]
    if "spin" in does:
        return Row("spin", 1 / abs(ratio), lambda u: (moved(rest, axis=does["spin"], angle=math.copysign(2 * pi * u, ratio)), 1.0))
    way = lambda u: does["amount"] * (math.sin(2 * pi * (math.copysign(u, ratio) + does["phase"])) - math.sin(2 * pi * does["phase"]))
    if "stretch" in does:
        return Row(name, 1 / abs(ratio), lambda u: (rest, 1 + way(u) / does["length"]))
    return Row(name, 1 / abs(ratio), lambda u: (moved(rest, **{does["slide"]: way(u)}), 1.0))


def belt(name, does, rest, film):
    """The ends of belts inside a machine, which run by its shaft also where the machine's own moves.py says nothing of them."""
    if "way" not in does or "motion" in does:
        return None
    from parts.machine import belt_moves
    return belt_moves(name, does, rest, film)


class Moves:
    """All movements of a machine. things: its meshes as make.fetch gives them; chains are cut into their links."""

    def __init__(self, machine, things, film=True):
        self.own = importlib.import_module(machine + ".moves")
        self.rows = {}                                       # thing: Row
        for thing in [t for t in things if t.type == "MESH"]:
            links = self.own.split(thing, film) if len(thing.keys()) else None
            if links is not None:
                things.remove(thing)
                for new, row in links:
                    things.append(new)
                    self.rows[new] = row
            else:
                name = thing.name.split(".")[0]
                does = dict(thing.items())
                row = does and (self.own.special(name, does, thing.matrix_world.copy(), film) or plain(name, does, thing.matrix_world.copy())
                                or belt(name, does, thing.matrix_world.copy(), film))
                if row:
                    self.rows[thing] = row

    def rest(self):
        """Everything where it stands at T 0, in its full size. The game works out from the table how a part stood here."""
        for thing, row in self.rows.items():
            if row.key != "spin":
                place = row.at(0)[0]
                if any(abs(v - 1) > 1e-4 for v in place.to_scale()):      # a movement may squeeze a part; its node never does
                    where, turn, _ = place.decompose()
                    place = Matrix.LocRotScale(where, turn, None)
                thing.matrix_world = place

    def show(self, T):
        for thing, row in self.rows.items():
            place, stretch = row.at(T)
            thing.hide_render = stretch < .01
            thing.matrix_world = place @ Matrix.Diagonal((1, 1, max(stretch, .01), 1))


def for_game(rows, file):
    """Writes the table and gives the extras of every node: {name: extras}, see "What a finished .glb holds" in
    ../README.md. `rows` is {name: (Row, extras so far)}."""
    number = table([row for row, _ in rows.values() if row.key != "spin"], file)
    out = {}
    for name, (row, does) in rows.items():
        if row.key == "spin":
            x, y, z = AXES[does["spin"]]
            out[name] = {"motion": "spin", "axis": [float(x), float(z), float(-y)], "turns": does["ratio"]}
        else:
            out[name] = {"motion": "table", "row": number[row.key], "phase": round(row.phase * 360, 4)}
    return out


def table(rows, file):
    """Writes the rows as one table and gives {key: number}.

    file.json   {"steps": 256, "rows": [{"key", "turns"}]}: a row lasts `turns` turns of the drive shaft and then starts again
    file.bin    floats, little end first: rows x steps x 8. Place x, y, z and stretch; then the turn as a quaternion
                x, y, z, w. Directions of the .glb: x east, y up, z south, metres. Go straight from one step to the next, the
                last goes on to the first. Quaternions next to each other lie on the same side, also across the end.
    A corner p, seen from its node, stands at  place + turn * (p with its own up times stretch).
    In the .glb every node stands where the table has it at its phase, but in its full size, also where the stretch is 0.
    """
    file_turn = Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))       # model to file
    out, listed, number = bytearray(), [], {}
    for row in rows:
        if row.key in number:
            continue
        number[row.key] = len(listed)
        listed.append({"key": row.key, "turns": round(row.turns, 6)})
        before = None
        for i in range(STEPS):
            place, stretch = row.place(i / STEPS)
            q = (file_turn @ place.to_3x3().normalized() @ file_turn.transposed()).to_quaternion()
            if before and before.dot(q) < 0:
                q = -q
            before = q
            out += struct.pack("<8f", *(file_turn @ place.translation), stretch, q.x, q.y, q.z, q.w)
    file.with_suffix(".bin").write_bytes(out)
    file.with_suffix(".json").write_text(json.dumps({"steps": STEPS, "rows": listed}, indent=1) + "\n", "utf-8")
    return number

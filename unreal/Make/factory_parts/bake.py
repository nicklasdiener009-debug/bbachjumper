"""Prepares the finished models for bulk drawing. Needs only Python, no engine.

    python3 bake.py <folder with .glb files> <output folder> [<content/data>]

A machine is drawn as one mesh however many wheels it has, so every corner must know how it moves.
This writes, per model and level of detail, `<id>_level0.glb` to `_level3.glb` with one mesh in which
the texture coordinates 3 to 6 hold that:

    3: pivot north, pivot east      5: axis north, axis east
    4: pivot up, kind + phase       6: axis up, turns

in metres, in the axes of the engine after import (x north, y east, z up). Kinds are listed in KINDS.
A part that is only seen in some states of its thing, such as the bell that rings, adds 32 for the first state, 64 for
the second and so on to its kind, BY_STATE when its movement begins with the state, and ONCE when it ends there too.
Coordinate 7 of a machine says when each loose piece of it comes when the machine builds itself, see `rises`.
Kind TABLE is different: 5 holds the row of moves.png and the phase, 6 a nought and how often its row passes in one
turn of the drive shaft. See Moves.
It also writes `marks.txt`, the openings and ways of every model for `ff_draw_models`, in the axes
of the simulation, `models.json`, the list of files with the numbers that a check can compare, and
`same.json`, what is drawn in the place of things that have no model of their own. A belt also gets `<id>_x8`, eight
of its last level in a row, for far away. With content/data
everything in there that has no finished model gets a plain piece, see standin.py.
"""
import bisect
import itertools
import json
import math
import re
import struct
import sys
import zlib
from array import array
from pathlib import Path

import standin

STILL, SPIN, SWING, SLIDE, SIGNAL, TABLE, SCROLL, ROLL, STRIDE, COVER, OPEN, RAISE, LEVEL, CLIMB = range(14)
STATES, BY_STATE, ONCE = 8, 1 << 13, 1 << 14
KINDS = {"swing": SWING, "slide": SLIDE, "signal": SIGNAL, "scroll": SCROLL,
         # Of a horse: a leg. Of a cart: the cloth that hides a load. Its wheels are "wheel".
         "open": OPEN, "level": LEVEL, "wheel": ROLL, "stride": STRIDE, "cover": COVER}
# A belt's picture repeats after this many metres; crates/drawing has the same number.
BELT_CYCLE = 4.0
# Laid one after the other along a way, so they begin at 0 instead of having their middle there.
LAID = re.compile(r"(?:(belt|lift|shaft|pipe)_\d+|rail_track)$")
# What closes a belt or takes it round a corner runs with it, but stands where it is.
BELONGS = re.compile(r"(belt|lift)(_\d+)?_(start|end|corner_left|corner_right)$|lift_\d+_(foot|head)$")
# Far away a belt is drawn in lengths of so many pieces; crates/drawing has the same number.
LONG = 8
# `plank_floor_2` is another look of `plank_floor`; crates/drawing chooses one by the place.
VERSION = re.compile(r"_[2-9]$")
# Edges this close to the end of such a piece go up to it, or one would see through the joints.
ENDS = 0.02
MARKS = ("port_belt_", "way_in_", "way_out_", "fire_", "smoke_", "steam_", "sparks_", "dust_", "light_", "gauge_")
# crates/drawing/src/marks.rs refuses the whole list, and with it every model, for one name that it can't read.
READABLE = re.compile(r"(port_belt|way)_(in|out)_\d+(_\d+)?$|(fire|smoke|steam|sparks|dust|light|gauge)_")
# Pieces up to so many metres come with a larger one, which is looked for this far around them.
SMALL, CELL = 0.45, 1.0
# Seconds until the last piece of the largest thing comes. `RISES` in crates/drawing/src/scene.rs is a little longer.
LONGEST = 6.0
COMPONENTS = {5121: ("B", 255.0), 5123: ("H", 65535.0), 5125: ("I", 1.0), 5126: ("f", 1.0)}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def turned(v):
    """So that north, which is -z in the model, is x in the engine after its import."""
    return (-v[2], v[1], v[0])


def placed(v):
    """The same as `turned`, but already in the order of the engine: north, east, up."""
    return (-v[2], v[0], v[1])


def rotate(q, v):
    x, y, z, w = q
    t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
    return (v[0] + w * t[0] + y * t[2] - z * t[1],
            v[1] + w * t[1] + z * t[0] - x * t[2],
            v[2] + w * t[2] + x * t[1] - y * t[0])


class Glb:
    def __init__(self, path):
        data = Path(path).read_bytes()
        if data[:4] != b"glTF":
            raise ValueError(f"{path}: not a .glb file")
        length = struct.unpack_from("<I", data, 12)[0]
        self.json = json.loads(data[20:20 + length])
        self.bytes = data[28 + length:]
        self.nodes = self.json["nodes"]

    def top(self):
        return [self.nodes[i] for i in self.json["scenes"][0]["nodes"]]

    def read(self, number):
        """The rows of an accessor."""
        a = self.json["accessors"][number]
        view = self.json["bufferViews"][a["bufferView"]]
        letter, whole = COMPONENTS[a["componentType"]]
        width = WIDTH[a["type"]]
        row = struct.Struct(f"<{width}{letter}")
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        step = view.get("byteStride", row.size)
        rows = [row.unpack_from(self.bytes, start + i * step) for i in range(a["count"])]
        return [tuple(v / whole for v in r) for r in rows] if a.get("normalized") else rows


class Moves:
    """The tables `<model>_moves.bin` of all models as one picture, for parts that go on in steps, ride on a chain or
    stretch. A table has STEPS rows of eight numbers: place in metres, stretch along the part's own up, and its turn as
    x, y, z, w. The row passes once in `turns` turns of the drive shaft, for a belt in `turns` lengths of BELT_CYCLE.

    In moves.png, as the engine sees it, a step is four points and each point two numbers of 16 bits, high byte first.
    Eight bits a colour is what every import leaves alone; the low byte in the last place is never 0, because
    Unreal paints over what is fully see-through.
    """
    STEPS = 1024
    # Metres, and stretches: 1 / 1024 is a millimetre, and 16 bits reach past the tallest towers.
    FINE, REACH = 1024.0, 31.9

    def __init__(self):
        self.turns, self.lines = [], []

    def add(self, model, shift=0.0):
        """Takes over the table beside this model, if it has one; its places go `shift` to the north, like its corners. Gives the number of its first row."""
        first, file = len(self.turns), model.with_name(model.stem + "_moves.json")
        if not file.exists():
            return first
        about = json.loads(file.read_text("utf-8"))
        flat = array("f", file.with_suffix(".bin").read_bytes())
        if about["steps"] != self.STEPS or len(flat) != len(about["rows"]) * self.STEPS * 8:
            raise ValueError(f"{file}: needs {self.STEPS} steps of 8 numbers a row")
        for number, row in enumerate(about["rows"]):
            line = bytearray()
            for i in range(number * self.STEPS * 8, (number + 1) * self.STEPS * 8, 8):
                x, y, z, stretch, *q = flat[i:i + 8]
                if max(map(abs, (x, y, z, stretch))) > self.REACH:
                    raise ValueError(f"{file}: {row['key']} goes further than {self.REACH} m from the middle")
                # The engine's space is mirrored: the axis goes over like a place, the angle the other way.
                for four in ([v * self.FINE for v in (*placed((x, y, z - shift)), stretch)],
                             [v * 32767.0 for v in (*(-c for c in placed(q[:3])), q[3])]):
                    for n, v in enumerate(four):
                        high, low = divmod(min(max(round(v) + 32768, 0), 65535), 256)
                        line += bytes((high, max(low, 1) if n % 2 else low))
            self.turns.append(float(row["turns"]))
            self.lines.append(bytes(line))
        return first

    def write(self, path):
        lines = self.lines or [bytes((128, 1)) * (self.STEPS * 8)]

        def chunk(name, data):
            return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

        Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", self.STEPS * 4, len(lines), 8, 6, 0, 0, 0))
                               + chunk(b"IDAT", zlib.compress(b"".join(b"\0" + line for line in lines))) + chunk(b"IEND", b""))


def seen(extras, states):
    """What a part adds to its kind. `state` names the states in which it is there, `runs` is "state" when its movement
    begins with the state; its `turns` are then turns or rounds a second. With `once` it stays at its end."""
    names = extras.get("state", "").split()
    if len(states) > STATES or not set(names) <= set(states):
        raise ValueError(f"states {names}: the model has {states}, at most {STATES}")
    return (32 * sum(1 << states.index(name) for name in set(names)) + (BY_STATE if extras.get("runs") == "state" else 0)
            + (ONCE if extras.get("once") else 0))


def motion(extras, turn, first=0, table=()):
    """Kind plus phase, axis times reach, turns."""
    name = extras.get("motion")
    if name is None:
        return STILL, (0.0, 0.0, 0.0), 0.0
    if name == "table":
        row = first + extras["row"]
        # In the order that `placed` turns into row, phase, 0.
        turns = table[row] if extras.get("runs") == "state" else 1.0 / table[row]
        return TABLE, ((extras.get("phase", 0.0) / 360.0) % 1.0, 0.0, -float(row)), turns
    axis = rotate(turn, extras.get("axis", (0.0, 0.0, 1.0)))
    turns = extras.get("turns", 0.0)
    phase = (extras.get("phase", 0.0) / 360.0) % 1.0
    # Behind the point there must never be a full 1.
    phase = min(phase, 0.99)
    # The engine's space is mirrored, so everything turns the other way round there.
    reach = -1.0
    if name == "spin":
        radius = extras.get("roll_radius", 0.0)
        kind = ROLL if radius > 0 else SPIN
        if radius > 0:
            turns = float(max(1, round(BELT_CYCLE / (math.tau * radius))))
    elif name in KINDS:
        kind = KINDS[name]
        if kind in (SWING, STRIDE):
            reach = -math.radians(extras.get("amplitude", 0.0))
        elif kind == SLIDE:
            reach = extras.get("amplitude", 0.0)
        elif kind == OPEN:
            # A leaf turns by degrees, or with "rise" it goes up along the axis by metres.
            kind, reach = (RAISE, extras["rise"]) if "rise" in extras else (OPEN, -math.radians(extras.get("amplitude", 90.0)))
        elif kind == LEVEL:
            # The same for how full a store is.
            kind, reach = (CLIMB, extras["rise"]) if "rise" in extras else (LEVEL, -math.radians(extras.get("amplitude", 90.0)))
        elif kind == SIGNAL:
            # An arm that reaches along +x from a pin along "y" goes up with the angle of motion.hlsl; side -1 is its mirror.
            reach = -1.0 if extras.get("side", 1) < 0 else 1.0
        elif kind == ROLL:
            turns = float(extras.get("turns", 1.0))  # a smaller wheel turns faster
        elif kind == SCROLL:
            turns = -1.0 if extras.get("sign", 1) < 0 else 1.0
    else:
        raise ValueError(f"unknown motion {name}")
    return kind + (phase if kind in (SWING, SLIDE, STRIDE) else 0.0), tuple(a * reach for a in axis), turns


def closed(along):
    """Where a corner of a laid piece goes, which reaches half a metre both ways."""
    return math.copysign(0.5, along) if 0.5 - ENDS < abs(along) < 0.5 else along


def bake(glb, level, shift=0.0, row=0, table=(), states=()):
    """One level as lists per material: every corner's numbers, and the triangles."""
    out = {}
    # Some are one mesh under the name of the level, others have a node for each part below it.
    whole = [{**level, "children": []}] if "mesh" in level else []
    for part in whole + [glb.nodes[i] for i in level.get("children", [])]:
        at = part.get("translation", (0.0, 0.0, 0.0))
        turn = part.get("rotation", (0.0, 0.0, 0.0, 1.0))
        if any(abs(s - 1) > 1e-5 for s in part.get("scale", (1, 1, 1))):
            raise ValueError(f"{part.get('name')}: a part must not be scaled")
        extras = part.get("extras", {})
        kind, axis, turns = motion(extras, turn, row, table)
        kind += seen(extras, states)
        pivot, axis = placed(at), placed(axis)
        pivot = (pivot[0] + shift, pivot[1], pivot[2])
        moves = ((pivot[0], pivot[1]), (pivot[2], kind), (axis[0], axis[1]), (axis[2], turns))
        for p in glb.json["meshes"][part["mesh"]]["primitives"]:
            a = p["attributes"]
            name = glb.json["materials"][p["material"]]["name"] if "material" in p else "none"
            to = out.setdefault(name, {"at": [], "normal": [], "tangent": [], "colour": [], "index": [],
                                       "uv": [[] for _ in range(7)]})
            first = len(to["at"])
            for v in glb.read(a["POSITION"]):
                v = turned([c + o for c, o in zip(rotate(turn, v), at)])
                to["at"].append((closed(v[0]) + shift if shift else v[0], v[1], v[2]))
            count = len(to["at"]) - first
            to["normal"] += [turned(rotate(turn, n)) for n in glb.read(a["NORMAL"])]
            if "TANGENT" in a:
                to["tangent"] += [turned(rotate(turn, t[:3])) + (t[3],) for t in glb.read(a["TANGENT"])]
            else:
                to["tangent"] += [(1.0, 0.0, 0.0, 1.0)] * count
            colours = glb.read(a["COLOR_0"]) if "COLOR_0" in a else [(1.0,) * 4] * count
            to["colour"] += [(tuple(c) + (1.0,))[:4] for c in colours]
            for n in range(3):
                name = f"TEXCOORD_{n}"
                to["uv"][n] += glb.read(a[name]) if name in a else [(0.0, 0.0)] * count
            for n, pair in enumerate(moves):
                to["uv"][3 + n] += [pair] * count
            corners = [i[0] for i in glb.read(p["indices"])] if "indices" in p else range(count)
            to["index"] += [first + i for i in corners]
    return out


def rises(levels):
    """When each loose piece of a machine comes while it builds itself, in seconds, and a number from 0 to 1 by chance. A piece is what hangs together by corners in one place. The small ones, such as nails, come
    with the larger piece nearest to them. The order goes from the ground up and is the same in every level of detail."""
    every = [v for baked in levels for m in baked.values() for v in m["at"]]
    if not every:
        return
    lows, highs = ([end(v[k] for v in every) for k in range(3)] for end in (min, max))
    low, west, (wide, tall) = lows[1], lows[0], (max(b - a, 0.01) for a, b in zip(lows[:2], highs))
    # A chest is quickly there, a mill takes its time.
    long, steps = min(0.4 + 0.48 * math.dist(lows, highs), LONGEST), None
    for baked in levels:
        first, root = 0, []
        place = {}

        def top(i):
            while root[i] != i:
                root[i] = root[root[i]]
                i = root[i]
            return i

        for m in baked.values():
            for i, v in enumerate(m["at"]):
                root.append(place.setdefault(tuple(round(c * 1000) for c in v), first + i))
            for a, b, c in zip(*[iter(m["index"])] * 3):
                a, b, c = top(first + a), top(first + b), top(first + c)
                root[b] = a
                root[top(c)] = a
            first += len(m["at"])
        box, at = {}, [v for m in baked.values() for v in m["at"]]
        for i, v in enumerate(at):
            b = box.setdefault(top(i), [*v, *v])
            for k in range(3):
                b[k], b[k + 3] = min(b[k], v[k]), max(b[k + 3], v[k])
        middle = {r: [(b[k] + b[k + 3]) / 2 for k in range(3)] for r, b in box.items()}
        large = [r for r, b in box.items() if math.dist(b[:3], b[3:]) > SMALL] or list(box)
        cells = {}
        for r in large:
            # Every cell that the piece reaches, so that a nail finds the long beam it is in.
            b = box[r]
            for cell in itertools.product(*(range(int(b[k] // CELL), int(b[k + 3] // CELL) + 1) for k in range(3))):
                cells.setdefault(cell, []).append(r)

        def off(r, v):
            b = box[r]
            return sum(max(b[k] - v[k], v[k] - b[k + 3], 0.0) ** 2 for k in range(3)), math.dist(middle[r], v)

        goes, big = {}, set(large)
        for r, v in middle.items():
            if r in big:
                goes[r] = r
                continue
            cell = [int(c // CELL) for c in v]
            near = {o for d in itertools.product((-1, 0, 1), repeat=3) for o in cells.get(tuple(c + e for c, e in zip(cell, d)), ())}
            goes[r] = min(near or large, key=lambda o: off(o, v))
        when = {r: ((box[r][1] - low) * 0.6 + (middle[r][1] - low) * 0.2) / tall + 0.2 * (middle[r][0] - west) / wide for r in large}
        # Evenly over the time, as the nearest level counts it.
        steps = steps or sorted(when.values())
        pair = {r: (long * bisect.bisect_left(steps, w) / len(steps), zlib.crc32(b"%d %d %d" % tuple(round(c * 20) for c in middle[r])) / 2**32)
                for r, w in when.items()}
        first = 0
        for m in baked.values():
            m["uv"].append([pair[goes[top(first + i)]] for i in range(len(m["at"]))])
            first += len(m["at"])


def write(path, name, materials):
    data = bytearray()
    views, accessors, primitives = [], [], []

    def add(rows, letter, kind, target, limits=False):
        flat = array(letter, [v for r in rows for v in r] if kind != "SCALAR" else rows)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(flat) * 4, "target": target})
        data.extend(flat.tobytes())
        a = {"bufferView": len(views) - 1, "componentType": 5126 if letter == "f" else 5125,
             "count": len(rows), "type": kind}
        if limits:
            a["min"], a["max"] = [min(c) for c in zip(*rows)], [max(c) for c in zip(*rows)]
        accessors.append(a)
        return len(accessors) - 1

    for number, m in enumerate(materials.values()):
        attributes = {"POSITION": add(m["at"], "f", "VEC3", 34962, True),
                      "NORMAL": add(m["normal"], "f", "VEC3", 34962),
                      "TANGENT": add(m["tangent"], "f", "VEC4", 34962),
                      "COLOR_0": add(m["colour"], "f", "VEC4", 34962)}
        for n, uv in enumerate(m["uv"]):
            attributes[f"TEXCOORD_{n}"] = add(uv, "f", "VEC2", 34962)
        primitives.append({"attributes": attributes, "indices": add(m["index"], "I", "SCALAR", 34963),
                           "material": number})
    text = json.dumps({
        "asset": {"version": "2.0", "generator": "unreal/Make/factory_parts/bake.py"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": name, "mesh": 0}],
        "meshes": [{"name": name, "primitives": primitives}],
        "materials": [{"name": m} for m in materials],
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(data)}],
    }, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    Path(path).write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(data))
                           + struct.pack("<I4s", len(text), b"JSON") + text
                           + struct.pack("<I4s", len(data), b"BIN\0") + data)


def states_of(glb):
    """The words in `states` of the nearest level: all states of the thing, the usual one first."""
    return next((n["extras"]["states"].split() for n in glb.top() if n["name"].endswith("_lod0") and "states" in n.get("extras", {})), [])


def marks(name, glb):
    lines = [f"model {name}"]
    if states := states_of(glb):
        lines.append(" ".join(("states", *states)))
    for node in glb.top():
        if not node["name"].startswith(MARKS):
            continue
        if not READABLE.match(node["name"]):
            raise ValueError(f"{name}: the game can't read the mark {node['name']}")
        x, y, z = node.get("translation", (0.0, 0.0, 0.0))
        line = f"{node['name']} {x:.4f} {y:.4f} {-z:.4f}"
        extras = node.get("extras", {})
        if extras.get("wait") is True:
            line += " wait"
        for key in ("at", "hot", "high", "size", "per"):
            if key in extras:
                line += f" {key} {float(extras[key]):.4f}"
        lines.append(line)
    return lines


def what_is(name):
    """Which numbers the engine gives with each copy: those of a good, a belt or a machine."""
    if name.startswith("item_"):
        return "good"
    # A pipe stands still, and only what runs in it moves: see "liquid" in nodes.py.
    if name.startswith("pipe_"):
        return "machine"
    return "belt" if LAID.match(name.removesuffix(f"_x{LONG}")) or BELONGS.match(name) else "machine"


def is_laid(baked):
    """Whether it fills its metre, so that one piece meets the next."""
    along = [v[0] for m in baked.values() for v in m["at"]]
    return min(along) < ENDS and max(along) > 1.0 - ENDS


def lengthened(piece):
    """Several pieces in a row as one. It is only seen where nothing moves any more, so all of it is still."""
    out = {}
    for name, m in piece.items():
        count = len(m["at"])
        out[name] = {**{key: rows * LONG for key, rows in m.items() if key not in ("at", "index", "uv")},
                     "at": [(x + n, y, z) for n in range(LONG) for x, y, z in m["at"]],
                     "index": [i + n * count for n in range(LONG) for i in m["index"]],
                     "uv": [uv * LONG for uv in m["uv"][:3]] + [[(0.0, 0.0)] * (count * LONG)] * (len(m["uv"]) - 3)}
    return out


def make(sources, target, content=None):
    """Bakes every model in the folders, of two with one name the later, and plain pieces for the rest of the content. Gives what is in models.json."""
    target = Path(target)
    target.mkdir(parents=True, exist_ok=True)
    text, listed, last, moves = [], {}, {}, Moves()

    def put(name, number, baked):
        # Not called lod: Unreal's import expects such names to be all levels of one mesh in one file.
        file = f"{name}_level{number}.glb"
        write(target / file, f"{name}_level{number}", baked)
        kinds = sorted({int(uv[1]) % 32 for m in baked.values() for uv in m["uv"][4]})
        return {"file": file, "materials": list(baked), "kinds": kinds,
                "triangles": sum(len(m["index"]) for m in baked.values()) // 3}

    files = {path.stem: path for source in sources for path in sorted(Path(source).glob("*.glb"))}
    for path in (files[name] for name in sorted(files)):
        glb, name = Glb(path), path.stem
        shift = 0.5 if LAID.match(name) else 0.0
        levels, row, states = {}, moves.add(path, shift), states_of(glb)
        for node in glb.top():
            level = re.search(r"_lod(\d)$", node["name"])
            if not level:
                continue
            levels[level[1]] = bake(glb, node, shift, row, moves.turns, states)
        if sorted(levels) != ["0", "1", "2", "3"]:
            raise ValueError(f"{name}: needs the levels 0 to 3, has {sorted(levels)}")
        if LAID.match(name) and not is_laid(levels["0"]):
            print(f"{name}: is not a piece of one metre, so it can't be laid; a plain one is used")
            continue
        if content and (corner := standin.outside(Path(content), VERSION.sub("", name), levels["0"])):
            print(f"{name}: {tuple(round(v, 2) for v in corner)} (east, up, north) is outside its boxes in content/data; a plain one is used")
            continue
        text += marks(name, glb)
        if what_is(name) == "machine":
            rises(levels.values())
        listed[name] = {number: put(name, number, baked) for number, baked in sorted(levels.items())}
        if LAID.match(name):
            last[name] = levels["3"]
    pieces, same, goods = standin.all_of(Path(content), set(listed)) if content else ({}, {}, {})
    for name, (levels, openings) in pieces.items():
        text += [f"model {name}", *openings]
        if what_is(name) == "machine":
            rises(levels)
        listed[name] = {str(number): put(name, number, baked) for number, baked in enumerate(levels)}
        if LAID.match(name):
            last[name] = levels[-1]
    for name, level in last.items():
        long = f"{name}_x{LONG}"
        text.append(f"model {long}")
        listed[long] = {"0": put(long, 0, lengthened(level))}
    same.update({f"{name}_x{LONG}": f"{drawn}_x{LONG}" for name, drawn in same.items() if drawn in last})
    text += [f"model {name}" for name in same]
    moves.write(target / "moves.png")
    (target / "marks.txt").write_text("\n".join(text) + "\n", "utf-8")
    (target / "models.json").write_text(json.dumps(listed, indent=1) + "\n", "utf-8")
    (target / "same.json").write_text(json.dumps({"models": same, "goods": goods, "movers": standin.movers(Path(content)) if content else []}, indent=1) + "\n", "utf-8")
    return listed


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    for model, levels in make([sys.argv[1]], *sys.argv[2:]).items():
        print(model, [level["triangles"] for level in levels.values()], levels["0"]["kinds"])

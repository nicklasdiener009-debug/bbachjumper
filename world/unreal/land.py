"""The land as the running game draws it, for pictures and measurements without Unreal.

    land = Land()                        after make_files.py
    land.cover(n, e, half)               what lies on the ground around a place, every 2 m
    land.sprouts(n, e)                   what grows there, by the game's own rules

The rules are unreal/Source/FFWorld/Public/FFCover.h and FFGrowth.h, compiled here as they are.
"""
import ctypes
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
MADE = HERE.parents[1] / "unreal/Data/Made/world"
HEADERS = HERE.parents[1] / "unreal/Source/FFWorld/Public"
POINTS, WATERS, SIDE, DRY = 65, 17, 128, -100000.0
LAYERS = ["litter", "earth", "stones", "damp", "cliff", "white"]
SHED = {"pine": 1.0, "oak": .8, "birch": .5}
LEDGE = np.dtype([("north", "f4"), ("east", "f4"), ("yaw", "f4"), ("size", "f4"), ("pick", "u4")])
SPROUT = np.dtype([("plant", "u2"), ("pick", "u2"), ("at", "f4", 3), ("turn", "f4", 3), ("size", "f4"), ("tint", "f4", 3)])


class RegionMap(ctypes.Structure):
    _fields_ = [("bytes", ctypes.c_void_p), ("side", ctypes.c_int), ("corner", ctypes.c_double), ("step", ctypes.c_double)]


class Tile(ctypes.Structure):
    _fields_ = [("heights", ctypes.c_void_p), ("kinds", ctypes.c_void_p), ("levels", ctypes.c_void_p), ("dry", ctypes.c_float),
                ("trees", ctypes.c_void_p), ("tree_count", ctypes.c_size_t), ("north", ctypes.c_double), ("east", ctypes.c_double), ("where", RegionMap), ("lodes", ctypes.c_void_p), ("lode_count", ctypes.c_size_t), ("bushes", ctypes.c_bool)]


class Skin(ctypes.Structure):
    _fields_ = [("colour", ctypes.c_float * 3), ("stain", ctypes.c_float), ("earth", ctypes.c_float), ("stones", ctypes.c_float), ("damp", ctypes.c_float), ("of", ctypes.c_int32)]


LODE = np.dtype([("north", "<f4"), ("east", "<f4"), ("skin", f"V{ctypes.sizeof(Skin)}")])


def library():
    folder = Path(tempfile.mkdtemp())
    subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", f"-I{HEADERS}", str(HERE / "growth.cpp"), "-o", str(folder / "growth.so")], check=True)
    lib = ctypes.CDLL(str(folder / "growth.so"))
    lib.ff_plant.restype = ctypes.c_char_p
    lib.ff_reach.restype = lib.ff_square.restype = ctypes.c_float
    assert lib.ff_sprout() == SPROUT.itemsize
    return lib


class Land:
    def __init__(self):
        about = json.loads((MADE / "land.json").read_text("utf-8"))
        self.corner, self.points = about["map_corner"] / 100, about["map_points"]
        all_, skip = about["points"], round((about["map_corner"] - about["location"][0]) / 200)
        self.regions = about["regions"]
        raw = np.fromfile(MADE / "heights.r16", "<u2").reshape(all_, all_)
        # In the file each row runs north; here rows go from south to north and run east, as ff_tile has them.
        up = (raw.T.astype("f4") - 32768) * about["scale"][2] / 12800 + about["location"][2] / 100
        inside = slice(skip, skip + self.points)
        self.heights = np.ascontiguousarray(up[inside, inside])
        self.kinds = np.fromfile(MADE / "kinds.bin", "u1").reshape(self.points, self.points)
        wet = self.points // 4
        self.levels = np.fromfile(MADE / "levels.f32", "<f4").reshape(wet, wet)
        self.where = np.fromfile(MADE / "regions.bin", "u1")
        self.lib = library()
        self.lib.ff_look.restype = ctypes.POINTER(ctypes.c_float)
        # Colours of each region, in the order of its table.
        self.looks = [dict(zip(("ground", "rock", "grass", "leaf", "needle"), np.array(self.lib.ff_look(k)[:15]).reshape(5, 3))) for k in range(5)]
        self.names = [self.lib.ff_plant(k).decode() for k in range(self.lib.ff_plants())]
        self.reach = [self.lib.ff_reach(k) for k in range(3)]
        self.square = [self.lib.ff_square(k) for k in range(3)]
        self.things = dict(self._things())
        self.lib.ff_planted.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int] + [ctypes.c_float] * 4 + [ctypes.c_void_p]
        # Bushes to pick, by the number of the plant in FFGrowth.h.
        self.bushes = {k: a for name, a in self.things.items() if (k := self.lib.ff_picked(name.encode())) >= 0}
        self.lib.ff_ore.restype = ctypes.POINTER(Skin)
        assert self.lib.ff_lode() == LODE.itemsize
        self.lib.ff_ore.argtypes = [ctypes.c_char_p]
        self.lib.ff_lean.argtypes = [ctypes.c_float] * 3 + [ctypes.c_void_p]
        # For each place with something to dig or gather: its number, north, east, percent, and its ground.
        self.ores = [(k, n, e, pure, look[0]) for k, (name, n, e, pure) in enumerate(about["ores"]) if (look := self.lib.ff_ore(name.encode()))]
        self.known = {}

    def _things(self):
        import struct
        b = (MADE / "things.bin").read_bytes()
        kinds, at = struct.unpack_from("<I", b, 8)[0], 12
        for _ in range(kinds):
            k, = struct.unpack_from("<I", b, at)
            name = b[at + 4:at + 4 + k].decode()
            many, = struct.unpack_from("<I", b, at + 4 + k)
            at += 8 + k
            a = np.frombuffer(b, np.dtype([("p", "<f4", 5), ("t", "u1", 4)]), many, at)["p"].copy()      # n, e, up, yaw, size
            a[:, :3] /= 100
            at += 24 * many
            yield name, a

    def _cut(self, a, row, column, many):
        """`many` rows and columns from a corner on; beyond the edge of the map the last one goes on."""
        rows, cols = (np.clip(np.arange(first, first + many), 0, len(a) - 1) for first in (row, column))
        return np.ascontiguousarray(a[np.ix_(rows, cols)])

    def tile(self, row, column):
        """The tile's table and what lies on it."""
        if (row, column) in self.known:
            return self.known[row, column]
        north, east = self.corner + row * SIDE, self.corner + column * SIDE
        heights = self._cut(self.heights, row * 64 - 1, column * 64 - 1, POINTS + 2)
        kinds = self._cut(self.kinds, row * 64 - 1, column * 64 - 1, POINTS + 2)
        levels = self._cut(self.levels, row * 16 - 1, column * 16 - 1, WATERS + 2)
        trees = []
        for name, dark in SHED.items():
            a = self.things[name]
            near = (a[:, 0] > north - 9) & (a[:, 0] < north + SIDE + 9) & (a[:, 1] > east - 9) & (a[:, 1] < east + SIDE + 9)
            trees.append(np.stack([a[near, 0] - north, a[near, 1] - east, np.full(near.sum(), dark)], 1))
        trees = np.ascontiguousarray(np.concatenate(trees).astype("f4"))
        lodes = np.array([(n - north, e - east, bytes(skin)) for _, n, e, _, skin in self.ores
                          if -13 < n - north < SIDE + 13 and -13 < e - east < SIDE + 13], LODE)
        address = lambda a: a.ctypes.data
        t = Tile(address(heights), address(kinds), address(levels), DRY + 1, address(trees), len(trees), north, east,
                 RegionMap(address(self.where), 512, self.corner, 16.0), address(lodes), len(lodes), any(len(a) for a in self.bushes.values()))
        cover = np.zeros((POINTS, POINTS, self.lib.ff_point()), "f4")
        self.lib.ff_cover(ctypes.byref(t), cover.ctypes.data_as(ctypes.c_void_p))
        self.known[row, column] = (t, cover, (heights, kinds, levels, trees, lodes))      # what the table points at stays alive
        return self.known[row, column]

    def cover(self, n, e, half):
        """(first north, first east, heights, cover) of all points within `half` metres, 2 m apart."""
        low = [int((v - half - self.corner) // SIDE) for v in (n, e)]
        high = [int((v + half - self.corner) // SIDE) for v in (n, e)]
        rows = []
        for r in range(low[0], high[0] + 1):
            rows.append(np.concatenate([self.tile(r, c)[1][:64, :64] for c in range(low[1], high[1] + 1)], 1))
        a = np.concatenate(rows)
        first = [round((v - half - self.corner) / 2) for v in (n, e)]
        many = int(half) + 1
        i, j = first[0] - low[0] * 64, first[1] - low[1] * 64
        return first[0] * 2 + self.corner, first[1] * 2 + self.corner, self._cut(self.heights, *first, many), a[i:i + many, j:j + many]

    def height(self, n, e):
        """Where feet stand: two flat triangles in every square."""
        y, x = (np.asarray(n) - self.corner) / 2, (np.asarray(e) - self.corner) / 2
        r, c = np.floor(y).astype(int), np.floor(x).astype(int)
        v, u, h = y - r, x - c, self.heights
        a, b, d, f = h[r, c], h[r, c + 1], h[r + 1, c], h[r + 1, c + 1]
        return np.where(u >= v, a + (b - a) * u + (f - b) * v, a + (d - a) * v + (f - d) * u)

    def ledges(self, n, e, reach):
        """The rocks at ore places near by: (north, east, up), (yaw, pitch, roll) in degrees, size, pick, colour."""
        room, lean = np.zeros(32, LEDGE), np.zeros(2, "f4")
        for number, north, east, pure, skin in self.ores:
            if skin.of >= 0 or np.hypot(north - n, east - e) > reach:
                continue
            for one in room[:self.lib.ff_ledges(number, pure, room.ctypes.data_as(ctypes.c_void_p))]:
                y, x = north + float(one["north"]), east + float(one["east"])
                here, ahead, aside = (float(self.height(*at)) for at in ((y, x), (y + 1, x), (y, x + 1)))
                self.lib.ff_lean(ahead - here, aside - here, float(one["yaw"]), lean.ctypes.data)
                yield (y, x, here), (float(one["yaw"]), *np.degrees(lean)), float(one["size"]), int(one["pick"]), skin.colour[:]

    def sprouts(self, n, e, near=1.0):
        """Everything that grows around a place, with `at` in metres in the world; `near` is ff.Land.Reach."""
        out, room = [], np.zeros(60000, SPROUT)
        for band, (side, reach) in enumerate(zip(self.square, self.reach)):
            every = int(SIDE // side)
            for r in range(int((n - reach - self.corner) // side), int((n + reach - self.corner) // side) + 1):
                for c in range(int((e - reach - self.corner) // side), int((e + reach - self.corner) // side) + 1):
                    t, cover, _ = self.tile(r // every, c // every)
                    many = self.lib.ff_grow(ctypes.byref(t), cover.ctypes.data_as(ctypes.c_void_p), band, r % every, c % every, room.ctypes.data_as(ctypes.c_void_p), len(room))
                    assert many <= len(room)
                    a = room[:many].copy()
                    a["at"] = a["at"] / 100 + [t.north, t.east, 0]
                    far = np.hypot(a["at"][:, 0] - n, a["at"][:, 1] - e)
                    out.append(a[far < reach * near])
        for k, a in self.bushes.items():
            a = a[np.hypot(a[:, 0] - n, a[:, 1] - e) < self.reach[2] * near]
            for one, (north, east, _, yaw, size) in zip(some := np.zeros(len(a), SPROUT), a):
                t, cover, _ = self.tile(int((north - self.corner) // SIDE), int((east - self.corner) // SIDE))
                self.lib.ff_planted(ctypes.byref(t), cover.ctypes.data, k, north - t.north, east - t.east, yaw / 360, size, one.ctypes.data)
                one["at"] = one["at"] / 100 + [t.north, t.east, 0]
            out.append(some)
        return np.concatenate(out)

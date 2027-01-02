"""Tests of the factory's part that need no Unreal: python3 -m unittest -q test_factory, in this folder.

The movement baked into the meshes is the same as in the models, and the code of the materials
compiles as HLSL. Unreal puts the code of a Custom node into a function with the inputs as arguments;
`program` does the same. It needs `glslangValidator`; without it that part is left out.
"""
import json
import math
import os
import random
import shutil
import re
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from array import array
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

sys.path.insert(0, str(Path(__file__).parent / "factory_parts"))
import bake  # noqa: E402
import nodes  # noqa: E402
import standin  # noqa: E402
import turn  # noqa: E402


VIEW = "struct FView { float3 ViewRight; float3 ViewUp; };\ncbuffer V { FView ResolvedView; };\n"
TOOL = shutil.which("glslangValidator")


def program(node):
    ins = [f"{kind} {name}" for name, kind in node["in"].items()]
    outs = [f"inout {kind} {name}" for name, kind in node["out"].items()]
    values = "".join(f"  {kind} {name} = 0;\n" for name, kind in node["out"].items())
    call = ", ".join([f"All{kind}" if kind == "Texture2D" else f"({kind})X.x" for kind in node["in"].values()] + list(node["out"]))
    total = " + ".join(["Made.x"] + [f"{n}.x" if k != "float" else n for n, k in node["out"].items()])
    return (f"{VIEW}Texture2D AllTexture2D;\nfloat3 Node({', '.join(ins + outs)})\n{{\n{nodes.code(node)}\n}}\n"
            f"float4 main(float4 X : TEXCOORD0) : SV_Target\n{{\n{values}  float3 Made = Node({call});\n"
            f"  return {total};\n}}\n")


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def around(axis, angle):
    s = math.sin(angle / 2)
    return tuple(a * s for a in axis) + (math.cos(angle / 2),)


def turned(v, q):
    """As in motion.hlsl."""
    t = tuple(c + q[3] * e for c, e in zip(cross(q[:3], v), v))
    return tuple(c + 2 * e for c, e in zip(v, cross(q[:3], t)))


def imported(v):
    """What Unreal's import makes of a place in a .glb: metres, before its factor of 100."""
    return (v[0], v[2], v[1])


def small_glb(path, extras, at):
    """One triangle that moves, on all four levels."""
    corner = {"at": [(1.0, 0.2, 0.3), (0.1, 1.0, -0.4), (0.0, 0.5, 1.0)], "normal": [(0.0, 1.0, 0.0)] * 3,
              "tangent": [(1.0, 0.0, 0.0, 1.0)] * 3, "colour": [(1.0,) * 4] * 3, "index": [0, 1, 2],
              "uv": [[(0.0, 0.0)] * 3] * 7}
    bake.write(path, "part", {"oak": corner})
    glb = bake.Glb(path)
    part = dict(glb.nodes[0], translation=list(at), extras=extras)
    glb.nodes[:] = [part] + [{"name": f"wheel_lod{n}", "children": [0]} for n in range(4)]
    return glb, corner["at"]


class Baked(unittest.TestCase):
    def test_parts_turn_the_same_way_after_the_import(self):
        dice = random.Random(1)
        with tempfile.TemporaryDirectory() as folder:
            for _ in range(50):
                axis = [dice.uniform(-1, 1) for _ in range(3)]
                size = math.sqrt(sum(a * a for a in axis))
                axis = [a / size for a in axis]
                at = [dice.uniform(-3, 3) for _ in range(3)]
                glb, corners = small_glb(Path(folder) / "a.glb", {"motion": "spin", "axis": axis, "turns": 1.0}, at)
                (m,) = bake.bake(glb, glb.nodes[1]).values()
                angle = dice.uniform(-3, 3)
                for i, corner in enumerate(corners):
                    # In the model: around the axis, by the right hand.
                    true = [c + o for c, o in zip(bake.rotate(around(axis, angle), corner), at)]
                    true = imported(bake.turned(true))
                    # In the engine, as motion.hlsl does it.
                    a, b, c, d = (m["uv"][n][i] for n in (3, 4, 5, 6))
                    pivot, baked = (a[0], a[1], b[0]), (c[0], c[1], d[0])
                    self.assertEqual(int(b[1]), bake.SPIN)
                    moved = turned([p - o for p, o in zip(imported(m["at"][i]), pivot)], around(baked, angle))
                    for got, want in zip((p + o for p, o in zip(moved, pivot)), true):
                        self.assertAlmostEqual(got, want, places=5)

    def test_a_signal_points_up_while_the_machine_runs(self):
        with tempfile.TemporaryDirectory() as folder:
            # As far.py writes axis "y" of a script; the arm of side -1 reaches the other way.
            for side in (1, -1):
                glb, corners = small_glb(Path(folder) / "a.glb", {"motion": "signal", "axis": [0.0, 0.0, -1.0], "side": side}, [0.0] * 3)
                (m,) = bake.bake(glb, glb.nodes[1]).values()
                c, d = m["uv"][5][0], m["uv"][6][0]
                for angle, up in ((0.9, 1), (-0.9, -1)):        # of motion.hlsl for a machine that runs, and for a blocked one
                    tip = turned(imported(bake.turned((side, 0.0, 0.0))), around((c[0], c[1], d[0]), angle))
                    self.assertGreater(tip[2] * up, 0.5)

    def test_parts_follow_their_table_after_the_import(self):
        dice, steps = random.Random(2), bake.Moves.STEPS

        def random_turn():
            q = [dice.gauss(0, 1) for _ in range(4)]
            size = math.sqrt(sum(c * c for c in q))
            return [c / size for c in q]

        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "a.glb"
            table = [[[dice.uniform(-7, 7) for _ in range(3)] + [dice.uniform(0.2, 1.5)] + random_turn()
                      for _ in range(steps)] for _ in range(2)]
            file.with_name("a_moves.json").write_text(json.dumps({"steps": steps, "rows": [{"key": "a", "turns": 3}, {"key": "b", "turns": 0.5}]}))
            file.with_name("a_moves.bin").write_bytes(array("f", [v for row in table for step in row for v in step]).tobytes())
            moves = bake.Moves()
            # Another model came before.
            moves.turns, moves.lines = [1.0] * 5, [b"\0" * (steps * 16)] * 5
            shift = 0.25
            first = moves.add(file, shift)
            moves.write(Path(folder) / "moves.png")
            # Nothing but the head, one block of data and the end; every line begins with its filter, 0.
            data = zlib.decompress((Path(folder) / "moves.png").read_bytes()[41:-16])

            def fetch(row, step):
                """As in motion.hlsl."""
                at = row * (steps * 16 + 1) + 1 + step * 16
                eight = [data[i] * 256 + data[i + 1] - 32768 for i in range(at, at + 16, 2)]
                turn = [v / 32767 for v in eight[4:]]
                size = math.sqrt(sum(c * c for c in turn))
                return [v / bake.Moves.FINE for v in eight[:3]], eight[3] / bake.Moves.FINE, [c / size for c in turn]

            for _ in range(50):
                row, was, now = dice.randrange(2), dice.randrange(steps), dice.randrange(steps)
                x, y, z, stretch, *q = table[row][was]
                glb, corners = small_glb(file, {"motion": "table", "row": row, "phase": was / steps * 360}, (x, y, z))
                glb.nodes[0]["rotation"] = q
                (m,) = bake.bake(glb, glb.nodes[1], shift, first, moves.turns).values()
                for i, corner in enumerate(corners):
                    # In the model: stretched along its own up, turned, put in its place. It was written with `was`, unstretched.
                    x, y, z, longer, *q = table[row][now]
                    true = bake.rotate(q, (corner[0], corner[1] * longer, corner[2]))
                    true = imported(bake.turned([c + o for c, o in zip(true, (x, y, z - shift))]))
                    b, c, d = (m["uv"][n][i] for n in (4, 5, 6))
                    self.assertEqual((int(b[1]), c[0], round(c[1] * steps) % steps, 1 / d[1]), (bake.TABLE, first + row, was, moves.turns[first + row]))
                    at, _, by = fetch(int(c[0]), round(c[1] * steps) % steps)
                    own = turned([p - o for p, o in zip(imported(m["at"][i]), at)], [-by[0], -by[1], -by[2], by[3]])
                    at, longer, by = fetch(int(c[0]), now)
                    moved = turned((own[0], own[1], own[2] * longer), by)
                    for got, want in zip((p + o for p, o in zip(moved, at)), true):
                        self.assertAlmostEqual(got, want, delta=0.002)

    def test_the_clock_and_the_tables_agree(self):
        here = Path(__file__).parents[2]
        self.assertIn("pub const TURNS: f64 = 24.0;", (here / "crates/drawing/src/scene.rs").read_text("utf-8"))
        text = nodes.code(nodes.NODES["motion"])
        self.assertIn("float Turns = 24.0 * Cycle", text)
        self.assertIn(f"* {bake.Moves.STEPS}.0;", text)
        self.assertIn(f"- 32768.0) / {bake.Moves.FINE};", text)

    def test_north_and_east_and_up(self):
        self.assertEqual(imported(bake.turned((0, 0, -1))), (1, 0, 0))
        self.assertEqual(imported(bake.turned((1, 0, 0))), (0, 1, 0))
        self.assertEqual(imported(bake.turned((0, 1, 0))), (0, 0, 1))
        for v in ((1, 2, 3), (-4, 5, 0.5)):
            self.assertEqual(imported(bake.turned(v)), bake.placed(v))

    def test_written_files_can_be_read_again(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "part.glb"
            _, corners = small_glb(file, {"motion": "still"}, (0.0, 0.0, 0.0))
            glb = bake.Glb(file)
            attributes = glb.json["meshes"][0]["primitives"][0]["attributes"]
            for got, want in zip(glb.read(attributes["POSITION"]), corners, strict=True):
                for a, b in zip(got, want, strict=True):
                    self.assertAlmostEqual(a, b, places=6)
            self.assertEqual(glb.read(attributes["TEXCOORD_6"]), [(0, 0)] * 3)

    def test_a_mark_that_the_game_cannot_read_never_gets_to_it(self):
        def named(*names):
            return SimpleNamespace(top=lambda: [{"name": n} for n in names], json={})
        with mock.patch.object(bake, "states_of", return_value=[]):
            # where hands work means nothing to the game
            self.assertEqual(bake.marks("loom", named("way_work_1", "way_in_1_2")), ["model loom", "way_in_1_2 0.0000 0.0000 -0.0000"])
            for bad in ("way_in_first", "port_belt_left_1"):
                with self.assertRaises(ValueError):
                    bake.marks("loom", named(bad))

    def test_a_machine_builds_itself_from_the_ground_up(self):
        def box(low, high):
            """Eight corners, each shared by all its sides."""
            at = [(x, y, z) for x in (low[0], high[0]) for y in (low[1], high[1]) for z in (low[2], high[2])]
            return at, [0, 1, 2, 2, 1, 3, 4, 5, 6, 6, 5, 7, 0, 1, 4, 4, 1, 5, 2, 3, 6, 6, 3, 7]
        at, index = [], []
        for one in (((0, 2, 0), (2, 3, 2)), ((0, 0, 0), (2, 1, 2)), ((0.9, 2.1, 2), (1, 2.2, 2.05))):
            corners, sides = box(*one)
            index += [len(at) + i for i in sides]
            at += corners
        levels = [{"oak": {"at": at, "index": index, "uv": [[]] * 7}}, {"oak": {"at": at[:16], "index": index[:48], "uv": [[]] * 7}}]
        for m in levels:
            m["oak"]["uv"] = list(m["oak"]["uv"])
        bake.rises(levels)
        near, far = (m["oak"]["uv"][7] for m in levels)
        roof, floor, nail = (set(near[n * 8:n * 8 + 8]) for n in range(3))
        self.assertEqual([len(roof), len(floor)], [1, 1])       # a piece stays whole
        self.assertLess(min(floor), min(roof))
        self.assertEqual(nail, roof)                            # and brings its nails
        self.assertEqual(near[:16], far)                        # the same from afar
        self.assertLess(max(roof)[0], bake.LONGEST)

    def test_the_picture_knows_how_long_that_takes(self):
        rust = (Path(__file__).parents[2] / "crates/drawing/src/scene.rs").read_text("utf-8")
        self.assertIn(f"const RISES: f64 = {bake.LONGEST + 1};", rust)

    def test_laid_pieces_touch(self):
        self.assertEqual([bake.closed(x) for x in (-0.486, 0.486, 0.5, 0.47, 0.0)], [-0.5, 0.5, 0.5, 0.47, 0.0])

    def test_eight_far_pieces_are_one(self):
        rust = (Path(__file__).parents[2] / "crates/drawing/src/scene.rs").read_text("utf-8")
        self.assertIn(f"pub const LONG: u32 = {bake.LONG};", rust)
        with tempfile.TemporaryDirectory() as folder:
            data = Path(__file__).parents[2] / "content/data"
            listed = bake.make([], folder, data)
            same = json.loads((Path(folder) / "same.json").read_text("utf-8"))["models"]
            known = (Path(folder) / "marks.txt").read_text("utf-8").split("\n")
            laid = [name for name in {**listed, **same} if bake.LAID.match(name)]
            self.assertIn("belt_1", laid)
            for name in laid:
                self.assertIn(f"model {name}_x{bake.LONG}", known)
            # The import refuses a model that lost some of them.
            for name, levels in listed.items():
                for level in levels.values():
                    made = bake.Glb(Path(folder) / level["file"]).json["meshes"][0]["primitives"]
                    sets = {sum(key.startswith("TEXCOORD") for key in part["attributes"]) for part in made}
                    self.assertEqual(sets, {8 if bake.what_is(name) == "machine" else 7}, level["file"])
            long = bake.Glb(Path(folder) / "belt_1_x8_level0.glb")
            one = bake.Glb(Path(folder) / "belt_1_level3.glb")
            size = [[a for a in g.json["accessors"] if "min" in a] for g in (one, long)]
            for a, b in zip(*size):
                self.assertEqual(b["count"], a["count"] * bake.LONG)
                # In the axes of the engine: along the belt, up, across.
                self.assertAlmostEqual(b["min"][0], a["min"][0], places=5)
                self.assertAlmostEqual(b["max"][0], a["max"][0] + bake.LONG - 1, places=5)
                self.assertEqual((a["min"][1:], a["max"][1:]), (b["min"][1:], b["max"][1:]))

    def test_what_runs_with_a_belt_is_drawn_like_one(self):
        kinds = {"belt": ("belt_1", "belt_2_x8", "belt_start", "belt_end", "belt_corner_left", "belt_2_end", "belt_6_corner_right", "shaft_1"), "good": ("item_plank",),
                 "machine": ("pipe_1", "pipe_2_x8", "pipe_joint", "belt_leg", "shaft_leg", "hearth", "plank_floor_2")}
        for kind, names in kinds.items():
            self.assertEqual({bake.what_is(name) for name in names}, {kind})

    def test_unknown_movements_are_refused(self):
        with self.assertRaises(ValueError):
            bake.motion({"motion": "wobble"}, (0, 0, 0, 1))



class StandIns(unittest.TestCase):
    """What has no finished model yet gets a plain piece."""

    @classmethod
    def setUpClass(cls):
        cls.data = Path(__file__).parents[2] / "content/data"
        cls.pieces, cls.same, cls.goods = standin.all_of(cls.data, {"hearth", "item_iron_ore"})

    def test_nothing_that_can_be_built_is_invisible(self):
        drawn = {*self.pieces, *self.same, "hearth"}
        for folder in ("machines", "structures", "transports"):
            for one in standin.read(self.data, folder):
                if one.get("kind") != "hound":  # drawn on its bones
                    self.assertIn(one["id"], drawn)
        self.assertTrue(set(self.same.values()) | set(self.goods.values()) <= set(self.pieces))
        self.assertEqual((self.goods["iron_bar"], "iron_ore" in self.goods, "water" in self.goods), ("item_any_bar", False, False))
        self.assertNotIn("hearth", self.pieces)

    def test_they_stay_inside_their_size(self):
        for folder in ("machines", "structures"):
            for one in standin.read(self.data, folder):
                if one["id"] == "hearth":
                    continue
                east, up, north = (v / 100 for v in one["size_cm"])
                for level in self.pieces[one["id"]][0]:
                    for x, y, z in (v for m in level.values() for v in m["at"]):
                        self.assertTrue(abs(x) < north / 2 + 0.01 and -0.01 < y < up + 0.01 and abs(z) < east / 2 + 0.01, (one["id"], x, y, z))

    def test_signals_stand_on_one_square_metre_and_differ(self):
        shapes = set()
        for name in ("signal_lever", "signal_sensor", "signal_gate"):
            for level in self.pieces[name][0]:
                corners = [v for m in level.values() for v in m["at"]]
                self.assertTrue(all(abs(x) <= 0.51 and -0.01 < y < 2.0 and abs(z) <= 0.51 for x, y, z in corners), name)
            shapes.add(len(corners))
        self.assertEqual(len(shapes), 3)

    def test_animal_yards_are_open_and_low(self):
        yards = [o for o in standin.read(self.data, "machines") if o["id"] in standin.YARDS]
        self.assertEqual(len(yards), len(standin.YARDS))
        for one in yards:
            east, _, north = (v / 100 for v in one["size_cm"])
            for level in self.pieces[one["id"]][0]:
                for x, y, z in (v for m in level.values() for v in m["at"]):
                    # Only the collar of a shaft is higher than the fence, and nothing stands in the middle.
                    self.assertTrue(y < 1.2 or one["id"] == "pasture" and y < 1.8 and abs(z) > east / 2 - 1.0, (one["id"], y))
                    self.assertTrue(abs(x) > north / 2 - 1.0 or abs(z) > east / 2 - 1.0, (one["id"], x, z))

    def test_horses_and_carts_have_moving_parts(self):
        movers = standin.movers(self.data)
        self.assertEqual({"riding_horse", "cargo_rope", "cart", "rail_cart", "boat", "skiff", "steam_wagon", "airship"}, set(movers))
        for name in ("riding_horse", "cargo_rope", "cart"):
            for level in self.pieces[name][0]:
                kinds = {int(uv[1]) for m in level.values() for uv in m["uv"][4]}
                self.assertEqual(kinds, {0, bake.STRIDE} if name == "riding_horse" else {0, bake.ROLL, bake.COVER})
                corners = [v for m in level.values() for v in m["at"]]
                # The road is only checked for 1.4 m, and everything stands on the ground.
                self.assertLessEqual(max(abs(v[2]) for v in corners), 0.7)
                self.assertAlmostEqual(min(v[1] for v in corners), 0.0, delta=0.08)

    def test_rail_cart_turns_its_wheels_and_the_barge_floats(self):
        for name, turns in (("rail_cart", {0, bake.ROLL, bake.COVER}), ("boat", {0, bake.COVER}), ("skiff", {0, bake.ROLL, bake.COVER})):
            for n, level in enumerate(self.pieces[name][0]):
                far = {bake.ROLL} if name == "skiff" and n == 3 else set()  # its oars are too thin to be seen from there
                self.assertEqual({int(uv[1]) for m in level.values() for uv in m["uv"][4]}, turns - far, name)
                low = min(v[1] for m in level.values() for v in m["at"])
                # Wheels stand on the ground, a hull dips a little into the water.
                self.assertAlmostEqual(low, -0.2 if name == "boat" else 0.0, delta=0.08)

    def test_solids_are_closed_and_face_outwards(self):
        p = standin.Piece()
        p.box("oak", (0, 0, 0), (1, 2, 3))
        p.rod("oak", (5, 0, 0), (5, 1, 0), 0.5, 24)
        p.rod("oak", (0, 0, 9), (0, 0, 8), 0.5, 24)
        p.rod("oak", (8, 0, 0), (9, 0, 0), 0.5, 24)
        m = p.out["plain_oak"]
        at, volume = m["at"], 0.0
        for i in range(0, len(m["index"]), 3):
            a, b, c = (at[k] for k in m["index"][i:i + 3])
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6
        self.assertAlmostEqual(volume, 6 + 3 * 12 * 0.25 * math.sin(math.tau / 24), 6)

    def test_what_is_round_is_lit_as_round(self):
        for shape in ("lump", "bar", "gear", "log", "roll", "barrel", "sack", "box"):
            for level in range(4):
                for m in standin.good(shape, level).out.values():
                    for i in range(0, len(m["index"]), 3):
                        a, b, c = (m["at"][k] for k in m["index"][i:i + 3])
                        u, v = ([q[k] - a[k] for k in range(3)] for q in (b, c))
                        face = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
                        for k in m["index"][i:i + 3]:
                            self.assertAlmostEqual(math.hypot(*m["normal"][k]), 1, 5)
                            self.assertGreater(sum(x * y for x, y in zip(face, m["normal"][k])), 0, (shape, level))
        p = standin.Piece()
        p.rod("oak", (0, 0, 0), (0, 1, 0), 0.5, 8)
        self.assertEqual(len({tuple(round(x, 4) for x in n) for n in p.out["plain_oak"]["normal"]}), 8 + 2)

    def test_the_world_has_their_surfaces(self):
        sys.path.insert(0, str(Path(__file__).parents[2] / "assets/style"))
        import unreal_style
        used = {material.removeprefix("plain_") for levels, _ in self.pieces.values() for level in levels for material in level}
        # The game gives liquids their colour, see make_liquid in factory.py.
        self.assertLessEqual(used - {"liquid"}, {one["name"].removeprefix("MI_") for one in unreal_style.plan()})

    def test_a_lift_has_a_foot_and_a_head_where_goods_ride(self):
        for end, port in (("foot", "port_belt_in_1 0 1 -1.0"), ("head", "port_belt_out_1 0 1 1.0")):
            levels, marks = self.pieces[f"lift_1_{end}"]
            self.assertEqual((len(levels), marks[0]), (4, port))
            self.assertEqual(bake.what_is(f"lift_1_{end}"), "belt")
            self.assertGreater(len(marks), 3)
        self.assertEqual(self.same["lift_2"], "lift_1")

    def test_a_door_opens_to_the_north_and_a_grate_goes_up(self):
        def leaf(name):
            """Its corners in the engine's axes, and where they are when it is open, as in motion.hlsl."""
            out = []
            for m in self.pieces[name][0][0].values():
                for at, a, b, c, d in zip(m["at"], *(m["uv"][n] for n in (3, 4, 5, 6))):
                    axis, pivot = (c[0], c[1], d[0]), (a[0], a[1], b[0])
                    if int(b[1]) == bake.OPEN:
                        moved = turned([p - o for p, o in zip(imported(at), pivot)], around([v / math.pi * 2 for v in axis], math.pi / 2))
                        out.append((imported(at), [p + o for p, o in zip(moved, pivot)]))
                    elif int(b[1]) == bake.RAISE:
                        out.append((imported(at), [p + o for p, o in zip(imported(at), axis)]))
            return out
        shut, opened = zip(*leaf("timber_door"))
        for (north, east, up), after in zip(shut, opened):
            self.assertAlmostEqual(after[0], east + 0.6)
            self.assertAlmostEqual(after[1], -0.6 - north)
            self.assertAlmostEqual(after[2], up)
        shut, opened = zip(*leaf("portcullis"))
        self.assertGreater(min(p[2] for p in opened), 2.6)
        self.assertLess(min(p[2] for p in shut), 0.1)

    def test_parts_are_seen_in_their_states(self):
        states = ["ready", "ringing", "cut"]
        self.assertEqual(bake.seen({}, states), 0)
        self.assertEqual(bake.seen({"state": "ready cut"}, states), 32 * 0b101)
        self.assertEqual(bake.seen({"state": "ringing", "runs": "state", "once": True}, states), 64 + bake.BY_STATE + bake.ONCE)
        with self.assertRaises(ValueError):
            bake.seen({"state": "flying"}, states)
        # The largest sum still has room for the phase, as the engine keeps it.
        most = bake.seen({"state": "a b c d e f g h", "runs": "state", "once": True}, list("abcdefgh")) + bake.CLIMB + 0.99
        self.assertAlmostEqual(struct.unpack("f", struct.pack("f", most))[0] % 1.0, 0.99, 2)
        # A table that runs with the state counts its rounds a second, others the turns of the shaft for one.
        table = {"motion": "table", "row": 0}
        self.assertEqual([bake.motion({**table, **more}, (0, 0, 0, 1), 0, [4.0])[2] for more in ({}, {"runs": "state"})], [0.25, 4.0])

    def test_what_works_says_how_it_does(self):
        """An arm of kind 4 that turns about the way north, so that it goes up when it works."""
        one = {"id": "mill", "kind": "crafter", "size_cm": [800, 800, 1000], "ports": []}
        for made, arms in ((one, True), ({**one, "id": "chest", "kind": "storage"}, False)):
            out = standin.machine(made, 1).out.values()
            moving = [i for m in out for i in zip(m["uv"][4], m["uv"][5]) if int(i[0][1]) & 31 == bake.SIGNAL]
            self.assertEqual(bool(moving), arms)
            self.assertTrue(all(axis == (1.0, 0.0) for _, axis in moving))

    def test_new_machines_have_their_states(self):
        for name in standin.NEW:
            one = {"id": name, "kind": "crafter", "size_cm": [800, 800, 1000],
                   "ports": [{"kind": "belt", "flow": "in", "pos_cm": [0, 100, -500], "facing": "south"}]}
            states = standin.STATED.get(name, "").split()
            levels = [standin.machine(one, n).out for n in range(4)]
            counts = [sum(len(m["index"]) for m in level.values()) // 3 for level in levels]
            self.assertTrue(counts == sorted(counts, reverse=True) and counts[0] <= 1000 and counts[3] <= 100, (name, counts))
            masks = [int(v[1]) // 32 & 255 for m in levels[0].values() for v in m["uv"][4]]
            for i, state in enumerate(states):
                self.assertTrue(not i or any(mask >> i & 1 for mask in masks), (name, state))
            self.assertTrue(all(mask < 1 << len(states) for mask in masks), name)
            self.assertEqual(any(line.startswith("states ") for line in standin.marks_of_new(one)), bool(states))

    def test_working_machines_give_off_something(self):
        machines = {one["id"]: one for one in standin.read(self.data, "machines")}
        self.assertLessEqual(set(standin.WORKS), set(machines))
        # Whatever burns fuel smokes.
        for name, one in machines.items():
            if one.get("source") == "fuel" and name != "horse_mill":
                self.assertIn("smoke", standin.WORKS[name], name)
        for name in standin.WORKS:
            w, h, d = standin.metres(machines[name]["size_cm"])
            marks = standin.marks_of_work(machines[name])
            self.assertTrue(marks, name)
            for mark in marks:
                x, y, z = map(float, mark.split()[1:4])
                self.assertTrue(abs(x) <= w / 2 and 0 <= y <= h and abs(z) <= d / 2 + 0.5, (name, mark))
            if name in self.pieces:
                self.assertLessEqual(set(marks), set(self.pieces[name][1]), name)

    def test_tanks_have_a_gauge_and_pipes_a_slit(self):
        for name in ("cistern", "great_cistern"):
            levels, marks = self.pieces[name]
            mark = [m for m in marks if m.startswith("gauge_1 ")]
            self.assertEqual(len(mark), 1)
            self.assertGreater(float(mark[0].split()[-1]), 2.0)
        self.assertFalse([m for m in self.pieces["chest"][1] if m.startswith("gauge")])
        self.assertEqual(["plain_liquid" in level for level in self.pieces["pipe_1"][0]], [True, True, True, False])
        self.assertEqual({v[1] for m in self.pieces["gauge"][0][0].values() for v in m["at"]}, {0.0, 1.0})

    def test_stairs_that_rise_the_wrong_way_are_noticed(self):
        for level in self.pieces["timber_stairs"][0]:
            self.assertIsNone(standin.outside(self.data, "timber_stairs", level))
            back = {name: {"at": [(-n, u, -e) for n, u, e in m["at"]]} for name, m in level.items()}
            self.assertIsNotNone(standin.outside(self.data, "timber_stairs", back))

    def test_a_guard_post_stays_under_the_ankles(self):
        for level in self.pieces["clockwork_guard"][0]:
            self.assertLess(max(y for m in level.values() for _, y, _ in m["at"]), 0.1)

    def test_far_levels_are_light(self):
        for name, (levels, _) in self.pieces.items():
            counts = [sum(len(m["index"]) for m in level.values()) // 3 for level in levels]
            self.assertTrue(counts == sorted(counts, reverse=True) and counts[0] <= 1000 and counts[3] <= 100, (name, counts))


def given(engine):
    """What was written into the list for the game."""
    made = engine.AssetToolsHelpers.get_asset_tools.return_value.create_asset.return_value
    return {c.args[0]: c.args[1] for c in made.set_editor_property.call_args_list}


class Script(unittest.TestCase):
    """factory.py runs from start to end against a stand-in that says yes to everything. This finds
    slips in our own code; whether Unreal agrees only shows in Unreal."""

    def test_it_runs_through(self):
        style = Path(__file__).parents[2] / "assets/style"
        if not style.exists():
            self.skipTest("assets/style is not here yet")
        engine = mock.MagicMock()
        subsystem = engine.get_editor_subsystem.return_value
        subsystem.set_lod_from_static_mesh.side_effect = lambda mesh, level, *_: level
        # Machines have one set more, for how they build themselves.
        subsystem.get_num_uv_channels.side_effect = lambda *_: 8 if bake.what_is(
            files.duplicate_asset.call_args[0][1].rsplit("/")[-1]) == "machine" else 7
        files, disk = engine.EditorAssetLibrary, set()
        # What is saved stands on the disk; an import that breaks off leaves nothing half done.
        files.does_asset_exist.side_effect = lambda path: path in disk
        files.delete_asset.side_effect = disk.discard
        files.delete_directory.side_effect = lambda path: disk.clear() if path == "/Game/Made/Factory" else None
        files.does_directory_exist.return_value = True
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "source"
            source.mkdir()
            corner = {"at": [(0.0, 0.0, 0.0)] * 3, "normal": [(0.0, 1.0, 0.0)] * 3, "index": [0, 1, 2],
                      "tangent": [(1.0, 0.0, 0.0, 1.0)] * 3, "colour": [(1.0,) * 4] * 3, "uv": [[(0.0, 0.0)] * 3] * 7}
            for name in ("hearth", "belt_1", "item_iron_ore"):
                bake.write(source / f"{name}.glb", "part", {"oak": corner})
                glb = bake.Glb(source / f"{name}.glb")
                head = dict(glb.json, scenes=[{"nodes": [1, 2, 3, 4]}])
                head["nodes"] = [{"mesh": 0}] + [{"name": f"{name}_lod{n}", "children": [0]} for n in range(4)]
                turn.write(source / f"{name}.glb", head, glb.bytes)
            bake.make([source], Path(folder) / "models/factory", Path(__file__).parents[2] / "content/data")
            for end in ("colour", "orm"):
                (Path(folder) / f"models/factory/stone_cut_{end}.png").touch()
            (Path(folder) / "models/factory/layers.json").write_text('{"stone_cut": {"Wear": 0.2, "WearColour": [1, 1, 1]}}')
            marks = (Path(folder) / "models/factory/marks.txt").read_text("utf-8")
            listed = json.loads((Path(folder) / "models/factory/models.json").read_text("utf-8"))
            levels = sum(len(each) for each in listed.values())
            slot = mock.MagicMock()
            slot.get_editor_property.side_effect = ["oak", "stone_cut", *["plain_oak"] * 9999]
            part = mock.MagicMock()
            part.get_editor_property.return_value = [slot]
            pictures = []
            with mock.patch.dict(sys.modules, unreal=engine):
                import factory
                get = factory.Assets.get

                def remember(assets, path, *more):
                    out = get(assets, path, *more)
                    disk.add(f"{factory.TO}/{path}")
                    return out

                def again(**more):
                    """Gives which meshes were made."""
                    files.duplicate_asset.reset_mock()
                    pictures.clear()
                    with mock.patch.dict(os.environ, more):
                        factory.make()
                    return [c.args[1].rsplit("/", 1)[1] for c in files.duplicate_asset.call_args_list]

                with (mock.patch.object(factory, "FROM", str(Path(folder) / "models/factory")),
                      mock.patch.object(factory, "MODELS", str(Path(folder) / "models")),
                      mock.patch.object(factory.Assets, "get", remember),
                      mock.patch.object(factory, "picture", side_effect=lambda file, *_: pictures.append(file)),
                      mock.patch.object(factory.common, "models", return_value={"a": part})):
                    plank = json.loads((Path(folder) / "models/factory/same.json").read_text("utf-8"))["goods"]["plank"]
                    first = [n for n in listed if n in ("hearth", plank) or n.startswith("belt_")]
                    self.assertEqual(again(FF_ONLY="hearth, belt_*,plank"), first)
                    few = given(engine)
                    self.assertEqual(len(few["models"]), marks.count("model "))
                    self.assertTrue(None in few["models"] and "plank" in few["goods"] and "iron_ore" not in few["goods"])
                    # The rest, and what was made before stays.
                    self.assertEqual(len(again()), len(listed) - len(first))
                    all_of_it = given(engine)
                    self.assertGreaterEqual(part.set_material.call_count, levels)
                    self.assertEqual((again(), pictures), ([], []))
                    # One model and one picture are new.
                    (Path(folder) / "models/factory/hearth_level2.glb").write_bytes(b"another")
                    (Path(folder) / "models/factory/stone_cut_orm.png").write_bytes(b"another")
                    self.assertEqual(again(), ["hearth"])
                    self.assertEqual([Path(p).name for p in pictures], ["stone_cut_orm.png"])
                    # Somebody emptied the folder, or the script is another one.
                    disk.discard("/Game/Made/Factory/Models/mill")
                    self.assertEqual(again(), ["mill"])
                    # New code for the looks makes the materials anew, inside the old ones, and no mesh.
                    marks_of, emptied = Path(folder) / "factory-kept.json", engine.MaterialEditingLibrary.delete_all_material_expressions

                    def with_marks(**changed):
                        emptied.reset_mock()
                        now = {k: v for k, v in json.loads(marks_of.read_text("utf-8")).items() if changed.get(k, "") is not None}
                        marks_of.write_text(json.dumps(now | {k: v for k, v in changed.items() if v is not None}), "utf-8")
                        return again()
                    self.assertEqual((with_marks(**{"code Surfaces/": "another"}), pictures, emptied.call_count), ([], [], 5))
                    self.assertEqual((again(), emptied.call_count), ([], 5))
                    # So does a file of marks from before they were apart.
                    parts = dict.fromkeys(("engine", "code Surfaces/", "code Models/", "code Pictures/"))
                    self.assertEqual((with_marks(code="old", **parts), pictures, emptied.call_count), ([], [], 5))
                    self.assertEqual(len(with_marks(**{"code Models/": "another"})), len(listed))
                    self.assertEqual((again(), pictures), ([], []))
                    engine.SystemLibrary.get_engine_version.return_value = "newer"
                    self.assertEqual(len(again()), len(listed))
                    with self.assertRaises(RuntimeError):
                        again(FF_ONLY="heart")
        self.assertEqual((len(all_of_it["models"]), None in all_of_it["models"]), (marks.count("model "), False))
        self.assertLessEqual({"iron_ore", "iron_bar", "plank"}, set(all_of_it["goods"]))


@unittest.skipUnless(TOOL, "glslangValidator is not installed")
class Compiles(unittest.TestCase):
    def test_every_node(self):
        with tempfile.TemporaryDirectory() as folder:
            for name, node in nodes.NODES.items():
                file = Path(folder) / f"{name}.frag"
                file.write_text(program(node), "utf-8")
                done = subprocess.run([TOOL, "-D", "-V", "-e", "main", "-o", str(file) + ".spv", str(file)],
                                      capture_output=True, text=True)
                self.assertEqual(done.returncode, 0, f"{name}:\n{done.stdout}")


@unittest.skipUnless(shutil.which("c++"), "needs a C++ compiler")
class Adapt(unittest.TestCase):
    def test_fewer_pixels_on_a_slow_computer(self):
        unreal_ = Path(__file__).resolve().parents[1]
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "adapt"
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", f"-I{unreal_ / 'Source/FFFactory/Public'}",
                            str(unreal_ / "Tests/adapt.cpp"), "-o", str(program)], check=True)
            self.assertEqual(subprocess.run([str(program)]).returncode, 0)


if __name__ == "__main__":
    unittest.main()

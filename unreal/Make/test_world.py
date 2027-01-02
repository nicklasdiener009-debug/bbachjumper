"""Tests of the land that need no Unreal: python3 -m unittest -q test_world, in this folder."""
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

from world_parts import plan, shaders

UNREAL = Path(__file__).resolve().parents[1]
ORDER = ["iron_hills", "stonevale", "dyers_meadow", "tar_marsh", "greatwood"]


class World(unittest.TestCase):
    def test_every_text_can_be_read(self):
        for name in ("ground", "growth", "leaf", "solid", "sway", "water"):
            code, inputs, _ = shaders.read(name, ORDER)
            self.assertNotIn("//!", code)
            self.assertEqual(code.count("{"), code.count("}"), name)
            for kind, one in inputs:
                self.assertIn(one, code, name)
                if kind == "Texture2D":
                    self.assertIn(plan.PICTURE_OF[one], plan.PICTURES)

    def test_corner_colours_are_joined_by_hand(self):
        # Unreal's node has no output for all four numbers at once; that stops the build only on the Mac.
        for file in [*Path(__file__).parent.glob("*.py"), *Path(__file__).parent.glob("world_parts/*.py")]:
            if file != Path(__file__):
                code = file.read_text("utf-8")
                self.assertNotRegex(code, r'"VertexColor"[^\n]*"RGBA"', file.name)
                for name in re.findall(r'(\w+) = [^\n]*"VertexColor"', code):
                    self.assertNotIn(f'({name}, "RGBA")', code, file.name)

    def test_colours_cover_all_ground_in_all_regions(self):
        code = shaders.colours(ORDER)
        self.assertIn("DARK[60]", code)
        self.assertIn("LIGHT[60]", code)
        self.assertEqual(shaders.linear("#FFFFFF"), [1.0, 1.0, 1.0])

    def test_the_things_at_the_start_stay_at_the_yard(self):
        """FFCover.h writes the team start down once more; moving the yard must move it too."""
        root = Path(__file__).resolve().parents[2]
        yard = json.loads((root / "world" / "shaped.json").read_text())["yard"]
        cover = (root / "unreal" / "Source" / "FFWorld" / "Public" / "FFCover.h").read_text()
        for name, key in (("StartNorth", "z"), ("StartEast", "x")):
            found = float(re.search(name + r"\s*=\s*([\d.]+)", cover).group(1))
            self.assertLess(abs(found - yard[key]), 25, name)

    def test_growth_knows_every_plant(self):
        code = shaders.read("growth", ORDER)[0]
        self.assertIn(f"MANY[{12 * len(plan.PLANTS)}]", code)

    def test_every_part_has_a_material(self):
        for shape in ("oak", "pine", "grass", "boulder"):
            for part in ("Leaf", "Bark", "Stone", "Ore"):
                self.assertIn(plan.material_of(shape, part)[0], ("M_Leaf", "M_Solid"))

    def test_the_brook_grows_the_same_every_time_and_faces_outwards(self):
        try:
            import scipy  # noqa: F401
        except ImportError:
            self.skipTest("scipy is not installed")
        sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
        import guild
        import trees

        def inside(p, i):
            return np.einsum("ij,ij->i", p[i[:, 0]], np.cross(p[i[:, 1]], p[i[:, 2]])).sum() / 6

        for name, make in guild.SHAPES.items():
            one = make()
            self.assertTrue(np.isfinite(one["p"]).all() and np.isfinite(one["n"]).all(), name)
            self.assertGreater(inside(one["p"], one["i"]), .1, f"{name} is inside out")
        for make, one in ((trees.oak, trees.OAKS[2]), (trees.fir, trees.FIRS[1])):
            sizes = []
            for step in range(len(trees.TREE)):
                parts = make(one, step=step)
                sizes.append(sum(len(part["i"]) for part in parts.values()))
                for part in parts.values():
                    self.assertTrue(np.isfinite(part["p"]).all() and np.isfinite(part["n"]).all())
                    self.assertLess(part["i"].max(), len(part["p"]))
            for near, far in zip(sizes, sizes[1:]):
                self.assertLess(far * 2, near, "a step further away must be much lighter")
        first, again = (trees.oak(trees.OAKS[2]) for _ in range(2))
        for part in first:
            self.assertTrue(np.isfinite(first[part]["p"]).all(), part)
            self.assertTrue((first[part]["p"] == again[part]["p"]).all(), part)
            self.assertLess(first[part]["i"].max(), len(first[part]["p"]))
        self.assertGreater(inside(first["Bark"]["p"], first["Bark"]["i"]), .1)

    def test_every_tree_keeps_to_its_triangles_at_every_step(self):
        try:
            import scipy  # noqa: F401
        except ImportError:
            self.skipTest("scipy is not installed")
        sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
        import trees

        # docs/plan/DRAWING.md: a tree, by the metres from which a step stands. The great oak, which stands once,
        # and bare dead oaks have no steps and are left to Nanite.
        budget = lambda far: 100_000 if far < 25 else 10_000 if far < 60 else 1_500
        # The last step is the flat picture, from 150 m on.
        self.assertEqual((len(trees.FROM), trees.FROM[-1]), (len(trees.TREE) + 1, 150))
        for make, many in ((trees.oak, trees.OAKS[1:]), (trees.fir, trees.FIRS), (trees.oak, trees.BIRCHES)):
            for one in many:
                for step, far in zip(range(len(trees.TREE)), trees.FROM):
                    size = sum(len(part["i"]) for part in make(one, step=step).values())
                    self.assertLessEqual(size, budget(far), f"seed {one['seed']} from {far} m")

    def test_a_far_tree_is_a_flat_picture_of_the_near_one(self):
        try:
            import scipy  # noqa: F401
            from PIL import Image
        except ImportError:
            self.skipTest("scipy or PIL is not installed")
        sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
        import brook_files
        import trees

        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            trees.make_leaf(folder / "leaf.png")
            brook_files.sprays.sheet("fir").save(folder / "spray_fir.png")
            Image.new("RGB", (8, 8), (112, 100, 86)).save(folder / f"{brook_files.PINE}_colour.jpg")
            parts = brook_files.grown_tree("fir", 1, 0)
            triangles = brook_files.write_card("fir", 1, "fir_2", folder / "fir_2_far3.glb", folder)
            colour, season, facing, shape = brook_files.card(parts, folder)
            colour, season = np.asarray(colour), np.asarray(season)
            self.assertTrue((colour == np.asarray(Image.open(folder / "card_fir_2_colour.png"))).all(), "the same every time")
            self.assertTrue((season == np.asarray(Image.open(folder / "card_fir_2_season.png"))).all(), "the same every time")

        # A few triangles of one material, a view to a quarter of the sheet.
        self.assertEqual(triangles, 8 * brook_files.VIEWS_OF_CARD)
        # What is seen stands on the tree's axis at its foot and leans out of its own shadow; what throws it is upright.
        self.assertLess(np.ptp(shape["p"][8:12][:, [0, 2]].mean(0) - shape["p"][8:10][:, [0, 2]].mean(0)), 1e-6)
        self.assertEqual(sorted(set(shape["c"][:, 1])), [0, 1])
        foot, wide = shape["p"][:2].mean(0), shape["p"][2:4].mean(0)
        self.assertGreater(np.hypot(*(wide - foot)[[0, 2]]), 1)
        # The crown is round: its left faces left, its right faces right, and all of it the eye.
        half = brook_files.CELL // 2
        ways, there = (np.asarray(facing) / 127.5 - 1)[:2 * half, :2 * half], colour[:2 * half, :2 * half, 3] >= .4 * 255
        self.assertLess(ways[:, :half][there[:, :half]][:, 0].mean(), -.2)
        self.assertGreater(ways[:, half:][there[:, half:]][:, 0].mean(), .2)
        self.assertGreater(ways[there][:, 2].mean(), .2)
        self.assertTrue(((shape["uv"] >= 0) & (shape["uv"] <= 1)).all())
        high = parts["Pine"]["p"][:, 1].max()
        self.assertAlmostEqual(shape["p"][:, 1].max(), max(high, parts["Bough"]["p"][:, 1].max()))
        # Cut out around the tree, and about as much of it stands as the tree covers: a fir is neither a slab nor gone.
        cell = brook_files.CELL
        for row, col in ((0, 0), (0, 1), (1, 0), (1, 1)):
            kept = (colour[row * cell:(row + 1) * cell, col * cell:(col + 1) * cell, 3] >= .4 * 255).mean()
            self.assertTrue(.08 < kept < .6, kept)
        self.assertEqual(colour[0, 0, 3], 0)
        # Alpha of the season's picture is a number, and a wholly clear point would be repainted by Unreal.
        self.assertGreaterEqual(season[..., 3].min(), 1)
        leaves = colour[..., 3] >= .4 * 255
        self.assertGreater(season[leaves][:, 2].mean(), 30, "firs take snow")

    def test_a_tile_is_drawn_as_a_body_walks_on_it(self):
        self.runs("tile")

    def test_what_grows_is_the_same_everywhere_and_stands_on_the_ground(self):
        self.runs("growth")

    def test_trees_fall_and_rocks_break_as_they_sound(self):
        self.runs("fall")

    def runs(self, name):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / name
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", "-O1", f"-I{UNREAL / 'Source/FFWorld/Public'}",
                            str(UNREAL / f"Tests/{name}.cpp"), "-o", str(program)], check=True)
            subprocess.run([str(program)], check=True)

    def test_every_plant_and_every_thing_has_its_shapes(self):
        try:
            import scipy  # noqa: F401
        except ImportError:
            self.skipTest("scipy is not installed")
        sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
        import land_numbers
        import plants
        rules = (UNREAL / "Source/FFWorld/Public/FFGrowth.h").read_text("utf-8")
        self.assertEqual(set(re.findall(r'^\t\t\{"(\w+)"', rules, re.M)), set(plants.SHAPES))
        # The bushes of the map have shapes with something to pick on them.
        sys.path.insert(0, str(UNREAL.parent / "world"))
        sys.path.insert(0, str(plan.ROOT / "world"))
        import pack
        self.assertEqual({f"{name}_full" for name in pack.BUSHES}, set(plants.FULL))
        self.assertEqual(set(re.findall(r'^\t\t\{"(\w+)".*, false, true\},$', rules, re.M)), set(pack.BUSHES))
        # Where players are small, other turf grows in the place of this, and never more of it.
        many = {name: len(plants.OWN[name]()["Grass"]["i"]) for name in plants.OWN if name.startswith("turf")}
        for name, shapes in plants.SMALL.items():
            self.assertLess(max(many[one] for one in shapes), min(many[one] for one in plants.SHAPES[name.removesuffix("_small")]))
        self.assertEqual(len(land_numbers.SOIL), 6)
        for make in plants.OWN.values():
            (part,) = make().values()
            self.assertTrue(np.isfinite(part["p"]).all() and np.isfinite(part["n"]).all())
            self.assertLess(part["i"].max(), len(part["p"]))
            self.assertTrue(((part["c"] >= 0) & (part["c"] <= 1)).all())

    def test_both_sizes_get_into_the_great_oak(self):
        try:
            from scipy.ndimage import label
        except ImportError:
            self.skipTest("scipy is not installed")
        sys.path[:0] = [str(plan.ROOT / "world"), str(plan.ROOT / "world/unreal")]
        import great_oak
        import old_oak
        import places_blocks
        thing = places_blocks.Thing("great_oak", 0, 0, lambda x, z: 0.0, great_oak.SEED, 0)
        great_oak.blocks(thing)
        boxes = np.array([at for _, at in thing.blocks]) / 1000
        # How tall a body is, half its width, the step it takes, and the metres between two places that are looked at.
        for tall, half, step, apart in ((1.8, .3, .45, .1), (.15, .026, .04, .05)):
            axis = np.arange(-14, 14, apart)
            x, z = np.meshgrid(axis, axis)
            shut = np.zeros(x.shape, bool)
            for x0, y0, z0, x1, y1, z1 in boxes[(boxes[:, 4] > step) & (boxes[:, 1] < tall)]:
                shut |= (x > x0 - half) & (x < x1 + half) & (z > z0 - half) & (z < z1 + half)
            ways, _ = label(~shut)
            middle = len(axis) // 2
            self.assertGreater(ways[middle, middle], 0)
            self.assertEqual(ways[middle, middle], ways[0, 0], f"a body of {tall} m does not get into the hollow")
            # Nobody stands shut in between the roots.
            self.assertLess((~shut & (ways != ways[0, 0])).sum() * apart ** 2, half ** 2)
        for part in old_oak.make().values():
            self.assertTrue(np.isfinite(part["p"]).all() and np.isfinite(part["n"]).all())
            self.assertLess(part["i"].max(), len(part["p"]))

    def test_unreal_finds_a_file_for_all_that_the_map_can_hold(self):
        sys.path.insert(0, str(plan.ROOT / "world"))
        import pack
        made = set(re.findall(r'^\s+\("(\w+)", ', (plan.ROOT / "world/unreal/export/src/shapes.rs").read_text("utf-8"), re.M))
        land = {"things": {name: 1 for name in [*(kind for kind, *_ in pack.PROPS), *pack.BUSHES, "ore"]}}
        self.assertLessEqual(set(plan.shapes(land)), made)

    def test_undergrowth_gets_simpler_with_distance_and_keeps_its_outline(self):
        sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
        import undergrowth
        for name in undergrowth.KINDS:
            whole = None
            for step, most in enumerate(undergrowth.STEPS):
                parts = undergrowth.make(name, step)
                fruit = parts.pop("Fruit", None)
                # What can be picked shows close by only, on a bush that is the same without it.
                self.assertEqual(fruit is not None, "_full_" in name and step < 2, name)
                (part,) = parts.values()
                if fruit:
                    (bare,) = undergrowth.make(name.replace("_full", ""), step).values()
                    self.assertTrue(np.array_equal(bare["p"], part["p"]))
                    self.assertLessEqual(len(fruit["i"]), (6800, 200)[step], name)
                    self.assertTrue(np.isfinite(fruit["p"]).all() and fruit["i"].max() < len(fruit["p"]))
                    self.assertTrue(((fruit["c"] >= 0) & (fruit["c"] <= 1)).all())
                single = step == 0 and undergrowth.KINDS[name]["part"] == "Bush"
                self.assertLessEqual(len(part["i"]), (undergrowth.NEAR if single else most) * 1.05, name)
                self.assertTrue(np.isfinite(part["p"]).all() and np.isfinite(part["n"]).all())
                self.assertLess(part["i"].max(), len(part["p"]))
                self.assertTrue(((part["c"] >= 0) & (part["c"] <= 1)).all())
                size = np.ptp(np.percentile(part["p"], (3, 97), axis=0), axis=0)
                whole = size if whole is None else whole
                self.assertTrue((abs(size / whole - 1) < .25).all(), f"{name} changes its size at step {step}: {size / whole}")

    def test_gusts_begin_anew_where_they_fit_onto_themselves(self):
        import breeze
        import land_numbers
        code = (UNREAL / "Source/FFWorld/Private/FFLand.cpp").read_text("utf-8")
        self.assertEqual(float(re.search(r"GustsRound = ([\d.]+)", code).group(1)), breeze.ROUND)
        self.assertEqual(set(land_numbers.FLIES.values()), set(breeze.FLYERS))
        for name in land_numbers.FLIES:
            self.assertGreater(land_numbers.SWAY[name], 30, "an animal that no longer moves lies on the ground")
        for text in (breeze.bend(.3), breeze.LEAF, *map(breeze.fly, breeze.FLYERS)):
            self.assertEqual(text.count("{"), text.count("}"))
            self.assertNotRegex(text, r"STIFF|PACE|PATH|FLAP|AWAKE|EDGE")

    def test_every_ore_has_its_look(self):
        looks = set(re.findall(r'^\t\t\{"(\w+)", \{\{', (UNREAL / "Source/FFWorld/Public/FFOre.h").read_text("utf-8"), re.M))
        dug = {ore for file in (UNREAL.parent / "content/data/machines").glob("*.json") for one in json.loads(file.read_text("utf-8")) for ore in one.get("extracts", [])}
        self.assertEqual({ore for ore in dug if not ore.endswith("_grove")}, looks)

    def test_the_game_reads_the_abbeys_buildings(self):
        sys.path.insert(0, str(UNREAL.parent / "world"))
        import abbey_blocks
        plan_ = json.loads((UNREAL.parent / "docs/plan/world-art/map/expedition.json").read_text("utf-8"))
        data, blocks, spots = abbey_blocks.build(plan_, lambda x, z: 40.0, 20.0, -480)
        look = (UNREAL / "Source/FFWorld/Private/FFBlocks.cpp").read_text("utf-8")
        import land_numbers
        found = {kind: (timber == "true", tuple(float(v.rstrip("f")) for v in tint.split(", ")))
                 for kind, timber, tint in re.findall(r'\{TEXT\("(\w+)"\), (true|false), FVector3f\(([^)]+)\)', look)}
        self.assertEqual(found, land_numbers.BOXES)
        self.assertEqual(set(found), set(abbey_blocks.KINDS))
        with tempfile.TemporaryDirectory() as folder:
            program, file = Path(folder) / "blocks", Path(folder) / "abbey.ffblocks"
            file.write_bytes(data)
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", "-fsanitize=address,undefined", f"-I{UNREAL / 'Source/FFWorld/Public'}",
                            str(UNREAL / "Tests/blocks.cpp"), "-o", str(program)], check=True)
            sys.path.insert(0, str(UNREAL.parent / "world/unreal"))
            import blocks as reader
            again, places = reader.read(data)
            self.assertEqual((len(again), len(places)), (len(blocks), len(spots)))
            subprocess.run([str(program), str(file), *map(str, (len(abbey_blocks.KINDS), len(blocks), len(spots)))], check=True)

    @unittest.skipUnless((plan.FILES / "land.json").exists(), "the map is not in git; world/unreal/make_files.py makes these files")
    def test_the_game_reads_all_things(self):
        land = json.loads((plan.FILES / "land.json").read_text("utf-8"))
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "things"
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", "-fsanitize=address,undefined", f"-I{UNREAL / 'Source/FFWorld/Public'}",
                            str(UNREAL / "Tests/things.cpp"), "-o", str(program)], check=True)
            subprocess.run([str(program), str(plan.FILES / "things.bin"), *(f"{k}={v}" for k, v in land["things"].items())], check=True)


if __name__ == "__main__":
    unittest.main()

"""The things of marks.py: whoever is a hand high gets into them and up on them, and every height is a step, a lip or a wall.

    python3 -m unittest discover -s unreal/Make -p "test_marks.py"
"""
import collections
import json
import math
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "world"))
import great_oak  # noqa: E402
import places_blocks  # noqa: E402
import small_places  # noqa: E402
import marks  # noqa: E402

CELL = .03
# A body: how tall, half its width, the step it takes. Small ones are a twelfth of these, for both the sums are crates/players/src/walk.rs.
TALL, SMALL = (1.8, .30, .50), (.15, .025, .0416)
# What a small one has to reach on foot, without a jump: {mark: [(x, z, how high)]}.
REACHED = {
    "fallen_trunk": [(0, 0, 0), (-6.5, 0, 0), (6.3, 0, 0), (-2.0, 0, 1.62), (5.0, 0, 1.62)],
    "old_wall": [(0, 0, 0), (0, 6.5, 0), (0, -2.0, 1.20), (0, 4.0, 1.20), (.7, 4.0, 2.30), (0, -1.0, 2.30), (-.7, -3.0, 2.30)],
    "stump_steps": [(-.6, 0, great_oak.STUMP[3])],
    "oak_mill": [(0, 1.2, .30), (-2.5, 2.8, .30), (marks.MILL_BROOK, 5.5, 1.02)],
    "iron_ridge": [(0, 5.0, 0), (-6.5, -1.7, 0), (-3.5, -1.7, 0), (-10.6, -4.0, .40), (-10.6, -1.5, .80), (-10.6, .5, 1.20), (3.0, 4.0, marks.TOP), (7.0, 4.5, marks.TOP)],
    "stone_viaduct": [(-12.6, 2.65, 0), (-8.7, 2.2, marks.DECK / 2), (-12.6, 1.6, marks.DECK), (-6.0, 0, marks.DECK), (2.2, 0, marks.DECK), (-2.9, -2.4, 0), (9.6, -5.0, 1.4),
                      (4.4, -4.8, .03), (0, -7.7, .035)],
    "dye_terraces": [(0, -1.5, .45), (0, .5, .90), (0, 3.0, 1.35), (-3.6, -4.1, 0), (-1.0, -4.4, 0), (4.4, -5.4, .04), (4.4, -5.4, 1.26)],
    "tar_landing": [(0, 3.2, .035), (-1.5, .8, .56), (-4.0, -1.2, .035), (-1.5, -3.6, .035), (.8, 1.0, 0)],
    "trace_wreckers": [(-.05, -.7, .035)],
    "trace_beacon": [(-.05, -.7, .035)],
    "trace_pilgrim": [(-.05, -.7, .035)],
    "trace_deep_hall": [(-.05, -.7, .035)],
    "trace_hammer": [(-.05, -.7, .035)],
    "trace_under_mountain": [(0, -.5, .035)],
    "trace_masons": [(-.05, -.7, .035)],
    "trace_spring": [(-.05, -.7, .035)],
    "trace_echo": [(.75, 0, .08)],
    "trace_shepherds": [(-.05, -.7, .035)],
    "trace_white_cave": [(-.05, -.7, .035)],
    "trace_garnet": [(-.05, -.7, .035)],
    "trace_flax": [(0, -.5, .035)],
    "trace_harvest": [(-.05, -.7, .035)],
    "trace_bleachers": [(-.05, -.7, .035)],
    "trace_red_vat": [(-.05, -.7, .035)],
    "trace_quicksilver": [(-.05, -.7, .035)],
    "trace_mirror": [(-.05, -.7, .035)],
    "trace_lantern": [(-.05, -.7, .035)],
    "trace_drowned": [(.55, 0, 0), (.27, -.5, .035)],
    "trace_pitch": [(-.05, -.7, .035)],
    "trace_wax": [(-.05, -.7, .035)],
    "trace_blackfire": [(-.05, -.7, .035)],
    "trace_salt": [(-.05, -.7, .035)],
    "trace_foresters": [(.25, .2, .035)],
    "trace_sawyers": [(-.05, -.7, .035)],
    "trace_wheelwrights": [(-.05, -.7, .035)],
    "trace_silkworm": [(-.05, -.7, .035)],
    "trace_carvers": [(-.05, -.7, .035)],
    "trace_amber": [(-.05, -.7, .035)],
    "quarry_arch": [(0, -2.7, .01), (0, 0, .01), (-2.0, 1.4, .01), (2.0, 1.4, .01)],
}


def boxes(mark):
    return [(*p["low"], *p["high"], p["kind"], p.get("step", False)) for p in mark.pieces if p["stops"]]


def all_boxes(name):
    """With what stands right beside it."""
    mine = boxes(marks.MARKS[name]())
    if name == "stump_steps":
        _, _, wide, high = great_oak.STUMP
        mine.append((-wide * .9, -.4, -wide * .9, wide * .9, high, wide * .9, "ledge", False))
    return mine


def walked(solid, body, margin=1.0):
    """Every place where such a body can stand that walks in from outside: {(column, row): heights}, over level ground."""
    tall, half, step = body
    x0, z0 = min(b[0] for b in solid) - margin, min(b[2] for b in solid) - margin
    wide, deep = (int((max(b[k] for b in solid) + margin - low) / CELL) for k, low in ((3, x0), (5, z0)))
    near = collections.defaultdict(list)
    for b in solid:
        for c in range(int((b[0] - half - x0) / CELL), int((b[3] + half - x0) / CELL) + 1):
            for r in range(int((b[2] - half - z0) / CELL), int((b[5] + half - z0) / CELL) + 1):
                x, z = x0 + (c + .5) * CELL, z0 + (r + .5) * CELL
                if b[0] - half < x < b[3] + half and b[2] - half < z < b[5] + half:
                    near[c, r].append((b[1], b[4]))
    seen, open_ = collections.defaultdict(set), collections.deque([(0, 0, 0.0)])
    seen[0, 0].add(0.0)
    while open_:
        c, r, y = open_.popleft()
        for a, b in ((c + 1, r), (c - 1, r), (c, r + 1), (c, r - 1)):
            if not (0 <= a < wide and 0 <= b < deep):
                continue
            # It stands on the highest thing under any part of it that is no more than a step up.
            to = max([0.0] + [top for _, top in near[a, b] if top <= y + step + 1e-6])
            if to in seen[a, b] or any(low < to + tall - 1e-6 and top > to + 1e-6 for low, top in near[a, b]):
                continue
            seen[a, b].add(to)
            open_.append((a, b, to))
    return lambda x, z: seen.get((int((x - x0) / CELL), int((z - z0) / CELL)), set())


class Marks(unittest.TestCase):
    def test_somebody_small_walks_in_and_up(self):
        self.assertEqual(set(REACHED), set(marks.MARKS))
        for name, places in REACHED.items():
            stands = walked(all_boxes(name), SMALL)
            for x, z, high in places:
                self.assertTrue(any(abs(y - high) < .02 for y in stands(x, z)), f"{name}: nobody gets to {x}, {z} at {high} m, only {sorted(stands(x, z))}")

    def test_every_stopped_clock_has_its_traces_within_eight_metres(self):
        root = pathlib.Path(__file__).resolve().parents[2]
        sites = json.loads((root / "world/shaped.json").read_text())["marks"]
        rows = [row.split("|") for row in (root / "content/source/guild_clocks.txt").read_text().splitlines()
                if not row.startswith("#") and row.count("|") > 4]
        self.assertEqual(len(rows), 30)
        for row in rows:
            name = "trace_" + row[0].strip().removesuffix("_clock")
            x, z = map(float, row[4].split())
            site = sites[name]
            for piece in marks.MARKS[name]().pieces:
                for end in ("low", "high"):
                    east, _, north = piece[end]
                    self.assertLessEqual(math.hypot(site["x"] + east - x, site["z"] + north - z), 8, f"{name}: {piece['how']}")

    def test_every_well_has_water_to_drink_at_its_rim(self):
        """A village's, the town's and a turned farmstead's, whose well stands beside its middle."""
        flat = lambda x, z: 0.0
        for make in (places_blocks.village, places_blocks.town, small_places.farmstead):
            t = small_places.Turned("t", 0, 0, flat, 1, 1, 1)
            make(t)
            wet = [at for kind, _, _, at in t.spots if kind == "spring"]
            self.assertEqual(len(wet), 1, make.__name__)
            posts = [b for k, b in t.blocks if t.kinds[k] == "timber" and b[4] - b[1] >= 1400 and abs((b[0] + b[3]) / 2 - wet[0][0]) + abs((b[2] + b[5]) / 2 - wet[0][2]) < 1800]
            self.assertEqual(len(posts), 2, make.__name__)

    def test_every_height_is_a_step_a_lip_or_a_wall(self):
        step, (low, high), wall = marks.CLASSES
        for name in marks.MARKS:
            solid = all_boxes(name)
            for one in solid:
                # What touches it or overlaps it from above to below, and the ground.
                if one[7]:                                                      # the side of a stair: nobody has to go there
                    continue
                floors = [0.0] if one[1] <= 0 else []
                floors += [b[4] for b in solid if b is not one and b[0] < one[3] + .01 and b[3] > one[0] - .01 and b[2] < one[5] + .01 and b[5] > one[2] - .01
                           and one[1] - .15 <= b[4] < one[4]]
                for floor in floors:
                    up = one[4] - floor
                    self.assertTrue(up <= step or low <= up <= high or up >= wall, f"{name}: {up:.3f} m from {floor:.2f} up to {one[:6]}")


if __name__ == "__main__":
    unittest.main()

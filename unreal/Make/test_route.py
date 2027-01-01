"""Tests of the fixed ways that need no Unreal: python3 -m unittest -q test_route, in this folder."""
import json
import unittest
from pathlib import Path

import route

ABOUT = json.loads((Path(__file__).resolve().parent.parent / "Data/routes.json").read_text("utf-8"))
LOG = """[2026.12.28-10.00.05:250][ 12]LogFFLink: Display: something else
[2026.12.28-10.00.11:500][ 99]LogFFLink: Display: act: 1 s, feet 1.0 2.0 3.0, weapon out 0, swords 0
[2026.12.28-10.00.16:500][199]LogFFLink: Display: act: 6 s, feet 1.0 2.0 3.0, weapon out 0, swords 0
"""
FRAMES = """# utc 2026-12-28 10:00:00.500
# card Some Card 7
at,frame_ms,game_ms,render_ms,rhi_ms,gpu_ms,calls,memory_mb
9.9,90,1,1,1,1,1,1
10.1,10,2,3,1,9,900,4000
10.2,11,2,3,1,9,900,4000
10.3,40,2,3,1,9,900,4100
"""


class Route(unittest.TestCase):
    def test_a_factory_is_the_same_one_in_every_size(self):
        small, large = route.factory(1, 10), route.factory(20, 10)
        self.assertEqual(small, large[:len(small)])
        for steps, hearths in ((small, 1), (large, 20)):
            self.assertEqual(sum(s.get("build") == "hearth" for s in steps), hearths)
            names = [s["as"] for s in steps if "as" in s]
            self.assertEqual(len(names), len(set(names)))

    def test_every_way_ends_after_its_parts_and_deeds(self):
        ways = route.scripts(ABOUT)
        self.assertIn("factory-100", ways)
        for name, way in ways.items():
            ends = [p["to"] for p in way["parts"]] + [d["at"] + d.get("for", 0) for d in way["do"]]
            self.assertLessEqual(max(ends), way["seconds"], name)
            for one, other in zip(way["parts"], way["parts"][1:]):
                self.assertLessEqual(one["to"], other["from"], name)

    def test_pictures_are_counted_from_where_the_way_begins(self):
        pictures, card = route.read(FRAMES, LOG)
        self.assertEqual(card, "Some Card 7")
        # The way began at 10:00:10.5, ten seconds after the first picture.
        self.assertAlmostEqual(pictures[1]["at"], 0.1, places=3)
        rows = route.rows("field", "high", 1, {"parts": [{"name": "standing", "from": 0, "to": 5}]}, pictures)
        self.assertEqual(rows, [("field", "high", 1, "standing", 3, "11.0", "40.0", "40.0", "40.0", 1, "2.0", "3.0", "9.0", "900", "4100")])
        self.assertEqual(len(route.sheet(rows).splitlines()), 2)
        self.assertIn("| field | high |", route.table(rows))

    def test_a_log_without_a_way_is_an_error(self):
        with self.assertRaises(ValueError):
            route.read(FRAMES, "nothing")


if __name__ == "__main__":
    unittest.main()

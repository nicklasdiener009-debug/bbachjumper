"""Tests of the measuring run that need no Unreal: python3 -m unittest -q test_costs, in this folder."""
import json
import re
import tempfile
import unittest
from pathlib import Path

import costs

HERE = Path(__file__).resolve().parent
QUALITY = json.loads((HERE.parent / "Data/quality.json").read_text("utf-8"))
ABOUT = json.loads((HERE.parent / "Data/costs.json").read_text("utf-8"))


def row(trial, ms, view="a"):
    return {"view": view, "trial": trial, "frame_ms": str(ms), "game_ms": "1", "render_ms": "2", "rhi_ms": "1", "gpu_ms": str(ms), "calls": "900", "triangles": "2e6", "memory_mb": "2048", "left": "0"}


class Costs(unittest.TestCase):
    def test_every_place_has_a_plan(self):
        with tempfile.TemporaryDirectory() as made:
            for folder in ("brook", "stage"):
                (Path(made) / folder).mkdir()
                (Path(made) / folder / "stage.json").write_text(json.dumps({"views": [{"name": "brook", "eye": [1, 2, 3], "on": [0, 0, 0], "wide": 50.0}]}))
            for name in ABOUT["places"]:
                plan = costs.plan(ABOUT, name, Path(made))
                self.assertEqual((plan["trials"][0]["name"], plan["trials"][-1]["name"]), (costs.NORMAL, costs.NORMAL))
                # A place of stills is only looked at, with no trial on top of the game's own settings.
                wanted = 0 if ABOUT["places"][name].get("stills") else sum(name in t.get("only", [name]) for t in ABOUT["trials"])
                self.assertEqual(sum(t["name"] != costs.NORMAL for t in plan["trials"]), wanted)
                # The engine writes them into a table with commas and into names of files.
                for one in (*plan["trials"], *plan["views"]):
                    self.assertRegex(one["name"], r"^[A-Za-z0-9 -]+$")
            brook = costs.plan(ABOUT, "brook", Path(made))
            self.assertEqual(brook["views"][0]["eye"], [-300, 100, 200])
            shadows = {t["name"]: t["set"].get("r.Shadow.Virtual.Enable") for t in brook["trials"]}
            self.assertEqual((shadows["normal"], shadows["no brook"], shadows["ordinary shadows"]), ("1", "1", "0"))

    def test_a_place_may_have_whole_sets_of_its_own(self):
        own = {one["name"] for one in costs.turns(ABOUT, ABOUT["places"]["brook"])}
        self.assertTrue({"as it is", "light", "lighter", "lightest"} <= own)

    def test_whole_sets_are_measured_there_and_back(self):
        names = [t["name"] for t in costs.plan(ABOUT, "yard", Path(), True)["trials"]]
        once = [one["name"] for one in ABOUT["whole"]]
        self.assertEqual(names[:2 * len(once)], once + once[::-1])
        self.assertIn("  12.0 ms  x (10.0, 12.0, 13.0)", costs.compared([row("x", 10), row("x", 12), row("x", 13)]))
        with self.assertRaises(ValueError):
            costs.turns({"rounds": 1, "whole": [{"name": "a", "set": {"r.Nanite": 0}}, {"name": "b", "set": {}}]})

    def test_the_quality_levels(self):
        plan = costs.plan(costs.levels(ABOUT, QUALITY), "yard", Path(), True)
        self.assertEqual([t["name"] for t in plan["trials"]][:6], ["low", "middle", "high", "high", "middle", "low"])
        # Groups first, because the engine takes them in this order and single settings would be lost otherwise.
        for one in QUALITY["levels"]:
            groups = [key.startswith("sg.") for key in one["set"]]
            self.assertEqual(groups, sorted(groups, reverse=True))
            # What a slow place leaves away is set by the level too, or it never came back.
            for step in one.get("ease", []):
                self.assertEqual(step.keys(), one["ease"][0].keys())
                self.assertLessEqual(step.keys(), one["set"].keys())
        # A player can set a part to another level: every setting of it is in all of them, and in no other part.
        parts = [key for part in QUALITY["parts"].values() for key in part]
        self.assertEqual(len(parts), len(set(parts)))
        for one in QUALITY["levels"]:
            self.assertLessEqual(set(parts), one["set"].keys())
        # A higher level never draws less.
        for key in QUALITY["levels"][0]["set"]:
            if key.startswith("sg.") or key == "r.ScreenPercentage":
                values = [one["set"][key] for one in QUALITY["levels"]]
                self.assertEqual(values, sorted(values))
        rows = [row(name, ms, view) for view, more in (("a", 0), ("b", 4)) for name, ms in (("low", 9), ("middle", 14), ("high", 30))
                for ms in (ms + more, ms + more, 99)]
        said = costs.reached(rows, QUALITY)
        self.assertIn("middle: 1 of 2 views within 16.6 ms, the slowest 18.0 ms (b)", said)
        self.assertIn("here: up to low", said)
        self.assertIn("no level yet", costs.reached([row("low", 20)], QUALITY))

    def test_the_steps_from_the_usual_level(self):
        plan = costs.plan(costs.steps(ABOUT, QUALITY), "game", Path(), True)
        self.assertEqual(len({frozenset(t["set"]) for t in plan["trials"]}), 1)
        self.assertEqual(len({tuple(t["set"].values()) for t in plan["trials"]}), len({t["name"] for t in plan["trials"]}))
        self.assertFalse([t["name"] for t in plan["trials"] if "," in t["name"]], "the result is a table with commas")
        for name, where in ABOUT["places"].items():
            self.assertFalse([one["name"] for one in where.get("steps", {}).get("sets", []) if "," in one["name"]], name)
        self.assertNotIn("whole", costs.steps(ABOUT, QUALITY)["places"]["brook"])
        own = costs.plan(costs.steps(ABOUT, QUALITY, "factory"), "factory", Path(), True)
        self.assertEqual(own["trials"][1]["name"], ABOUT["places"]["factory"]["steps"]["sets"][1]["name"])

    def test_the_parts_of_a_picture(self):
        row_ = "x ┃ 0 │ 0 │ 0.0% ┊ │ {} ms ┃ 0 │ 9.0% ┊ │ {} ms ┃   {}   ┃"
        log = "\n".join(["LogFFCosts: Display: PARTS yard-front,normal", row_.format("0.000", "9.0", "Frame 91"), row_.format("2.5", "2.5", "Shadows"),
                         row_.format("1.0", "1.0", "Shadows"), row_.format("0.05", "0.05", "Small"), row_.format("5.0", "5.0", "Clouds")])
        self.assertEqual(costs.parts(log), "yard-front, normal: 8.6 ms on the graphics chip\n     5.00 ms  Clouds\n     3.50 ms  Shadows\n"
                         "  with all inside them:\n     9.00 ms    Frame 91\n     2.50 ms    Shadows\n     1.00 ms    Shadows\n     5.00 ms    Clouds\n")

    def test_some_views_only(self):
        self.assertEqual([v["name"] for v in costs.plan(ABOUT, "yard", Path(), True, ["yard-hearth"])["views"]], ["yard-hearth"])
        with self.assertRaises(ValueError):
            costs.plan(ABOUT, "yard", Path(), True, ["nowhere"])

    def test_a_group_after_a_single_setting_is_refused(self):
        wrong = dict(ABOUT, trials=[{"name": "a", "set": {"r.Nanite": 0}}, {"name": "b", "set": {"sg.ShadowQuality": 0}}])
        with self.assertRaises(ValueError):
            costs.plan(wrong, "yard", Path())

    def test_the_yard_is_where_the_game_has_it(self):
        said = (HERE.parent / "Source/FFLink/Public/FFPlace.h").read_text("utf-8")
        found = re.search(r"Yard\(\) \{ return FromLandMillimetres\((\d+), (\d+), (\d+)\)", said)
        self.assertEqual(tuple(int(n) / 1000 for n in found.groups()), costs.YARD)

    def test_a_computer_that_warms_up_does_not_blame_the_trials(self):
        rows = [row("normal", 10), row("x", 9), row("normal", 12), row("y", 13), row("normal", 14)]
        found = costs.saved(rows)["a"]
        self.assertEqual(found["trials"], [("x", 9.0, 2.0), ("y", 13.0, 0.0)])
        self.assertEqual((found["normal"], found["from"], found["to"]), (12, 10, 14))
        self.assertIn("maybe chance", costs.table(rows))

    def test_a_crash_leaves_what_was_measured(self):
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "costs.csv"
            file.write_text("view,trial,frame_ms,game_ms,render_ms,rhi_ms,gpu_ms,calls,triangles,memory_mb,left\na,normal,10,1,2,1,9,5,6,100,0\na,x,8,1", "utf-8")
            self.assertEqual(len(costs.read(file)), 1)


if __name__ == "__main__":
    unittest.main()

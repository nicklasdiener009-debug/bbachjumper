"""Tests that need no Unreal: python3 -m unittest -q test_make, in this folder."""
import ast
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import numpy as np

import prepare
import stage
import turn

UNREAL = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(UNREAL))
import make  # noqa: E402


def small_model(file):
    """Two nodes with one triangle each; the second stands away from the origin."""
    corners = np.array([[0, 0, 0], [2, 0, 0], [0, 3, 5]], "<f4")
    up = np.array([[0, 0, 1]] * 3, "<f4")
    order = np.array([0, 1, 2], "<u2")
    head = {
        "asset": {"version": "2.0"},
        "nodes": [{"name": "still", "mesh": 0}, {"name": "goods_ore_0", "mesh": 0, "translation": [1, 2, 3]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2}]}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [2, 3, 5]},
            {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR"}],
        "bufferViews": [{"buffer": 0, "byteOffset": o, "byteLength": n} for o, n in ((0, 36), (36, 36), (72, 6))],
        "buffers": [{"byteLength": 80}],
    }
    turn.write(file, head, corners.tobytes() + up.tobytes() + order.tobytes() + b"\0\0")


class Guest(unittest.TestCase):
    """What keeps us from disturbing the owner of the computer that builds."""

    def test_only_the_editors_of_others_count(self):
        ours = f"  11 /UE/Engine/Binaries/Mac/UnrealEditor-Cmd {make.PROJECT} -unattended"
        theirs = "  12 /UE/Engine/Binaries/Mac/UnrealEditor.app/Contents/MacOS/UnrealEditor /work/Other.uproject"
        idle = "  13 /UE/Engine/Binaries/Mac/UnrealEditor.app/Contents/MacOS/UnrealEditor"
        self.assertEqual(make.other_editors("\n".join([ours, theirs, "  14 vim UnrealEditor.txt", idle])), [theirs, idle])

    def test_waits_for_memory_and_then_gives_up(self):
        with mock.patch.dict(os.environ, FF_HOME="/x"), mock.patch.object(make.time, "sleep"), \
                mock.patch.object(make, "free_memory", side_effect=[10, 20, 40]) as asked:
            make.room()
            self.assertEqual(asked.call_count, 3)
        with mock.patch.dict(os.environ, FF_HOME="/x"), mock.patch.object(make, "WAIT_MINUTES", -1), \
                mock.patch.object(make, "free_memory", return_value=10), self.assertRaises(SystemExit):
            make.room()

    def test_our_cache_server_has_its_own_port_and_folder(self):
        with mock.patch.dict(os.environ, FF_HOME="/x"):
            self.assertEqual(make.cache(), [f"-ZenDataPath={Path('/x').resolve() / 'Cache'}"])
            with mock.patch.object(make, "free_memory", return_value=90):
                make.room()

    def test_a_run_neither_reads_nor_changes_the_kept_settings(self):
        file = Path(make.settings().removeprefix("-GameUserSettingsINI="))
        default = UNREAL / "Config/DefaultGameUserSettings.ini"
        file.write_text("[ScalabilityGroups]\nsg.ShadowQuality=3\n", "utf-8")
        make.settings()
        self.assertEqual(file.read_text("utf-8"), default.read_text("utf-8"))
        # Only somebody who plays keeps what they set.
        text = (UNREAL / "make.py").read_text("utf-8")
        runs = re.findall(r"^    game\((.*)", text, re.M)
        self.assertEqual([r for r in runs if "settings()" not in r],
                         ['"-FFMenu", f"-FFWorlds={player / \'worlds\'}", f"-GameUserSettingsINI={kept}", *the_land(), "-ForceRes", wide=1600 * times, high=900 * times, person=True)'])

    def test_another_screen_and_another_sky(self):
        with mock.patch.object(sys, "argv", ["make.py", "costs", "--size=2560x1440", "--weather=hour=0,rain=1"]):
            self.assertEqual(make.screen(), ({"wide": 2560, "high": 1440}, ["-ForceRes"]))
            self.assertEqual(make.sky(), ["-FFWeather=hour=0,rain=1"])
        with mock.patch.object(sys, "argv", ["make.py", "costs", "--size=big"]), self.assertRaises(SystemExit):
            make.screen()

    def test_a_person_plays_with_their_own_settings_and_worlds(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(make, "HERE", Path(folder)), \
                mock.patch.object(make, "game") as game, mock.patch.object(sys, "argv", ["make.py", "play"]):
            (Path(folder) / "Config").mkdir()
            (Path(folder) / "Config/DefaultGameUserSettings.ini").write_text("usual")
            make.play()
            kept = Path(folder) / "Saved/Player/GameUserSettings.ini"
            self.assertEqual(kept.read_text(), "usual")
            kept.write_text("mine")
            make.play()
            self.assertEqual(kept.read_text(), "mine")
            self.assertIn(f"-GameUserSettingsINI={kept}", game.call_args.args)
            self.assertIn("-FFMenu", game.call_args.args)
            self.assertNotIn("-unattended", game.call_args.args)
            with mock.patch.dict(os.environ, FF_HOME=folder):
                make.play()
            self.assertIn(f"-FFWorlds={Path(folder).resolve() / 'player/worlds'}", game.call_args.args)

    def test_a_person_gets_the_app_because_only_that_hears_the_keys(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(make, "engine", lambda: Path(folder)), \
                mock.patch.object(make, "SYSTEM", "Mac"):
            for name in ("UnrealEditor-Cmd", "UnrealEditor.app/Contents/MacOS/UnrealEditor"):
                (Path(folder) / "Binaries/Mac" / name).parent.mkdir(parents=True, exist_ok=True)
                (Path(folder) / "Binaries/Mac" / name).touch()
            self.assertEqual(make.editor(person=True).name, "UnrealEditor")
            self.assertEqual(make.editor().name, "UnrealEditor-Cmd")

    def test_nothing_is_stopped_by_name(self):
        for folder in (UNREAL, UNREAL.parent / "tools/unreal"):
            for file in folder.rglob("*.py"):
                if file.name != "test_make.py":
                    self.assertNotRegex(file.read_text("utf-8"), r"pkill|killall|taskkill.*/IM", str(file))


class Make(unittest.TestCase):
    def test_places_and_turns(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "place"
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", f"-I{UNREAL / 'Source/FFLink/Public'}",
                            str(UNREAL / "Tests/place.cpp"), "-o", str(program)], check=True)
            subprocess.run([str(program)], check=True)

    def test_lights_stay_at_their_fires(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "fires"
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", f"-I{UNREAL / 'Source/FFFactory/Public'}",
                            str(UNREAL / "Tests/fires.cpp"), "-o", str(program)], check=True)
            subprocess.run([str(program)], check=True)

    def test_blows_and_the_aim(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "feel"
            parts = [f"-I{UNREAL / 'Source' / part}" for part in ("FFPlayer/Public", "FFPeople/Private")]
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Wshadow", "-Werror", *parts, str(UNREAL / "Tests/feel.cpp"),
                            "-o", str(program)], check=True)
            subprocess.run([str(program)], check=True)

    def test_a_turned_model_faces_north(self):
        with tempfile.TemporaryDirectory() as folder:
            source, target = Path(folder) / "a.glb", Path(folder) / "out/b.glb"
            small_model(source)
            places = turn.turn(source, target)
            self.assertEqual(places, {"still": [0.0, 0.0, 0.0], "goods_ore_0": [1, 2, 3]})
            head, body = turn.read(target)
            self.assertFalse(any("translation" in node for node in head["nodes"]))
            got = np.frombuffer(bytes(body), "<f4", 18).reshape(-1, 3)
            # What Unreal's import makes of it: (x, z, y). East must be Y, up Z, south -X.
            np.testing.assert_allclose(got[:3][:, [0, 2, 1]], [[0, 0, 0], [0, 2, 0], [-5, 0, 3]])
            np.testing.assert_allclose(got[3:][:, [0, 2, 1]], [[-1, 0, 0]] * 3)
            self.assertEqual(head["accessors"][0]["min"], [-5, 0, 0])

    def test_a_stage_holds_what_is_seen_at_its_place(self):
        with tempfile.TemporaryDirectory() as folder:
            job, target = Path(folder) / "job", Path(folder) / "stage"
            job.mkdir()
            small_model(job / "thing.glb")
            head, body = turn.read(job / "thing.glb")
            head["nodes"] = [
                {"name": "thing_lod0", "children": [1, 2], "translation": [0, 1, 0]}, {"name": "body", "mesh": 0},
                {"name": "fire_1", "translation": [0, 0, 2]}, {"name": "body_lod1", "mesh": 0, "translation": [50, 0, 0]}]
            turn.write(job / "thing.glb", head, body)
            (job / "job.json").write_text(json.dumps({"place": [{"model": "thing.glb", "at": [10, 0, 0], "turn": 90}], "light": {"sun": {"lux": 3}},
                                                          "marks": {"fire": {"candela": 14}}}))
            stage.prepare(job, target, UNREAL / "Data/light.json")
            plan = json.loads((target / "stage.json").read_text())
            self.assertEqual([t["name"] for t in plan["things"]], ["thing", "ground"])
            # South of the model, a quarter clockwise, is west.
            np.testing.assert_allclose(plan["effects"][0]["at"], [8, 1, 0], atol=1e-9)
            self.assertEqual({k: plan["effects"][0][k] for k in ("candela", "reach", "colour")}, {"candela": 14, "reach": 9, "colour": [1, 0.44, 0.14]})
            self.assertEqual(len(plan["views"]), 5)
            head, body = turn.read(target / "thing.glb")
            np.testing.assert_allclose(stage.table(head, body, 0)[:, [0, 2, 1]], [[0, 0, 1], [0, 2, 1], [-5, 0, 4]])
            light = json.loads((target / "light.json").read_text())
            ours = json.loads((UNREAL / "Data/light.json").read_text("utf-8"))
            self.assertEqual(light, {**ours, "sun": {**ours["sun"], "lux": 3}})
            (job / "job.json").write_text(json.dumps({"marks": {"fire": {"watt": 5}}}))
            with self.assertRaises(ValueError):
                stage.prepare(job, target, UNREAL / "Data/light.json")

    def test_the_plan_of_the_yard(self):
        plan = {"moves": {"mill": {"axis": "x", "turns": -0.4}}, "belts": [1], "lights": [2], "fx": [3]}
        made = prepare.yard_plan({"mill": [1, 2, 3], "goods_ore_0": [0, 0, 0]}, plan)
        self.assertEqual(made["parts"][0], {"name": "mill", "place": [1, 2, 3], "axis": "x", "turns": -0.4})
        self.assertEqual(made["parts"][1]["goods"], "ore")

    def test_the_parts_fit_together(self):
        """Every module is listed and starts, and areas don't know each other."""
        listed = [m["Name"] for m in json.loads((UNREAL / "FactoryFighter.uproject").read_text("utf-8"))["Modules"]]
        folders = [f.parent.name for f in (UNREAL / "Source").glob("*/*.Build.cs")]
        self.assertEqual(sorted(listed), sorted(folders))
        allowed = {"FactoryFighter": set(listed), "FFTests": set(listed), "FFWorldEditor": {"FFWorld", "FFLink"}}
        for name in folders:
            code = "\n".join(f.read_text("utf-8") for f in (UNREAL / "Source" / name / "Private").glob("*.cpp"))
            self.assertRegex(code, rf"IMPLEMENT_(PRIMARY_GAME_)?MODULE\([^)]*\b{name}\b")
            build = (UNREAL / "Source" / name / f"{name}.Build.cs").read_text("utf-8")
            used = set(re.findall(r'"(FF[A-Z][a-z]\w*)"', build)) - {name}
            self.assertLessEqual(used, allowed.get(name, {"FFLink"}), name)
        parts = re.findall(r"^\+Parts=/Script/(\w+)\.(\w+)", (UNREAL / "Config/DefaultGame.ini").read_text("utf-8"), re.M)
        self.assertTrue(parts)
        for module, actor in parts:
            code = "\n".join(f.read_text("utf-8") for f in (UNREAL / "Source" / module).rglob("*.h"))
            self.assertRegex(code, rf"class \w+_API A{actor} ")

    def test_the_walk(self):
        walk = json.loads((UNREAL / "Data/walk.json").read_text("utf-8"))
        times = [p["at"] for p in walk["way"]]
        self.assertEqual(times, sorted(set(times)))
        self.assertEqual(times[-1], walk["seconds"])
        self.assertLess(max(walk["pictures"]), walk["seconds"])

    def test_the_import_shows_a_window_only_when_it_must(self):
        """Never on somebody's computer; elsewhere at the last try. A failed script is not tried twice."""
        good, no, yes = "good look 3 s", False, True
        for home, said, windows in (({}, [good], [no]), ({}, [None, None, good], [no, no, yes]), ({}, ["failed look"], [no]),
                                    ({"FF_HOME": "/x"}, [None, good], [no, no]), ({"FF_HOME": "/x"}, [None, None], [no, no])):
            with tempfile.TemporaryDirectory() as folder:
                here, seen, answers = Path(folder), [], iter(said)
                (here / "Saved").mkdir()

                def start(command, **_):
                    seen.append("-RenderOffScreen" not in command)
                    if text := next(answers):
                        (here / "Saved/assets.txt").write_text(text, "utf-8")

                without = {k: v for k, v in os.environ.items() if k != "FF_HOME"}
                with mock.patch.multiple(make, HERE=here, editor=lambda: "editor"), mock.patch.object(make.subprocess, "run", start), \
                        mock.patch("builtins.print"), mock.patch.dict(os.environ, {**without, **home}, clear=True):
                    if said[-1] == good:
                        make.assets()
                    else:
                        with self.assertRaises(SystemExit):
                            make.assets()
                self.assertEqual(seen, windows)

    def test_every_header_of_ours_exists(self):
        """Only the PC compiles this C++, hours later; a wrong name of a header is seen here already."""
        source = UNREAL / "Source"
        headers = {f.name for f in source.rglob("*.h")}
        for file in [*source.rglob("*.h"), *source.rglob("*.cpp")]:
            for name in re.findall(r'^\s*#include "(?:.*/)?(FF\w+\.h)"', file.read_text("utf-8"), re.M):
                self.assertIn(name, headers, f"{file.name} includes it")

    def test_no_script_calls_a_function_whose_name_it_uses_itself(self):
        """Python then takes its own, still empty name, and only the import on the PC would tell."""
        for file in sorted((UNREAL / "Make").glob("*.py")):
            tree = ast.parse(file.read_text("utf-8"))
            ours = {f.name for f in tree.body if isinstance(f, ast.FunctionDef)}
            for f in (f for f in tree.body if isinstance(f, ast.FunctionDef)):
                own = {n.id for n in ast.walk(f) if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)}
                called = {n.func.id for n in ast.walk(f) if isinstance(n, ast.Call) and isinstance(n.func, ast.Name)}
                self.assertFalse(ours & own & called, f"{file.name}, {f.name}()")


if __name__ == "__main__":
    unittest.main()

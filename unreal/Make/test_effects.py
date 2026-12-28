"""Tests of the effects that need no Unreal: python3 -m unittest -q test_effects, in this folder.

The shader code compiles as HLSL, the way Unreal puts it into a function; preview.py compiles the same as GLSL.
It needs `glslangValidator`; without it that part is left out.
"""
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE / "effects_parts"), str(HERE / "factory_parts")]
import bake  # noqa: E402
import codes  # noqa: E402
import looks  # noqa: E402
import pieces  # noqa: E402

TOOL = shutil.which("glslangValidator")


class Numbers(unittest.TestCase):
    def test_nothing_jumps_when_the_clock_starts_anew(self):
        for name, p in looks.PUFFS.items():
            lives = looks.lives(p["seconds"])
            self.assertEqual(lives, int(lives), name)
            self.assertAlmostEqual(looks.PERIOD / lives, p["seconds"], delta=0.05)
        rust = (HERE.parents[1] / "crates/drawing/src/clock.rs").read_text("utf-8")
        self.assertEqual(float(re.search(r"PERIOD: f64 = ([\d.]+)", rust)[1]), looks.PERIOD)
        cpp = (HERE.parent / "Source/FFEffects/Private/FFEffects.cpp").read_text("utf-8")
        for text in [cpp, *(codes.code(name) for name in codes.NODES)]:
            for period in re.findall(r"Period = ([\d.]+);", text):
                self.assertEqual(float(period), looks.PERIOD)

    def test_the_game_and_the_script_use_the_same_names(self):
        script = (HERE / "effects.py").read_text("utf-8")
        cpp = (HERE.parent / "Source/FFEffects/Private/FFEffects.cpp").read_text("utf-8")
        block = script[script.index("NUMBERS = {"):script.index("meshes = ")]
        known = set(re.findall(r'"(\w+)": ', block))
        told = set(re.findall(r'Tell\(TEXT\("(\w+)"\)', cpp))
        # The clock of the machines comes from FFFactory.
        self.assertEqual(known - {"Time"}, told)
        factory = (HERE.parent / "Source/FFFactory/Private/FFFactoryActor.cpp").read_text("utf-8")
        hung = set(re.findall(r'\{FF_DRAW_\w+, TEXT\("(\w+)"\)\}', factory))
        self.assertEqual(hung, {*looks.PUFFS, *looks.FLAMES, *looks.SPARKS})
        for name in hung:
            self.assertIn(f"{name}_", bake.MARKS)


    def test_the_game_scales_clouds_as_they_are_drawn(self):
        cpp = (HERE.parent / "Source/FFEffects/Private/FFEffects.cpp").read_text("utf-8")
        told = {name: float(mouth) for name, mouth in re.findall(r'\{TEXT\("(cloud_\w+)"\), \d, ([\d.]+)f\}', cpp)}
        self.assertEqual(told, {name: p["mouth"] for name, p in {**looks.CLOUDS, **looks.BLAZES}.items()})


class Pieces(unittest.TestCase):
    def test_far_levels_are_lighter_and_inside_the_same_reach(self):
        for name, levels in pieces.every().items():
            counts = [len(level["index"]) // 3 for level in levels]
            self.assertEqual(counts, sorted(set(counts), reverse=True), name)
            size = [max(abs(c) for at in level["at"] for c in at) for level in levels]
            self.assertEqual(len(set(size)), 1)
            if name not in looks.AIR:
                # Thousands of machines may be in sight, most of them far away.
                self.assertTrue(counts[0] <= 44 and counts[-1] <= 12, (name, counts))

    def test_files_hold_what_the_material_reads(self):
        with tempfile.TemporaryDirectory() as folder:
            pieces.make(folder)
            glb = bake.Glb(Path(folder) / "smoke_level1.glb")
            attributes = glb.json["meshes"][0]["primitives"][0]["attributes"]
            self.assertEqual(glb.read(attributes["TEXCOORD_0"])[:4], [(-1, -1), (1, -1), (1, 1), (-1, 1)])
            own = sorted({uv[0] for uv in glb.read(attributes["TEXCOORD_1"])})
            self.assertEqual(len(own), looks.PUFFS["smoke"]["count"] // 2)
            self.assertTrue((Path(folder) / "black.png").read_bytes().startswith(b"\x89PNG"))
            self.assertEqual(sum(f.stat().st_size for f in Path(folder).iterdir()) < 3_000_000, True)


class Script(unittest.TestCase):
    """effects.py runs from start to end against a stand-in that says yes to everything. This finds slips in our own
    code, such as a pin that is missing; whether Unreal agrees only shows in Unreal."""

    def test_it_runs_through(self):
        engine = mock.MagicMock()
        subsystem = engine.get_editor_subsystem.return_value
        subsystem.set_lod_from_static_mesh.side_effect = lambda mesh, level, *_: level
        subsystem.get_num_uv_channels.return_value = 2
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(sys.modules, unreal=engine):
            for name in ("common", "graph", "effects"):
                sys.modules.pop(name, None)
            import effects
            pieces.make(Path(folder) / "effects")
            made = {}
            with mock.patch.object(effects, "MODELS", folder), \
                    mock.patch.object(effects.common, "picture"), \
                    mock.patch.object(effects, "make_mesh", side_effect=lambda name, look: made.setdefault(name, look)) as mesh:
                effects.make()
                self.assertEqual(set(made), {*looks.PUFFS, *looks.FLAMES, *looks.CLOUDS, *looks.BLAZES, *looks.SPARKS, *looks.AIR, *looks.WATER})
            self.assertTrue(mesh.called)
            with mock.patch.object(effects, "MODELS", folder), \
                    mock.patch.object(effects.common, "models", side_effect=lambda *_: {"a": mock.MagicMock()}) as read:
                effects.make_mesh("smoke", None)
                self.assertEqual(read.call_count, pieces.LEVELS)
                with self.assertRaises(RuntimeError):
                    effects.make_mesh("snow", None)
        for name in ("common", "graph", "effects"):
            sys.modules.pop(name, None)


@unittest.skipUnless(TOOL, "glslangValidator is not installed")
class Compiles(unittest.TestCase):
    def test_every_node(self):
        with tempfile.TemporaryDirectory() as folder:
            for name, node in codes.NODES.items():
                outs = "".join(f"  {kind} {pin} = 0;\n" for pin, kind in node["out"].items())
                call = ", ".join([f"({kind})X.x" for kind in node["in"].values()] + list(node["out"]))
                total = " + ".join(["Made.x", *node["out"]])
                file = Path(folder) / f"{name}.frag"
                file.write_text(f"{codes.function(name)}float4 main(float4 X : TEXCOORD0) : SV_Target\n{{\n{outs}"
                                f"  float3 Made = fx_{name}({call});\n  return {total};\n}}\n", "utf-8")
                done = subprocess.run([TOOL, "-D", "-V", "-e", "main", "-o", str(file) + ".spv", str(file)],
                                      capture_output=True, text=True)
                self.assertEqual(done.returncode, 0, f"{name}:\n{done.stdout}")


if __name__ == "__main__":
    unittest.main()

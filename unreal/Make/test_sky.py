"""Tests of sky.py that need no Unreal: python3 -m unittest -q test_sky, in this folder."""
import json
import re
import shutil
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

import grade
import sky

TOOL = shutil.which("glslangValidator")
LOOK = Path(__file__).parents[1] / "Source/FFLook"


class Sky(unittest.TestCase):
    def test_the_light_file_and_the_material_name_the_same_numbers(self):
        light = json.loads((Path(__file__).parents[1] / "Data/light.json").read_text("utf-8"))
        for name in ("Cover", "High", "Wind"):
            self.assertIn(name, sky.NUMBERS)
            self.assertIn(name.lower(), light["sky"])
        code = (LOOK / "Private/FFSky.cpp").read_text("utf-8")
        for name in (*sky.NUMBERS, *sky.COLOURS):
            self.assertIn(f'TEXT("{name}")', code)

    def test_every_hour_says_everything(self):
        light = json.loads((Path(__file__).parents[1] / "Data/light.json").read_text("utf-8"))
        code = (LOOK / "Private/FFSky.cpp").read_text("utf-8")
        code = code[code.index("bool Mood("):code.index("FLinearColor Linear(")]
        colours, numbers = set(re.findall(r'Three\(From, TEXT\("(\w+)"', code)), set(re.findall(r'NumberField\(TEXT\("(\w+)"', code))
        self.assertEqual((len(colours), len(numbers)), (6, 6))
        for mood in (*light["hours"], light["overcast"]):
            self.assertEqual(mood.keys() - {"hour"}, colours | numbers)
            for name in colours:
                self.assertEqual(len(mood[name]), 3)
        hours = [mood["hour"] for mood in light["hours"]]
        self.assertEqual(hours, sorted(set(hours)))
        self.assertTrue(0 <= hours[0] and hours[-1] < 24)

    def test_the_palette(self):
        # Greys stay grey enough, lighter stays lighter, fire and the pale green of the Unwound stay strong, grass is green but never loud.
        greys = [grade.palette(k / 20, k / 20, k / 20) for k in range(21)]
        for low, high in zip(greys, greys[1:]):
            self.assertLess(sum(low), sum(high))
        for grey in greys[4:]:
            self.assertLess(max(grey) - min(grey), .05)

        def strong(*c):
            return max(grade.palette(*c)) - min(grade.palette(*c))
        self.assertGreater(strong(.95, .45, .12), .75)
        self.assertGreater(strong(.35, .80, .72), .36)
        self.assertTrue(.38 < strong(.65, .70, .20) < .46)
        with tempfile.TemporaryDirectory() as folder:
            grade.write(Path(folder) / "palette.png")
            head = (Path(folder) / "palette.png").read_bytes()[16:24]
        self.assertEqual(struct.unpack(">II", head), (256, 16))

    @unittest.skipUnless(shutil.which("c++"), "needs a C++ compiler")
    def test_the_day_goes_round(self):
        self.runs("mood")

    @unittest.skipUnless(shutil.which("c++"), "needs a C++ compiler")
    def test_the_skin_over_a_workshop(self):
        self.runs("skin")

    def runs(self, name):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / name
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Werror", f"-I{LOOK / 'Public'}", str(LOOK.parents[1] / f"Tests/{name}.cpp"),
                            "-o", str(program)], check=True)
            self.assertEqual(subprocess.run([str(program)], stdout=subprocess.DEVNULL).returncode, 0)

    @unittest.skipUnless(TOOL, "needs glslangValidator")
    def test_the_code_compiles(self):
        kinds = {"View": "float3", "Air": "float3", "ToSun": "float3", "Disk": "float3", "Around": "float3", "Time": "float",
                 **{name: "float" for name in sky.NUMBERS}, **{name: "float3" for name in sky.COLOURS}}
        ins = ", ".join(f"{kind} {name}" for name, kind in kinds.items())
        call = ", ".join(f"({kind})X.x" for kind in kinds.values())
        code = ("#define Texture2DSample(T, S, UV) T.Sample(S, UV)\n#define Texture2DSampleBias(T, S, UV, B) T.SampleBias(S, UV, B)\n#define Texture2DSampleLevel(T, S, UV, L) T.SampleLevel(S, UV, L)\nTexture2D Tex : register(t0);\nSamplerState TexSampler : register(s1);\n"
                f"float3 Node({ins})\n{{\n{sky.CODE}\n}}\nfloat4 main(float4 X : TEXCOORD0) : SV_Target\n{{\n  return float4(Node({call}), 1.0);\n}}\n")
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / "sky.frag"
            file.write_text(code, "utf-8")
            done = subprocess.run([TOOL, "-D", "-V", "-e", "main", "-o", str(Path(folder) / "out"), str(file)], capture_output=True, text=True)
            self.assertEqual(done.returncode, 0, done.stdout)


if __name__ == "__main__":
    unittest.main()

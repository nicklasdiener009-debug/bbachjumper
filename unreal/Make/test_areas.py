"""Which areas an import may leave as they are."""
import shutil
import tempfile
import unittest
from pathlib import Path

import areas

REAL = Path(__file__).resolve().parents[2]


def build(tmp_path):
    for folder in ("unreal/Make", "assets/style"):
        shutil.copytree(REAL / folder, tmp_path / folder, ignore=shutil.ignore_patterns("__pycache__", "tex"))
    for name, text in {"unreal/Data/Made/brook/brook.json": "{}", "unreal/Data/Made/models/people/a.glb": "one",
                       "unreal/Source/FFWorld/Public/FFLandLooks.h": "class FFWORLD_API UFFLandLooks : public UDataAsset\n{\n",
                       "unreal/Data/Made/abbey/abbey.ffmodels": '{"meshes": ["wall"]}',
                       "unreal/Data/Made/abbey/meshes/wall.glb": "wall"}.items():
        write(tmp_path / name, text)


def write(file, text):
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, "utf-8")


def made(place, engine="5.9", only=tuple(areas.AREAS)):
    """One import: the areas that were made again."""
    again = []
    one = areas.Areas(place, engine)
    for area in only:
        asset = place / "unreal/Content/Made" / areas.AREAS[area][0] / "M_One.uasset"
        if not one.make(area, lambda: write(asset, "asset")):
            again.append(area)
    return again


class Kept(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.place = Path(folder.name)
        build(self.place)

    def test_an_area_is_made_again_only_when_something_it_reads_changed(self):
        place = self.place
        self.assertEqual(made(place), list(areas.AREAS))
        self.assertEqual(made(place), [])
        write(place / "unreal/Data/Made/models/people/a.glb", "two")
        self.assertEqual(made(place), ["people"])
        write(place / "unreal/Data/Made/models/people/b.glb", "new")
        self.assertEqual(made(place), ["people"])
        (place / "unreal/Data/Made/models/people/b.glb").unlink()
        self.assertEqual(made(place), ["people"])
        write(place / "unreal/Data/Made/abbey/meshes/wall.glb", "thicker")
        self.assertEqual(made(place), ["abbey"])
        self.assertEqual(made(place, engine="5.10"), list(areas.AREAS))


    def test_scripts_and_our_cpp_count(self):
        place = self.place
        made(place)
        script = place / "unreal/Make/breeze.py"  # brook imports it, and abbey imports brook
        write(script, script.read_text("utf-8") + "# changed\n")
        self.assertEqual(made(place), ["brook", "abbey"])
        write(place / "unreal/Source/FFWorld/Public/FFLandLooks.h", "class FFWORLD_API UFFLandLooks : public UDataAsset\n{\nint More;\n")
        self.assertEqual(made(place), ["brook", "abbey"])


    def test_who_uses_an_area_follows_it_also_in_a_later_run(self):
        place = self.place
        made(place)
        write(place / "assets/style/looks.json", "{}")
        self.assertEqual(made(place, only=("style",)), ["style"])
        self.assertEqual(made(place), ["fighters"])
        write(place / "unreal/Data/Made/brook/brook.json", '{"new": 1}')
        self.assertEqual(made(place), ["brook", "abbey"])


    def test_effects_follow_their_parts(self):
        place = self.place
        made(place)
        for name in ("flame.hlsl", "looks.py"):  # read as text, and imported
            part = place / "unreal/Make/effects_parts" / name
            write(part, part.read_text("utf-8") + "\n")
            self.assertEqual(made(place), ["effects"])

    def test_missing_or_half_made_assets_are_made_again(self):
        place = self.place
        made(place)
        (place / "unreal/Content/Made/World/M_One.uasset").unlink()
        self.assertEqual(made(place), ["world"])

        write(place / "unreal/Data/Made/models/people/a.glb", "two")

        def breaks():
            raise RuntimeError("the editor stopped")

        with self.assertRaises(RuntimeError):
            areas.Areas(place, "5.9").make("people", breaks)
        write(place / "unreal/Data/Made/models/people/a.glb", "one")  # back as before, but what lies there is half new
        self.assertEqual(made(place), ["people"])

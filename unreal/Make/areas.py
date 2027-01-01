"""Which areas of assets.py can stay as they are: those whose scripts, files and engine are the same as at the last
import, and whose assets are all still there. Needs no Unreal.

A mark holds the contents of everything the area reads. A file that is read and not named here would leave old assets
behind, so a new one goes into `inputs`. Areas that are not named here are made every time."""
import ast
import json
import re
import uuid
from pathlib import Path

from factory_parts import kept

# area: (its folder in Content/Made, the areas whose assets it uses)
AREAS = {"style": ("Style", ()), "world": ("World", ()), "brook": ("Brook", ()), "abbey": ("Abbey", ("brook",)),
         "fighters": ("Fighters", ("style",)), "people": ("People", ()), "effects": ("Effects", ())}


def under(*folders):
    return [f for folder in folders for f in sorted(folder.rglob("*")) if f.is_file() and "__pycache__" not in f.parts]


def scripts(root, area):
    """The script of an area and every script of ours that it imports, directly or not."""
    places = [root / "unreal/Make", root / "unreal/Make/effects_parts", root / "assets/style"]
    found, todo = set(), [root / f"unreal/Make/{area}.py"]
    while todo:
        script = todo.pop()
        if script in found:
            continue
        found.add(script)
        for node in ast.walk(ast.parse(script.read_text("utf-8"))):
            if isinstance(node, ast.Import):
                names = [a.name for a in node.names]
            elif isinstance(node, ast.ImportFrom):
                base = node.module or ""
                if node.level:  # from . import x
                    base = f"{script.parent.name}.{base}".strip(".")
                names = [base, *(f"{base}.{a.name}" for a in node.names)]
            else:
                continue
            for name in names:
                for place in places:
                    for file in (place / f"{name.replace('.', '/')}.py", place / name.replace(".", "/") / "__init__.py"):
                        if file.is_file():
                            todo.append(file)
    return sorted(found)


def classes(root, texts):
    """The C++ of our classes that these scripts call or fill: a change there can change what they make."""
    names = sorted({name for text in texts for name in re.findall(r"\bunreal\.(FF\w+)", text)})
    if not names:
        return []
    declares = re.compile(r"\b(?:class|struct)\b[^;{()]*\b[UAF](?:%s)\b\s*(?:final\s*)?[:{\r\n]" % "|".join(names))
    found = set()
    for header in (root / "unreal/Source").rglob("*.h"):
        if declares.search(header.read_text("utf-8", "replace")):
            found |= {header, *(root / "unreal/Source").rglob(header.stem + ".cpp")}
    return sorted(found)


def abbey_files(made):
    listed = made / "abbey/abbey.ffmodels"
    if not listed.is_file():
        return []
    return [listed, *(made / f"abbey/meshes/{name}.glb" for name in json.loads(listed.read_text("utf-8"))["meshes"]),
            made / "brook/brook.json"]


def inputs(root, area):
    """Every file the area reads."""
    made = root / "unreal/Data/Made"
    code = scripts(root, area)
    data = {
        "style": lambda: under(root / "assets/style"),
        "world": lambda: [*under(made / "world", root / "unreal/Shaders/World"), root / "world/unreal/regions.json"],
        "brook": lambda: under(made / "brook"),
        "abbey": lambda: abbey_files(made),
        "fighters": lambda: under(made / "models/fighters"),
        "people": lambda: under(made / "models/people"),
        "effects": lambda: [*under(made / "models/effects", root / "assets/effects"),
                            *sorted((root / "unreal/Make/effects_parts").glob("*.hlsl"))],
    }[area]()
    settings = [root / "unreal/FactoryFighter.uproject", root / "unreal/Config/DefaultEngine.ini"]
    return [*code, *classes(root, [f.read_text("utf-8") for f in code]), *data, *(f for f in settings if f.is_file())]


class Areas:
    def __init__(self, root, engine):
        self.root, self.engine = Path(root), engine
        self.kept = kept.Kept(self.root / "unreal/Data/Made/areas-kept.json")

    def mark(self, area):
        files = inputs(self.root, area)
        names = [f.relative_to(self.root).as_posix() for f in files]
        # The stamp of an area changes each time it is made again, and so then does everything that uses it.
        used = [self.kept.marks.get(other, {}).get("stamp") for other in AREAS[area][1]]
        return kept.mark(self.engine, names, used, *(f if f.is_file() else None for f in files))

    def assets(self, area):
        folder = self.root / "unreal/Content/Made" / AREAS[area][0]
        return [f.relative_to(folder).as_posix() for f in under(folder) if f.suffix in (".uasset", ".umap")]

    def make(self, area, make):
        """Calls `make` unless the area is still good. Says whether it was kept."""
        if area not in AREAS:
            make()
            return False
        mark, old = self.mark(area), self.kept.marks.get(area)
        if old and old["mark"] == mark and set(old["assets"]) <= set(self.assets(area)):
            return True
        self.kept.forget(area)  # half made, it must not count
        make()
        assets = self.assets(area)
        if assets:  # without its files an area makes nothing, and looks again next time
            self.kept.done(area, {"mark": mark, "stamp": uuid.uuid4().hex, "assets": assets})
        return False

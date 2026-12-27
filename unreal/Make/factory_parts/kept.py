"""Remembers from which files every asset was made, so that the next import only makes what has changed."""
import ast
import hashlib
import json
from pathlib import Path


def mark(*things):
    """One short text for files (as Path) and values together. Another one as soon as anything in them differs."""
    whole = hashlib.sha256()
    for thing in things:
        data = thing.read_bytes() if isinstance(thing, Path) else json.dumps(thing, sort_keys=True).encode()
        whole.update(len(data).to_bytes(8, "little") + data)
    return whole.hexdigest()[:24]


def code(file, *names):
    """The text of these functions of a script."""
    text = Path(file).read_text("utf-8")
    found = {part.name: ast.get_source_segment(text, part) for part in ast.parse(text).body if isinstance(part, ast.FunctionDef)}
    return [found[name] for name in names]


class Kept:
    def __init__(self, file):
        self.file = Path(file)
        try:
            self.marks = json.loads(self.file.read_text("utf-8"))
        except (OSError, ValueError):
            self.marks = {}

    def has(self, asset, mark):
        return self.marks.get(asset) == mark

    def done(self, asset, mark):
        """Only after the asset is on the disk: an import that breaks off goes on here next time."""
        self.marks[asset] = mark
        self.write()

    def forget(self, *assets):
        """Before one of them is changed. Without names: all."""
        self.marks = {k: v for k, v in self.marks.items() if assets and k not in assets}
        self.write()

    def write(self):
        self.file.parent.mkdir(parents=True, exist_ok=True)
        new = self.file.with_suffix(".new")
        new.write_text(json.dumps(self.marks, indent=0, sort_keys=True), "utf-8")
        new.replace(self.file)

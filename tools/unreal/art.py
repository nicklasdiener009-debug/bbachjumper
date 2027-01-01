#!/usr/bin/env python3
"""Brings a folder up to the branch `art`. Its manifest has one line for each pack: name, sum, the pieces of its zip.
A pack named SET is a whole folder SET; packs named SET+NN share the folder SET, so that a changed model is fetched
without the rest of its set. ART/have/PACK holds the sum of what is there and, for a shared folder, its files.

    art.py ART-FOLDER URL-OF-THE-BRANCH      without git, as the Mac does; only Python's own library
"""
import hashlib
import re
import shutil
import sys
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path


def sum_of(file):
    """Piece by piece, and without hashlib.file_digest: the Python of a Mac can be too old for it."""
    whole = hashlib.sha256()
    with open(file, "rb") as inside:
        while piece := inside.read(1 << 20):
            whole.update(piece)
    return whole.hexdigest()


def update(art, manifest, get, say=print):
    """`get(piece, file)` writes a piece of a zip into the open file. A set with a damaged pack stays as it is."""
    have = art / "have"
    have.mkdir(parents=True, exist_ok=True)
    sets = {}
    for line in manifest.splitlines():
        name, sha, *parts = line.split()
        # brook-N are changes to lay over each other, which only one script of the Mac reads.
        if not name.startswith("brook-") and re.fullmatch(r"[\w-]+(\+\d+)?", name):
            sets.setdefault(name.split("+")[0], {})[name] = sha, parts
    for folder, packs in sets.items():
        marks = {f.name: f.read_text("utf-8").splitlines() for f in have.iterdir() if f.name.split("+")[0] == folder}
        there = (art / folder).is_dir()
        changed = [name for name, (sha, _) in packs.items() if not there or marks.get(name, [""])[0] != sha]
        gone = [name for name in marks if name not in packs]
        if not changed and not gone:
            continue
        say(f"art: gets {folder}" + (f", {len(changed)} of {len(packs)} packs" if len(packs) > 1 else ""))
        with tempfile.TemporaryDirectory(dir=art) as fetched:
            zips = {name: Path(fetched) / name for name in changed}
            damaged = False
            for name, pack in zips.items():
                sha, parts = packs[name]
                with open(pack, "wb") as file:
                    for part in parts:
                        file.flush()
                        get(part, file)
                damaged = sum_of(pack) != sha
                if damaged:
                    say(f"art: {name} is damaged, the old {folder} stays")
                    break
            if damaged:
                continue
            # A whole folder, or one that changes to or from a shared one: nothing of the old one stays.
            if not there or folder in packs or folder in marks:
                shutil.rmtree(art / folder, ignore_errors=True)
                for name in marks:
                    (have / name).unlink()
            # Every old file goes before any new one comes: a file may have moved to another pack.
            for name in [*changed, *gone]:
                if (have / name).exists():
                    for old in (have / name).read_text("utf-8").splitlines()[1:]:
                        (art / folder / old).unlink(missing_ok=True)
                    (have / name).unlink()
            (art / folder).mkdir(exist_ok=True)
            for name, pack in zips.items():
                with zipfile.ZipFile(pack) as inside:
                    inside.extractall(art / folder)
                    files = inside.namelist() if "+" in name else []
                (have / name).write_text("\n".join([packs[name][0], *files]) + "\n", "utf-8")


def download(url, file):
    """Three times, for a line that drops."""
    start = file.tell()
    for left in (2, 1, 0):
        try:
            with urllib.request.urlopen(url, timeout=60) as answer:
                shutil.copyfileobj(answer, file)
            return
        except OSError:
            if not left:
                raise
            file.seek(start)
            file.truncate()
            time.sleep(2)


def main(art, url):
    def get(piece, file):
        download(f"{url.rstrip('/')}/{piece}", file)

    with urllib.request.urlopen(f"{url.rstrip('/')}/manifest", timeout=60) as answer:
        update(art, answer.read().decode(), get)


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])

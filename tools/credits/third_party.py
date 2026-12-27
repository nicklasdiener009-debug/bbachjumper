#!/usr/bin/env python3
"""Writes crates/menus/text/third_party.txt, the end of the credits: the code of others that is built
into what players get, with its copyright lines and licence texts, and the free assets by name.

    python3 tools/credits/third_party.py           write it (after Cargo.lock or an asset list changed)
    python3 tools/credits/third_party.py --check   fail if what is checked in is not what would be written

The code is what `cargo metadata` says the shipped programs link on Windows, Linux and macOS:
normal dependencies of the crates in SHIPPED, without build tools and macros. Where a crate offers
a choice of licences, one is taken (the first of PREFERRED), so that each text is printed once."""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
OUT = ROOT / "crates/menus/text/third_party.txt"
SHIPPED = ("ff-client-lib", "ff-server", "ff-lobby")
PLATFORMS = ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin")
PREFERRED = ("MIT", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "Unicode-3.0", "MPL-2.0")
# Surfaces and plants from elsewhere: none of them asks to be named, we name them all the same.
SCANS = ("assets/source/models/fine/surfaces.json", "assets/source/models/fine/more_surfaces.json", "world/unreal/scans.json")
# Libraries in C that come inside a package, under notices of their own: those are printed whole.
WHOLE = {"ring": ("LICENSE", "LICENSE-other-bits"), "zstd-sys": ("zstd/LICENSE",)}
# Its notice is shown under "Voices" already (crates/voice/NOTICE.txt).
ELSEWHERE = {"unsafe-libopus": "Opus, its notice stands above under Voices"}
# Licences in assets/assets.json whose notice the credits page shows by itself (settings.rs).
SHOWN = {"crates/sound/data/instruments/NOTICE.txt"}
# Licences that ask for nothing. What is in the public domain we name all the same.
PUBLIC = "public domain (US government work)"
FREE = ("own", "CC0-1.0", PUBLIC)


def chosen(expression):
    """The licences that hold for us: of each part joined by AND, one of its choices."""
    taken = []
    for part in re.split(r"\s+AND\s+", expression.replace("/", " OR ")):
        offered = [w.strip("() ") for w in part.split(" OR ")]
        ours = next((p for p in PREFERRED if p in offered), None)
        if ours is None:
            sys.exit(f"no licence of '{expression}' is known to this script: add its text to tools/credits/licences")
        taken.append(ours)
    return taken


def shipped():
    """The packages of others, by name and version."""
    found = {}
    for platform in PLATFORMS:
        meta = json.loads(subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", platform],
            cwd=ROOT, check=True, capture_output=True).stdout)
        packages = {p["id"]: p for p in meta["packages"]}
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        todo = [i for i, p in packages.items() if p["name"] in SHIPPED and not p["source"]]
        seen = set()
        while todo:
            one = todo.pop()
            if one in seen:
                continue
            seen.add(one)
            for dep in nodes[one]["deps"]:
                macro = any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"])
                if not macro and any(k["kind"] is None for k in dep["dep_kinds"]):
                    todo.append(dep["pkg"])
        for one in seen:
            package = packages[one]
            if package["source"]:
                found[(package["name"], package["version"])] = package
    return [found[key] for key in sorted(found)]


def files(package, prefixes):
    folder = Path(package["manifest_path"]).parent
    return sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(prefixes))


def holders(package):
    """The copyright lines of its licence files; without any, the authors it names."""
    lines = []
    for path in files(package, ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "UNLICENSE", "NOTICE")):
        for line in path.read_text("utf-8", "replace").splitlines():
            # Addresses of people stay out of this repository.
            line = " ".join(re.sub(r"\s*<[^>]*@[^>]*>", "", line).strip(" \t/*#").split())
            # "Copyright [yyyy] [name]" is the blank form at the end of the Apache licence.
            if re.match(r"(?i)copyright\b.*(\d{4}|\(c\)|©)", line) and "[yyyy]" not in line and line not in lines:
                lines.append(line)
    if not lines:
        names = [re.sub(r"\s*<[^>]*>", "", a) for a in package["authors"]]
        lines = [f"Copyright (c) {', '.join(names) or 'the ' + package['name'] + ' developers'}"]
    return lines


def scans():
    names = {}
    for path in SCANS:
        for name, entry in json.loads((ROOT / path).read_text("utf-8")).items():
            for source in entry.get("sources", [{"name": name, "page": entry.get("source", ""), "licence": entry.get("licence")}]):
                if source["licence"] != "CC0-1.0":
                    sys.exit(f"{path}: {source['name']} is not CC0, so the credits have to name whom it is from")
                where = "ambientCG" if "ambientcg" in source["page"] else "Poly Haven"
                names.setdefault(where, set()).add(source["name"])
    return [f"{where}: {', '.join(sorted(found))}." for where, found in sorted(names.items())]


def written():
    assets = json.loads((ROOT / "assets/assets.json").read_text("utf-8"))["files"]
    for entry in assets:
        if entry["licence"] not in FREE and entry.get("notice") not in SHOWN:
            sys.exit(f"assets.json: {entry['path']} asks for a notice that the credits don't show: add it to settings.rs")
    recorded = sorted({entry["author"] for entry in assets if entry["licence"] == PUBLIC})
    out = ["Surfaces and plants", "Free for anybody to use (CC0), with thanks.", *scans(), "",
           "Recordings", "In the public domain, with thanks.", *(f"{author}." for author in recorded), "",
           "Code of others",
           "Built into the game, the server and the lobby. Each with the licence it is used under.", ""]
    used = {"MIT"}  # the standard library
    out.append("The Rust standard library (MIT): Copyright (c) The Rust Project Contributors")
    for package in shipped():
        licences = chosen(package["license"] or "")
        used.update(licences)
        head = f"{package['name']} {package['version']} ({' and '.join(licences)}): "
        out.append(head + (ELSEWHERE.get(package["name"]) or "; ".join(holders(package))))
        for name in WHOLE.get(package["name"], ()):
            whole = (Path(package["manifest_path"]).parent / name).read_text("utf-8", "replace")
            out.extend("  " + line.strip() for line in whole.replace("*", "").splitlines())
        if "MPL-2.0" in licences:
            out.append(f"  Its source code: https://crates.io/crates/{package['name']}/{package['version']}")
        for path in files(package, ("NOTICE",)):
            out.extend("  " + line for line in path.read_text("utf-8", "replace").splitlines())
    for licence in sorted(used):
        out.extend(["", f"Licence: {licence}", "", (HERE / "licences" / f"{licence}.txt").read_text("utf-8").strip()])
    text = "\n".join(line.rstrip() for line in out) + "\n"
    text = re.sub(r" ?<?[\w.+-]+@[\w-]+\.\w[\w.-]*>?", "", text)
    # The lettering has the signs of European languages only (crates/menus/art/make_fonts.py).
    for sign, plain in (("“", '"'), ("”", '"'), ("‘", "'"), ("’", "'"), ("\t", " "), ("\f", "")):
        text = text.replace(sign, plain)
    odd = {c for c in text if ord(c) >= 0x180 and c not in "–—"}
    if odd:
        sys.exit(f"signs that the lettering lacks: {odd}")
    return text


def main(words):
    text = written()
    if "--check" in words:
        if not OUT.is_file() or OUT.read_text("utf-8") != text:
            sys.exit(f"{OUT.relative_to(ROOT)} is out of date: run python3 tools/credits/third_party.py")
    else:
        OUT.write_text(text, "utf-8", newline="\n")
        print(f"{OUT.relative_to(ROOT)}: {len(text.encode())} bytes")


if __name__ == "__main__":
    main(sys.argv[1:])

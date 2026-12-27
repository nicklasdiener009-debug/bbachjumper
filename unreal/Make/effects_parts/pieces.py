"""The meshes of the effects: loose squares that a material puts in their place. Needs only Python, no engine.

    coordinate 0: the corner, -1 to 1
    coordinate 1: which piece it is, 0 to 1, and one more number: how much wider (puffs, sparks) or which kind

Where the corners are here only tells the engine how far the effect reaches.
"""
import struct
import sys
import zlib
from pathlib import Path

import looks

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "factory_parts"))
import bake  # noqa: E402

LEVELS = 3


def squares(pieces, reach):
    """`pieces`: (own, more) of each. `reach`: metres to all sides, down and up."""
    side, down, up = reach
    m = {"at": [], "normal": [], "tangent": [], "colour": [], "index": [], "uv": [[], []]}
    for piece in pieces:
        first = len(m["at"])
        for x, y in ((-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)):
            m["at"].append((side * x, up if y > 0 else -down, side * x * y))
            m["uv"][0].append((x, y))
            m["uv"][1].append(piece)
        m["index"] += [first + i for i in (0, 1, 2, 0, 2, 3)]
    corners = len(m["at"])
    m["normal"], m["tangent"] = [(0.0, 1.0, 0.0)] * corners, [(1.0, 0.0, 0.0, 1.0)] * corners
    m["colour"] = [(1.0,) * 4] * corners
    return m


def every():
    """{name: [level, ...]}, the finest first."""
    out = {}
    for name, p in looks.PUFFS.items():
        # A strong wind carries it far to the side.
        reach = (p["large"] / 100 * 1.5 + looks.STRONG_WIND * p["seconds"] * 0.55, p["large"] / 100, (p["rise"] * 1.2 + p["large"]) / 100)
        out[name] = [squares(looks.copies(p["count"], level), reach) for level in range(LEVELS)]
    for name, p in looks.FLAMES.items():
        reach = (0.8 + looks.STRONG_WIND * 0.5, 0.2, p["high"] * 1.5 / 100)
        flames = [(n / p["flames"], 0.0) for n in range(p["flames"])]
        embers = [((n + 0.5) / p["embers"], 1.0) for n in range(p["embers"])]
        out[name] = [squares(flames + embers, reach), squares(flames, reach), squares(flames[:2], reach)]
    for name, p in looks.CLOUDS.items():
        reach = (p["mouth"] * 1.3 + p["large"]) / 100 + looks.STRONG_WIND * 0.5
        high = (p["rise"] * 1.4 + p["large"] * 1.5) / 100
        out[name] = [squares(looks.copies(p["count"], level), (reach, p["large"] / 100, high)) for level in range(LEVELS)]
    for name, p in looks.BLAZES.items():
        reach = (p["mouth"] + p["wide"]) / 100 + looks.STRONG_WIND * 0.5
        flames = [(n / p["flames"], 0.0) for n in range(p["flames"])]
        embers = [((n + 0.5) / p["embers"], 1.0) for n in range(p["embers"])]
        out[name] = [squares(flames + embers, (reach, 0.2, p["high"] * 2.5 / 100)),
                     squares(flames, (reach, 0.2, p["high"] * 2.5 / 100)),
                     squares(flames[::3], (reach, 0.2, p["high"] * 2.5 / 100))]
    for name, p in looks.SPARKS.items():
        out[name] = [squares(looks.copies(p["count"], level), (2.0, 2.0, 1.5)) for level in range(LEVELS)]
    for name, (some, others) in {"rain": ("streaks", "rings"), "leaves": ("leaves", "specks")}.items():
        p = looks.AIR[name]
        pieces = [(n / p[some], 0.0) for n in range(p[some])] + [((n + 0.3) / p[others], 1.0) for n in range(p[others])]
        out[name] = [squares(pieces, (p["box"] / 200,) * 3)]
    for name, p in looks.WATER.items():
        out[name] = [squares([(0.0, 0.0)], (p["reach"], 0.1, 0.1))]
    return out


def black(path):
    """A picture of 4 by 4 noughts: the land under rain that nobody has told how high the roofs are."""
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    lines = (b"\0" + b"\0\0\0\xff" * 4) * 4
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 4, 4, 8, 6, 0, 0, 0))
                           + chunk(b"IDAT", zlib.compress(lines)) + chunk(b"IEND", b""))


def make(target):
    target = Path(target)
    target.mkdir(parents=True, exist_ok=True)
    for name, levels in every().items():
        for number, level in enumerate(levels):
            bake.write(target / f"{name}_level{number}.glb", f"{name}_level{number}", {name: level})
    black(target / "black.png")

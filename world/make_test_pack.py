#!/usr/bin/env python3
"""Writes crates/terrain/tests/golden.ffmap: a tiny map that the tests of ff-terrain read.

    python3 world/make_test_pack.py

Only whole numbers go in, so it comes out the same on every computer. Run it again only
together with a new version of the format.
"""
import pathlib

import numpy as np
import pack

SIDE = 2
N = SIDE * pack.TILE


def main():
    x = np.arange(N) * 200 - N * 100
    x, z = np.meshgrid(x, x)                           # centimetres
    far = np.maximum(abs(x), abs(z))
    heights = x // 40 + z // 100
    heights = np.where(far <= 2400, -300, heights)
    ground = np.where(far <= 2400, pack.GROUNDS.index("bed"), 0)
    water = np.where(far[::4, ::4] <= 2400, 50, pack.DRY)
    land = np.where(x[::8, ::8] < 0, 1, 0)
    rng = np.random.default_rng(1)
    things = np.stack([rng.integers(0, high, 400) for high in (len(pack.PROPS), 25600, 25600, 256, 1)], 1)
    things[:, 4] = 75 + things[:, 3] % 60
    more = np.random.default_rng(2)
    bushes = np.stack([more.integers(low, high, 60) for low, high in ((len(pack.PROPS), len(pack.PROPS) + len(pack.BUSHES)), (0, 25600), (0, 25600), (0, 256), (75, 135))], 1)
    things = np.concatenate([things, bushes])
    head = {
        "regions": ["iron_hills"], "resources": ["iron_ore_vein"], "site_kinds": ["home", "near"],
        "sites": [("first", 0, 1, -80_000, 0, 40), ("second", 1, 0, 80_000, 0, 30)],
        "starts": [0], "deposits": [(0, 100, 0, -80_500, 30_300), (0, 50, 1, 80_000, 30_000)],
        "places": [("ruin", 90_000, 90_000)], "roads": [[(-80_000, 0), (80_000, 0)]],
    }
    target = pathlib.Path(__file__).resolve().parents[1] / "crates/terrain/tests/golden.ffmap"
    target.write_bytes(pack.write(head, heights, ground, land, water, things))


if __name__ == "__main__":
    main()

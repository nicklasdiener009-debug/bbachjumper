"""Clean surfaces out of scans: the detail stays, the noise goes.

A scan has everything that lay on the real thing: specks, pinholes, stains, a grey fuzz over all. On a screen that
flickers and looks dirty. What tells what a thing is made of, such as joints, grain, boards and scales, has strong
edges, and that stays sharp here, while what is weak or tiny goes. Every surface of the game goes through the same
sums, so that they all look like the work of one hand. This is done once, before Unreal, and costs the game nothing.

    python3 calm.py FROM TO    shows a picture before and after

Needs numpy, scipy and Pillow.
"""
import sys
from pathlib import Path

import numpy as np

try:
    from scipy.ndimage import gaussian_filter, uniform_filter
except ImportError:      # As where only the rest of prepare.py is tested; cleaning a picture then fails.
    gaussian_filter = uniform_filter = None

# In parts of the picture's width: how wide what counts as a speck is, and the brush. Then how much of the noise goes.
SPECK, BRUSH, MUCH = 1 / 512, 1 / 340, .8
# Woven, laid and grained things live by their fine pattern: they lose less of it.
LESS = {"rope": .15, "linen": .2, "straw": .45, "thatch": .45, "steel": .5,
        # Ground and cloth are seen from a step away: with more of it blades, crumbs and weave run into blotches.
        "forrest_ground_01": .10, "brown_mud_dry": .10, "forest_leaves_02": .25, "burned_ground_01": .15, "forrest_ground_03": .15, "hessian_380": .1, "raw_plank_wall": .3, "rough_wood": .3}
# Boards, with the grain upright in the picture: a narrow, long brush.
GRAIN = ("oak", "oak_dark", "oak_green", "oak_grey", "shingle_laid")
# These have nothing to take away, or are sheets of many small pictures, where neighbours would run into each other.
LEAVE = ("coals", "melt", "glass", "kit", "goods")
SEEN = np.array([.30, .59, .11], "f4")


def left(name):
    """Whether the pictures of the surface `name` stay as they are. Far models have sheets of their own."""
    return name.startswith(LEAVE) or name.endswith("_far") or "_far_" in name


def painted(guide, picture, size):
    """`picture` as if laid down with a brush of `size` (high, wide): each place takes the mean of the calmest of the four squares
    that touch it, by `guide`. So weak noise becomes one tone, and edges get crisp instead of soft. Pictures repeat, so
    what leaves on the right comes in on the left."""
    high, wide = (one // 2 for one in size)
    corners = [(y, x) for y in (-high, high) for x in (-wide, wide)]

    def mean(x):
        return uniform_filter(x, size, mode="wrap")
    middle = mean(guide)
    # Weighed instead of chosen, or the smallest difference would make the picture jump.
    weight = 1 / (np.maximum(mean(guide * guide) - middle * middle, 0) + 2e-5) ** 3
    total = sum(np.roll(weight, at, (0, 1)) for at in corners)
    out = np.empty_like(picture)
    for k in range(picture.shape[2]):
        one = mean(picture[..., k]) * weight
        out[..., k] = sum(np.roll(one, at, (0, 1)) for at in corners) / total
    return out


def softened(relief, size, edge):
    """The slopes of `relief` smoothed with a brush of `size`, but where they are steeper than `edge`, such as joints, as they were."""
    def mean(x):
        return uniform_filter(x, size, mode="wrap")
    steep = np.abs(relief[..., 0] - .5) + np.abs(relief[..., 1] - .5)
    stay = np.clip(gaussian_filter(steep, 1.0, mode="wrap") / edge - .5, 0, 1)[..., None]
    out = np.stack([mean(relief[..., k]) for k in range(3)], 2)
    return out + (relief - out) * stay


def without_specks(light, size):
    """`light` where small spots, dark or bright, are as their surroundings. Long thin things such as grain stay."""
    around = gaussian_filter(light, size * 2.5, mode="wrap")
    spot = gaussian_filter(light, size * .5, mode="wrap") - around
    # A spot is alone: along a line or at an edge there is as much of it further on.
    alone = np.abs(spot) - gaussian_filter(np.abs(spot), size * 4, mode="wrap") * 1.6
    return light + (around - light) * np.clip(alone / .05, 0, 1)


def calm(name, colour, normal=None, orm=None):
    """The three pictures of one surface as arrays of whole numbers, made calm."""
    much = LESS.get(name, 1.0) * MUCH
    wide = colour.shape[1]
    speck, size = max(SPECK * wide, 1.0), max(int(BRUSH * wide) | 1, 3)
    brush = (size * 4 + 1, max(size // 2 | 1, 3)) if name in GRAIN else (size, size)
    c = colour[..., :3].astype("f4") / 255
    light = c @ SEEN
    clean = without_specks(light, speck)
    c = np.clip(c * ((clean + .02) / (light + .02))[..., None], 0, 1)
    out = [whole(c + (painted(clean, c, brush) - c) * much, colour)]
    for picture, relief in ((normal, True), (orm, False)):
        if picture is None or picture.shape[:2] != colour.shape[:2]:
            out.append(picture)
            continue
        p = picture[..., :3].astype("f4") / 255
        # Grain is steep everywhere, so there the long brush alone tells it from the fuzz.
        p += ((softened(p, *(((size * 2, 3), 9.0) if name in GRAIN else (size, .10))) if relief else painted(clean, p, brush)) - p) * much
        if relief:
            n = p * 2 - 1
            p = n / np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-4) * .5 + .5
        out.append(whole(p, picture))
    return out


def whole(made, like):
    """Back to whole numbers, with the fourth part of the picture as it was."""
    out = like.copy()
    out[..., :3] = np.clip(made * 255 + .5, 0, 255).astype("u1")
    return out


def surface(name, source, target):
    """Reads NAME_colour.png, _normal and _orm in `source` and writes them calm into `target`."""
    from PIL import Image  # The sums above need no Pillow, and neither do their tests.
    files = [Path(source) / f"{name}_{end}.png" for end in ("colour", "normal", "orm")]
    pictures = []
    for file in files:
        pictures.append(np.asarray(Image.open(file).convert("RGB")) if file.exists() else None)
    for file, made in zip(files, calm(name, *pictures)):
        if made is not None:
            Image.fromarray(made).save(Path(target) / file.name, compress_level=1)


if __name__ == "__main__":
    from PIL import Image
    file = Path(sys.argv[1])
    before = np.asarray(Image.open(file).convert("RGB"))
    after = calm(file.stem.rsplit("_", 1)[0], before)[0]
    Image.fromarray(np.hstack([before, after])).save(sys.argv[2])

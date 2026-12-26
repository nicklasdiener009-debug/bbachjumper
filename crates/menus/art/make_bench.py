#!/usr/bin/env python3
"""The bench that hand work lies on where the engine draws none: the picture that the mock's
`bench.py` rendered from the game's own shaping bench and surfaces, with the thing on the table
painted out, a little brighter and warmer, in 256 colours.

    python3 crates/menus/art/make_bench.py <bench-chain.png>      needs pillow and numpy"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

W, H = 1280, 720
picture = np.asarray(Image.open(sys.argv[1]).convert("RGB").resize((W, H), Image.LANCZOS), np.float32)
# Where the thing and its shadow lie.
left, right, top, bottom = 355, 950, 250, 580
# Clean wood beside it, with the same boards at the same heights.
clean_left, clean_right = (80, left), (right, 1200)
soft = np.asarray(Image.fromarray(picture.astype(np.uint8)).filter(ImageFilter.GaussianBlur(6)), np.float32)
out = picture.copy()
rng = np.random.default_rng(3)
# The light on each row: a smooth curve through the clean wood on both sides, lifted in the
# middle as the window lights it.
xs = np.r_[np.arange(*clean_left), np.arange(*clean_right)]
for y in range(top, bottom):
    row = picture[y]
    light = np.stack([np.polyval(np.polyfit(xs, row[xs, c], 2), np.arange(W)) for c in range(3)], 1)
    # The grain: strips of clean wood side by side, without their own light.
    detail = np.ones((W, 3))
    x = left
    while x < right:
        wide = int(rng.integers(60, 140))
        side = clean_left if rng.random() < 0.5 else clean_right
        start = int(rng.integers(side[0] + 20, side[1] - wide - 20))
        part = row[start : start + wide] / np.maximum(
            np.linspace(row[start - 6 : start + 6].mean(0), row[start + wide - 6 : start + wide + 6].mean(0), wide), 1
        )
        n = min(wide, right - x)
        detail[x : x + n] = part[:n]
        x += n
    filled = light * detail
    # Into the old wood without a seam.
    mix = np.clip(np.minimum((np.arange(W) - left) / 30, (right - np.arange(W)) / 30), 0, 1)[:, None]
    out[y] = row * (1 - mix) + filled * mix
image = Image.fromarray(np.clip(out, 0, 255).astype(np.uint8))
# Brighter and warmer, as the mock shows it.
image = ImageEnhance.Color(ImageEnhance.Brightness(image).enhance(1.12)).enhance(1.05)
tint = np.asarray(image, np.float32) * np.array([1.02, 1.0, 0.95])
image = Image.fromarray(np.clip(tint, 0, 255).astype(np.uint8))
image.quantize(256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG).save(
    Path(__file__).parent / "bench.png", optimize=True
)

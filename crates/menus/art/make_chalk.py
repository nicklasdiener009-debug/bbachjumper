#!/usr/bin/env python3
"""The stroke of red chalk: 512 x 16 pixels with a solid heart and powder at the edge, both ends
cut hard. It is stretched along the line it marks, 16 pixels across standing for 8 points.

    python3 crates/menus/art/make_chalk.py      needs pillow"""
import random
from pathlib import Path

from PIL import Image, ImageDraw

WIDE, HIGH = 512, 16
# Drawn four times as large, then made smaller, so that the grains are soft.
S = 4
random.seed(7)
image = Image.new("RGBA", (WIDE * S, HIGH * S), (0, 0, 0, 0))


def grain(x, y, size, colour, alpha):
    dot = Image.new("RGBA", (size, size), (*colour, alpha))
    image.alpha_composite(dot, (max(0, min(int(x), WIDE * S - size)), max(0, min(int(y), HIGH * S - size))))


# The heart: 5 of the 16 pixels either side of the middle are dense.
ImageDraw.Draw(image).rectangle([0, 4 * S, WIDE * S - 1, 12 * S - 1], fill=(0xC4, 0x47, 0x2B, 245))
for _ in range(9000):
    x = random.random() * WIDE * S
    y = HIGH * S / 2 + (random.random() + random.random() + random.random() - 1.5) / 1.5 * 8 * S
    size = random.randint(2, 6)
    if random.random() < 0.3:
        grain(x, y, size, (236, 132, 100), random.randint(70, 170))
    else:
        colour = (178 + random.randrange(40), 58 + random.randrange(22), 34 + random.randrange(18))
        grain(x, y, size, colour, random.randint(130, 255))
image.resize((WIDE, HIGH), Image.LANCZOS).save(Path(__file__).parent / "chalk.png", optimize=True)

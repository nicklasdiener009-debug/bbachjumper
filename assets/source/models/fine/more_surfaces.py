"""python more_surfaces.py FROM TO [NAME...]: the surfaces of the later stages, made from the shared scans in FROM and one marble scan.

    marble, gold, lead, enamel_blue, enamel_white, paper           plain scans, as the shared ones
    linen_oiled                                                    the linen of windows, with a _glow picture for the light behind it
    glass, glass_clear, glass_red, glass_blue, glass_gold, glass_green          panes. In a picture here light goes through them, see late.py;
                                                                   a game that draws them solid takes their _glow picture too

FROM also holds marble_01_diff_2k.jpg, _nor_gl_2k.jpg and _rough_2k.jpg from polyhaven.com/a/marble_01 (CC0).
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from melt import noise

HERE = Path(__file__).parent
# colour in linear light, contrast kept, own hue kept, roughness (mean, contrast), metal, strength of the bumps
PLAIN = {
    "marble": ("marble_01", (.56, .53, .47), .9, .7, (.24, 1.0), 0, .7),
    "gold": ("brass", (.86, .54, .17), .7, .4, (.27, 1.0), 1, .7),
    "lead": ("steel", (.150, .156, .168), .6, .4, (.52, .8), 1, .8),
    "enamel_blue": ("brass", (.010, .030, .125), .45, 0, (.17, .5), 0, .35),
    "enamel_white": ("brass", (.63, .59, .49), .25, 0, (.20, .5), 0, .35),
    "paper": ("lime", (.60, .52, .385), .35, .5, (.86, .4), 0, .35),
    "linen_oiled": ("linen", (.66, .49, .25), .9, .5, (.52, .8), 0, .8),
}
# Cloth that light comes through: how much of it.
LIT = {"linen_oiled": .30}
PANES = {"glass": (.16, .22, .19), "glass_clear": (.16, .22, .19), "glass_red": (.50, .018, .012), "glass_blue": (.018, .065, .46), "glass_gold": (.80, .36, .04), "glass_green": (.03, .24, .07)}


def linear(a):
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)


def screen(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= .0031308, a * 12.92, 1.055 * np.maximum(a, 1e-9) ** (1 / 2.4) - .055)


def read(file):
    return np.asarray(Image.open(file).convert("RGB"), "f4") / 255


def write(folder, name, end, a):
    Image.fromarray(np.uint8(np.clip(a, 0, 1) * 255 + .5)).save(folder / f"{name}_{end}.png", compress_level=3)


def plain(scans, folder, name):
    source, tone, contrast, hue, (rough, spread), metal, bump = PLAIN[name]
    if source == "marble_01":
        colour, normal, r = (read(scans / f"marble_01_{end}_2k.jpg") for end in ("diff", "nor_gl", "rough"))
        shade, r = np.ones(r.shape[:2], "f4"), r[..., 0]
    else:
        colour, normal, orm = (read(scans / f"{source}_{end}.png") for end in ("colour", "normal", "orm"))
        shade, r = orm[..., 0], orm[..., 1]
    c = linear(colour)
    light = c.mean(2, keepdims=True)
    mean = light.mean()
    own = c / np.maximum(light, 1e-4) / (c.mean((0, 1)) / mean)
    strength = np.maximum(light / mean, 1e-3) ** contrast
    seen = np.array(tone) * strength / strength.mean() * (1 + (np.clip(own, .3, 3) - 1) * hue)
    write(folder, name, "colour", screen(seen))
    if name in LIT:         # the threads stay darker than what is between them
        write(folder, name, "glow", screen(seen * LIT[name]))
    n = normal * 2 - 1
    n[..., :2] *= bump
    write(folder, name, "normal", n / np.linalg.norm(n, axis=2, keepdims=True) * .5 + .5)
    write(folder, name, "orm", np.dstack([shade, np.clip(rough + (r - r.mean()) * spread, .06, 1), np.full_like(r, metal)]))


def pane(folder, name, size=1024):
    """Blown and rolled glass: a slow wave in the surface, faint streaks, a few seeds of air, dust towards nowhere in particular."""
    rng = np.random.default_rng(41)

    def cloud(cells):
        a = Image.fromarray(np.uint8(np.clip(noise(rng, cells) * .5 + .5, 0, 1) * 255)).resize((size, size), Image.Resampling.BICUBIC)
        return np.asarray(a, "f4") / 255
    wave = cloud(5) * .7 + cloud(13) * .3
    dx, dy = (np.roll(wave, -1, a) - np.roll(wave, 1, a) for a in (1, 0))
    n = np.dstack([-dx * 9, dy * 9, np.ones_like(dx)])
    tone = np.array(PANES[name]) * (.72 + .56 * cloud(4))[..., None] * (.9 + .2 * cloud(37))[..., None]
    write(folder, name, "colour", screen(tone))
    write(folder, name, "normal", n / np.linalg.norm(n, axis=2, keepdims=True) * .5 + .5)
    write(folder, name, "orm", np.dstack([np.ones((size, size)), .06 + .14 * cloud(9), np.zeros((size, size))]))
    write(folder, name, "glow", screen(tone * (.18 if name in ("glass", "glass_clear") else .8)))


def main(scans, folder, only):
    folder.mkdir(parents=True, exist_ok=True)
    for name in PLAIN:
        if not only or name in only:
            plain(scans, folder, name)
    for name in PANES:
        if not only or name in only:
            pane(folder, name)
    file = folder / "materials.json"
    known = json.loads(file.read_text("utf-8")) if file.exists() else {}
    known.update(json.loads((HERE / "more_surfaces.json").read_text("utf-8")))
    file.write_text(json.dumps(known, indent=1), "utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:])

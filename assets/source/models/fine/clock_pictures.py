"""The house of the great clock for the menus, with none to all five great deliveries made, always from the same place:
clock.0 to clock.5, each as a picture (OUT/large), a small one (OUT/models) and its lines (OUT/parts).

    python clock_pictures.py OUT [NUMBER ...]

FF_SURFACES as for menu_pictures.py. Put what comes out into crates/menus/art.
"""
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image

import menu_parts as parts
import menu_pictures as pictures
from great_clock.body import FACE_UP, PARTS, TOWER, side
from kit import X90, placed, plate, turned

STOPPED = 53 / 60       # of an hour; the clock runs again when all is done, and then it is noon


def hands(minute):
    """As in clock.py of the game, in one state."""
    hour = (11 + minute) / 12
    for k in range(4):
        with side(k):
            for shape, share, out in (
                ([(-.16, -.35), (.16, -.35), (.12, 1.3), (0, 1.65), (-.12, 1.3)], hour, .28),
                ([(-.1, -.45), (.1, -.45), (.07, 2.0), (0, 2.35), (-.07, 2.0)], minute, .34),
            ):
                with placed((0, -(TOWER + out), FACE_UP), X90 @ turned(0, 0, -math.tau * share)):
                    plate("iron_forged", shape, .04, edge=.008)


def build(done):
    """All of it; what is not there yet is hidden. Returns the frame that holds the finished house."""
    pictures.kit.clear(1)
    for number, make in enumerate([*PARTS.values(), lambda: hands(1.0 if done == 5 else STOPPED)]):
        before = set(bpy.data.objects)
        make()
        for thing in set(bpy.data.objects) - before:
            if thing.type == "MESH" and hasattr(thing.data, "shade_flat"):
                thing.data.shade_flat()
            # Two parts stand from the start, and the hands are always there.
            thing.hide_render = 1 + done < number < len(PARTS)
    bpy.context.view_layer.update()
    back = np.array((-pictures.WAY).to_track_quat("-Z", "Y").inverted().to_matrix())
    low, high = np.full(3, 1e9), np.full(3, -1e9)
    for thing in bpy.context.scene.objects:
        if thing.type == "MESH":
            points = np.array([thing.matrix_world @ Vector(corner) for corner in thing.bound_box]) @ back.T
            low, high = np.minimum(low, points.min(0)), np.maximum(high, points.max(0))
    return low, high


def main():
    out, *asked = sys.argv[1:]
    out = Path(out).resolve()
    large, small, lines = (out / name for name in ("large", "models", "parts"))
    for folder in (large, small, lines):
        folder.mkdir(parents=True, exist_ok=True)
    usual, pictures.SIZE = pictures.SIZE, pictures.LARGE
    for done in map(int, asked or range(6)):
        name = f"clock.{done}"
        frame = build(done)
        colour, normal = parts.render(lines / f"{name}.png", False, 0, pictures.WAY, frame)
        there = colour[..., 3] > .5
        edges = np.rint(parts.lines_of_a_building(there, normal, colour[..., 1]) * 7) * 36.4
        made = np.dstack([there, edges, np.zeros_like(edges)]).astype("u1")
        Image.fromarray(made).save(lines / f"{name}.webp", lossless=True, method=6, quality=100)
        build(done)
        pictures.dressed()
        pictures.polished()
        pictures.picture(large / f"{name}.png", 0, False, .5, frame=frame)
        pictures.SIZE = usual
        pictures.small(Image.open(large / f"{name}.webp"), small / f"{name}.png")
        pictures.SIZE = pictures.LARGE
        print("done", name, flush=True)


if __name__ == "__main__":
    main()

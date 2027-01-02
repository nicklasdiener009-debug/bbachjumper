"""Where the three balls of the tower stand, how their oil drips and how pitch slides to the belt."""
from mathutils import Vector as V

from parts.works import along, line

# x, y, z and radius; in the order of the recipes: lamp oil, heavy oil, pitch
BALLS = ((-3.5, 2.15, 16.9, .86), (3.10, 2.20, 12.5, .98), (2.95, -2.35, 8.2, 1.08))
WAYS = {"pitch": (along([(1, line((0, 1.85, 1.77), (0, 3.45, 1.22), 0, .6)), (.25, line((0, 3.45, 1.22), (0, 3.62, 1.10), 0, .1))]), 4)}


def drop(i):
    """A drop swells at the spout, falls and is gone in what stands in the ball."""
    x, y, z, r = BALLS[i]
    start, end = z + r * .58, z - r * .45

    def place(u):
        if u < .45:
            return V((x, y, start)), .05 + .95 * u / .45
        t = (u - .45) / .22
        return (V((x, y, start - (start - end) * t * t)), 1.0) if t < 1 else (V((x, y, start)), 0.0)
    return place

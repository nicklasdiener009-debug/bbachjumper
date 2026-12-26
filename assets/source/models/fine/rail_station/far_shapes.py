"""The usual levels of parts/auto_far.py, but the roofs keep their tiles near by: the thinning may move them much less
than the rest."""
from parts import auto_far

SIZE, GRID, OWN, INSIDE, POINTS = auto_far.SIZE, auto_far.GRID, {}, {}, {}
LEVELS = auto_far.levels()


class Marks(dict):
    def get(self, name, default=None):
        marked = ("port_", "way_", "slot_", "fire_", "smoke_", "steam_", "sparks_", "dust_", "light_", "gauge_")
        return name if name.startswith(marked) else default


MARKS = Marks()


def tiles(low, high):
    """Is it a group of roof tiles? Told by its box: the end gables, the aisles, the spine and the clock tower's hat."""
    x, y, z = (b - a for a, b in zip(low, high))
    if low[2] < 5.9:
        return False
    return (x > 3 and .9 < y < 2.5 and z > 3) or (y > 2 and .5 < x < 1.4 and .3 < z < 1.0) or (y > 20 and x > 1 and z > .8) \
        or (low[2] > 11.4 and low[1] > 13.5 and x > .8 and z > 1.5)


def near(area, node, low, high, size):
    """How far the surface of a part may move in level 0."""
    error = auto_far.near(area, node, low, high, size)
    if error and not node and tiles(low, high):
        return error * .08
    return error

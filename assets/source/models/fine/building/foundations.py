"""Foundations and the steps up to them. A foundation is 4 x 4 m and 1 m high, and its top is a floor that walls stand
on; it sinks into rising land, so every side is finished down to its foot. The steps are four of 0.25 m, climbing to the
north, and fill the boxes of content/data."""
import kit
from kit import turned

from building.floors import _arch, _arch_stones, _face, head, plank, plank_floor, rect, sheets, stone, stone_floor

pi = 3.141592653589793
SIDES = [(0, -1), (1, 0), (0, 1), (-1, 0)]       # where each face looks


def _spin(q):
    """Point and turn for face q: what is built on the south face (x along it, -y out) is carried round."""
    spin = turned(0, 0, q * pi / 2)
    return (lambda x, y, z: tuple(spin @ kit.V((x, y, z)))), spin


def timber_foundation():
    with kit.placed((0, 0, .8)):
        plank_floor(0)
    for q in range(4):
        out, spin = _spin(q)
        def beam(size, mid, grain=0, edge=.014):
            plank("oak_dark", size, out(*mid), grain=grain, edge=edge, turn=spin, coarse=False)
        sheets("oak_dark", [([out(-1.9, -1.9, 0), out(1.9, -1.9, 0), out(1.9, -1.9, .8), out(-1.9, -1.9, .8)], out(.4, -1.9, .42))])
        for i in range(16):                     # boarding behind the frame
            x = -1.875 + .25 * i
            plank("oak", (.243, .035, .56), out(x, -1.915, .45), grain=2, edge=.008, turn=spin)
        beam((3.56, .12, .15), (0, -1.93, .11))                                    # sill
        beam((3.56, .12, .14), (0, -1.93, .73))                                    # the beam that carries the deck
        plank("oak_dark", (.24, .24, .8), out(-1.88, -1.88, .4), grain=2, edge=.022, turn=spin, coarse=False)
        for x in (-.62, .62):
            beam((.14, .13, .5), (x, -1.93, .42), 2)
        for x in (-1.19, 0, 1.19):              # a pointed brace in every bay, as under the stairs
            _arch("oak_dark", 1.0 if x else 1.1, .14, .85, out(x, -1.945, 0), spin, .085, .07, 4)
        for x in (-1.88, -.62, .62):
            for z in (.11, .73):
                head("oak", out(x, -2.0 if x == -1.88 else -1.992, z), .026, .006, 8, spin @ kit.X90)
        for x in (-1.3, 0, 1.3):                # pads of stone under the sill
            plank("stone_cut", (.34, .18, .05), out(x, -1.905, .025), edge=.012, turn=spin)


def stone_foundation():
    with kit.placed((0, 0, .8)):
        stone_floor(1)
    for q in range(4):
        out, spin = _spin(q)
        sheets("stone_cut", [([out(-1.93, -1.93, 0), out(1.93, -1.93, 0), out(1.93, -1.93, .81), out(-1.93, -1.93, .81)], out(.4, -1.93, .12))])
        def block(a, b, low, high, deep, edge=.016):
            plank("stone_cut", (b - a - .008, deep, high - low - .008), out((a + b) / 2, -2 + deep / 2, (low + high) / 2),
                  edge=edge, turn=spin)
        # Each face runs from its own corner to the next one's, so no two stones lie in one another.
        for low, high, joints, deep in ((0, .19, (-2, -1.05, -.1, .9, 1.82), .18),
                                        (.19, .49, (-1.98, -1.25, -.5, .35, 1.1, 1.86), .12),
                                        (.49, .8, (-1.98, -1.6, -.85, -.05, .72, 1.5, 1.86), .12)):
            for a, b in zip(joints, joints[1:]):
                block(a, b, low, high, deep)
        turn = _face(SIDES[q] + (0,))
        for x in (-1.0, 1.0):                   # two small blind arches, the mark of our stonework
            _arch_stones(.5, .42, .085, 3, .82, out(x, -1.995, 0), turn, .19, 1)


def timber_foundation_stairs():
    for i in range(4):
        y, z = -2 + i, .25 * (i + 1)
        for k in range(4):                                                         # treads, four boards deep
            plank("oak", (3.74, .246, .06), (0, y + .125 + .25 * k, z - .03), edge=.011, coarse=False)
        sheets("oak_dark", [([(-1.87, y + .03, z - .25), (1.87, y + .03, z - .25), (1.87, y + .03, z - .055), (-1.87, y + .03, z - .055)],
                             (.4, y + .03, z - .1))])                             # riser
        plank("oak_dark", (3.74, .04, .07), (0, y + .045, z - .095), edge=.008, coarse=False)
        for s in (-1, 1):
            plank("oak_dark", (.13, .99, z - .004), (s * 1.935, y + .5, (z - .004) / 2), grain=1, edge=.016, coarse=False)
            plank("oak_dark", (.15, .17, z), (s * 1.925, y + .9, z / 2), grain=2, edge=.014)
            for k in range(4):
                head("oak_dark", (s * 1.72, y + .125 + .25 * k, z), .022, .004)
    plank("oak_dark", (3.74, .1, .9), (0, 1.94, .45), edge=.012, coarse=False)            # closed at the upper end


def stone_foundation_stairs():
    for i in range(4):
        y, z = -2 + i, .25 * (i + 1)
        joints = ((-2, -.72, .66, 2), (-2, -1.28, .04, 1.34, 2), (-2, -.62, .78, 2), (-2, -1.36, -.02, 1.26, 2))[i]
        for a, b in zip(joints, joints[1:]):                                       # treads with their noses
            plank("stone_cut", (b - a - .006, 1.0, .085), ((a + b) / 2, y + .5, z - .0425), edge=.016, coarse=False)
        front = y + .035
        sheets("stone_cut", [([(-1.98, front, z - .25), (1.98, front, z - .25), (1.98, front, z - .08), (-1.98, front, z - .08)],
                              (.4, front, z - .12))])
        for j in range(i + 1):                                                     # the ashlar under the step, seen at the sides
            for s in (-1, 1):
                low, high = .25 * j, min(.25 * (j + 1), z - .085)
                if high - low > .04:
                    split = y + (.56 if (i + j) % 2 else 1.0)
                    for a, b in ((y, split), (split, y + 1.0)):
                        if b - a > .05:
                            plank("stone_cut", (.11, b - a - .008, high - low - .008), (s * 1.93, (a + b) / 2, (low + high) / 2), edge=.013)
    for j in range(3):                                                             # the upper end
        for a, b in zip((-1.87, -.9 + .2 * (j % 2), .55 + .2 * (j % 2), 1.87), (-.9 + .2 * (j % 2), .55 + .2 * (j % 2), 1.87)):
            plank("stone_cut", (b - a - .008, .12, .2967 - .008), ((a + b) / 2, 1.93, .2967 * j + .148), edge=.013)


PIECES = {f.__name__: f for f in (timber_foundation, stone_foundation, timber_foundation_stairs, stone_foundation_stairs)}

"""Battlement: 4 m long, .4 m thick, 1.8 m high, joined to its neighbours at x -2 and 2. A chest-high breast wall of single
stones with a small pointed corbel arcade under its weathered sill, and three merlons with two gaps of .5 m between them.
Each merlon has a pointed arrow slit, a low pointed gable with a coping and a bronze gear in its field. The solid parts are
the boxes_cm of the content."""
import math

from parts.shared import *

SILL = 1.10                     # the breast wall ends here, the gaps begin
FACE = .155                     # faces of the stones
SHOULDER, TIP = 1.53, 1.80      # the coping at the merlon's edges and at its point
MERLONS = (-1.5, 0.0, 1.5)      # their middles, each 1 m wide


def breast():
    flat_wall("stone_cut", 4, .99, 2 * FACE, .2475, .5)
    for s in (-1, 1):                                   # the corbel arcade on both faces, half a corbel at each end
        z0, spring, top, wide, sharp = .755, .785, 1.0, .25, .8
        line = [(-2.0, z0)]
        for i in range(12):
            x = -2 + (i + .5) / 3
            line += [(x - wide / 2, z0)] + [(x + a, b) for a, b in pointed(wide, spring, 6, sharp)] + [(x + wide / 2, z0)]
        plate("lime", flat(line + [(2.0, z0), (2.0, top), (-2.0, top)]), .042, (0, s * (FACE + .018), 0), FRONT, edge=.005, rounds=1)
        for i in range(13):                             # what carries it
            x = max(-1.979, min(1.979, -2 + i / 3))
            wide_ = .042 if i in (0, 12) else .075
            plate("stone_cut", [(s * FACE, .755), (s * (FACE + .04), .755), (s * (FACE + .012), .69), (s * FACE, .665)][::s],
                  wide_, (x, 0, 0), SIDE, edge=.005, rounds=1)
    weathered = [(-.20, .992), (.20, .992), (.20, 1.050), (.155, SILL), (-.155, SILL), (-.20, 1.050)]
    for i in range(4):
        plate("lime", weathered, .997, (-1.5 + i, 0, 0), SIDE, edge=.008, rounds=1, grain=2)
    for x in (-1.0, 1.0):
        cramp(x, 0, SILL + .001)


def rise(x):
    """Height of the coping's outer line, x from the middle of the merlon."""
    u = max(0.0, 1 - abs(x) / .5)
    return SHOULDER + (TIP - SHOULDER) * math.sin(.9 * u) / math.sin(.9)


def stone(x0, x1, z0, z1):
    box("stone_cut", (x1 - x0 - .006, 2 * FACE + dice().uniform(-.003, .003), z1 - z0 - .006), ((x0 + x1) / 2, 0, (z0 + z1) / 2), edge=.008)


def merlon(x):
    z0, z1, z2 = SILL, 1.32, 1.54
    for s in (-1, 1):
        for a, b, c, d in ((.04, .5, z0, z1), (.14, .29, z1, z2), (.29, .5, z1, z2), (.04, .14, z1, 1.41)):
            stone(*sorted((x + s * a, x + s * b)), c, d)
    # the head of the slit: one stone with a small pointed arch cut into it
    head = [(-.137, 1.413), (-.04, 1.413)] + pointed(.08, 1.42, 5, 1.1) + [(.04, 1.413), (.137, 1.413), (.137, z2 - .003), (-.137, z2 - .003)]
    plate("lime", flat(head), 2 * FACE + .012, (x, 0, 0), FRONT, edge=.006, rounds=1)
    box("lime", (.14, .37, .03), (x, 0, SILL + .015), edge=.008)                              # sill of the slit
    steps = [-.5 + i / 24 for i in range(25)]
    under = [(q, max(z2, rise(q) - .055)) for q in steps]
    plate("stone_cut", flat([(-.485, z2 - .002), (.485, z2 - .002)] + [p for p in under[::-1] if abs(p[0]) < .485]), 2 * FACE - .004, (x, 0, 0), FRONT, edge=.006, rounds=1)
    for side in (-1, 1):                                # the coping, two stones that meet at the point
        half = [q for q in steps if q * side >= -1e-6]
        outline = [(q, rise(q) - .058) for q in half] + [(q, rise(q)) for q in half[::-1]]
        plate("lime", [(q * .998 + side * .001, z) for q, z in outline], .35, (x, 0, 0), FRONT, edge=.009, rounds=1)
    for s in (-1, 1):
        turn = FRONT @ turned(0, 0, pi / 12)
        gear("bronze", 12, .0095, .022, (x, s * (FACE + .006), 1.632), turn, spokes=0, bore=.018, hub=.028)
        rivet((x, s * (FACE + .03), 1.632), towards((0, s, 0)), .016)


def make():
    breast()
    for x in MERLONS:
        merlon(x)

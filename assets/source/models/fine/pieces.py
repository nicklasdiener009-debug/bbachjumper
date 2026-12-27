"""The game files of the small pieces: decorations, floors, walls with a way through, sorting gates, the clutch and the
belt post. One function a piece, named by its content id; the four levels and the limits are those of game.py.

    python pieces.py WORK TO [ID...]      all pieces without ids. FF_SURFACES as for make.py.

Metres, x east, y north, z up, from the middle of the floor. Decorations are squeezed into their size in content/data
if they reach over it.
"""
import importlib
import json
import math
import os
import random
import subprocess
import sys
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE))
pi = math.pi

# The way through a belt wall and a lift floor, see boxes_cm of stone_belt_wall and stone_belt_floor.
SLOT, SLOT_LOW, SLOT_HIGH, SHAFT = .6, .6, 2.2, .55


def _wall_belt_stone():
    from kit import box, flat_wall
    keep = lambda x, z: not (abs(x) < SLOT + .12 and SLOT_LOW - .06 < z < SLOT_HIGH + .2)
    flat_wall("stone_cut", 4, 4, .2, .25, .5, keep=keep)
    # the stones that were left out beside the way, cut to fit, and the frame of the way
    for s in (-1, 1):
        z = SLOT_LOW
        while z < SLOT_HIGH - .01:
            box("lime", (.16, .22, .316), (s * (SLOT + .08), 0, z + .16), edge=.012)
            z += .32
        box("stone_cut", (.5, .2, .1), (s * (SLOT + .25), 0, SLOT_LOW - .05), edge=.008)
    box("lime", (2 * SLOT + .5, .23, .12), (0, 0, SLOT_LOW - .06), edge=.012)
    box("lime", (2 * SLOT + .5, .23, .3), (0, 0, SLOT_HIGH + .15), edge=.012)
    for x in (-.93, .93):
        box("stone_cut", (.42, .2, SLOT_HIGH + .3 - SLOT_LOW), (x, 0, (SLOT_LOW + SLOT_HIGH + .3) / 2), edge=.008)


def _wall_belt_timber():
    from kit import beam, box
    from parts.shared import peg
    for x in (-1.92, -SLOT - .08, SLOT + .08, 1.92):
        beam("oak_dark", (x, 0, 0), (x, 0, 3.84), .16, .2, edge=.012)
    for z in (.08, SLOT_LOW - .07, SLOT_HIGH + .08, 3.92):
        beam("oak_dark", (-2, 0, z), (2, 0, z), .2 if z > 3 else .16, .2, edge=.012)
    d = random.Random(3)

    def boards(x0, x1, z0, z1):
        n = max(1, round((x1 - x0) / .2))
        for i in range(n):
            w = (x1 - x0) / n
            box("oak", (w - .006, .08 + d.uniform(-.004, .004), z1 - z0), (x0 + w * (i + .5), 0, (z0 + z1) / 2), edge=.006, grain=2)
    boards(-1.84, -SLOT - .16, .16, 3.84)
    boards(SLOT + .16, 1.84, .16, 3.84)
    boards(-SLOT, SLOT, .16, SLOT_LOW - .15)
    boards(-SLOT, SLOT, SLOT_HIGH + .16, 3.84)
    for x in (-1.92, -SLOT - .08, SLOT + .08, 1.92):
        for z in (.08, 3.92):
            peg((x, -.1, z), (0, -1, 0), .018, .01)


def _floor(stone):
    from kit import box
    d = random.Random(5)
    surface = "stone_cut" if stone else "oak"
    step = .5 if stone else .25
    x = -2.0
    while x < 2.0 - 1e-6:
        spans = [(-2.0, -SHAFT), (SHAFT, 2.0)] if x + step > -SHAFT and x < SHAFT else [(-2.0, 2.0)]
        for y0, y1 in spans:
            if stone:
                y = y0
                while y < y1 - 1e-6:
                    long = min(d.uniform(.45, .8), y1 - y)
                    if y1 - y - long < .2:
                        long = y1 - y
                    box(surface, (step - .012, long - .012, .2), (x + step / 2, y + long / 2, .1), edge=.012)
                    y += long
            else:
                box(surface, (step - .008, y1 - y0, .06), (x + step / 2, (y0 + y1) / 2, .17), edge=.006, grain=1)
        x += step
    if not stone:
        for y in (-1.9, -.75, .75, 1.9):
            box("oak_dark", (4.0, .18, .14), (0, y, .07), edge=.012)
    for s in (-1, 1):       # the iron rim round the way
        box("iron_forged", (2 * SHAFT + .12, .06, .03), (0, s * (SHAFT + .03), .186), edge=.004)
        box("iron_forged", (.06, 2 * SHAFT, .03), (s * (SHAFT + .03), 0, .186), edge=.004)


def bound_wall():
    from kit import box, flat_wall, rivet, towards
    for s, depth in ((-1, -.5), (1, .5)):
        flat_wall("stone_cut", 4, 1.6, .4, .4, .8, place=(0, depth, 0))
        flat_wall("brick_laid", 4, 4.1, .2, .25, .5, place=(0, s * .48, 1.6))
    box("cobble", (3.98, .76, 5.6), (0, 0, 2.8), edge=.02)
    box("lime", (4.0, 1.4, .16), (0, 0, 1.68), edge=.03)
    box("lime", (4.0, 1.36, .3), (0, 0, 5.85), edge=.05)
    for z in (2.3, 3.6, 4.9):
        for s in (-1, 1):
            box("iron_forged", (4.0, .05, .16), (0, s * .6, z), edge=.008)
            for i in range(8):
                rivet((-1.75 + i * .5, s * .63, z), towards((0, s, 0)), .035)
    for x in (-1.4, 0, 1.4):
        for s in (-1, 1):
            box("iron_forged", (.14, .06, 3.9), (x, s * .63, 3.7), edge=.008)


def gravel_path():
    from kit import box, turned
    d = random.Random(11)
    box("earth", (4.0, 4.0, .05), (0, 0, .025), edge=.01)
    for i in range(26):
        for j in range(26):
            w = d.uniform(.07, .15)
            place = (-1.86 + i * .149 + d.uniform(-.05, .05), -1.86 + j * .149 + d.uniform(-.05, .05), .05 + d.uniform(0, .012))
            box("cobble" if d.random() < .7 else "stone_cut", (w, w * d.uniform(.6, 1.0), .045), place,
                turned(d.uniform(-.2, .2), d.uniform(-.2, .2), d.uniform(0, pi)), edge=.012, rounds=1)


def _decor(module, name):
    def make():
        getattr(importlib.import_module("decor." + module), name)(0, 0)
    return make


def _defence(name):
    return lambda: importlib.import_module("defence." + name).make()


def _keepsake(name):
    return lambda: getattr(importlib.import_module("decor.keepsakes"), name)()


def _junction(kind):
    def make():
        from parts import junction
        from kit import box, gear, lathe, rod, turned
        junction.make(kind, {"south": -1, "west": 1, "north": 1, "east": 1} if "sorter" in kind else {"south": -1, "west": -1, "north": 1, "east": -1})
        crown = 1.75
        if "sorter" in kind:        # a reading wheel above the crown with a flag for every way out
            rod("iron_forged", (0, 0, crown - .02), (0, 0, 1.96), .018, 8)
            gear("bronze", 48, .008, .02, (0, 0, 1.84), spokes=8, bore=.02)
            for i, cloth in enumerate(("melt4", "brass", "bronze")):
                a = i * pi / 2
                x, y = math.cos(a) * .2, math.sin(a) * .2
                rod("iron_forged", (0, 0, 1.9), (x, y, 1.9), .008, 6)
                lathe(cloth, [(0, -.045), (.045, 0), (0, .045)], (x, y, 1.9), sides=6)
        if kind == "programmable_sorter":       # the clerk's drum of pegs, lying over two ways
            for s in (-1, 1):
                lathe("brass", [(0, 0), (.09, 0), (.09, .22), (0, .22)], (s * .36 - .11, -.71, 1.55), turned(0, pi / 2, 0), sides=24)
                for i in range(18):
                    a = i * 2.4
                    rod("iron_forged", (s * .36 - .08 + (i % 6) * .03, -.71, 1.55), (s * .36 - .08 + (i % 6) * .03, -.71 + .105 * math.cos(a), 1.55 + .105 * math.sin(a)), .006, 5)
        if kind == "priority_merger":       # a toll bar over the way that waits, and its bell
            rod("oak_dark", (-.74, .5, 1.0), (-.74, .5, 1.62), .035, 8)
            box("oak", (.09, .95, .07), (-.74, .05, 1.6), edge=.008)
            for i in range(4):
                box("linen", (.095, .1, .075), (-.74, -.33 + i * .24, 1.6), edge=.004)
            lathe("iron_cast", [(0, 0), (.07, 0), (.07, .12), (0, .12)], (-.74, .62, 1.56), sides=12)
            lathe("brass", [(.11, 0), (.085, .02), (.06, .11), (.02, .14), (0, .145)], (0, 0, 1.84), sides=20)
    return make


def clutch():
    """The bevel drive of the gearbox with a lever that throws it out of gear."""
    importlib.import_module("gearbox.body").make()
    from kit import Y90, box, gear, lathe, rod
    for s in (-1, 1):       # the sliding dog on the through shaft, both halves
        gear("steel", 16, .02, .07, (s * .46, 0, 1.5), Y90, spokes=0, bore=.05)
    rod("iron_forged", (.46, -.62, .5), (.46, -.62, 1.95), .025, 10)
    rod("iron_forged", (.46, -.62, 1.5), (.46, -.1, 1.5), .02, 8)
    lathe("melt4", [(0, -.07), (.06, 0), (0, .07)], (.46, -.62, 1.98), sides=10)
    box("oak_dark", (.22, .22, .5), (.46, -.62, .25), edge=.015)
    box("brass", (.03, .34, .06), (.46, -.62, .95), edge=.004)


def goods_post():
    """A post with a short bed of rollers, where a rope of goods is taken on and let go."""
    from kit import X90, box, gear, lathe, rod
    lathe("stone_cut", [(0, 0), (.36, 0), (.34, .1), (.24, .16), (0, .16)], (0, 0, 0), sides=8)
    for x in (-.34, .34):
        box("oak_dark", (.1, .12, 1.78), (x, 0, .89), edge=.012)
        box("oak", (.05, 1.0, .12), (x * .82, 0, .9), edge=.008)
    for i in range(6):
        rod("iron_forged", (-.28, -.42 + i * .168, .96), (.28, -.42 + i * .168, .96), .04, 12)
    box("oak_dark", (.82, .14, .12), (0, 0, 1.82), edge=.012)
    gear("bronze", 24, .012, .05, (0, 0, 1.6), X90, spokes=6, bore=.025)
    rod("iron_forged", (0, 0, 1.6), (0, 0, 1.78), .016, 8)
    for y in (-.4, .4):
        rod("oak_dark", (0, 0, .5), (0, y, .86), .035, 8)


def rail_track():
    """A metre of iron rail on oak sleepers, laid one after the other along y. Low enough that everything drives over it,
    with the heads of the rails where the wheels of the carts run."""
    from kit import box
    from parts.shared import nail
    for x in (-.47, .47):
        # Foot, web and head, open at the ends so that one metre meets the next without a seam.
        for wide, low, high in ((.11, .060, .074), (.035, .074, .114), (.064, .114, .140)):
            box("iron_forged" if high < .14 else "steel", (wide, 1.0, high - low), (x, 0, (low + high) / 2), edge=0)
    d = random.Random(5)
    for y in (-.25, .25):
        box("oak_dark", (1.5, .22, .06), (d.uniform(-.015, .015), y, .030), edge=.008)
        for x in (-.47, .47):
            box("iron_cast", (.22, .17, .008), (x, y, .064), edge=.002)
            for s in (-1, 1):
                for t in (-.055, .055):
                    nail((x + s * .08, y + t, .068), (0, 0, 1), .016)
    # The plate that holds two lengths of rail together, with its bolts.
    for x in (-.47, .47):
        for s in (-1, 1):
            box("iron_cast", (.008, .16, .030), (x + s * .022, 0, .094), edge=.002)
            for y in (-.045, .045):
                nail((x + s * .026, y, .094), (s, 0, 0), .010)


def _clock(part):
    def make():
        importlib.import_module("great_clock.body").PARTS[part]()
        import kit
        for thing, _ in kit.parts:      # thousands of stones: their flat faces are not divided for the shade of the wear
            thing["coarse"] = True
            if hasattr(thing.data, "shade_flat"):      # or a large stone face would take its shade from its rounded edges
                thing.data.shade_flat()
    return make


# The one house at the town: larger pictures and more triangles than a small piece.
CLOCK = [f"great_clock_{p}" for p in ("ruin", "dials", "foundations", "hall", "windows", "bells", "heavens")]


def fire_stack():
    """Logs laid crosswise and burning, with a drystone back towards the rock and two buckets of water beside it."""
    import math
    import random
    from kit import box, lathe, rod, turned
    d = random.Random(11)
    for layer in range(4):          # crossed logs, charred on top
        for k in range(4 - layer // 2):
            off, z = (k - 1.5 + layer // 2 * .5) * .24, .10 + layer * .17
            wood = "oak_dark" if layer > 1 else "oak"
            ends = ((-.52, off, z), (.52, off, z)) if layer % 2 else ((off, -.46, z), (off, .46, z))
            rod(wood, *ends, .085, 9)
    for k in range(22):             # embers between them and flames over them
        a, r = d.uniform(0, 2 * math.pi), d.uniform(0, .34)
        lathe("fire", [(0, -.05), (.05, 0), (.03, .09), (0, .16)], (r * math.cos(a), r * math.sin(a), .45 + d.uniform(0, .35)),
              turned(d.random() * .5, d.random() * .5), sides=6)
    for k in range(6):
        box("stone_cut", (.30, .14, .20 + d.uniform(0, .16)), (-.75 + k * .30, .52, .14), edge=.02)
    for x in (-.82, .82):           # the buckets
        lathe("oak", [(.10, 0), (.14, .30), (.125, .30), (.09, .03), (0, .03)], (x, -.40, 0), sides=14)
        lathe("iron_forged", [(.118, .07), (.128, .07), (.132, .10), (.122, .10), (.118, .07)], (x, -.40, 0), sides=14)
        lathe("iron_forged", [(.138, .23), (.148, .23), (.150, .26), (.140, .26), (.138, .23)], (x, -.40, 0), sides=14)
        lathe("liquid", [(0, .26), (.13, .26), (0, .265)], (x, -.40, 0), sides=14)


def sounding_stake():
    """An iron-shod stake with a small bell on a bent spring, which rings when the stake is struck."""
    from kit import lathe, rod, sweep
    rod("oak", (0, 0, 0), (0, 0, 1.25), .045, 8)
    lathe("iron_forged", [(.050, 1.18), (.062, 1.20), (.062, 1.30), (.045, 1.32), (0, 1.32)], (0, 0, 0), sides=10)
    lathe("iron_forged", [(.050, 0), (.056, .02), (.056, .16), (.046, .18)], (0, 0, 0), sides=10)
    sweep("steel", [(0, 0, 1.20), (.05, 0, 1.40), (.10, 0, 1.44), (.13, 0, 1.38)], .007)
    lathe("brass", [(.055, 0), (.045, .012), (.034, .06), (.012, .08), (0, .082)], (.13, 0, 1.29), sides=16)


def flood_gate():
    """A little dam: planks between posts, a sluice gate in the middle that a windlass lifts, water held behind it."""
    import math
    from kit import box, lathe, rod
    for x in (-2.05, -.72, .72, 2.05):
        tall = 2.18 if abs(x) < 1 else 1.55
        box("oak_dark", (.20, .24, tall), (x, 0, tall / 2), edge=.02)
        rod("oak", (x, .74, .06), (x, .10, tall * .62), .055, 8)                 # a strut downstream
    for side in (-1, 1):
        for k in range(5):
            box("oak", (1.20, .07, .245), (side * 1.385, -.09, .14 + k * .255), edge=.008)
    for k in range(4):                                                            # the gate, a hand open
        box("oak_dark", (1.22, .06, .245), (0, -.02, .30 + k * .255), edge=.008)
    for x in (-.42, .42):
        box("iron_forged", (.07, .02, 1.02), (x, .02, .68), edge=.004)
        rod("rope", (x, .01, 1.18), (x, .01, 2.02), .016, 8)
    rod("oak", (-.95, .01, 2.03), (.95, .01, 2.03), .075, 14)                     # the windlass
    for k in range(4):
        a = k * math.pi / 2 + .4
        rod("oak", (.98, .01, 2.03), (.98, .01 + .30 * math.cos(a), 2.03 + .30 * math.sin(a) * .45), .022, 8)
    lathe("iron_forged", [(.085, -.03), (.10, -.03), (.10, .03), (.085, .03)], (-.60, .01, 2.03), sides=14)
    box("oak", (3.9, .16, .10), (0, .10, .05), edge=.01)                          # the sill, and an apron for the flood
    for k in range(6):
        box("oak", (.21, .62, .05), (-.56 + k * .225, .46, .035), edge=.006)


def log_slide():
    """Two greased timbers on trestles that run down a bank, with round sleepers and a log on its way."""
    from kit import box, rod
    high, low = 1.18, .22
    at = lambda y: high + (low - high) * (y + 2.9) / 5.8                          # down towards the water
    for x in (-.52, .52):
        rod("oak", (x, -2.9, at(-2.9)), (x, 2.9, at(2.9)), .125, 14)
    for k in range(7):
        y = -2.6 + k * .86
        rod("oak_dark", (-.92, y, at(y) - .16), (.92, y, at(y) - .16), .075, 10)
    for y in (-2.6, -.88, .84):                                                   # trestles
        for x in (-1, 1):
            rod("oak_dark", (x * 1.0, y, 0), (x * .66, y, at(y) - .14), .07, 10)
            box("iron_forged", (.05, .20, .10), (x * .70, y, at(y) - .16), edge=.004)
    for x in (-.95, .95):                                                         # rails that keep a log in
        rod("oak", (x, -2.8, at(-2.8) + .20), (x, 2.7, at(2.7) + .20), .05, 10)
        for y in (-2.6, -.02, 2.56):                                              # and the pegs that carry them
            rod("oak_dark", (x * .93, y, at(y) - .16), (x, y, at(y) + .20), .035, 8)
    rod("oak_dark", (-.02, -2.3, at(-2.3) + .27), (.02, -.5, at(-.5) + .27), .19, 16)


def log_boom():
    """Three long logs end to end, chained, between two posts that hold them against the stream."""
    from kit import box, lathe, rod
    for x in (-3.86, 3.86):
        rod("oak_dark", (x, 0, 0), (x, 0, .79), .12, 14)
        lathe("iron_forged", [(.125, 0), (.14, 0), (.14, .06), (.125, .06)], (x, 0, .52), sides=16)
    for k, x in enumerate((-2.42, 0, 2.42)):
        rod("oak", (x - 1.10, .04 * (k - 1), .34), (x + 1.10, -.04 * (k - 1), .34), .20, 18)
        for end in (-1, 1):
            rod("iron_forged", (x + end * .88 - .025, 0, .34), (x + end * .88 + .025, 0, .34), .213, 18)
    for x in (-3.62, -1.21, 1.21, 3.62):                                          # the chains
        for k in (-1, 0, 1):
            size = (.10, .03, .055) if k % 2 else (.10, .055, .03)
            box("iron_forged", size, (x + k * .075, 0, .36), edge=.012)
    for y in (-.42, .42):                                                         # two caught logs
        rod("oak_dark", (-1.7 + y, y, .15), (1.3 + y, y * 1.05, .15), .14, 14)


def mill_dam():
    """A dam across a river: ends of cut stone, a wall of planks between heavy posts, three gates that racks and wheels
    lift, and a plank way with a rail over all of it."""
    from kit import box, lathe, rod
    from mathutils import Matrix
    rng = random.Random(7)
    for side in (-1, 1):                                                          # the ends, in courses that step in
        for row in range(7):
            low, deep, long = row * .40, 2.72 - row * .13, .98 - row * .02
            joint = -.22 + .44 * rng.random() + (.15 if row % 2 else 0)
            for a, b in ((-deep / 2, joint - .012), (joint + .012, deep / 2)):
                box("stone_cut", (long, b - a, .385), (side * (4.48 - long / 2), (a + b) / 2, low + .195), edge=.03)
        box("stone_cut", (1.12, 2.02, .14), (side * 3.93, 0, 2.87), edge=.03)
    posts = (-3.36, -2.24, -.80, .80, 2.24, 3.36)
    for x in posts:
        box("oak_dark", (.26, .30, 3.02), (x, 0, 1.51), edge=.025)
        rod("oak_dark", (x, 1.32, .10), (x, .12, 1.95), .085, 12)                 # struts on both sides: it stands in any stream
        rod("oak_dark", (x, -1.32, .10), (x, -.12, 1.60), .085, 12)
        for z in (.55, 2.05):
            box("iron_forged", (.285, .325, .07), (x, 0, z), edge=.006)
    for y in (-1.30, 0, 1.30):                                                    # sills
        box("oak_dark", (7.0, .22, .18), (0, y, .09), edge=.02)
    gates = ((-1.52, .30), (0, .52), (1.52, .20))                                 # where, and how far it is lifted
    for x, wide in ((-2.80, .86), (2.80, .86)):                                   # planks that stay
        for k in range(8):
            box("oak", (wide, .085, .262), (x, .01 * (k % 2), .31 + k * .27), edge=.010)
    for x, up in gates:
        for k in range(6):
            box("oak", (1.16, .080, .262), (x, -.03, .20 + up + k * .27), edge=.010)
        for q in (-.36, .36):
            box("iron_forged", (.09, .025, 1.56), (x + q, .025, .20 + up + .68), edge=.005)
        box("iron_forged", (.09, .07, 1.60), (x, -.03, 2.32 + up), edge=.005)     # the rack, and its teeth
        for k in range(14):
            box("iron_forged", (.045, .055, .045), (x + .06, -.03, 1.66 + up + k * .105), edge=.004)
        # The wheel that lifts it, on an axle over the way.
        rod("iron_forged", (x + .13, -.42, 2.92), (x + .13, .16, 2.92), .030, 12)
        for k in range(3):
            a = k * math.pi / 3 + x
            rod("oak", (x + .13 - .27 * math.cos(a), -.40, 2.92 - .27 * math.sin(a)), (x + .13 + .27 * math.cos(a), -.40, 2.92 + .27 * math.sin(a)), .020, 8)
        lathe("iron_forged", [(.235, -.022), (.265, -.022), (.265, .022), (.235, .022)], (x + .13, -.40, 2.92),
              Matrix.Rotation(pi / 2, 4, "X"), 26)
    box("oak_dark", (6.9, .20, .22), (0, 0, 2.60), edge=.02)                      # the beam over the gates
    for k in range(27):                                                           # the way
        box("oak", (.245, .84, .05), (-3.38 + k * .26, .56, 2.62 + .004 * (k % 3)), edge=.007)
    for x in posts:
        box("oak_dark", (.10, .98, .12), (x, .50, 2.53), edge=.012)
        rod("oak", (x, .92, 2.60), (x, .92, 3.42), .042, 10)
    rod("oak", (-3.5, .92, 3.40), (3.5, .92, 3.40), .044, 12)
    rod("rope", (-3.4, .92, 3.05), (3.4, .92, 3.05), .018, 8)
    for x, _ in gates:                                                            # aprons for the fall, one a side
        for k in range(5):
            for y in (.72, -.72):
                box("oak", (.22, .98, .05), (x - .47 + k * .235, y, .205), edge=.006)


def raising_crane():
    """A mast on crossed sills with a treadwheel at its foot, a jib with a stay, and a rope with a hook."""
    import math
    from kit import box, lathe, rod, sweep
    for turn in (0, 1):
        size = (2.8, .22, .20) if turn else (.22, 2.8, .20)
        box("oak_dark", size, (0, 0, .10 + .02 * turn), edge=.02)
    box("oak", (.26, .26, 5.4), (0, 0, 2.85), edge=.03)
    for x, y in ((1, 0), (-1, 0), (0, 1), (0, -1)):         # struts from the sills to the mast
        rod("oak", (x * 1.25, y * 1.25, .2), (x * .10, y * .10, 1.9), .07, 8)
    rod("oak", (-.55, 0, 5.05), (1.42, 0, 5.75), .085, 8)     # the jib, its strut and its stay
    rod("oak", (.08, 0, 3.7), (.95, 0, 5.55), .06, 8)
    sweep("rope", [(0, 0, 5.60), (.7, 0, 5.72), (1.36, 0, 5.80)], .014)
    lathe("iron_forged", [(.16, 5.50), (.17, 5.50), (.17, 5.62), (.16, 5.62)], (0, 0, 0), sides=12)
    # The treadwheel, on an axle that runs through the mast.
    wheel, wide = .95, .5
    rod("iron_forged", (0, -1.0, 1.25), (0, .3, 1.25), .035, 10)
    for y in (-.92, -.92 + wide):
        ring = [(wheel * math.cos(a / 24 * 2 * math.pi), y, 1.25 + wheel * math.sin(a / 24 * 2 * math.pi)) for a in range(25)]
        sweep("oak", ring, .035)
        for k in range(3):
            a = k * math.pi / 3
            rod("oak", (-wheel * math.cos(a), y, 1.25 - wheel * math.sin(a)), (wheel * math.cos(a), y, 1.25 + wheel * math.sin(a)), .03, 8)
    for k in range(20):                                       # the treads
        a = k / 20 * 2 * math.pi
        rod("oak", (wheel * math.cos(a), -.94, 1.25 + wheel * math.sin(a)), (wheel * math.cos(a), -.90 + wide, 1.25 + wheel * math.sin(a)), .028, 6)
    sweep("rope", [(0, -.2, 1.30), (.12, -.05, 3.4), (.2, 0, 5.36), (1.38, 0, 5.80), (1.42, 0, 5.70), (1.42, 0, 2.6)], .014)
    lathe("iron_forged", [(0, 2.46), (.05, 2.48), (.06, 2.56), (.03, 2.62), (0, 2.62)], (1.42, 0, 0), sides=12)
    sweep("iron_forged", [(1.42, 0, 2.48), (1.42, 0, 2.34), (1.47, 0, 2.26), (1.43, 0, 2.20), (1.36, 0, 2.25)], .016)


def apprentice_stand():
    """Where a clockwork apprentice is wound and waits: a low round floor for it, a post behind with an arm that holds
    a lamp, a slate for its round, a peg with a coil of rope, and the ratchet it is wound with."""
    from kit import box, lathe, rod, sweep, turned
    lathe("oak_dark", [(0, 0), (.76, 0), (.78, .012), (.78, .045), (.76, .058), (0, .058)], (0, 0, 0), sides=40)
    lathe("brass", [(.779, .012), (.79, .016), (.79, .042), (.779, .046)], (0, 0, 0), sides=40)
    lathe("oak", [(0, .058), (.50, .058), (.51, .06), (.50, .064), (0, .064)], (0, 0, 0), sides=32)      # where it stands
    for k in range(12):                                       # a cog laid into the floor, as a mark
        a = k / 12 * 2 * math.pi
        rod("brass", (.53 * math.cos(a), .53 * math.sin(a), .056), (.60 * math.cos(a), .60 * math.sin(a), .056), .013, 8)
    for x in (-.46, .46):                                     # the frame behind it
        box("oak", (.10, .10, 1.92), (x, .60, 1.0), edge=.012)
        rod("oak", (x, .56, .55), (x * .98, .28, .06), .028, 8)
        lathe("brass", [(0, 1.955), (.045, 1.955), (.055, 1.975), (.038, 2.0), (.03, 2.03), (0, 2.045)], (x, .60, 0), sides=16)
    box("oak", (1.12, .11, .12), (0, .60, 1.80), edge=.014)
    box("oak", (.86, .07, .09), (0, .60, .62), edge=.012)
    # the slate, with a round chalked on it: a line with stops
    box("oak_dark", (.70, .045, .52), (0, .575, 1.42), edge=.008)
    box("slate", (.62, .012, .44), (0, .549, 1.42), edge=.003)
    way = [(-.22, 1.30), (-.24, 1.50), (-.08, 1.56), (.06, 1.46), (.22, 1.54), (.23, 1.32), (.02, 1.27), (-.22, 1.30)]
    sweep("lime", [(x, .5415, z) for x, z in way], .0035)
    for x, z in way[1:7:2]:
        rod("lime", (x, .545, z), (x, .539, z), .019, 12)
    # the ratchet: a wheel with teeth on the right post, its pawl, and the crank of the winder
    wheel = (.46, .50, 1.02)
    rod("iron_forged", (wheel[0], .56, wheel[2]), (wheel[0], .36, wheel[2]), .018, 12)
    rod("brass", (wheel[0], .515, wheel[2]), (wheel[0], .485, wheel[2]), .125, 32)
    for k in range(18):
        a = k / 18 * 2 * math.pi
        box("brass", (.026, .028, .03), (wheel[0] + .132 * math.cos(a), .50, wheel[2] + .132 * math.sin(a)), edge=.003, turn=turned(0, -a, 0))
    rod("iron_forged", (.46, .50, 1.24), (.555, .50, 1.13), .012, 8)
    rod("iron_forged", (.46, .37, 1.02), (.46, .37, .82), .014, 10)
    rod("oak", (.46, .38, .82), (.46, .24, .82), .022, 14)
    # the arm with a lamp, over its head to one side
    sweep("iron_forged", [(-.46, .60, 1.93), (-.46, .50, 2.07), (-.46, .30, 2.12), (-.46, .10, 2.09), (-.46, .06, 2.04)], .013)
    rod("iron_forged", (-.46, .06, 2.05), (-.46, .06, 1.98), .006, 6)
    lathe("brass", [(0, 1.985), (.02, 1.98), (.06, 1.94), (.07, 1.93), (.07, 1.92), (0, 1.92)], (-.46, .06, 0), sides=20)
    lathe("glass", [(.05, 1.92), (.058, 1.86), (.05, 1.80)], (-.46, .06, 0), sides=20)
    lathe("brass", [(0, 1.80), (.06, 1.80), (.062, 1.785), (.045, 1.765), (0, 1.76)], (-.46, .06, 0), sides=20)
    # a coil of rope on a peg and an oil can on the rail
    rod("oak", (-.46, .56, 1.12), (-.46, .44, 1.15), .014, 8)
    for k in range(4):
        r = .115 + .008 * k
        sweep("rope", [(-.46 + r * math.sin(a / 20 * 2 * math.pi), .525 - .018 * k, 1.02 + 1.25 * r * math.cos(a / 20 * 2 * math.pi)) for a in range(21)], .011)
    lathe("copper", [(0, .665), (.05, .665), (.052, .69), (.045, .74), (.012, .79), (.008, .87), (0, .87)], (.12, .60, 0), sides=20)


PIECES = {
    "apprentice_stand": apprentice_stand,
    **importlib.import_module("building").PIECES,
    **importlib.import_module("places").PIECES,
    **{name: _defence(name) for name in ("battlement", "snare", "spike_bed")},
    "raising_crane": raising_crane,
    "flood_gate": flood_gate, "log_slide": log_slide, "log_boom": log_boom, "mill_dam": mill_dam,
    **{name: _clock(name.removeprefix("great_clock_")) for name in CLOCK},
    "rail_track": rail_track, "stock_pen": lambda: importlib.import_module("stock_pen.body").make(),
    **{name: _keepsake(name) for name in ("keepsake_house", "fountain", "street_clock", "founders_statue", "great_orrery")},
    "hand_cart": _decor("more", "hand_cart"), "vine_trellis": _decor("more", "vine_trellis"), "sundial": _decor("more", "sundial"),
    "weather_vane": _decor("more", "weather_vane"),
    "fire_stack": fire_stack, "sounding_stake": sounding_stake,
    "stone_belt_wall": _wall_belt_stone, "timber_belt_wall": _wall_belt_timber,
    "stone_belt_floor": lambda: _floor(True), "plank_belt_floor": lambda: _floor(False),
    "bound_wall": bound_wall, "gravel_path": gravel_path,
    "iron_railing": _decor("more", "iron_railing"), "name_board": _decor("body", "name_board"), "fingerpost": _decor("body", "fingerpost"),
    "lamp_post": _decor("body", "post_lamp"), "brazier": _decor("body", "brazier"), "banner": _decor("more", "banner"),
    "pennant_line": _decor("more", "pennants"), "rail_fence": _decor("more", "rail_fence"), "hedge": _decor("more", "hedge"),
    "flower_box": _decor("more", "flower_box"), "bench": _decor("more", "bench"), "trestle_table": _decor("more", "table_set"),
    "rain_barrel": _decor("more", "rain_barrel"), "boardwalk": _decor("body", "boardwalk"),
    "sorter": _junction("sorter"), "programmable_sorter": _junction("programmable_sorter"), "priority_merger": _junction("priority_merger"),
    "clutch": clutch, "goods_post": goods_post,
    "bedroll": lambda: importlib.import_module("bedroll.body").make(),
}
# Metres a surface may move near by, for pieces whose layers lie closer than the usual 3 to 5 mm and would cross. In
# level 1, which such a small piece reaches after a few metres, they may move five times that.
CLOSE = {"bedroll": .0003}
# How far the surface of a part may move near by, as a share of what auto_far allows.
FINER = {**importlib.import_module("building").FINER, **importlib.import_module("places").FINER, "banner": .3, "battlement": .08, "snare": .15, "spike_bed": .3}
# The content lays the boardwalk along x.
TURNED = {"boardwalk": pi / 2}


def sizes():
    """{id: (wide, deep, high)} of the structures."""
    out = {}
    for file in (ROOT / "content/data/structures").glob("*.json"):
        for one in json.loads(file.read_text("utf-8")):
            w, h, d = (v / 100 for v in one["size_cm"])
            out[one["id"]] = (w, d, h)
    return out


def fit(name):
    """Turns a decoration as the content lays it and squeezes it into its size."""
    import bpy
    import kit
    from mathutils import Matrix, Vector
    size = sizes().get(name)
    if not size:
        return
    bpy.context.view_layer.update()
    things = [t for t, _ in kit.parts]
    if name in TURNED:
        for t in things:
            t.matrix_world = Matrix.Rotation(TURNED[name], 4, "Z") @ t.matrix_world
        bpy.context.view_layer.update()
    corners = [t.matrix_world @ Vector(c) for t in things for c in t.bound_box]
    low = [min(c[i] for c in corners) for i in range(3)]
    high = [max(c[i] for c in corners) for i in range(3)]
    middle = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, min(low[2], 0)]
    scale = [min(1.0, size[i] / max(high[i] - (low[i] if i < 2 else middle[2]), 1e-6)) for i in range(3)]
    change = Matrix.Diagonal((*scale, 1)) @ Matrix.Translation([-v for v in middle])
    for t in things:
        t.matrix_world = change @ t.matrix_world


def one(work, to, name, coarse):
    """Builds and finishes one piece, in a process of its own."""
    import make
    import far
    import game
    from parts import auto_far, moves as belt_moves
    package = types.ModuleType("pieces")
    package.__path__ = []
    sys.modules["pieces"] = package
    module = types.ModuleType("pieces." + name)

    def build():
        PIECES[name]()
        fit(name)
    module.make = build
    sys.modules[module.__name__] = module

    if name == "clutch":
        movement = importlib.import_module("gearbox.moves")
    elif name in ("sorter", "programmable_sorter", "priority_merger", "stock_pen", "keepsake_house"):
        movement = belt_moves
    else:
        movement = types.ModuleType("pieces.moves")
        movement.special, movement.split = lambda *a: None, lambda *a: None
    sys.modules["pieces.moves"] = movement
    area = "pieces/" + name
    make.build(work, area)

    class Marks(dict):
        def get(self, mark, default=None):
            return mark if mark.startswith(("port_", "way_", "slot_", "fire_", "smoke_", "light_", "gauge_")) else default
    shapes = types.ModuleType("pieces.far_shapes")
    if name in ("sorter", "programmable_sorter", "priority_merger"):
        from parts import far_shapes
        setattr(shapes, name.upper(), far_shapes.SPLITTER if "sorter" in name else far_shapes.MERGER)
    else:
        near = auto_far.near
        if name in FINER:       # small things seen from a step away: thinned less, they are far below the limit
            near = lambda *a: (error := auto_far.near(*a)) and error * FINER[name]
        if name in CLOSE:
            near = lambda *a: auto_far.near(*a) and CLOSE[name]
        if name.startswith(("place_", "yard_", "wayside_")) or "foundation" in name:
            # Walked round and into, so level 0 keeps every part: thinned or left out where no ray found it, walls get holes.
            near = lambda *a: .001
        # Seen from below and from inside too: a face left out for lying in the dark is a hole in an eave.
        hidden = 2.0 if name.startswith(("place_", "yard_", "wayside_")) or "foundation" in name else .97
        shapes.__dict__.update(SIZE=1024 if name in ("bound_wall", "gravel_path", "stock_pen", "keepsake_house", "great_orrery", "fountain", "founders_statue", *CLOCK) else 512, GRID=.5, OWN={}, INSIDE={}, POINTS={}, MARKS=Marks(), near=near, HIDDEN=hidden,
                               LEVELS=auto_far.levels())
        if name == "battlement":        # thinned, its single stones leave holes: from far off it is its four blocks
            blocks = auto_far.levels(((-2, -.19, 0), (2, .19, 1.1)), *(((x - .5, -.17, 1.1), (x + .5, .17, 1.68)) for x in (-1.5, 0, 1.5)))
            shapes.LEVELS = {**blocks, 2: blocks[3]}
        if name in CLOSE:
            shapes.LEVELS[1] = (None, 9000, 1, CLOSE[name] * 5)
    sys.modules["pieces.far_shapes"] = shapes

    fetch = far.make.fetch

    def fetched(out, names):
        import bpy
        things = fetch(out, names)
        meshes = [t.data for t in things if t.type == "MESH"]
        count = {}
        for mesh in meshes:
            for face in mesh.polygons:
                surface = mesh.materials[face.material_index].name.split(".")[0]
                count[surface] = count.get(surface, 0) + 1
        change = game.merged(count)
        for mesh in meshes:
            for slot, material in enumerate(mesh.materials):
                surface = material.name.split(".")[0]
                if surface in change:
                    mesh.materials[slot] = next(m for m in bpy.data.materials if m.name.split(".")[0] == change[surface])
        return things
    far.make.fetch = fetched
    if coarse > 1:
        near = far.near

        def coarser(full, seen, area_of, shapes_of):
            own = shapes_of.near
            shapes_of.near = lambda *a: (error := own(*a)) and error * coarse
            try:
                return near(full, seen, area_of, shapes_of)
            finally:
                shapes_of.near = own
        far.near = coarser
    far.far(work, [area], name, to / name, True)


def main():
    if sys.argv[1] == "--one":
        return one(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4], int(sys.argv[5]))
    import game
    work, to, failed = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), []
    work.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[3:] or PIECES:
        log = work / f"{name}.log"
        for coarse in (1, 2, 4, 8):
            with open(log, "w", encoding="utf-8") as file:
                good = subprocess.run([sys.executable, __file__, "--one", str(work / name), str(to), name, str(coarse)], cwd=HERE,
                                      stdout=file, stderr=subprocess.STDOUT, env=os.environ).returncode == 0
            if not good or game.near_triangles(to / name / f"{name}.glb") <= (120_000 if name in CLOCK or name in ("stock_pen", "keepsake_house") else 150_000 if name.startswith(("place_", "yard_", "wayside_")) else 30_000):
                break
        print(name, "ok" if good else f"FAILED, see {log}", flush=True)
        failed += [] if good else [name]
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()

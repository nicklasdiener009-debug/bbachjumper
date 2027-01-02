"""A stone arcade carries a high braced tower of oak. One heavy skip, as large as a cart, hangs on two ropes over the walled
shaft and runs on two guides of oak: it comes up full, tips over the hopper and goes back. A great drum with a gear at either
end winds the ropes; chains from both ends of the drive turn its pinions. The numbers stand in way.py.
"""
from deep_shaft import body as deep
from mine_head_3.way import *
from parts.headframe import *
from parts.works import *
from power.common import bearing

BASE, HEAD = 4.2, 14.2
IN = 2.45                                       # where the chains run


def make():
    arcade(6.0, 6.0, BASE)
    for x in (-3, 3):
        for y in (-3, 3):
            box("stone_cut", (1.0, 1.0, .30), (x, y, .15), edge=.04)
            box("stone_cut", (.90, .90, .18), (x, y, BASE + .05), edge=.03)
    tower(6.0, 6.0, 3.0, 3.4, BASE + .1, HEAD, 4, .34)
    mouth()
    deep.skip(wet=False)
    d = random.Random(5)
    for k in range(22):
        with moving(f"lump_{k + 1}", placed_at(ore()(0)).translation, lump=(1 - .0042 * k) % 1):
            with placed((d.uniform(-.32, .32), d.uniform(-.1, .1), 0)):
                stone(d.uniform(.14, .22), "stone_cut", k % 6)
    guides()
    wheels()
    winch()
    hopper()
    slate_roof(16.15, 2.35, 1.35, 4.0, .40, surface="tile_clay")
    gallery(2.35, 7.8 + .9)
    lever(3.6, -4.9, 0, big=1.2)
    belt_out("belt_out_1", 0, 6.0, 1.65)
    mark("port_belt_out_1", (0, 6.0, 1.0))
    mark("way_out_1_1", tuple(HOPPER[1]))
    mark("way_out_1_2", tuple(HOPPER[2]))
    for x in (-3.9, 3.9):
        heart((x, 3.9, 2.0), 1.4)
    mark("dust_1", (0, 1.0, 6.4), size=2.0)
    same(steel="iron_forged", iron_cast="iron_forged", oak_dark="oak", cobble="stone_cut")


def mouth():
    """The walls of the shaft, its dark, and an oak rim."""
    x, y, t, high = 1.50, 1.05, .36, 1.05
    for s in (-1, 1):
        flat_wall("stone_cut", 2 * x + 2 * t, high, t, .35, .68, (0, SKIP_Y + s * (y + t / 2), 0), turned(0, 0, 0 if s < 0 else pi))
        flat_wall("stone_cut", 2 * y, high, t, .35, .68, (s * (x + t / 2), SKIP_Y, 0), turned(0, 0, s * pi / 2))
        beam("oak", (-x - t - .06, SKIP_Y + s * (y + t / 2), high + .07), (x + t + .06, SKIP_Y + s * (y + t / 2), high + .07), .42, .14, edge=.018)
        beam("oak", (s * (x + t / 2), SKIP_Y - y, high + .07), (s * (x + t / 2), SKIP_Y + y, high + .07), .42, .14, edge=.018)
    box("coals", (2 * x, 2 * y, .04), (0, SKIP_Y, .05), edge=0)


def guides():
    for s in (-1, 1):
        timber("oak", (s * 1.16, SKIP_Y, .1), (s * 1.16, SKIP_Y, 13.0), .18, .24, .018, .1)
        for i in range(1, 5):
            z = BASE + .1 + (HEAD - BASE - .1) * i / 4
            x = 3.0 - 1.5 * i / 4
            beam("oak", (s * 1.2, SKIP_Y, z), (s * x, SKIP_Y, z), .18, edge=.014)
        beam("oak", (s * 1.2, SKIP_Y, BASE + .1), (s * 2.9, SKIP_Y, BASE + .1), .20, edge=.014)
        beam("oak", (s * 2.95, -3, BASE + .1), (s * 2.95, 3, BASE + .1), .26, edge=.014)


def wheels():
    with moving("rope_wheel", (0, WHEEL_Y, WHEEL_Z), radius=WHEEL_R):
        for x in (-.45, .45):
            for q in (-.07, .07):
                tube("iron_forged", (x + q - .025, 0, 0), (x + q + .025, 0, 0), WHEEL_R + .06, WHEEL_R - .12, 64, .008)
            tube("bronze", (x - .06, 0, 0), (x + .06, 0, 0), WHEEL_R - .015, WHEEL_R - .13, 64, .004)
            for i in range(10):
                a = 2 * pi * i / 10
                beam("oak", (x, .1 * math.cos(a), .1 * math.sin(a)), (x, (WHEEL_R - .09) * math.cos(a), (WHEEL_R - .09) * math.sin(a)), .10, .09, edge=.012)
            lathe("bronze", [(0, -.14), (.19, -.14), (.22, 0), (.19, .14), (0, .14)], (x, 0, 0), Y90, sides=24)
        rod("iron_forged", (-1.5, 0, 0), (1.5, 0, 0), .09, 16)
    for s in (-1, 1):
        beam("oak", (s * 1.38, WHEEL_Y - .9, WHEEL_Z - .33), (s * 1.38, 1.85, WHEEL_Z - .33), .28, .30, edge=.02)
        bearing((s * 1.38, WHEEL_Y, WHEEL_Z), "x", .09, .28, .18)
        for y in (-1.7, 1.6):
            beam("oak", (s * 1.38, y, HEAD), (s * 1.38, y, 16.15), .24, edge=.02)
        beam("oak", (s * 1.38, -2.1, 16.05), (s * 1.38, 2.0, 16.05), .22, edge=.02)
    for y in (-1.7, 1.6):
        beam("oak", (-1.9, y, 16.0), (1.9, y, 16.0), .20, edge=.02)
    for x in (-.45, .45):
        a, b = V((x, DRUM_Y, DRUM_Z)), V((x, WHEEL_Y, WHEEL_Z))
        to = (b - a).normalized()
        out = V((0, -to.z, to.y))
        rod("rope", a + out * (DRUM_R + .03), b + out * WHEEL_R, .045, 10)
        with moving(f"rope_{'e' if x > 0 else 'w'}", (x, SKIP_Y, WHEEL_Z), turned(pi, 0, 0), rope=1, above=.62, length=1.0):
            rod("rope", (0, 0, 0), (0, 0, 1), .045, 10)


def winch():
    """The drum turns with the ropes; the line shaft under it is driven all the time and takes hold through its claws."""
    z, y, wide = DRUM_Z, DRUM_Y, 2.5
    low = .58
    for s in (-1, 1):
        x = s * 1.92
        box("stone_cut", (.46, 2.7, .24), (x, y, .12), edge=.03)
        for t in (-1, 1):
            timber("oak", (x, y + t * 1.18, .24), (x, y + t * .10, z + .1), .26, .28, .025, .2)
        beam("oak", (x, y - .62, 1.25), (x, y + .62, 1.25), .16, edge=.014)
        lathe("bronze", [(.11, -.15), (.24, -.15), (.26, 0), (.24, .15), (.11, .15), (.11, -.15)], (x, y, z), Y90, sides=28)
    m = .0575
    with moving("drum", (0, y, z), radius=DRUM_R):
        rod("oak", (-wide / 2, 0, 0), (wide / 2, 0, 0), DRUM_R - .06, 48)
        for x in (-.45, .45):
            for k in range(9):
                tube("rope", (x - .40 + .088 * k, 0, 0), (x - .40 + .088 * k + .084, 0, 0), DRUM_R + .045, DRUM_R - .07, 56, .02)
        for x in (-1.12, 0, 1.12):
            tube("iron_forged", (x - .045, 0, 0), (x + .045, 0, 0), DRUM_R + .17, DRUM_R - .1, 64, .01)
        for s in (-1, 1):
            gear("iron_forged", 52, m, .16, (s * 1.40, 0, 0), Y90, spokes=8, bore=.11)
        rod("iron_forged", (-2.15, 0, 0), (2.15, 0, 0), .11, 16)
    # the pinion meshes at the foot of the great gear
    far = m * (52 + 12) / 2
    ly, lz = y + math.sqrt(max(0, far ** 2 - (z - low) ** 2)), low
    with moving("line_shaft", (0, ly, lz), spin="x", ratio=-1.0):
        rod("iron_forged", (-IN - .12, 0, 0), (IN + .12, 0, 0), .065, 16)
        for s in (-1, 1):
            gear("bronze", 12, m, .18, (s * 1.40, 0, 0), Y90, spokes=0, bore=.06)
            gear("bronze", 18, .030, .07, (s * IN, 0, 0), Y90, spokes=5, bore=.06)
            lathe("iron_forged", [(.06, -.09), (.16, -.09), (.16, .05), (.06, .05)], (s * 1.24, 0, 0), Y90, sides=20)
    for s in (-1, 1):
        bearing((s * 2.16, ly, lz), "x", .065, .16, .17)
        box("stone_cut", (.30, .60, lz - .17), (s * 2.16, ly, (lz - .17) / 2), edge=.03)
        name = "east" if s > 0 else "west"
        with moving(f"main_shaft_{name}", (0, 0, SHAFT), spin="x", ratio=-1.0):
            rod("iron_forged", (s * (IN - .14), 0, 0), (s * 4.46, 0, 0), .0465, 16)
            gear("bronze", 18, .030, .07, (s * IN, 0, 0), Y90, spokes=5, bore=.05)
            coupling(s, 4.5)
        for x in (2.78, 4.0):
            stand(s * x, 0, braced=True)
        a, b = V((s * IN, 0, SHAFT)), V((s * IN, ly, lz))
        to = (b - a).normalized()
        out = V((0, -to.z, to.y)) * .27
        for q in (-1, 1):
            chain("iron_forged", a + out * q, b + out * q, .075, .012)


def hopper():
    a, b, c = HOPPER
    trough([a, b], 1.42, .36)
    trough([b + V((0, -.10, -.10)), b.lerp(c, .5) + V((0, 0, .04)), c], .78, .30)
    for s in (-1, 1):
        plate("oak", [(0, 0), (.62, -1.04), (.62, -.48), (.0, .62)], .05, (s * .78, .24, 6.60), SIDE, edge=.01)
        beam("oak", (s * .82, .45, BASE + .1), (s * .82, .45, 6.0), .15, edge=.014)
        timber("oak", (s * .56, 3.95, 0), (s * .50, 3.85, 1.50), .15, .15, .016, .1)
        box("stone_cut", (.36, .36, .18), (s * .56, 3.95, .09), edge=.025)
    beam("oak", (-2.9, .45, BASE + .1), (2.9, .45, BASE + .1), .22, edge=.016)
    beam("oak", (-.9, .55, 5.92), (.9, .55, 5.92), .16, edge=.014)

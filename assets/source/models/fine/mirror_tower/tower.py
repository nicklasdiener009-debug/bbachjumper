"""What stands in every state: the stepped foot, the eight-sided stem of pale stone, the iron stair that winds round it,
the eight ribs that open from it like a flower, the platform with its railing, the lanterns under their pointed cap and
spire, and at the foot the dial of the land with the gear that turns its pointer.

The stair starts south-east and passes the south face again 3 m up, over the dial. It ends at a door 11 m up."""
from mirror_tower.common import *

FOOT, NECK = .5, 11.6
RISE, STEPS_, TURN_ = .178, 59, 24          # stair: rise, treads, degrees a tread
START = -66
OUT = 1.95
from mirror_tower.common import few


def apothem(z):
    return 1.08 - .34 * (z - FOOT) / (NECK - FOOT)


def octagon(r_ap, a):
    """Distance from the axle at angle a of an eight-sided prism whose faces look to 45 k degrees."""
    q = (a + pi / 8) % (pi / 4) - pi / 8
    return r_ap / math.cos(q)


def stone_(a0, a1, z0, z1, off=0.0):
    """One stone of the stem between two angles; it may turn a corner."""
    corners = [rad(22.5 + 45 * k) + 2 * pi * t for t in (-1, 0, 1) for k in range(8)]
    turns = [a0] + [c for c in sorted(corners) if a0 + .02 < c < a1 - .02] + [a1]
    out_ = [polar(octagon(apothem(z0) + off, a), a, z0) for a in turns]
    in_ = [polar(octagon(apothem(z0) - .2, a), a, z0) for a in turns]
    top_out = [polar(octagon(apothem(z1) + off, a), a, z1) for a in turns]
    top_in = [polar(octagon(apothem(z1) - .2, a), a, z1) for a in turns]
    low = out_ + in_[::-1]
    high = top_out + top_in[::-1]
    n = len(low)
    faces = [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))] + [(q, (q + 1) % n, (q + 1) % n + n, q + n) for q in range(n)]
    finish(raw(low + high, faces), "stone_cut", None, .008, rounds=1)


def stem():
    for r, z0, z1 in ((2.3, 0, .24), (1.85, .25, FOOT)):
        plate("stone_cut", circle(r, 8, start=pi / 8), z1 - z0, (0, 0, (z0 + z1) / 2), edge=.025, rounds=1)
    courses = 26
    h = (NECK - FOOT) / courses
    for c in range(courses):
        z = FOOT + c * h
        if c in (0, 9, 18, 25):              # moulded bands
            lift_ = .09 if c in (0, 25) else .06
            for k in range(8):
                stone_(rad(45 * k - 22.5) + .003, rad(45 * k + 22.5) - .003, z + .004, z + h - .004, lift_)
            continue
        for k in range(8):
            a = rad(45 * k - 22.5 + (22.5 if c % 2 else 0))
            stone_(a + .004, a + pi / 4 - .004, z + .004, z + h - .004, dice().uniform(-.004, .004))
    # slits, a quarter round further each time
    for k, z in ((0, 2.3), (2, 4.6), (4, 6.9), (6, 9.2), (3, 3.4), (7, 8.0)):
        a = rad(45 * k)
        with placed(polar(apothem(z), a), turned(0, 0, a - pi / 2)):
            plate("iron_cast", arch_outline(.16, z, z + .55, 1.0, 8), .03, (0, .004, 0), FRONT, edge=0)
            sweep("stone_cut", [(-.12, .02, z - .02)] + [(x, .02, q) for x, q in pointed(.24, z + .55, 8, 1.0)] + [(.12, .02, z - .02)], rect(.08, .09), edge=.006)
            box("stone_cut", (.42, .14, .08), (0, .03, z - .05), edge=.012)
    # slim bronze shafts up the eight corners
    for k in range(8):
        a = rad(22.5 + 45 * k)
        sweep("bronze", [polar(octagon(apothem(z), a) + .015, a, z) for z in (FOOT + .4, 4.4, 8.2, NECK)], .028, round_=1)
    hoop("gold", octagon(apothem(NECK), pi / 8) + .06, NECK, .045, 32, round_=1)
    lathe("stone_cut", [(.72, NECK), (.5, 12.3), (.24, 13.3), (.45, TOP - .1)], sides=8, turn=turned(0, 0, pi / 8), edge=0)


def door():
    top = FOOT + RISE * STEPS_
    a = rad(START + TURN_ * (STEPS_ - .5))
    k = round(a / (pi / 4)) * pi / 4
    z = top - .02
    if z + 1.0 > NECK:
        z = NECK - 1.05
    with placed(polar(apothem(z), k), turned(0, 0, k - pi / 2)):
        plate("oak_dark", arch_outline(.46, z, z + .55, .8, 10), .05, (0, .03, 0), FRONT, edge=.006)
        sweep("stone_cut", [(-.28, .05, z)] + [(x, .05, q) for x, q in pointed(.56, z + .55, 10, .8)] + [(.28, .05, z)], rect(.11, .12), edge=.008)
        for q in (z + .15, z + .6):
            box("iron_forged", (.4, .03, .04), (-.02, .07, q), edge=.005)


def stair():
    n = 4
    rail = []
    for i in range(STEPS_):
        z = FOOT + RISE * (i + 1)
        a0, a1 = rad(START + TURN_ * i - 2), rad(START + TURN_ * (i + 1) + 1)
        inner = apothem(z) + .03
        ring_ = [polar(inner, a0 + (a1 - a0) * j / n) for j in range(n + 1)] + [polar(OUT, a1 - (a1 - a0) * j / n) for j in range(n + 1)]
        plate("iron_forged", [(p.x, p.y) for p in ring_], .028, (0, 0, z - .014), edge=.004, rounds=1)
        m = (a0 + a1) / 2
        # a bracket with a pointed curve under each tread
        sweep("iron_forged", [polar(inner - .02, m, z - .42), polar(inner + .16, m, z - .2), polar(inner + .42, m, z - .08), polar(OUT - .12, m, z - .045)], rect(.03, .045), edge=0)
        rod("bronze", polar(inner - .06, m, z - .46), polar(inner + .05, m, z - .46), .045, 8, edge=0)
        rod("iron_forged", polar(OUT - .04, m, z - .02), polar(OUT - .04, m, z + .95), .015, 6, edge=0)
        if i % 3 == 0:
            lathe("gold", [(0, -.03), (.03, 0), (0, .05)], polar(OUT - .04, m, z + .99), sides=8)
        rail += [polar(OUT - .04, m + rad(TURN_) * j / 3, z + .95 + RISE * j / 3) for j in range(3)]
    sweep("bronze", rail[:-2], .028, round_=2)
    # the string that carries the treads' outer ends
    sweep("iron_forged", [p - V((0, 0, 1.0)) for p in rail[:-2]], rect(.03, .11), edge=.004)
    sweep("iron_forged", [p - V((0, 0, .45)) for p in rail[:-2]], .011, round_=1)


def flower():
    n = 16
    for k in range(8):
        a = rad(22.5 + 45 * k)

        def spot(t, out=0.0, up=0.0):
            q = t * pi / 2
            return polar(.72 + 1.6 * (1 - math.cos(q)) + out, a, 11.3 + 2.6 * math.sin(q) + up)
        sweep("stone_cut", [spot(i / n) for i in range(n + 1)], rect(.14, .17), edge=.012)
        sweep("gold", [spot(i / n, .09, -.05) for i in range(n + 1)], .022, round_=1)
        # the petal's tip curls outwards over the floor's rim
        sweep("gold", scroll(spot(1.0, .02, .0), polar(1, a), (0, 0, -1), .11, 1.1, 18), .022, round_=1)
        # a small leaf turned down below
        sweep("bronze", [polar(octagon(.77, a) + .02, a, 11.3)] + scroll(polar(.95, a, 10.95), polar(1, a), (0, 0, -1), .12, 1.0, 16), .024, round_=1)
        # an inner stay to the floor
        beam("iron_forged", spot(.55), polar(.85, a, TOP - .1), .05, .06, edge=.005)
        b = a + pi / 4
        # pointed arches from petal to petal
        p0, p1 = spot(.62), polar(.72 + 1.6 * (1 - math.cos(.62 * pi / 2)), b, 11.3 + 2.6 * math.sin(.62 * pi / 2))
        apex = polar(2.12, a + pi / 8, TOP - .16)
        for p in (p0, p1):
            mid = p.lerp(apex, .5) + V((0, 0, .2))
            sweep("stone_cut", [p, p.lerp(mid, .55) + V((0, 0, .05)), mid, mid.lerp(apex, .55) + V((0, 0, .03)), apex], rect(.06, .08), edge=.006)
        lathe("gold", [(0, -.24), (.05, -.13), (.02, -.08), (.05, -.02), (0, .02)], apex - V((0, 0, .06)), sides=8)


def platform():
    edge_r = 2.42
    plate("stone_cut", circle(edge_r - .04, 8, start=pi / 8), .12, (0, 0, TOP - .06), edge=.02, rounds=1)
    for k in range(8):
        a, b = rad(22.5 + 45 * k), rad(67.5 + 45 * k)
        for r, z, w, h, s in ((edge_r, TOP - .09, .09, .2, "stone_cut"), (edge_r + .01, TOP + .03, .05, .05, "gold")):
            beam(s, polar(r, a, z), polar(r, b, z), w, h, edge=.008)
        p0, p1 = polar(edge_r - .08, a, TOP), polar(edge_r - .08, b, TOP)
        for h, w in ((.1, .025), (.82, .02), (.97, .05)):
            beam("bronze" if h > .9 else "iron_forged", p0 + V((0, 0, h)), p1 + V((0, 0, h)), w, .035, edge=0)
        rod("iron_forged", p0, p0 + V((0, 0, 1.0)), .03, 8, edge=0)
        lathe("gold", [(.045, 0), (.02, .05), (.055, .12), (0, .27)], p0 + V((0, 0, .98)), sides=8)
        d = (p1 - p0) / 6
        for i in range(6):
            sweep("iron_forged", [p0 + d * (i + t) + V((0, 0, .1 + .72 * (1 - abs(2 * t - 1) ** 2.2))) for t in (j / 8 for j in range(9))], rect(.014, .018), edge=0)
    # rollers under the wheel
    for i in range(8):
        a = rad(45 * i + 10)
        with placed((0, 0, 0), turned(0, 0, a)):
            box("iron_cast", (.18, .2, .07), (WHEEL_R - .03, 0, TOP + .035), edge=.012)
            for s in (-1, 1):
                plate("iron_forged", [(-.07, 0), (.07, 0), (.03, .16), (-.03, .16)], .018, (WHEEL_R - .03, s * .055, TOP + .06), FRONT, edge=.004)
            lathe("steel", [(.012, -.035), (.07, -.035), (.07, .035), (.012, .035)], (WHEEL_R - .03, 0, WHEEL_Z - .105), X90, 16)
    # the pinion that drives the wheel and its upright from the stem
    m = 2 * WHEEL_R / 96
    a = rad(-135)
    at_ = polar(WHEEL_R + 12 * m / 2, a, WHEEL_Z)
    rod("steel", (at_.x, at_.y, TOP - .25), (at_.x, at_.y, WHEEL_Z + .12), .035, 10)
    lathe("bronze", [(.04, 0), (.09, 0), (.07, .09), (.04, .1)], (at_.x, at_.y, TOP), sides=12)
    beam("iron_forged", (at_.x, at_.y, TOP - .22), polar(.45, a, TOP - .5), .07, .07, edge=.006)


def head():
    lathe("bronze", [(.3, TOP), (.3, TOP + .08), (.14, TOP + .2), (.09, TOP + .34), (.09, 14.75), (.16, 14.82), (.09, 14.9), (.075, 16.35), (0, 16.35)], sides=16)
    for i, p in enumerate(lantern_places()):
        x, y = p.x, p.y
        sweep("iron_forged", [(x * .18, y * .18, 14.65), (x * .55, y * .55, 14.68), (x * .95, y * .95, 15.0), (x, y, 15.21)], rect(.035, .045), edge=.004)
        lathe("bronze", [(0, -.34), (.06, -.3), (.17, -.22), (.175, -.17), (0, -.17)], p, sides=8)
        lathe("bronze", [(0, .2), (.19, .2), (.2, .23), (.1, .36), (.035, .40), (.05, .45), (0, .5)], p, sides=8)
        for k in range(8):
            a = pi / 4 * k + pi / 8
            rod("iron_forged", p + polar(.155, a, -.17), p + polar(.155, a, .2), .01, 6, edge=0)
        lathe("glass_gold", [(.145, -.17), (.145, .2)], p, sides=8)
        beam("iron_forged", p + V((0, 0, .46)), (x * .12, y * .12, 16.12), .022, .022, edge=0)
    # the cap over the lanterns: eight lead fields between gilded ribs, then the spire
    shape = [(.82, 16.22), (.6, 16.34), (.34, 16.62), (.17, 16.98), (.09, 17.25)]
    lathe("lead", shape, sides=8, turn=turned(0, 0, pi / 8))
    for k in range(8):
        a = rad(22.5 + 45 * k)
        sweep("gold", [polar(r + .012, a, z) for r, z in shape], .02, round_=1)
        sweep("gold", scroll(polar(.83, a, 16.23), polar(1, a), (0, 0, 1), .07, 1.0, 14), .016, round_=1)
        b = a + pi / 4
        sweep("gold", [polar(.82, a, 16.22).lerp(polar(.82, b, 16.22), t) - V((0, 0, .1 * (1 - abs(2 * t - 1) ** 1.6))) for t in (j / 8 for j in range(9))], .016, round_=1)
        rod("iron_forged", polar(.08, a, 16.2), polar(.8, a, 16.22), .016, 6, edge=0)
    lathe("gold", [(.1, 17.22), (.14, 17.3), (.05, 17.4), (.028, 17.5), (.028, 17.6), (.08, 17.68), (.02, 17.78), (.012, 17.99), (0, 18.0)], sides=12)
    mark("light_1", polar(LANTERN_R, pi / 4, 15.55))


def dial():
    x, y, z = DIAL
    stack("stone_cut", [(0, FOOT - .25), (0, .38), (.06, .48), (.11, .8), (.04, .88), (.04, .96)], .66, .52, (x, y, 0), edge=.012)
    with placed(DIAL, TILT):
        lathe("bronze", [(0, -.11), (.2, -.11), (.5, -.05), (.62, -.03), (.64, .0), (.62, .018), (.58, .018), (.57, 0), (0, 0)], sides=48)
        hoop("gold", .6, .022, .014, 64, round_=1)
        hoop("gold", .42, .004, .007, 48, round_=1)
        for i in range(24):
            a = 2 * pi * i / 24
            beam("gold", polar(.47 if i % 3 == 0 else .52, a, .006), polar(.565, a, .006), .018 if i % 3 == 0 else .008, .006, edge=0)
        # the land: a river, hills, the sites as studs
        sweep("enamel_blue", [(-.45, -.1, .004), (-.25, .02, .004), (-.08, -.03, .004), (.06, -.2, .004), (.22, -.22, .004), (.36, -.34, .004)], rect(.035, .007), edge=0)
        for px, py, r in ((-.2, .25, .07), (-.06, .3, .1), (.1, .24, .065), (.27, .08, .055), (-.3, -.25, .06)):
            lathe("bronze", [(r, 0), (r * .6, r * .28), (0, r * .5)], (px, py, 0), sides=7)
        for px, py in ((.14, -.08), (-.22, .12), (.3, .22), (-.1, -.3), (.02, .12)):
            lathe("gold", [(.022, 0), (.022, .012), (.008, .028), (0, .03)], (px, py, 0), sides=8)
        rod("steel", (0, .33, -.2), (0, .33, -.09), .014, 8)
        rod("iron_forged", (0, 0, -.42), (0, 0, -.1), .03, 10)
    a = DIAL + TILT @ V((0, .33, -.19))
    rod("steel", a, (0, -1.02, 1.0), .022, 10)
    lathe("bronze", [(.03, 0), (.08, 0), (.08, .04), (.03, .09)], (0, -1.075, 1.01), towards((0, -1, .35)), sides=12)


def make():
    stem()
    door()
    stair()
    flower()
    platform()
    head()
    dial()
    few()

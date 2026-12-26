"""Spike Bed: 2 x 2 m and a hand high. An iron-bound oak frame round dark boards, crowded with forged spikes whose ground
points of steel catch the light; iron straps with pointed ends hold the boards, a small gear is let into each corner."""
import math

from parts.shared import *

HALF, TALL = .99, .099


def spike(x, y, high, lean, spin):
    """Square forged spike on a washer: iron below, the ground point bright."""
    z, w = .022, .040
    top = V((x + lean[0], y + lean[1], high))
    base = [V((x + w * math.cos(spin + i * pi / 2), y + w * math.sin(spin + i * pi / 2), z)) for i in range(4)]
    mid = [b.lerp(top, .34) for b in base]
    quads = [(i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i) for i in range(4)]
    for surface, points, faces in (("iron_forged", base + mid, quads), ("steel", mid + [top], [(i, (i + 1) % 4, 4) for i in range(4)])):
        finish(raw(points, faces), surface, None, 0, sharp=20).data.shade_flat()


def make():
    d = dice()
    for i in range(9):                                  # the boards
        x = -.90 + i * .225
        box("oak_dark", (.218, 1.86, .022), (x, d.uniform(-.004, .004), .011), edge=.006, grain=1)
    for s in (-1, 1):                                   # the frame, its corners mitred
        turn = turned(0, 0, 0 if s < 0 else pi)
        mitred("oak", [(-.09, 0), (0, 0), (0, .032), (-.022, .046), (-.09, .046)], -HALF + .0, HALF - .0, False, False, (0, s * (HALF - .0), 0), turn)
        box("oak", (.09, 1.80, .044), (s * (HALF - .045), 0, .022), edge=.012)
    for y in (-.62, -.21, .21, .62):                    # straps across the boards
        plate("iron_forged", [(-.93, 0), (-.86, -.035), (.86, -.035), (.93, 0), (.86, .035), (-.86, .035)], .012, (0, y, .027), edge=.002, rounds=1)
        for x in (-.86, -.43, 0, .43, .86):
            nail((x + .11 if x < .8 else x - .11, y, .033), (0, 0, 1), .022)
    for sx in (-1, 1):                                  # corners: a plate of iron and a bronze gear
        for sy in (-1, 1):
            outline = [(0, 0), (-.27, 0), (-.30, -.045), (-.27, -.09), (-.09, -.09), (-.09, -.27), (-.045, -.30), (0, -.27)]
            line = [(sx * (HALF + u), sy * (HALF + v)) for u, v in outline]
            plate("iron_forged", line if sx * sy > 0 else line[::-1], .010, (0, 0, .050), edge=.002, rounds=1)
            gear("bronze", 12, .009, .016, (sx * (HALF - .046), sy * (HALF - .046), .062), spokes=0, bore=.012, hub=.022)
            for q in (.17, .25):
                nail((sx * (HALF - q), sy * (HALF - .045), .055), (0, 0, 1), .018)
                nail((sx * (HALF - .045), sy * (HALF - q), .055), (0, 0, 1), .018)
    n = 8
    for i in range(n):
        for j in range(n):
            x = -.78 + i * 1.56 / (n - 1) + (.04 if j % 2 else -.04)
            y = -.81 + j * 1.62 / (n - 1)
            spike(x, y, TALL - d.uniform(0, .012), (d.uniform(-.008, .008), d.uniform(-.008, .008)), d.uniform(-.3, .3))

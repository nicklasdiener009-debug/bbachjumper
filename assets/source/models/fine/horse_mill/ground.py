"""What lies on the ground: the cobbled ring between two kerbs, the paving inside it and the footstep in which the post
turns."""
from horse_mill.sizes import *
from parts.shared import *


def disc(surface, r0, r1, z, sides=96):
    """A flat ring seen only from above."""
    points = [(r * math.cos(a), r * math.sin(a), z) for r in (r0, r1) for a in (2 * pi * i / sides for i in range(sides))]
    finish(raw(points, [(i, sides + i, sides + (i + 1) % sides, (i + 1) % sides) for i in range(sides)]), surface, None, 0, grain=1)


def kerb(inner, stones):
    """Dressed stones on edge, their upper corners rubbed round by hooves."""
    for i in range(stones):
        a, b, g = 2 * pi * i / stones, 2 * pi * (i + 1) / stones, .002 / inner
        high = KERB_HIGH + dice().uniform(-.006, .004)
        lines = [(inner, 0), (inner + KERB, 0), (inner + KERB, high - .030), (inner + KERB - .010, high - .008), (inner + KERB - .034, high), (inner + .034, high), (inner + .010, high - .008), (inner, high - .030)]
        n, bow, points = len(lines), 4, []
        for q in range(bow + 1):
            t = a + g + (b - a - 2 * g) * q / bow
            points += [(r * math.cos(t), r * math.sin(t), z) for r, z in lines]
        faces = [tuple(range(n)), tuple(range(bow * n + n - 1, bow * n - 1, -1))]
        faces += [(q * n + k, q * n + n + k, q * n + n + (k + 1) % n, q * n + (k + 1) % n) for q in range(bow) for k in range(1, n)]
        mesh = raw(points, faces)
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        finish(mesh, "stone_cut", None, .004, rounds=1, sharp=40, grain=2)


def paving():
    """Flags in two rings round the footstep."""
    for r0, r1, count, off in ((.46, 1.26, 12, 0), (1.26, INNER - .002, 24, .5)):
        for i in range(count):
            a, b = 2 * pi * (i + off) / count, 2 * pi * (i + 1 + off) / count
            g, up = .003, .058 + dice().uniform(-.005, .003)
            low = [(r * math.cos(t), r * math.sin(t)) for r, turns in ((r0 + g, (0, .5, 1)), (r1 - g, (1, .5, 0))) for t in (a + g / r + (b - a - 2 * g / r) * q for q in turns)]
            if area(low) < 0:
                low = low[::-1]
            n = len(low)
            points = [(x, y, z) for z in (0, up) for x, y in low]
            finish(raw(points, [tuple(range(n, 2 * n))] + [(q, (q + 1) % n, (q + 1) % n + n, q + n) for q in range(n)]), "stone_cut", None, .006, rounds=1, grain=dice().choice((0, 1)))


def footstep():
    eight = 1 / math.cos(pi / 8)
    turn = turned(0, 0, pi / 8)
    lathe("stone_cut", [(0, 0), (.455, 0), (.455, .130), (.440, .150), (.360, .160), (.345, .178), (.300, .250), (.285, .330), (.290, .350), (.290, .392), (.270, .420), (0, .420)], turn=turn, sides=8, edge=.007, rounds=1, sharp=25)
    lathe("iron_forged", [(.278 * eight, .352), (.298 * eight, .352), (.298 * eight, .388), (.278 * eight, .388)], turn=turn, sides=8, edge=.002, rounds=1)
    lathe("bronze", [(0, .418), (.170, .418), (.170, .432), (.158, .440), (.108, .446), (.090, .462), (.082, .520), (.084, .560), (.078, .566), (.056, .566), (.050, .556), (.0425, .540), (.0425, .500), (0, .500)], sides=36)
    for i in range(6):
        a = pi / 3 * i + pi / 6
        bolt((.140 * math.cos(a), .140 * math.sin(a), .436), None, .026)


def tub():
    """Water for the horse outside the ring: a coopered tub, with a bucket beside it."""
    a = pi * .39
    with placed((4.22 * math.cos(a), 4.22 * math.sin(a), 0), turned(0, 0, a)):
        staves, high = 18, .46
        line = lambda t: .275 + .045 * t
        for i in range(staves):
            q, g = 2 * pi * i / staves, .001
            ends = []
            for z, t in ((.012, 0), (high, 1)):
                r, w = line(t), math.tan(pi / staves)
                ends += [(r, -r * w + g, z), (r, r * w - g, z), (r - .022, (r - .022) * w - g, z), (r - .022, g - (r - .022) * w, z)]
            finish(raw(ends, [(3, 2, 1, 0), (4, 5, 6, 7)] + [(k, (k + 1) % 4, (k + 1) % 4 + 4, k + 4) for k in range(4)]), "oak", turned(0, 0, q), .002, rounds=1, grain=2)
        for z in (.075, .345):
            k = 1 / math.cos(pi / 36)
            r0, r1 = (line((z + d) / high) * k for d in (-.017, .017))
            lathe("iron_forged", [(r0 + .001, z - .017), (r0 + .006, z - .017), (r1 + .006, z + .017), (r1 + .001, z + .017)], sides=36)
        plate("iron_forged", circle(.288, 24), .004, (0, 0, .385), edge=0)
        with placed((-.06, -.50, 0)):           # the bucket
            n = 12
            for i in range(n):
                w = math.tan(pi / n)
                ends = [p for z, r in ((.0, .098), (.235, .124)) for p in ((r, -r * w + .0008, z), (r, r * w - .0008, z), (r - .013, (r - .013) * w, z), (r - .013, -(r - .013) * w, z))]
                finish(raw(ends, [(3, 2, 1, 0), (4, 5, 6, 7)] + [(k, (k + 1) % 4, (k + 1) % 4 + 4, k + 4) for k in range(4)]), "oak", turned(0, 0, 2 * pi * i / n), .0015, rounds=1, grain=2)
            plate("oak", circle(.092, 16), .012, (0, 0, .022), edge=0)
            for z, r in ((.045, .1075), (.190, .1235)):
                lathe("iron_forged", [(r, z - .011), (r + .003, z - .011), (r + .005, z + .011), (r + .002, z + .011)], sides=24)
            sweep("iron_forged", [(.124 * math.cos(t), .030 * math.sin(t) + .05 * math.sin(t), .222 + .105 * math.sin(t)) for t in (pi * i / 14 for i in range(15))], .0045, round_=0)
            for s in (-1, 1):
                box("iron_forged", (.006, .028, .060), (s * .1235, 0, .215), edge=.001, rounds=1)


def make():
    tub()
    r0, r1 = INNER + KERB - .01, OUTER + .01
    lathe("earth", [(r0, 0), (r1, 0), (r1, FLOOR), (r0, FLOOR), (r0, 0)], sides=96, edge=0)
    kerb(INNER, 28)
    kerb(OUTER, 40)
    paving()
    footstep()

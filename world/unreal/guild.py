"""What the old guild of builders left in the land: a great stone gear, a broken arch, a boundary
stone. Shapes only, x north, y up, z east in metres, each around its own foot. Their picture is the
picture `stonework`, laid on from the nearest side; red in the corners' colour says how much moss.

Two shapes return everywhere in the guild's work: the gear, with a multiple of twelve teeth, and
the pointed arch.
"""
import numpy as np

from trees import unit, wobble

PICTURE = 1.7      # metres


def dressed(p, tri, seed, worn=.02):
    """Wears the stone, and gives it normals, a place in the picture and moss."""
    p = p + unit(p - p.mean(0)) * (wobble(p * 1.1, seed) * worn + wobble(p * 4.3, seed + 1) * worn * .45)[:, None]
    face = np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]])
    size = np.linalg.norm(face, axis=1)
    p, tri, face = p, tri[size > 1e-9], face[size > 1e-9]
    # Every face that turns another way takes the picture from another side, with corners of its own.
    side = np.abs(face).argmax(1)
    key = tri * 3 + side[:, None]
    used, index = np.unique(key, return_inverse=True)
    index = index.reshape(-1, 3)
    corner, axis = used // 3, used % 3
    # The light runs on over them all the same, or the border between two pictures shows as teeth.
    normal = np.zeros((len(p), 3))
    for k in range(3):
        np.add.at(normal, tri[:, k], face)
    q, n = p[corner], unit(normal)[corner]
    flat = np.where(axis[:, None] == 0, q[:, [2, 1]], np.where(axis[:, None] == 1, q[:, [2, 0]], q[:, [0, 1]]))
    moss = np.clip(n[:, 1] * 1.1 + wobble(q * 1.7, seed + 2) * .7 - .05 + .35 * np.exp(-np.maximum(q[:, 1], 0) / .35), 0, 1)
    c = np.stack([moss, np.ones(len(q)), np.zeros(len(q)), np.zeros(len(q))], 1)
    return dict(p=q, n=n, uv=flat / PICTURE * [1, -1], i=index, c=c)


def slab(edge, relief, thick, seed, around=1080, rings=240):
    """A standing stone, cut from both sides: `edge(angle)` is its outline seen from the middle,
    `relief(x, y)` how deep the front lies at a place, in metres."""
    a = np.arange(around) / around * 2 * np.pi
    far = edge(a)
    t = np.linspace(0, 1, rings) ** .85
    # Rings stay round and end where the outline cuts them, so that nothing cut into the face is pulled along.
    r = np.minimum(far, t[:, None] * far.max())
    x, y = (r * f(a) for f in (np.cos, np.sin))
    # The rim is rounded off where the chisel stopped.
    rim = np.clip(1 - (far - r) / .05, 0, 1) ** 2 * .035
    front = np.stack([x, y, thick / 2 - relief(x, y) - rim], -1)
    back = np.stack([x, y, -thick / 2 + relief(x, y) * .35 + rim], -1)[::-1]
    steps = np.linspace(0, 1, 7)[1:-1, None, None]
    wall = front[-1] * (1 - steps) + back[0] * steps
    all_ = np.concatenate([front, wall, back])
    rows = len(all_)
    i, j = np.mgrid[0:rows - 1, 0:around]
    k = lambda r, c: r * around + c % around
    tri = np.concatenate([np.stack([k(i, j), k(i + 1, j), k(i + 1, j + 1)], -1).reshape(-1, 3), np.stack([k(i, j), k(i + 1, j + 1), k(i, j + 1)], -1).reshape(-1, 3)])
    return all_.reshape(-1, 3), tri


def step(a, lo, hi):
    t = np.clip((a - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def cog(x, y, r, teeth):
    """1 inside a small gear, 0 outside."""
    d, a = np.hypot(x, y), np.arctan2(y, x)
    edge = r * (1 + .16 * step(np.cos(a * teeth), -.25, .25))
    return step(edge - d, -.006, .006) * step(d - r * .42, -.006, .006)


def gear(radius=1.75, teeth=24, seed=4):
    def edge(a):
        tooth = step(np.cos(a * teeth), -.35, .1)
        r = radius * (.885 + .115 * tooth)
        # A piece has broken off, and some teeth are gone.
        broken = np.exp(-((np.angle(np.exp(1j * (a - .95)))) / .30) ** 4)
        lost = sum(np.exp(-((np.angle(np.exp(1j * (a - at)))) / .11) ** 4) for at in (2.35, 4.9, 5.7))
        jag = .045 * np.sin(a * 19) + .02 * np.sin(a * 37 + 1)
        return r * (1 - broken * (.34 + jag)) * (1 - np.clip(lost, 0, 1) * (.105 + jag * .3))

    def relief(x, y):
        d, a = np.hypot(x, y) / radius, np.arctan2(y, x)
        # Six windows shaped as pointed arches between the spokes, a sunk ring with marks, a hub.
        turn = np.angle(np.exp(1j * 6 * a)) / 6
        wide = .40 * np.sqrt(np.clip((.70 - d) / .42, 0, 1)) * step(d, .26, .30)
        window = step(wide - np.abs(turn), -.022, .03) * step(d, .27, .30) * step(.71 - d, 0, .02)
        ring = step(d, .742, .758) * step(.858 - d, 0, .016)
        marks = step(np.cos(a * 60), .45, .85) * step(d, .762, .776) * step(.835 - d, 0, .01) * (1 + .0 * a)
        hub = step(.10 - d, -.009, .009) * .16
        return window * .13 + ring * .028 - marks * ring * .022 + hub - step(.20 - d, -.01, .01) * .03

    p, tri = slab(edge, relief, .44, seed)
    p[:, 1] += radius
    # Faces north; whoever sets it turns it.
    return dressed(p[:, [2, 1, 0]], tri[:, ::-1], seed, .028)


def boundary(seed=9):
    high, wide = 1.75, .42

    def edge(a):
        # Straight sides, and a top like a pointed arch.
        c, s = np.cos(a), np.sin(a)
        best = np.full(len(a), 9.0)
        for r in np.linspace(.2, 1.3, 2200)[::-1]:
            x, y = r * c, r * s
            top = .28 + np.sqrt(np.clip((2.1 * wide) ** 2 - (np.abs(x) + 1.1 * wide) ** 2, 0, None))
            best = np.where((np.abs(x) > wide * (1 + .06 * (y < -.6))) | (y > top) | (y < -high / 2), r, best)
        return best * (1 - .03 * np.exp(-((a - .7) / .12) ** 2))

    def relief(x, y):
        frame = step(wide * .80 - np.abs(x), -.006, .006) * step(.28 + np.sqrt(np.clip((2.1 * wide * .86) ** 2 - (np.abs(x) + 1.1 * wide * .9) ** 2, 0, None)) - y, -.006, .006) * step(y, -.62, -.60)
        sign = np.maximum(cog(x, y - .17, .215, 12), step(.035 - np.hypot(x, y - .17), -.004, .004))
        bars = sum(step(.016 - np.abs(y + at), -.004, .004) * step(.20 * k - np.abs(x), -.01, .01) for at, k in ((.20, 1.0), (.29, .75), (.38, .9)))
        return frame * .035 - np.clip(sign + bars, 0, 1) * .028 * frame

    p, tri = slab(edge, relief, .30, seed, 960, 200)
    p[:, 1] += high / 2 - .25
    return dressed(p[:, [2, 1, 0]], tri[:, ::-1], seed, .02)


def block(size, seed):
    """One worn stone of about 9 by 9 corners a side."""
    m = 9
    u = np.linspace(-1, 1, m)
    a, b = np.meshgrid(u, u, indexing="ij")
    P, T = [], []
    i, j = np.mgrid[0:m - 1, 0:m - 1]
    q = (i * m + j).ravel()
    for axis in range(3):
        for sign in (-1, 1):
            face = np.zeros((m * m, 3))
            face[:, axis], face[:, (axis + 1) % 3], face[:, (axis + 2) % 3] = sign, a.ravel(), b.ravel()
            quad = np.concatenate([np.stack([q, q + m, q + m + 1], 1), np.stack([q, q + m + 1, q + 1], 1)])
            T.append((quad if sign > 0 else quad[:, ::-1]) + len(P) * m * m)
            P.append(face)
    p = np.concatenate(P)
    # Rounded corners: a cube pressed a little towards a ball.
    core = np.clip(p, -.86, .86)
    p = core + unit(p - core) * .14 * np.minimum(1, np.linalg.norm(p - core, axis=1, keepdims=True) / .14) if True else p
    p = p * np.array(size) / 2
    p = p + unit(p) * (wobble(p * 3.1 + seed, seed) * .022)[:, None]
    return p, np.concatenate(T)


def arch(seed=21):
    """A pointed gateway, its right side fallen. Seen from the south it stands across the view."""
    rng = np.random.default_rng(seed)
    P, T, many = [], [], 0
    half, deep, foot = 1.75, .85, 2.5

    def lay(at, size, turn, tip=0.0, yaw=0.0):
        nonlocal many
        p, tri = block(np.array(size) * rng.uniform(.95, 1.0, 3), int(rng.integers(1e6)))
        for ang, (i, j) in ((turn + rng.normal() * .012, (0, 1)), (tip, (1, 2)), (yaw + rng.normal() * .02, (0, 2))):
            c, s = np.cos(ang), np.sin(ang)
            p[:, i], p[:, j] = c * p[:, i] - s * p[:, j], s * p[:, i] + c * p[:, j]
        P.append(p + at + rng.normal(size=3) * .012); T.append(tri + many); many += len(p)

    for side in (-1, 1):
        y, row = -.35, 0
        while y < foot:
            h = rng.uniform(.36, .48)
            wide = 1.0 if row > 1 else 1.25
            for z in ((-deep / 4, deep / 4) if row % 2 else (0,)):
                lay([side * (half + .45), y + h / 2, z], [wide, h, deep / (2 if row % 2 else 1)], 0)
            y, row = y + h, row + 1
        # The arch is struck from the other side's foot: that makes the point.
        r, last = 2 * half + .32, np.arccos(half / (2 * half + .32))
        steps = 9
        for k in range(steps if side < 0 else 4):
            a = (k + .5) / steps * last
            lay([side * (r * np.cos(a) - half), foot + .1 + r * np.sin(a), 0], [.62, r * last / steps * .97, deep * .94], a if side > 0 else -a)
    for at, size, turn, tip, yaw in (([2.6, .10, 1.5], [.62, .45, .8], .5, .2, .6), ([1.4, .06, 1.9], [.62, .42, .75], -.9, .1, 1.9), ([3.6, .02, .9], [.95, .4, .8], .25, 0, 2.6),
                                     ([.6, .0, 1.1], [.55, .4, .7], .2, .5, .3), ([3.2, .0, 2.6], [.6, .45, .7], 1.2, .3, 1.1)):
        lay(at, size, turn, tip, yaw)
    p = np.concatenate(P)
    tri = np.concatenate(T)
    # x across the view becomes east.
    return dressed(p[:, [2, 1, 0]], tri[:, ::-1], seed, .0)


SHAPES = {"guild_gear": gear, "guild_boundary": boundary, "guild_arch": arch}

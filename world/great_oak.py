"""The great oak of the Greatwood: where its roots, its hollow and its stump lie. `blocks` stops bodies there
(build_map.py); world/unreal/old_oak.py draws the same lines. Metres from the middle of its foot, x east, z north.

Made for somebody fifteen centimetres high as much as for a grown one: three places for a workshop (the top of
the stump, the hollow trunk, the cellar below the arched root) and a way through under the roots on every side.
"""
import math

import numpy as np

SEED = 1907
MODEL = "/Game/Made/Brook/Stand/great_oak"             # where unreal/Make/brook.py puts it
# The trunk: how wide below the flare, and the hollow in it: how wide, how high, the side its mouth is on (from east
# towards north) and half the mouth's width on the ground.
TRUNK, HOLLOW, CEILING, MOUTH, HALF = 2.15, 1.50, 3.0, math.radians(211), .85
# The level ground around it; the brook runs just outside.
LEVEL = 15
# Each root: the way it goes, how far, how thick at the trunk, how high its arch stands and where along it (0: it lies).
ROOTS = [(10, 11.5, .56, 0, 0), (52, 9.0, .50, .50, .42), (88, 12.5, .60, 0, 0), (126, 8.5, .46, .36, .5), (158, 12.0, .62, .95, .40),
         (182, 10.5, .58, .85, .42), (240, 11.0, .60, .42, .5), (262, 8.0, .44, 0, 0), (292, 12.0, .58, .60, .45), (330, 9.5, .48, .30, .5)]
# Between these two the cellar lies, with a roof of smaller roots from so far to so far.
CELLAR, CELLAR_FROM, CELLAR_TO = (4, 5), 3.0, 6.4
STUMP = (-3.2, -10.2, 1.25, .62)                        # x, z, how wide, how high


def root(k, many=64):
    """Its middle line, many x 3 (x east, y up, z north), and how thick it is there."""
    way, far, thick, arch, where = ROOTS[k]
    a, rng = math.radians(way), np.random.default_rng(SEED + k)
    t = np.linspace(0, 1, many)
    away = TRUNK * .55 + t * (far - TRUNK * .55)
    side = (np.sin(t * rng.uniform(3, 4.5) + k) - np.sin(k)) * .060 * far * t + np.sin(t * 11 + k) * .018 * far * t * (1 - t)
    r = thick * (1 - t) ** .75 * (1 + .10 * np.sin(t * 23 + k)) + .05
    # High on the trunk, down to the ground, over its arch and at last under the earth.
    lies = 3.1 * np.exp(-t * 6.5) + r * .30 - 5.5 * np.maximum(0, t - .74) ** 1.4
    near = np.exp(-((t - where) / .19) ** 2) if arch else 0
    over = (arch + r * .9 + 1.5) * near - 1.5 if arch else lies
    y = np.log(np.exp(lies * 5) + np.exp(over * 5)) / 5 - (0 if arch else np.log(2) / 5)
    return np.stack([np.cos(a) * away - np.sin(a) * side, y, np.sin(a) * away + np.cos(a) * side], 1), r


def mouth(y):
    """Half the width of the hollow's mouth at this height."""
    return HALF * np.sqrt(np.clip(1 - (np.asarray(y, float) / 2.7) ** 2.2, 0, 1))


def cellar_roof():
    """The small roots across the cellar: (line, thickness) each."""
    (a, _), (b, _) = (root(k) for k in CELLAR)
    rng, out = np.random.default_rng(SEED + 50), []
    far = [np.hypot(v[:, 0], v[:, 2]) for v in (a, b)]
    for d in np.linspace(CELLAR_FROM, CELLAR_TO, 15):
        p, q = (np.array([np.interp(d + rng.uniform(-.15, .15), f, v[:, i]) for i in range(3)]) for f, v in zip(far, (a, b)))
        t = np.linspace(0, 1, 9)[:, None]
        line = p + (q - p) * t + np.array([0, 1, 0]) * (np.sin(t * np.pi) * rng.uniform(-.02, .10) + .10)
        out.append((line, rng.uniform(.07, .13) * (1 + .15 * np.sin(t[:, 0] * 9 + d))))
    return out


def blocks(t):
    """All that is solid, as small upright boxes (a `Thing` of places_blocks.py)."""
    def along(line, r, every):
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        for d in np.arange(every / 2, far[-1], every):
            x, y, z = (np.interp(d, far, line[:, i]) for i in range(3))
            w = np.interp(d, far, r) * .86
            if y + w > .06:
                # What nearly lies leaves no crack to get a foot into.
                low = -.4 if y - w < .10 else y - w
                t.box("crag", x - w, z - w, x + w, z + w, low, y + w)

    # The trunk's wall, and above the hollow all of it.
    many = 32
    for k in range(many):
        a = (k + .5) / many * math.tau
        off = abs((a - MOUTH + math.pi) % math.tau - math.pi)
        x, z, w = math.cos(a) * (HOLLOW + .38), math.sin(a) * (HOLLOW + .38), .26
        for low, high in ((-.4, .5), (.5, 1.0), (1.0, 1.5), (1.5, CEILING)):
            if off * (HOLLOW + .38) > float(mouth(max(low, 0))) + w * .8:
                t.box("crag", x - w, z - w, x + w, z + w, low, high)
    for y in range(3, 9):
        t.box("crag", -1.6, -1.6, 1.6, 1.6, CEILING if y == 3 else y, y + 1)
    for k in range(len(ROOTS)):
        line, r = root(k)
        out = np.hypot(line[:, 0], line[:, 2]) > HOLLOW + .5
        along(line[out], r[out], .34)
    for line, r in cellar_roof():
        along(line, r, .30)
    x, z, wide, high = STUMP
    for a, b in ((1, .38), (.92, .70), (.70, .92), (.38, 1)):
        t.box("ledge", x - wide * a * .95, z - wide * b * .95, x + wide * a * .95, z + wide * b * .95, -.4, high)

#!/usr/bin/env python3
"""Builds the map pack: turns the 16 m planning map into land with a height every 2 m.

    python3 world/build_map.py OUT.ffmap [--plan FOLDER]

It runs the planning tool (docs/plan/world-art/map/tools), adds detail, carves rivers,
lays roads, plants trees and writes the pack described in crates/terrain/PACK.md.
Needs numpy and scipy. Takes four minutes, most of them to see that everybody gets
everywhere and out again. The pack is over 1 MB and never goes into git; `world/map.json`
holds the hash of the one that everybody uses.
"""
import argparse
import heapq
import json
import math
import pathlib
import subprocess
import sys
import tempfile

import numpy as np
from scipy.ndimage import distance_transform_edt, label, minimum_filter
from scipy.spatial import cKDTree

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "world"))
import pack
import caves  # noqa: E402
import great_oak  # noqa: E402
import marks  # noqa: E402
import mountains  # noqa: E402
import places_blocks  # noqa: E402
import small_places  # noqa: E402
import yard_blocks  # noqa: E402

SIZE, CELL, COARSE = 8192, 2, 16
# Metres east and north of every start: where the guard to practise with stands.
SPARRING = (-24, 30)
N = SIZE // CELL
LAKE = 12.0
GROUND = {name: i for i, name in enumerate(pack.GROUNDS)}
PROP = {name: i for i, name in enumerate([p[0] for p in pack.PROPS] + pack.BUSHES)}
# Bushes to pick, for each kind: how many of 1000 squares of 4 m have one where it likes everything; how well it likes
# woods, open land, heath and marsh; how well each region; its drifts, so many metres wide, and which share of the land they take; its size.
BUSHES = {
    "hazel": (640, (1, .40, .35, .15), {"iron_hills": .8, "stonevale": 1, "dyers_meadow": 1, "tar_marsh": .4}, 26, .34, (70, 136)),
    "bramble": (660, (.9, .40, .75, .30), {"iron_hills": .9, "stonevale": 1, "dyers_meadow": .9, "tar_marsh": .7}, 15, .36, (80, 161)),
    "shrub": (330, (.7, .8, .8, .35), {"iron_hills": .7, "stonevale": 1, "dyers_meadow": 1, "tar_marsh": .6}, 17, .40, (85, 161)),
}
# Share of the land under trees, and how many of them stand on a wooded square.
LOOK = {
    "iron_hills": {"trees": .24, "pine": .8, "ground": "grass", "patch": "red_rock", "patches": .30},
    "stonevale": {"trees": .10, "pine": .1, "ground": "grass", "patch": "pale_rock", "patches": .34},
    "dyers_meadow": {"trees": .10, "pine": .0, "ground": "grass", "patch": "flowers", "patches": .48},
    "tar_marsh": {"trees": .16, "pine": .2, "ground": "grass", "patch": "marsh", "patches": .55},
    "greatwood": {"trees": .62, "apart": .30, "pine": .25, "ground": "forest", "patch": "grass", "patches": .25},
    None: {"trees": .24, "pine": .6, "ground": "heath", "patch": "grass", "patches": .12},
}
ROAD_HALF, ROAD_SHOULDER = 2.6, 11.0
# The causeway to the island town: from how far out to how far in it runs, and how high above the lake.
CAUSEWAY_FROM, CAUSEWAY_TO, CAUSEWAY_UP = 860, 200, 1.5
RIVER_HALF = 14.0
FORD_DEPTH = .35
FAR = 1e6
# Sixteen directions: with eight, a path can't climb a steep hill in bends.
WAYS_ON = [(a, b) for a in range(-2, 3) for b in range(-2, 3) if math.gcd(a, b) == 1]


def measure(metres):
    """For another map than the big one: how long its sides are."""
    global SIZE, N
    SIZE, N = metres, metres // CELL


def smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Noise:
    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)

    def __call__(self, metres):
        """Smooth random hills of about this size, with spread 1."""
        step = max(1, int(metres / CELL / 5))        # large hills don't need the fine grid
        n = -(-N // step)
        drawn = self.rng.standard_normal((n, n), dtype=np.float32)
        # The rare far values come out of the C library's logarithm, whose last bit differs on Windows. Rounded,
        # they are the same everywhere.
        far = np.abs(drawn) > 3.65
        drawn[far] = np.round(drawn[far] * 64) / 64
        a = pack.gaussian_filter(drawn, metres / CELL / step / 2, mode="wrap")
        if step > 1:
            c = np.arange(N, dtype=np.float32) / step
            a = resample(a, c, c)
        return a / a.std()


def resample(a, rows, cols):
    """Cubic interpolation on a regular grid, one direction after the other."""
    def along(b, at):
        i = np.floor(at).astype(int)
        t = (at - i).astype(np.float32)[:, None]
        p = [b[np.clip(i + k, 0, len(b) - 1)] for k in (-1, 0, 1, 2)]
        return p[1] + .5 * t * (p[2] - p[0] + t * (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3] + t * (3 * (p[1] - p[2]) + p[3] - p[0])))
    return along(along(a.astype(np.float32), rows).T.copy(), cols).T.copy()


def index(p):
    """Grid row and column of places given as (x, z)."""
    p = np.asarray(p, dtype=float)
    q = np.clip(np.round((p + SIZE / 2) / CELL), 0, N - 1).astype(int)
    return q[..., 1], q[..., 0]


def resampled_line(points, step, soften):
    p = np.asarray(points, dtype=float)
    keep = np.r_[True, pack.hypot(*np.diff(p, axis=0).T) > .01]
    p = p[keep]
    along = np.r_[0, np.cumsum(pack.hypot(*np.diff(p, axis=0).T))]
    n = max(2, int(along[-1] / step) + 1)
    at = np.linspace(0, along[-1], n)
    line = np.stack([np.interp(at, along, p[:, i]) for i in (0, 1)], 1)
    if soften:
        line = pack.gaussian_filter1d(line, soften / step, axis=0, mode="nearest")
        ends = smooth(0, soften * 2, np.minimum(at, at[-1] - at))[:, None]
        line = line * ends + np.stack([np.interp(at, along, p[:, i]) for i in (0, 1)], 1) * (1 - ends)
    return line


def nearest(points, values, reach):
    """Distance in metres to the nearest of the points, and that point's value; FAR beyond `reach`."""
    far = np.ones((N, N), bool)
    value = np.zeros((N, N), np.float32)
    r, c = index(points)
    far[r, c] = False
    value[r, c] = values
    d, (a, b) = distance_transform_edt(far, return_indices=True)
    d = (d * CELL).astype(np.float32)
    return np.where(d <= reach, d, FAR), value[a, b]


def discs(shape_points, radius):
    """True within `radius` metres of any of the places."""
    out = np.zeros((N, N), bool)
    k = int(radius / CELL) + 1
    oz, ox = np.ogrid[-k:k + 1, -k:k + 1]
    disc = pack.hypot(oz, ox) * CELL <= radius
    for r, c in zip(*index(shape_points)):
        r0, r1, c0, c1 = max(0, r - k), min(N, r + k + 1), max(0, c - k), min(N, c + k + 1)
        out[r0:r1, c0:c1] |= disc[r0 - r + k:r1 - r + k, c0 - c + k:c1 - c + k]
    return out


def carve_brooks(h, shaped):
    """Cuts narrow brooks that always run down. Gives back the land, the distance to a brook and its level."""
    points, levels = [], []
    yard = shaped["yard"]
    for brook in shaped["brooks"]:
        line = resampled_line(brook["points"], 1, 4)
        # Smoothing rounds the bends, but at the water wheels the channel has to be straight.
        wheels = []
        for straight in yard["channels"]:
            inside = (line[:, 1] < straight["from"][1]) & (line[:, 1] > straight["to"][1])
            inside &= np.abs(line[:, 0] - straight["from"][0]) < 3
            line[inside, 0] = straight["from"][0]
            wheels.append((np.flatnonzero(inside), straight["level"]))
        r, c = index(line)
        low = pack.gaussian_filter1d(h[r, c], 12) - .7
        # Only the brook of the yard runs past its wheels.
        if all(len(at) for at, _ in wheels):
            first, last = wheels[0][0][0], wheels[-1][0][-1]
            low[:first] = np.maximum(low[:first], wheels[0][1])
            low[first:last + 1] = np.interp(np.arange(first, last + 1), np.concatenate([w for w, _ in wheels]),
                                            np.concatenate([np.full(len(w), level) for w, level in wheels]))
            low[last:] = np.minimum(low[last:], wheels[-1][1])
        points.append(line)
        levels.append(np.minimum.accumulate(low))
    line, level_at = np.concatenate(points), np.concatenate(levels)
    # Exact distances: a brook is hardly wider than the 2 m between two heights.
    near = nearest(line, level_at, 63)[0] < FAR
    r, c = np.nonzero(near)
    away, i = cKDTree(line).query(np.stack([c, r], 1) * float(CELL) - SIZE / 2)
    d, level = np.full((N, N), FAR, np.float32), np.zeros((N, N), np.float32)
    d[near], level[near] = away, level_at[i]
    # Water is kept and drawn in squares of 8 m. The bed follows that, or a steep brook comes and goes.
    level = np.where(d < 45, between(level[::4, ::4], 4), level)
    bank = level + .25 + np.maximum(0, d - 3) * .03
    h = np.where(near & (d < 16), np.maximum(h, bank), h)
    h = np.where(near, np.minimum(h, level + .25 + np.maximum(0, d - 3) * .55), h)
    bed = level - .6 + .85 * smooth(1.3, 3, d)
    x, z = np.arange(N) * CELL - SIZE / 2, np.arange(N)[:, None] * CELL - SIZE / 2
    h = np.where(outside(yard["level"], *in_yard(shaped, x, z)) == 0, yard["height"], h)
    return np.where(d < 3, np.minimum(h, bed), h), d, level


def between(a, step):
    """From a coarse grid to a fine one by two flat triangles a square, as the simulation reads it."""
    a = np.pad(a, (0, 1), mode="edge")
    at = np.arange(N)
    whole, t = at // step, (at % step / step).astype(np.float32)
    v, u, r, c = t[:, None], t[None, :], whole[:, None], whole[None, :]
    low, high = a[r, c], a[r + 1, c + 1]
    return np.where(u >= v, low + (a[r, c + 1] - low) * u + (high - a[r, c + 1]) * v, low + (a[r + 1, c] - low) * v + (high - a[r + 1, c]) * u)


def heights_at(h, x, z):
    """The ground at a place in metres: two flat triangles a square, as the simulation reads it."""
    c, r = (x + SIZE / 2) / CELL, (z + SIZE / 2) / CELL
    i, j = int(r), int(c)
    v, u = r - i, c - j
    low, high = h[i, j], h[i + 1, j + 1]
    return low + (h[i, j + 1] - low) * u + (high - h[i, j + 1]) * v if u >= v else low + (h[i + 1, j] - low) * v + (high - h[i + 1, j]) * u


def level_places(h, places, water, flat=9, end=26, most=0):
    """A level ledge under each place, `flat` metres to all sides, then a slope. Never under water.
    Where the land differs less than `most` metres there, it stays as it is."""
    k = end // CELL
    oz, ox = np.ogrid[-k:k + 1, -k:k + 1]
    d = pack.hypot(oz, ox) * CELL
    w = 1 - smooth(flat, end, d)
    h = h.copy()
    for r, c in zip(*index([(p["x"], p["z"]) for p in places])):
        around = np.s_[r - k:r + k + 1, c - k:c + k + 1]
        here, top = h[around][d < flat], water[around][d < flat].max()
        if np.ptp(here) > most or here.min() < top + .3:
            h[around] = h[around] * (1 - w) + max(np.median(here), top + .8) * w
    return h


def lines_to_keep_off(plan, shaped):
    """Points along the roads and along the water that runs."""
    roads = [resampled_line(r["points"], 2, 22) for r in plan["routes"] if r["kind"] == "cart" and r["possible"]]
    rivers = [resampled_line(r, 2, 30) for r in plan["rivers"]]
    rivers += [resampled_line(b["points"], 2, 4) for b in shaped["brooks"]]
    return cKDTree(np.concatenate(roads)), cKDTree(np.concatenate(rivers))


def move_off_the_ways(plan, shaped, h, water):
    """Something is built at every place, so none may lie on a road or in a river."""
    roads, rivers = lines_to_keep_off(plan, shaped)
    veins = cKDTree([(v["x"], v["z"]) for v in plan["veins"]])

    def good(x, z, aside):
        row, col = index((x, z))
        return (roads.query((x, z))[0] >= aside and rivers.query((x, z))[0] >= 40 and veins.query((x, z))[0] >= 45
                and h[row, col] > water[row, col] + 1
                and all(math.hypot(x - s["x"], z - s["z"]) > s["pad_m"] * 1.4 for s in plan["sites"]))

    turns = [math.tau * k / 16 for k in range(16)]
    for p in plan["places"] + plan["raid_camps"]:
        # A cave is wide: no road may run into its hill.
        aside = caves.REACH + 6 if p.get("kind") == "cave" else 14
        near = [(p["x"], p["z"])] + [(round(p["x"] + d * math.sin(a)), round(p["z"] + d * math.cos(a)))
                                     for d in range(8, 160, 8) for a in turns]
        p["x"], p["z"] = next((q for q in near if good(*q, aside)), near[0])


def taken(plan, villages):
    """Where the smaller places may not lie: x, z and how far to keep off."""
    return ([(v["x"], v["z"], 45) for v in plan["veins"]] + [(s["x"], s["z"], s["pad_m"] * 1.4) for s in plan["sites"]]
            + [(p["x"], p["z"], 110) for p in plan["places"] + plan["raid_camps"] + plan["lands"]["visitor_gates"]]
            + [(v["x"], v["z"], 160) for v in villages])


def place_villages(plan, shaped, h, water, many=10):
    """Villages on gentle dry land, near a road and far from everything else."""
    roads, rivers = lines_to_keep_off(plan, shaped)
    veins = cKDTree([(v["x"], v["z"]) for v in plan["veins"]])
    others = cKDTree([(p["x"], p["z"]) for p in plan["places"] + plan["raid_camps"] + plan["lands"]["visitor_gates"]])
    yard = shaped["yard"]
    rng = np.random.default_rng(plan["seed"] + 6000)
    found = []
    for _ in range(200000):
        x, z = (int(v) for v in rng.integers(-3600, 3600, 2))
        if not (1000 < math.hypot(x, z) < 3900 and 45 <= roads.query((x, z))[0] <= 400 and rivers.query((x, z))[0] >= 90):
            continue
        if (veins.query((x, z))[0] < 85 or others.query((x, z))[0] < 120 or math.hypot(x - yard["x"], z - yard["z"]) < 260
                or any(math.hypot(x - s["x"], z - s["z"]) < s["pad_m"] * 1.5 + 60 for s in plan["sites"])
                or any(math.hypot(x - v["x"], z - v["z"]) < 850 for v in found)):
            continue
        row, col = index((x, z))
        around = np.s_[row - 16:row + 17, col - 16:col + 17]
        if np.ptp(h[around]) > 12 or h[around].min() < water[around].max() + 1:
            continue
        found.append({"x": x, "z": z})
        if len(found) == many:
            return found
    raise SystemExit(f"only {len(found)} of {many} villages found room")


class Walks:
    """Where a body gets to, by the rules of the simulation: down everywhere, up only on slopes below 45 degrees.
    crates/terrain/tests/playable.rs checks the finished map by the same rules, with its trees and rocks."""
    steepest = .97, 1.01                             # to get out and to get in: no rounding may hide a trap

    def __init__(self, h, water):
        h = np.round(h, 2)
        out, into = (self.free(h, (steep * CELL) ** 2) for steep in self.steepest)
        self.ways = [(step, one, two) for (step, one), (_, two) in zip(out, into)]
        self.dry = (h > water - 1.05).ravel()

    @staticmethod
    def free(h, most):
        """From a point, how far on in memory lies the next, and is the way there free?"""
        rise = lambda a, b: a * a + b * b <= most
        low, east, north, far = h[:-1, :-1], h[:-1, 1:], h[1:, :-1], h[1:, 1:]
        right, left = np.zeros((2, N, N), bool)      # the two triangles of a square: is it gentle?
        right[:-1, :-1] = rise(east - low, far - east)
        left[:-1, :-1] = rise(far - north, north - low)
        gentle = [right.copy(), left.copy(), right | left]
        gentle[0][1:] |= left[:-1]
        gentle[1][:, 1:] |= right[:, :-1]
        ways = []
        for (r, c), easy in zip(((0, 1), (1, 0), (1, 1)), gentle):
            there = np.full((N, N), -FAR, np.float32)
            there[:N - r, :N - c] = h[r:, c:]
            back = np.full((N, N), -FAR, np.float32)
            back[r:, c:] = h[:N - r, :N - c]
            before = np.zeros((N, N), bool)
            before[r:, c:] = easy[:N - r, :N - c]
            ways.append((r * N + c, ((easy | (there <= h)) & (there > -FAR)).ravel()))
            ways.append((-r * N - c, ((before | (back <= h)) & (back > -FAR)).ravel()))
        return ways

    def reach(self, first, back=False, wade=False, taken=None, sure=False):
        """Everything that can be reached from a point, `sure` or perhaps, or from where that point surely can be reached."""
        found = np.zeros(N * N, bool) if not wade else ~self.dry
        if taken is not None:
            found |= taken.ravel()
        found[first] = True
        at = np.array([first])
        while len(at):
            new = []
            for step, out, into in self.ways:
                free = out if back or sure else into
                to = at - step if back else at[free[at]] + step
                if back:
                    to = to[(to >= 0) & (to < N * N)]
                    to = to[free[to]]
                to = to[~found[to]]
                found[to] = True
                new.append(to)
            at = np.concatenate(new)
        if wade:
            found &= self.dry
        return found.reshape(N, N)


def gentle_beds(h, water):
    """Under water the ground rises gently to the shore, so that nobody who falls in is caught there."""
    top = np.minimum(h, water - 1)                   # what lies higher is shore and keeps its shape
    wet = h < water - 1
    for _ in range(200):
        before = top
        top = top.copy()
        for a, b, far in ((0, 1, 1), (1, 0, 1), (1, 1, math.sqrt(2)), (1, -1, math.sqrt(2))):
            for s in (1, -1):
                np.maximum(top, np.roll(before, (s * a, s * b), (0, 1)) - .6 * far * CELL, out=top)
        if np.abs(top - before)[wet].max() < .01:
            break
    return np.where(wet, top, h)


def lowest_places(h, groups):
    """The lowest point of each group, the first of equals. scipy's minimum_position leaves equals in the order of an
    unstable sort, which is another one on Windows."""
    at = np.flatnonzero(groups)
    at = at[np.lexsort((h.ravel()[at], groups.ravel()[at]))]
    at = at[np.r_[True, np.diff(groups.ravel()[at]) != 0]] if len(at) else at
    return list(zip(*(v.tolist() for v in np.unravel_index(at, h.shape))))


def ways_out(h, places, water, home):
    """Changes the land until everything can be reached on foot and nobody is ever stuck."""
    first = int(np.ravel_multi_index([int(v[0]) for v in index([home])], (N, N)))
    cut = np.zeros((N, N), bool)
    for turn in range(15):
        walks = Walks(h, water)
        main = walks.reach(first, wade=True, sure=True) & walks.reach(first, back=True, wade=True)
        held = walks.reach(first) & ~walks.reach(first, back=True)
        groups, count = label(held, np.ones((3, 3)))
        lowest = lowest_places(h, groups)
        lost = [(r, c) for r, c in zip(*(v.tolist() for v in index(places))) if not main[r, c]]
        print(f"ways out, turn {turn}: {count} places hold a body, {len(lost)} are out of reach", file=sys.stderr)
        if not count and not lost:
            return h, cut
        h, new = footpaths(h, lost + [tuple(map(int, p)) for p in lowest], water, main)
        h = gentle_beds(h, water)                    # a causeway has sides under water
        cut |= new
    raise SystemExit("the land still has places where a body is caught or never gets to")


def closes_the_way(h, water, props, home, places=()):
    """Which trees and rocks have to go, because someone would be caught between them and a crag, or because they
    close the only way to a place."""
    first = int(np.ravel_multi_index([int(v[0]) for v in index([home])], (N, N)))
    walks = Walks(h, water)
    half = np.array([p[1] for p in pack.PROPS])[props[:, 0]] * props[:, 4] / 1e5 + .3001     # no rounding decides
    x, z = props[:, 1] / 100 / CELL, props[:, 2] / 100 / CELL
    stand = cKDTree(np.stack([x, z], 1))
    gone, wide = np.zeros(len(props), bool), {}
    for _ in range(15):
        taken = np.zeros((N, N), bool)
        for a, b in ((-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 0), (0, 1), (1, -1), (1, 0), (1, 1)):
            r, c = np.rint(z).astype(int) + a, np.rint(x).astype(int) + b
            on = ~gone & (np.abs(r - z) * CELL <= half) & (np.abs(c - x) * CELL <= half) & (np.minimum(r, c) >= 0) & (np.maximum(r, c) < N)
            taken[r[on], c[on]] = True
        back = walks.reach(first, back=True, taken=taken)
        held = walks.reach(first, taken=taken) & ~back & ~taken
        main = walks.reach(first, taken=taken, wade=True, sure=True) & walks.reach(first, back=True, taken=taken, wade=True) & ~taken
        lost = [(r, c) for r, c in (zip(*(v.tolist() for v in index(places))) if len(places) else ()) if not main[max(0, r - 1):r + 2, max(0, c - 1):c + 2].any()]
        if not held.any() and not lost:
            return gone
        if held.any():
            r, c = np.nonzero(held)
            gone |= cKDTree(np.stack([c, r], 1)).query(np.stack([x, z], 1), distance_upper_bound=4 / CELL)[0] < FAR
        for r, c in lost:                            # twice as wide around it each time, until a way is free
            wide[r, c] = 2 * wide.get((r, c), 4)
            gone[stand.query_ball_point((c, r), wide[r, c] / CELL)] = True
    raise SystemExit(f"someone is still caught between rocks, or never gets to {len(lost)} places")


def footpaths(h, places, water, main):
    """Cuts paths, never steeper than 3 in 5, from places (row, column) to the main land."""
    step = 4                                         # searches on squares of 8 m
    steepest = .6
    wanted = []
    goals = minimum_filter(main, 3)[::step, ::step].copy()
    low, level = h[::step, ::step], water[::step, ::step] + .5
    deep = low < level - 1.5
    low = np.where(deep, level, low)
    for r, c in places:
        first = (r // step, c // step)
        best, before, queue, end = {first: 0.0}, {}, [(0.0, first)], None
        while queue:
            cost, at = heapq.heappop(queue)
            if cost > best[at]:
                continue
            if goals[at] and cost > 0:
                end = at
                break
            for a, b in WAYS_ON:
                to = (at[0] + a, at[1] + b)
                if not (0 <= to[0] < len(low) and 0 <= to[1] < len(low)):
                    continue
                far = math.hypot(a, b) * step * CELL
                climb = abs(low[to] - low[at]) / far
                # Through deep water only where nothing else leads there: a low causeway.
                new = cost + far * (1 + 150 * max(0, climb - steepest * .8) + 40 * deep[to])
                if new < best.get(to, FAR):
                    best[to], before[to] = new, at
                    heapq.heappush(queue, (new, to))
        way = [end]
        while way[-1] != first:
            way.append(before[way[-1]])
        line = resampled_line([(q * step * CELL - SIZE / 2, p * step * CELL - SIZE / 2) for p, q in way[:-1]]
                              + [(c * CELL - SIZE / 2, r * CELL - SIZE / 2)], 1, 3)
        rr, cc = index(line)
        ground = h[rr, cc].astype(float)
        far = np.arange(len(ground)) * (pack.hypot(*np.diff(line, axis=0).T).mean() if len(line) > 1 else 1)
        # Between the lowest and the highest line that nowhere rise faster than allowed.
        under = np.minimum(np.minimum.accumulate(ground - steepest * far) + steepest * far,
                           (np.minimum.accumulate((ground + steepest * far)[::-1]))[::-1] - steepest * far)
        over = np.maximum(np.maximum.accumulate(ground + steepest * far) - steepest * far,
                          (np.maximum.accumulate((ground - steepest * far)[::-1]))[::-1] + steepest * far)
        # It has to start level with the land it comes from.
        level_at = np.clip((under + over) / 2, ground[0] - steepest * far, ground[0] + steepest * far)
        level_at = np.maximum(level_at, water[rr, cc] + .5)
        for (q, p), level in zip(line, level_at):
            wanted.append((q, p, level))
        for p, q in way:
            goals[p, q] = True
    near = np.full((N, N), FAR)
    if wanted:
        q, p, level = np.array(wanted).T
        line = np.stack([q, p], 1)
        rr, cc = np.nonzero(nearest(line, level, 14)[0] < FAR)
        away, i = cKDTree(line).query(np.stack([cc, rr], 1) * float(CELL) - SIZE / 2)
        w = 1 - smooth(3, 9, away)                   # exact, or the path itself gets steps
        near[rr, cc] = away
        h = h.copy()
        h[rr, cc] = h[rr, cc] * (1 - w) + level[i] * w
    return h, near < 4


def in_yard(shaped, x, z):
    """Metres east and south of the middle of the yard."""
    return x - shaped["yard"]["x"], shaped["yard"]["z"] - z


def outside(box, x, z):
    """Distance in metres to a box given as west, north, east, south."""
    return pack.hypot(np.maximum(np.maximum(box[0] - x, x - box[2]), 0), np.maximum(np.maximum(box[1] - z, z - box[3]), 0))


def shape_yard(h, shaped, x, z, noise):
    """Levels the yard, with a wooded rise behind its wall."""
    yard = shaped["yard"]
    e, s = in_yard(shaped, x, z)
    d = outside(yard["level"], e, s)
    north = np.maximum(0, -s - 26)
    rise = 11 * smooth(0, 75, north) * (1 - smooth(110, 230, north)) * (1 - smooth(60, 150, np.abs(e)))
    h = h + rise * (1 + .06 * noise(26))
    w = 1 - smooth(1, 34, d)
    w = np.where(north > 0, np.minimum(w, 1 - smooth(0, 14, north)), w)
    # Around the level ground the meadow still has hollows to lie in.
    swell = smooth(2, 9, d) * (.20 * noise(24) + .09 * noise(9))
    return h * (1 - w) + (yard["height"] + swell) * w


def tread(h, shaped, brook_d, veins, noise):
    """Hollows and humps of a hand's height where the yard is level, none near water or ore, or nothing built there stands."""
    yard = shaped["yard"]
    x = z = np.arange(N, dtype=np.float32) * CELL - SIZE / 2
    x, z = x[None, :], z[:, None]
    w = 1 - smooth(2, 12, outside(yard["level"], *in_yard(shaped, x, z)))
    w = w * smooth(6, 10, brook_d)
    iron = yard["iron_ground"]
    e, s = in_yard(shaped, x, z)
    w *= smooth(iron[2], iron[2] + 5, pack.hypot(e - iron[0], s - iron[1]))
    for a, b in veins:
        w *= smooth(14, 22, pack.hypot(x - a, z - b))
    return h + w * (.11 * noise(11) + .06 * noise(5))


def build(plan_dir, variant=0):
    """`variant`: another land for a private world. It draws hills, crags, villages, small places, plants and finds anew;
    what the plan fixes, the rim and the start yard stay. 0 is the shared land."""
    shaped = json.load(open(ROOT / "world/shaped.json"))
    plan = json.load(open(plan_dir / "map.json"))
    fixed = plan["seed"]
    plan["seed"] = fixed + 100_003 * variant
    coarse = np.load(plan_dir / "heights_cm.npy").astype(np.float32) / 100
    home = np.load(plan_dir / "home_land.npy")
    regions = plan["regions"]
    noise = Noise(plan["seed"] + 1000)
    axis = np.arange(N, dtype=np.float32) * CELL - SIZE / 2
    x, z = axis[None, :], axis[:, None]
    r = pack.hypot(x, z)
    at = (np.arange(N) * CELL) / COARSE - .5
    h = resample(coarse, at, at)

    # The building land at the edge lay up to 170 m above all about it and stood there like tables. Now the mountains
    # are high and it lies among them.
    outer = np.zeros((N, N), np.float32)
    for s in plan["sites"]:
        if s["id"].startswith("border_"):
            outer = np.maximum(outer, 1 - smooth(s["pad_m"] * 1.1, s["pad_m"] * 1.1 + 380, pack.hypot(x - s["x"], z - s["z"])))
    # Not at the first yard: its brook has a fixed height and must not end up above the land.
    outer *= smooth(110, 300, pack.hypot(x - shaped["yard"]["x"], z - shaped["yard"]["z"]))
    h = np.where(h > 100, h - (h - 100) * .6 * outer, h)

    # Where something will be built the ground stays gentle.
    calm = np.zeros((N, N), np.float32)
    for s in plan["sites"]:
        d = pack.hypot(x - s["x"], z - s["z"])
        calm = np.maximum(calm, 1 - smooth(s["pad_m"] * .8, s["pad_m"] * 1.7, d))
    high = smooth(2650, 3350, r) * smooth(60, 160, h)
    rough = 1 - .85 * calm
    medium = noise(70)
    h += rough * (1.5 * medium + .55 * noise(26) + .16 * noise(9))
    h += high * (1 - calm) * (9 * (1 - 1.6 * np.abs(noise(120))) + 3.5 * (1 - 1.6 * np.abs(noise(48))))

    # The rim is mountains. What has its place there gets a shelf at the height where it comes to lie.
    keep = np.concatenate([resampled_line(route["points"], 4, 22) for route in plan["routes"] if route["possible"]]
                          + [resampled_line(river, 4, 30) for river in plan["rivers"]])
    still = nearest(keep, np.zeros(len(keep)), 60)[0] - 24
    for s in plan["sites"]:
        still = np.minimum(still, pack.hypot(x - s["x"], z - s["z"]) - s["pad_m"] * 1.02)
    # So does the first yard with its iron and its brook.
    still = np.minimum(still, pack.hypot(x - shaped["yard"]["x"], z - shaped["yard"]["z"]) - 95)
    shelf = np.full((N, N), FAR, np.float32)
    for p, wide in ([(p, caves.REACH if p.get("kind") == "cave" else mountains.SHELF["place"]) for p in plan["places"] + plan["raid_camps"]]
                    + [(v, mountains.SHELF["vein"]) for v in plan["veins"]]):
        near_it = tuple(slice(max(0, int((p[k] + SIZE / 2 - 200) / CELL)), int((p[k] + SIZE / 2 + 200) / CELL)) for k in ("z", "x"))
        shelf[near_it] = np.minimum(shelf[near_it], pack.hypot(axis[near_it[1]][None, :] - p["x"], axis[near_it[0]][:, None] - p["z"]) - wide)
    h, peaks = mountains.raise_up(h, r, still, shelf, Noise(fixed + 9000), resample)

    # Crags: hillsides break into steep steps with ledges between them. Where the rock is
    # softer the slope stays whole, so there is always a way up.
    own = Noise(plan["seed"] + 4000)
    gz, gx = np.gradient(pack.gaussian_filter(h[::4, ::4], 3), CELL * 4)
    hill = resample(smooth(.22, .5, pack.hypot(gx, gz)).astype(np.float32), np.arange(N) / 4, np.arange(N) / 4)
    hard = smooth(-.9, -.2, own(260) + .35 * own(60))
    ways = np.concatenate([resampled_line(route["points"], 10, 22) for route in plan["routes"] if route["possible"]]
                          + [resampled_line(brook["points"], 10, 4) for brook in shaped["brooks"]])
    hard *= smooth(20, 70, nearest(ways, np.zeros(len(ways)), 80)[0])
    for tall, part in ((46, .9), (13, .6)):
        step = h / tall + .45 * own(140) * min(1, tall / 30) + .12 * own(30) + .05 * own(9)
        whole = np.floor(step)
        cut = (whole + smooth(.62, .93, step - whole) - step) * tall
        h += cut * hill * hard * (1 - calm) * (1 - peaks) * part

    # The lake ends in a shore all round. Where the land lay lower than its water, the water broke off in steps.
    rim = np.abs(r - 975) / 45
    h = np.where(rim < 1, np.maximum(h, LAKE + 1.3 + .4 * medium - 6 * rim ** 2), h)

    # Rivers. The level runs down with the water; the banks always stand above it.
    points, levels, outlet = [], [], len(plan["rivers"]) - 1
    for i, river in enumerate(plan["rivers"]):
        line = resampled_line(river, 2, 30)
        q = pack.hypot(*line.T)
        level = np.interp(q, [640, 3000, 3700], [LAKE, 8, 0]) if i == outlet else LAKE + np.round(np.maximum(0, q - 1100) ** 1.35 * 1024) / 1024 / 750
        points.append(line)
        levels.append(level)
    river_d, river_level = nearest(np.concatenate(points), np.concatenate(levels), 90)
    inland = r > 700
    bank = river_level + .7 + np.maximum(0, river_d - RIVER_HALF - 5) * .05
    w = np.where(inland, 1 - smooth(28, 80, river_d), 0)
    h = h * (1 - w) + np.maximum(bank, np.minimum(h, bank + 3)) * w
    channel = river_level - 2 + 2.7 * smooth(RIVER_HALF - 6, RIVER_HALF + 5, river_d)
    in_channel = inland & (river_d < RIVER_HALF + 5) & (h > river_level - 2)
    h = np.where(in_channel, np.minimum(h, channel), h)

    h = shape_yard(h, shaped, x, z, Noise(fixed + 3000))
    water = np.where(inland & (river_d < RIVER_HALF + 14), river_level, np.where(r < 960, LAKE, np.where(r > 3000, 0, -FAR)))
    move_off_the_ways(plan, shaped, h, water)
    villages = place_villages(plan, shaped, h, water)
    town_at = plan["town"]
    small = small_places.choose(plan, h, water, index, *lines_to_keep_off(plan, shaped), taken(plan, villages), shaped["yard"])
    h = level_places(h, plan["places"] + plan["raid_camps"], water)
    hollows = [p for p in plan["places"] if p.get("kind") == "cave"]
    h = level_places(h, hollows, water, caves.REACH, caves.REACH + 24)
    for p in villages:
        h = level_places(h, [p], water, 30, 52)
    for p in small:
        h = level_places(h, [p], water, small_places.REACH[p["kind"]], small_places.REACH[p["kind"]] + 14)
    h = level_places(h, [town_at], water, 44, 72)
    # What digs or harvests is up to 16 m long, and a floor allows for 3.5 m of slope under it.
    h = level_places(h, plan["veins"], water, 13, 32, 2)
    h, brook_d, brook_level = carve_brooks(h, shaped)

    # Roads: a level strip that follows the land, and a shallow ford at every river.
    lines, heights = [], []
    for route in plan["routes"]:
        if route["kind"] == "cart" and route["possible"]:
            line = resampled_line(route["points"], 2, 22)
            if lines:                                # two roads side by side become one
                old = np.concatenate(lines)
                d, i = cKDTree(old).query(line)
                w = 1 - smooth(9, 26, d)[:, None]
                line = resampled_line(line * (1 - w) + old[i] * w, 2, 6)
            rr, cc = index(line)
            lines.append(line)
            heights.append(pack.gaussian_filter1d(pack.gaussian_filter(h[rr, cc], 1), 12, mode="nearest"))
    # The town lies on an island: a causeway leads there from the shore on the side of the first start.
    home_x, home_z = plan["sites"][0]["x"] - plan["town"]["x"], plan["sites"][0]["z"] - plan["town"]["z"]
    out = np.array([home_x, home_z]) / math.hypot(home_x, home_z)
    town = np.array([plan["town"]["x"], plan["town"]["z"]])
    line = resampled_line([town + out * CAUSEWAY_FROM, town + out * CAUSEWAY_TO], 2, 0)
    rr, cc = index(line)
    lines.append(line)
    heights.append(np.maximum(pack.gaussian_filter1d(pack.gaussian_filter(h[rr, cc], 1), 12, mode="nearest"), LAKE + CAUSEWAY_UP))
    road_d, road_h = nearest(np.concatenate(lines), np.concatenate(heights), 40)
    w = np.where(road_d < 40, 1 - smooth(ROAD_HALF + 1, ROAD_SHOULDER, road_d), 0)
    w = np.where((river_d < 30) | (brook_d < 9), 0, w)
    h = np.where(w > 0, h * (1 - w) + road_h * w, h)
    h = level_places(h, plan["veins"], water, 13, 32, 2)     # again, where a road passes close by
    ford = (road_d < 7) & (river_d < 30) & inland
    h = np.where(ford, np.maximum(h, river_level - FORD_DEPTH), h)
    h = np.where((road_d < 7) & (brook_d < 5), np.maximum(h, brook_level - FORD_DEPTH), h)

    # On foot everything can be reached.
    h = gentle_beds(h, water)
    start = plan["sites"][0]["x"], plan["sites"][0]["z"]
    goals = plan["places"] + plan["raid_camps"] + plan["lands"]["visitor_gates"] + plan["sites"] + plan["veins"] + villages + small
    h, cut = ways_out(h, [(p["x"], p["z"]) for p in goals], water, start)
    # Paths cut to reach one place may run over another's ledge: level what is built on again.
    h = level_places(h, plan["places"] + plan["raid_camps"], water, 11, 30)
    h = level_places(h, hollows, water, caves.REACH - 4, caves.REACH + 20)
    h, again = ways_out(h, [(p["x"], p["z"]) for p in goals], water, start)
    cut |= again
    h = tread(h, shaped, brook_d, [(v["x"], v["z"]) for v in plan["veins"]], Noise(plan["seed"] + 5100))

    # Water levels, one every 8 m, a bit wider than the water so the shore is where they cross.
    sea = discs_grow((h < 0) & (r > 3000), 24)
    lake = discs_grow((h < LAKE) & (r < 960), 24) & (r < 1000)
    river = (river_d < RIVER_HALF + 14) & inland
    level = np.full((N, N), np.nan, np.float32)
    level[brook_d < 14] = brook_level[brook_d < 14]
    level[sea] = 0
    level[river] = river_level[river]
    level[lake & ~river] = LAKE
    wet = h < np.nan_to_num(level, nan=-1e9)

    # What the ground is made of.
    gz, gx = np.gradient(h, CELL)
    slope = pack.hypot(gx, gz)
    fine, patch = noise(34), noise(150) + .35 * noise(30)
    up = np.repeat(np.repeat(home, COARSE // CELL, 0), COARSE // CELL, 1)
    # The look of a home land ends in a ragged line, not in the squares of the plan.
    look_z = np.clip(np.arange(N)[:, None] + 9 * fine, 0, N - 1).astype(int)
    look_x = np.clip(np.arange(N)[None, :] + 9 * medium, 0, N - 1).astype(int)
    looks = up[look_z, look_x]
    ground = np.zeros((N, N), np.uint8)
    trees = np.zeros((N, N), np.float32)
    pines = np.zeros((N, N), np.float32)
    cover = noise(190) + .45 * noise(60)
    order = np.sort(cover[::16, ::16], axis=None)
    patch_order = np.sort(patch[::16, ::16], axis=None)
    for i, region in enumerate([None, *regions]):
        here, look = looks == i, LOOK[region]
        kind = np.where(patch > patch_order[int((1 - look["patches"]) * (len(patch_order) - 1))], GROUND[look["patch"]], GROUND[look["ground"]])
        limit = order[int((1 - look["trees"]) * (len(order) - 1))]
        wood = smooth(limit - .08, limit + .25, cover)
        kind = np.where(wood > .5, GROUND["forest"], kind)
        ground = np.where(here, kind, ground).astype(np.uint8)
        trees = np.where(here, .012 + look.get("apart", .62) * wood, trees)
        pines = np.where(here, look["pine"], pines)
    pines = np.maximum(pines, smooth(110, 220, h))
    steep = slope + .08 * fine
    ground[steep > .62] = GROUND["rock"]
    ground[(looks == 1 + regions.index("iron_hills")) & (steep > .5)] = GROUND["red_rock"]
    ground[(looks == 1 + regions.index("stonevale")) & (steep > .45)] = GROUND["pale_rock"]
    # Snow lies in closed fields by the lie of the whole slope, not on each ledge by itself.
    gz, gx = np.gradient(pack.gaussian_filter(h, 5), CELL)
    ground[(h > 262 + 14 * patch + 5 * fine) & (pack.hypot(gx, gz) + .06 * fine < 1.42) & (steep < 2.2)] = GROUND["snow"]
    shore = (np.isfinite(level) & (h < np.nan_to_num(level) + .9 + .3 * fine)) | (r > 3000) & (h < 2.5 + fine)
    shore &= brook_d > 15
    ground[shore & (steep < .7)] = GROUND["sand"]
    ground[wet] = GROUND["bed"]
    pad = np.zeros((N, N), bool)
    for s in plan["sites"]:
        pad |= pack.hypot(x - s["x"], z - s["z"]) < s["pad_m"] * .5 + 9 * fine
    ground[(road_d < ROAD_HALF + .35 * fine) & (h > -1)] = GROUND["road"]

    e, s = in_yard(shaped, x, z)
    yard, about = shaped["yard"], pack.hypot(e, s) + 14 * fine
    ground[(about < 190) & (ground == GROUND["heath"])] = GROUND["grass"]
    ground[(about < 190) & (ground == GROUND["red_rock"]) & (slope < .5)] = GROUND["grass"]
    # Firs behind the wall, a mixed wood at the sides and past the meadow, open to the south-east.
    # No wood ends in a straight line.
    ragged = Noise(plan["seed"] + 5000)
    e_, s_ = e + 6 * ragged(28) + 2 * ragged(9), s + 6 * ragged(28) + 2 * ragged(9)
    wood = smooth(0, 9, outside([-32, -27, 32, 51], e_, s_)) * (1 - smooth(95, 135, about))
    behind = s_ < -24
    wood = np.where(behind, wood, wood * (.8 - .68 * smooth(-8, 8, e_) * smooth(-18, -2, s_)) * smooth(-.5, .2, noise(30)))
    trees = np.where(about < 135, .85 * wood, trees)
    trees *= 1 - smooth(225, 285, h + 12 * medium)       # above that nothing taller than grass grows
    pines = np.where(about < 135, np.where(behind, .9, .35), pines)
    ground[(about < 135) & (wood > .45) & (slope < .6)] = GROUND["forest"]
    ground[outside(yard["level"], e, s) < 3 + 5 * np.clip(ragged(14), -.6, 2)] = GROUND["grass"]
    for box in yard["trodden"]:
        ground[outside(box, e, s) < 1.2 - .7 * np.clip(fine, -1.5, 1.5)] = GROUND["road"]
    for path in yard["paths"]:
        line = resampled_line(path, 1, 5) * [1, -1] + [yard["x"], yard["z"]]
        path_d, _ = nearest(line, np.zeros(len(line)), 8)
        ground[(path_d < 1.7 + .3 * fine) & ~wet] = GROUND["road"]
        brook_d = np.minimum(brook_d, np.where(path_d < 5, 0, FAR))
    iron = yard["iron_ground"]
    ground[pack.hypot(e - iron[0], s - iron[1]) + .8 * np.clip(fine, -1.5, 1.5) < iron[2]] = GROUND["red_rock"]
    ground[wet] = GROUND["bed"]

    # Trees and rocks: at most one in each square of 6 m, never on roads, building land or ore.
    grid = 6 / CELL
    m = int(N / grid)
    rng = np.random.default_rng(plan["seed"] + 2000)
    pz, px = np.meshgrid(np.arange(m), np.arange(m), indexing="ij")
    tz = ((pz + rng.uniform(.1, .9, (m, m))) * grid).ravel()
    tx = ((px + rng.uniform(.1, .9, (m, m))) * grid).ravel()
    iz, ix = np.minimum(tz.astype(int), N - 1), np.minimum(tx.astype(int), N - 1)
    veins = [(v["x"], v["z"]) for v in plan["veins"]]
    free = ~(wet | pad | cut | (road_d < 6) | (river_d < 21) & inland | shore | (brook_d < 4.5))
    free &= ~discs(veins, 16) & ~discs([(p["x"], p["z"]) for p in plan["places"] + plan["raid_camps"]], 14)
    free &= ~discs([(p["x"], p["z"]) for p in plan["places"] if p.get("kind") == "cave"], caves.REACH)
    free &= ~discs([(p["x"], p["z"]) for p in villages], 34) & ~discs([(town_at["x"], town_at["z"])], 55)
    free &= ~discs([(g["x"], g["z"]) for g in plan["lands"]["visitor_gates"]], 28)
    for p in small:
        free &= ~discs([(p["x"], p["z"])], small_places.REACH[p["kind"]] + 3)
    free &= (h > 1.5) & (r < 4050)
    tree_line = 1 - smooth(230, 330, h)
    chance = np.where(slope < .75, trees * tree_line, 0)
    stony = .006 + .05 * smooth(.35, .8, slope) + .03 * np.isin(ground, [GROUND["rock"], GROUND["red_rock"], GROUND["pale_rock"]])
    u, v = rng.random(m * m), rng.random(m * m)
    ok = free[iz, ix]
    tree = ok & (u < chance[iz, ix])
    rock = ok & ~tree & (u > 1 - np.where(slope < 1.1, stony, 0)[iz, ix])
    # Open land is no lawn: groves with a ragged edge, boulders in heaps, and a lone tree here and there. The building
    # land of a team stays clear, and right behind its edge the trees begin: nobody starts in an empty field.
    room, rim = np.zeros((N, N), bool), np.zeros((N, N))
    for s_ in plan["sites"]:
        beyond = pack.hypot(x - s_["x"], z - s_["z"]) - s_["pad_m"] * .5
        room |= beyond < 14
        rim = np.maximum(rim, smooth(14, 40, beyond) * (1 - smooth(120, 200, beyond)))
    grove, heap, more = noise(46), noise(38), np.random.default_rng(plan["seed"] + 2200)
    grove_at, heap_at = (np.quantile(a[::16, ::16], q) for a, q in ((grove, .86), (heap, .93)))
    open_ = ~room & (trees < .3) & (slope < .75)
    groves = np.where(open_, tree_line * (.028 + .5 * smooth(grove_at - .15, grove_at + .45, grove)), 0)
    heaps = np.where(~room & (slope < .9), .34 * smooth(heap_at - .05, heap_at + .5, heap) + .03 * rim, 0)
    groves = np.where(open_, np.maximum(groves, tree_line * rim * (.07 + .45 * smooth(-.1, .5, grove))), groves)
    u2, u3 = more.random(m * m), more.random(m * m)
    tree |= ok & ~rock & (u2 < groves[iz, ix])
    rock |= ok & ~tree & (u3 < heaps[iz, ix])
    wild = up[iz, ix] == 0
    kind = np.where(v < pines[iz, ix], PROP["pine"], np.where(rng.random(m * m) < .2, PROP["birch"], PROP["oak"]))
    kind = np.where(wild & (rng.random(m * m) < .16) & (h[iz, ix] < 150), PROP["dead_tree"], kind)
    # Little that sheds its leaves lives long in the marsh. Its own numbers, so that all else stays as it was.
    sour = (looks == 1 + regions.index("tar_marsh"))[iz, ix] & (kind != PROP["pine"])
    kind = np.where(sour & (np.random.default_rng(plan["seed"] + 2100).random(m * m) < .5), PROP["dead_tree"], kind)
    kind = np.where(rock, np.where(v < .35, PROP["boulder"], PROP["stone"]), kind)
    use = np.flatnonzero(tree | rock)
    props = np.stack([kind[use], np.round(tx[use] * CELL * 100), np.round(tz[use] * CELL * 100),
                      rng.integers(0, 256, len(use)), rng.integers(75, 136, len(use))], 1).astype(np.int64)

    in_level = outside([v - w for v, w in zip(yard["level"], (0, 1, 0, -1))], *in_yard(shaped, props[:, 1] / 100 - SIZE / 2, props[:, 2] / 100 - SIZE / 2)) == 0
    props = props[~in_level]
    # Old, tall trees around the yard, and its two great oaks.
    far = pack.hypot(*in_yard(shaped, props[:, 1] / 100 - SIZE / 2, props[:, 2] / 100 - SIZE / 2))
    props[:, 4] = np.where((far < 110) & (props[:, 0] < PROP["dead_tree"]), props[:, 4] * 1.4, props[:, 4])
    # The great wood is great: half as tall again.
    great = (looks == 1 + regions.index("greatwood"))[iz[use], ix[use]][~in_level] & (props[:, 0] <= PROP["dead_tree"])
    props[:, 4] = np.where(great & (far > 110), props[:, 4] * 1.6, props[:, 4])
    # A second, younger tree between those of a wood, where there is room for it and a body still gets through.
    young = np.random.default_rng(plan["seed"] + 2300)
    az, ax = (np.clip((v + young.uniform(-.5, .5, m * m) * grid + grid / 2) % N, 0, N - 1) for v in (tz, tx))
    jz, jx = az.astype(int), ax.astype(int)
    second = np.flatnonzero(free[jz, jx] & ~room[jz, jx] & (young.random(m * m) < .75 * np.maximum(chance, groves)[jz, jx]))
    gap = cKDTree(props[:, 1:3] / 100).query(np.stack([ax, az], 1)[second] * CELL)[0] > 3.2
    second = second[gap]
    a_kind = np.where(young.random(len(second)) < pines[jz, jx][second], PROP["pine"], np.where(young.random(len(second)) < .35, PROP["birch"], PROP["oak"]))
    props = np.concatenate([props, np.stack([a_kind, np.round(ax[second] * CELL * 100), np.round(az[second] * CELL * 100),
                                             young.integers(0, 256, len(second)), young.integers(45, 90, len(second))], 1).astype(np.int64)])
    oaks = [[PROP["oak"], round((yard["x"] + a + SIZE / 2) * 100), round((yard["z"] - b + SIZE / 2) * 100), 40 + 90 * i, 165]
            for i, (a, b) in enumerate(yard["oaks"])]
    props = np.concatenate([props, np.array(oaks, np.int64)])

    # What draws the blocks, their places counted in `standing`.
    models = []
    standing = yard_blocks.build(yard, lambda a, b: float(heights_at(h, a, b)), models)
    # No tree or rock grows into what stands about the yard.
    at = np.array([b for _, b in standing]) / 1000
    mid = (at[:, [0, 2]] + at[:, [3, 5]]) / 2
    near = cKDTree(mid).query(props[:, 1:3] / 100 - SIZE / 2)[0] < 2.2
    props = props[~near]
    ground_at = lambda a, b: float(heights_at(h, a, b))
    stands = ([("town", town_at["x"], town_at["z"], 2)] + [("village", v["x"], v["z"], 2) for v in villages]
              + [(p["kind"].replace(" ", "_"), p["x"], p["z"], min(5, p["danger"] + 1)) for p in plan["places"]]
              + [("raid_camp", c["x"], c["z"], 3) for c in plan["raid_camps"]]
              + [("visitor_gate", g["x"], g["z"], 1) for g in plan["lands"]["visitor_gates"]])
    drawn = []
    built, spots = places_blocks.build(stands, ground_at, drawn)
    models += yard_blocks.shift(drawn, len(standing))
    # Beside every start a guard to practise with (crates/world/src/guards.rs), off the middle, where a factory begins.
    spots += [("sparring", s["id"], 1, [round(v * 1000) for v in (a, ground_at(a, b), b)])
              for s in plan["sites"] if s["kind"] == "home" for a, b in [(s["x"] + SPARRING[0], s["z"] + SPARRING[1])]]
    standing += built
    drawn = []
    more, more_spots = small_places.build(small, ground_at, drawn)
    models += yard_blocks.shift(drawn, len(standing))
    # Beside the roads, where nothing else is: off the water, the ore, the building land and the places.
    clear = ~(wet | pad | (river_d < 26) & inland | (brook_d < 8) | (slope > .35))
    clear &= ~discs(veins, 18) & ~discs([(p["x"], p["z"]) for p in plan["places"] + plan["raid_camps"] + small + villages], 40)
    clear &= ~discs([(town_at["x"], town_at["z"])], 120)
    drawn = []
    beside, lamps, stood = small_places.beside_the_roads(
        plan, lines, ground_at, lambda a, b: clear[tuple(index((a, b)))] and 1000 < math.hypot(a, b) < 3900, models=drawn)
    models += yard_blocks.shift(drawn, len(standing) + len(more))
    standing += more + beside
    spots += more_spots + lamps
    props = props[cKDTree(stood).query(props[:, 1:3] / 100 - SIZE / 2)[0] > 3.5]
    dry = ~(wet | (road_d < 4) | (river_d < 21) & inland | (brook_d < 4.5)) & (r < 3900)
    # The water at a place as the simulation reads it, from levels 8 m apart: it can reach a little past the wet squares.
    water_at = lambda a, b: heights_at(level[::4, ::4], *((v + SIZE / 2) / 4 - SIZE / 2 for v in (a, b)))
    spots += small_places.scatter(plan, ground_at, water_at, ground, {v: k for k, v in GROUND.items()}, slope, dry, index,
                                  cKDTree(np.concatenate(lines)), standing)
    spots += small_places.millcaps(plan, ground_at, water_at, ground, {v: k for k, v in GROUND.items()}, slope, dry, index, standing, spots)
    props = props[~closes_the_way(h, water, props, start, [(p["x"], p["z"]) for p in goals])]

    # Bushes to pick stop nobody, so they come last and with their own numbers: at most one in each square of 4 m, in
    # drifts, and right behind the edge of a team's building land more of them, for its first hour.
    own = np.random.default_rng(plan["seed"] + 2400)
    m = SIZE // 4
    bz, bx = np.meshgrid(np.arange(m), np.arange(m), indexing="ij")
    bz, bx = (((v + own.uniform(.05, .95, (m, m))) * 4 / CELL).ravel() for v in (bz, bx))
    iz, ix = np.minimum(bz.astype(int), N - 1), np.minimum(bx.astype(int), N - 1)
    luck, bushes = own.random(m * m), []
    likes = np.select([ground == GROUND["marsh"], trees >= .3, ground == GROUND["heath"]], [3, 0, 2], 1)
    soft = np.isin(ground, [GROUND[k] for k in ("grass", "forest", "heath", "marsh", "flowers")]) & (slope < .9)
    before = np.zeros((N, N))
    for kind_, (many, liked, regions_, wide, share, _) in BUSHES.items():
        drift = noise(wide)
        low = np.quantile(drift[::16, ::16], 1 - share)
        thick = smooth(low - .1, low + .5, drift) + .5 * rim * smooth(low - .9, low + .2, drift)
        well = np.array([1.0] + [regions_.get(region, 1.1) for region in regions])[looks]
        here = np.where(soft & free & ~room, many / 1000 * np.array(liked)[likes] * well * np.minimum(thick, 1), 0) * (1 - smooth(200, 270, h))
        mine = (luck >= before[iz, ix]) & (luck < (before + here)[iz, ix])
        before += here
        bushes.append(np.stack([np.full(mine.sum(), PROP[kind_]), np.round(bx[mine] * CELL * 100), np.round(bz[mine] * CELL * 100)], 1))
    bushes = np.concatenate(bushes).astype(np.int64)
    sizes = np.array([BUSHES[name][5] for name in pack.BUSHES])[bushes[:, 0] - len(pack.PROPS)]
    bushes = np.column_stack([bushes, own.integers(0, 256, len(bushes)), own.integers(sizes[:, 0], sizes[:, 1])])
    place = bushes[:, 1:3] / 100 - SIZE / 2
    clear_of = [(props[:, 1:3] / 100 - SIZE / 2, 1.5), (mid, 2.8), (stood, 3.5), (np.array([at_[::2] for *_, at_ in spots]) / 1000, 2.0)]
    bushes = bushes[np.all([cKDTree(there).query(place)[0] > far_ for there, far_ in clear_of], 0)
                    & (outside([v - w for v, w in zip(yard["level"], (0, 1, 0, -1))], *in_yard(shaped, *place.T)) > 0)]
    props = np.concatenate([props, bushes])

    site_no = {s["id"]: i for i, s in enumerate(plan["sites"])}
    kinds = list(dict.fromkeys(s["kind"] for s in plan["sites"]))
    resources = sorted({v["resource"] for v in plan["veins"]})
    head = {
        "regions": regions,
        "resources": resources,
        "site_kinds": kinds,
        "sites": [(s["id"], kinds.index(s["kind"]), regions.index(s["region"]) + 1 if s["region"] else 0,
                   s["x"] * 1000, s["z"] * 1000, s["pad_m"]) for s in plan["sites"]],
        "starts": [next(site_no[s["id"]] for s in plan["sites"] if s["kind"] == "home" and s["region"] == reg)
                   for reg in regions if reg not in plan["vacant_regions"]],
        "deposits": [(resources.index(v["resource"]), v["purity_pct"], site_no[v["site"]], v["x"] * 1000, v["z"] * 1000)
                     for v in plan["veins"]],
        "places": [("town", plan["town"]["x"] * 1000, plan["town"]["z"] * 1000)]
        + [("visitor_gate", g["x"] * 1000, g["z"] * 1000) for g in plan["lands"]["visitor_gates"]]
        + [("village", v["x"] * 1000, v["z"] * 1000) for v in villages]
        + [("raid_camp", c["x"] * 1000, c["z"] * 1000) for c in plan["raid_camps"]]
        + [(p["kind"], p["x"] * 1000, p["z"] * 1000) for p in small]
        + [(p["kind"].replace(" ", "_"), p["x"] * 1000, p["z"] * 1000) for p in plan["places"]],
        "roads": [[(round(a * 1000), round(b * 1000)) for a, b in line[::5]] for line in lines],
    }
    cm = np.round(h * 100).astype(np.int32)
    water = np.where(np.isfinite(level[::4, ::4]), np.round(np.nan_to_num(level[::4, ::4]) * 100), pack.DRY).astype(np.int32)
    return head, cm, ground, up[::8, ::8], water, props, (standing, spots), models


def aside(spots, free, at, was):
    """What can be picked moves to the nearest `free` place: a save counts these by their number, so none may go. `at` and
    `was` give the land's height now and before."""
    moved = []
    for kind, name, tier, (a, up, b) in spots:
        x, z = a / 1000, b / 1000
        if not free(x, z):
            x, z = next((p, q) for step in range(1, 200) for turn in range(16)
                        for p, q in [(x + step * .5 * math.cos(turn * math.tau / 16), z + step * .5 * math.sin(turn * math.tau / 16))] if free(p, q))
        if (x, z) != (a / 1000, b / 1000) or abs(at(x, z) - was(x, z)) > .004:
            up = round(at(x, z) * 1000) + (0 if (x, z) != (a / 1000, b / 1000) else up - round(was(x, z) * 1000))
        moved.append((kind, name, tier, [round(x * 1000), up, round(z * 1000)]))
    return moved


def stand_oak(parts, shaped):
    """Puts the great oak and its brook into a finished map. All else there keeps its place, its number and its luck."""
    head, cm, ground, home, water, props, (standing, spots), models = parts
    oak, old = shaped["oak"], cm / 100
    h, axis = old.copy(), np.arange(N) * CELL - SIZE / 2
    from_oak = pack.hypot(axis[None, :] - oak["x"], axis[:, None] - oak["z"])
    # Its ledge, as high as the land lies there, and the brook along the edge of that.
    w = 1 - smooth(great_oak.LEVEL + 1, great_oak.LEVEL + 13, from_oak)
    h = h * (1 - w) + np.median(old[from_oak < great_oak.LEVEL]) * w
    # And the bank on which the saw shed stands (marks.py).
    mill = shaped["marks"]["oak_mill"]
    from_mill = pack.hypot(axis[None, :] - mill["x"], axis[:, None] - mill["z"])
    w = (1 - smooth(mill["level"], mill["level"] + 9, from_mill)) * smooth(great_oak.LEVEL, great_oak.LEVEL + 3, from_oak)
    h = h * (1 - w) + np.median(old[from_mill < mill["level"]]) * w
    cut, brook_d, level = carve_brooks(h, {"brooks": [oak], "yard": shaped["yard"]})
    level = np.round(level[::4, ::4] * 100).astype(np.int32)
    wet = (brook_d[::4, ::4] < 14) & (water == pack.DRY)
    water = np.where(wet, level, water).astype(np.int32)
    h = np.where(brook_d < 60, cut, h)
    # Only here: the yard of another brook stays as it was trodden.
    cm = np.where((brook_d < 60) | (from_oak < great_oak.LEVEL + 13) | (from_mill < mill["level"] + 9), np.round(h * 100), cm).astype(np.int32)
    h = cm / 100
    gz, gx = np.gradient(h, CELL)
    soil = (from_oak < great_oak.LEVEL + 3) & (pack.hypot(gx, gz) < .6)
    ground = np.where(soil, GROUND["forest"], ground)
    ground = np.where((brook_d < 6) & (h < between(np.where(wet, level, -10 ** 6), 4) / 100), GROUND["bed"], ground).astype(np.uint8)

    at = lambda a, b: float(heights_at(h, a, b))
    far = lambda grid, p: grid[tuple(index(p))]
    place = props[:, 1:3] / 100 - SIZE / 2
    bush = props[:, 0] >= len(pack.PROPS)
    props = props[~((far(from_oak, place) < np.where(bush, great_oak.LEVEL, great_oak.LEVEL + 7)) | (far(brook_d, place) < np.where(bush, 3.5, 5)))]
    def under(x, z):                                                            # would the brook's new water cover it?
        iz, ix = (int((v + SIZE / 2) / CELL / 4) for v in (z, x))
        return brook_d[(iz * 4, ix * 4)] < 20 and water[iz:iz + 2, ix:ix + 2].max() / 100 > at(x, z) - .05
    moved = aside(spots, lambda x, z: min(far(from_oak, (x, z)) - 13.5, far(brook_d, (x, z)) - 4.5) > 0 and not under(x, z),
                  at, lambda a, b: float(heights_at(old, a, b)))

    thing = places_blocks.Thing("great_oak", oak["x"], oak["z"], at, great_oak.SEED, 0)
    with thing.model(great_oak.MODEL):
        great_oak.blocks(thing)
    return (head, cm, ground, home, water, props, (standing + thing.blocks, moved), models + yard_blocks.shift(thing.models, len(standing)))


def stand_marks(parts, shaped):
    """Puts the things of marks.py into a finished map, each at its place in shaped.json. Like the oak they move nothing else."""
    head, cm, ground, home, water, props, (standing, spots), models = parts
    cm, ground, standing, models = cm.copy(), ground.copy(), list(standing), list(models)
    axis = np.arange(N) * CELL - SIZE / 2
    # A thing that stands in several places lists them under "at", and comes last.
    each = [(name, site, place) for name, site in shaped["marks"].items() for place in site.get("at", [(site.get("x"), site.get("z"))])]
    for number, (name, site, (x, z)) in enumerate(each):
        mark, old = marks.MARKS[name](), cm / 100
        level = site["level"]
        far = pack.hypot(axis[None, :] - x, axis[:, None] - z)
        if level and name != "oak_mill":                                        # its bank came with the brook
            near = far < level + 14
            w = 1 - smooth(level, level + 14, far)
            cm = np.where(near, np.round((old * (1 - w) + np.median(old[far < level]) * w) * 100), cm).astype(np.int32)
        h = cm / 100
        at, was = (lambda a, b, h=h: float(heights_at(h, a, b))), (lambda a, b, old=old: float(heights_at(old, a, b)))
        corners = np.array([p[end][::2] for p in mark.pieces if p["stops"] for end in ("low", "high")])
        (w0, s0), (e1, n1) = corners.min(0), corners.max(0)
        beside = lambda p, q: np.maximum(np.maximum(w0 - (p - x), p - x - e1), np.maximum(s0 - (q - z), q - z - n1))
        ground[(far < level + 2) & (ground != GROUND["bed"]) & (beside(axis[None, :], axis[:, None]) < 2)] = GROUND[site["ground"]]
        place = props[:, 1:3] / 100 - SIZE / 2
        props = props[beside(place[:, 0], place[:, 1]) > np.where(props[:, 0] >= len(pack.PROPS), 1.2, site.get("clear", 4))]
        spots = aside(spots, lambda a, b: beside(a, b) > 1.5, at, was)
        thing = places_blocks.Thing(name, x, z, at, 7400 + number, 1)
        with thing.model(marks.MODELS + name):
            marks.solid(mark, thing)
        models += yard_blocks.shift(thing.models, len(standing))
        standing += thing.blocks
        spots += thing.spots
    return head, cm, ground, home, water, props, (standing, spots), models


# What somebody small finds first, for each home: of these finds so many, brought from where they lay, and new ones. A spring
# (`Map::spring`) gives water to drink and no goods. So many metres from the middle, to the south, clear of each other.
FIRST_MOVED, FIRST_NEW = ("branches", "stones", "branches", "stones"), ("flax_tufts", "flax_tufts")
FIRST_FAR, FIRST_TURN = (7.0, 9.5), math.radians(24)
# And two different small meals within two minutes' walk of each home: where fewer grow within `MEAL_WITHIN` metres, the
# nearest of another kind comes to `MEAL_FAR` of it.
MEALS, MEALS_LEAST, MEAL_WITHIN, MEAL_FAR = ("berries", "nest", "mushrooms", "nuts"), 2, 35.0, (26.0, 30.0)


def first_goods(parts):
    """The first goods near each home, for who is a hand high and needs half a minute for ten metres (D-017)."""
    head, cm, ground, home, water, props, (standing, spots), models = parts
    h, spots, new = cm / 100, list(spots), []
    boxes = np.array([b for _, b in standing]) / 1000
    built = cKDTree((boxes[:, [0, 2]] + boxes[:, [3, 5]]) / 2)
    lie = np.array([p[3][::2] for p in spots]) / 1000
    kinds = np.array([p[1].rsplit("_", 1)[0] if p[0] == "forage" else "" for p in spots])
    gone = np.zeros(len(spots), bool)
    for site, kind, _, x, z, _ in head["sites"]:
        if head["site_kinds"][kind] != "home":
            continue
        x, z = x / 1000, z / 1000
        fits = lambda p: built.query(p)[0] > 2.5 and np.ptp([float(heights_at(h, p[0] + a, p[1] + b)) for a in (-1, 1) for b in (-1, 1)]) < .35

        def around(rings):
            for k in range(24):
                a, far = math.pi + FIRST_TURN * ((k + 1) // 2) * (-1) ** k, rings[k % 2]
                p = (x + math.sin(a) * far, z + math.cos(a) * far)
                if fits(p):
                    yield p
        places = around(FIRST_FAR)

        def free(places=places):
            while True:
                p = next(places)
                if pack.hypot(lie[:, 0] - p[0], lie[:, 1] - p[1]).min() > 2.2:
                    return p
        for what in FIRST_MOVED:
            far = np.where((kinds == what) & ~gone, pack.hypot(lie[:, 0] - x, lie[:, 1] - z), FAR)
            near = int(np.argmin(far))
            gone[near] = True
            if far[near] > FIRST_FAR[1]:
                a, b = lie[near] = free()
                spots[near] = (*spots[near][:3], [round(v * 1000) for v in (a, float(heights_at(h, a, b)), b)])
        for group, name in [("forage", what) for what in FIRST_NEW] + [("spring", "spring")]:
            a, b = free()
            lie = np.concatenate([lie, [(a, b)]])
            new.append((group, f"{name}_{len(new)}", 1, [round(v * 1000) for v in (a, float(heights_at(h, a, b)), b)]))
        kinds, gone = np.append(kinds, [""] * (len(lie) - len(kinds))), np.append(gone, [True] * (len(lie) - len(gone)))
        away = pack.hypot(lie[:, 0] - x, lie[:, 1] - z)
        nearest = {what: int(np.argmin(np.where(kinds == what, away, FAR))) for what in MEALS}
        meals = sorted(MEALS, key=lambda what: away[nearest[what]])
        farther = around(MEAL_FAR)
        for what in [m for m in meals[:MEALS_LEAST] if away[nearest[m]] > MEAL_WITHIN]:
            near = nearest[what]
            a, b = lie[near] = free(farther)
            spots_, here = (spots, near) if near < len(spots) else (new, near - len(spots))
            spots_[here] = (*spots_[here][:3], [round(v * 1000) for v in (a, float(heights_at(h, a, b)), b)])
    return head, cm, ground, home, water, props, (standing, spots + new), models


def finished(parts, shaped):
    """What is put into the map once it stands: each step leaves all else as it was."""
    return first_goods(stand_marks(stand_oak(parts, shaped), shaped))


def discs_grow(mask, metres):
    return distance_transform_edt(~mask) * CELL <= metres


def main():
    a = argparse.ArgumentParser()
    a.add_argument("out", type=pathlib.Path)
    a.add_argument("--plan", type=pathlib.Path, help="a folder already made by mapgen.py")
    a.add_argument("--variant", type=int, default=0, help="another land for a private world (build)")
    args = a.parse_args()
    with tempfile.TemporaryDirectory() as t:
        plan = args.plan or pathlib.Path(t)
        if not args.plan:
            tools = ROOT / "docs/plan/world-art/map/tools"
            subprocess.run([sys.executable, tools / "mapgen.py", tools / "map_config_walls_and_wild.json",
                            ROOT / "content/data", plan], check=True)
        parts = finished(build(plan, args.variant), json.load(open(ROOT / "world/shaped.json")))
    *parts, standing, models = parts
    boxes = yard_blocks.encode(*standing)
    data = pack.write(*parts) + boxes
    args.out.write_bytes(data)
    args.out.with_suffix(".ffblocks").write_bytes(boxes)
    args.out.with_suffix(".ffmodels").write_text(yard_blocks.as_models(models), "utf-8")
    props = parts[5]
    print(json.dumps({"bytes": len(data), "sha256": pack.sha256(data), "lowest_cm": int(parts[1].min()), "highest_cm": int(parts[1].max()),
                      "props": {name: int((props[:, 0] == i).sum()) for name, i in PROP.items()}}))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Writes the piece by the brook for Unreal: shapes, pictures, places, fine ground, water, views.

    python3 world/unreal/brook_files.py      after make_files.py and scans.py; about ten seconds

Into unreal/Data/Made/brook, which stays out of git. unreal/Make/brook.py builds the level from it.
Shapes are written x north, y up, z east, in metres, so that Unreal reads them as X, Y, Z in cm.
"""
import json
import shutil
import struct
import sys
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image

import gear
import guild
import patch
import plants
import sprays
import trees
import undergrowth

HERE = Path(__file__).resolve().parent
SCANS = HERE / "scans"
OUT = HERE.parents[1] / "unreal/Data/Made/brook"
sys.path.insert(0, str(HERE.parents[1] / "unreal/Make"))
import calm  # noqa: E402
import land_numbers as numbers  # noqa: E402
import stage  # noqa: E402  the reader of glTF tables, of the shared Unreal project
from preview_views import VIEWS  # noqa: E402

QUARTER = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)     # x east, y up, z south to x north, y up, z east
# The layers of the ground, from the meadow up: FFCover.h's, damp left out.
SOIL = ["forrest_ground_01", "forest_leaves_02", "brown_mud_dry", "ganges_river_pebbles", "rock_face_03", "snow_02"]
# What dry earth looks like, for a scan that is far from it.
EARTH = {"brown_mud_dry": (.088, .061, .036)}
BARK, PINE, STONE = "jolcham_oak_bark_01", "pine_bark", "mossy_rock"
BARKS = {"Bark": BARK, "Pine": PINE, "Birch": "birch"}       # the picture of each part that is wood
# A tree's flat picture: the pixels of one of its views, how much finer it is drawn first, how much light reaches the
# deepest leaves, and the pixels left free around each view.
CELL, FINE, SHADED, FREE = 128, 4, .50, 3
VIEWS_OF_CARD = 4        # a quarter of the sheet each; brook.py shows the one that faces the eye
CENTRED = ("rock", "bark", "dead", "dry", "tree")
SPIKE = .16        # how wide a seed head of grass stays


def slender(p, uv, i, mask):
    """The points of a scanned grass with its seed heads pressed to spikes. A head is one flat piece with a picture of itself, and
    mostly empty; the game draws blades filled, for speed, and then heads are pale rags over the whole meadow."""
    _, same = np.unique(p.round(5), axis=0, return_inverse=True)
    same = same.ravel()
    # Which points hang together: each takes the lowest number among its neighbours until nothing changes.
    part, before = np.arange(same.max() + 1), None
    while before is None or (part != before).any():
        before = part.copy()
        low = part[same[i]].min(1)
        for k in range(3):
            np.minimum.at(part, same[i[:, k]], low)
    part = part[same]
    inside = np.random.default_rng(1).dirichlet((1, 1, 1), 24)
    at = np.mod(np.einsum("sk,tkc->tsc", inside, uv[i]), 1)
    high, wide = mask.shape
    full = (mask[np.minimum((at[..., 1] * high).astype(int), high - 1), np.minimum((at[..., 0] * wide).astype(int), wide - 1)] > 100).mean(1)
    area = np.linalg.norm(np.cross(p[i[:, 1]] - p[i[:, 0]], p[i[:, 2]] - p[i[:, 0]]), axis=1)
    p = p.copy()
    for one in np.unique(part[i[:, 0]]):
        its = part[i[:, 0]] == one
        if (area[its] * full[its]).sum() >= .5 * area[its].sum():
            continue
        points = np.unique(i[its])
        middle = p[points].mean(0)
        along = np.linalg.svd(p[points] - middle, full_matrices=False)[2][0]
        away = p[points] - middle
        length = np.outer(away @ along, along)
        p[points] = middle + length + (away - length) * SPIKE
    return p


def scanned(name):
    """The parts of a scan, each around its own foot: {part: (points, normals, uv, triangles)}."""
    file = next((SCANS / name).glob("*.gltf"))
    head = json.loads(file.read_text("utf-8"))
    body = (file.parent / head["buffers"][0]["uri"]).read_bytes()
    out = {}
    for node in head["nodes"]:
        if "mesh" not in node:
            continue
        turn = QUARTER @ stage.matrix(node)[:3, :3]
        part = head["meshes"][node["mesh"]]["primitives"][0]
        p, n, uv = (stage.table(head, body, part["attributes"][k]).astype(float) for k in ("POSITION", "NORMAL", "TEXCOORD_0"))
        p, n = p @ turn.T, n @ np.linalg.inv(turn)
        if name.startswith(CENTRED):
            p = p - [p[:, 0].mean(), p[:, 1].min(), p[:, 2].mean()]
        i = stage.table(head, body, part["indices"]).reshape(-1, 3).astype(int)
        if name.startswith("grass"):
            p = slender(p, uv, i, np.asarray(Image.open(SCANS / name / "textures/alpha.png")).astype("f4") / 257)
        out[node["name"].replace("_LOD0", "")] = (p, trees.unit(n), uv, i)
    return out


@lru_cache(maxsize=None)
def whole(name):
    """The pieces of a scanned thing where they belong, about the foot of all of it: {piece: (points, normals, uv, triangles)}."""
    file = next((SCANS / name).glob("*.gltf"))
    head = json.loads(file.read_text("utf-8"))
    body = (file.parent / head["buffers"][0]["uri"]).read_bytes()
    # Of several materials only the last has its pictures here, see scans.json.
    last, out = len(head["materials"]) - 1, {}
    for node in head["nodes"]:
        part = head["meshes"][node["mesh"]]["primitives"][0] if "mesh" in node else {}
        if part.get("material") == last:
            place = stage.matrix(node)
            p, n, uv = (stage.table(head, body, part["attributes"][k]).astype(float) for k in ("POSITION", "NORMAL", "TEXCOORD_0"))
            out[node["name"]] = (p @ place[:3, :3].T + place[:3, 3], n @ np.linalg.inv(place[:3, :3]), uv, stage.table(head, body, part["indices"]).reshape(-1, 3).astype(int))
    return out


def as_earth(colour, mean):
    """The picture (0 to 255) with `mean` as its colour on the whole, as parts of the light: each spot keeps how light
    it is beside the others and a third of its own hue. A tint can't do it: this scan is of wet soil, almost black."""
    part = np.maximum(colour / 255, 1e-3) ** 2.2
    light = part @ np.array([.3, .6, .1], "f4")
    hue = part / light[..., None]
    hue = 1 + (hue / hue.mean((0, 1)) - 1) / 3
    level = (light / light.mean()) ** .75
    made = np.asarray(mean, "f4") * hue * (level / level.mean())[..., None]
    return np.clip(made, 0, 1) ** (1 / 2.2) * 255


def soil_pictures(name, to):
    """Two pictures instead of four, or the ground reads two dozen at every point: the colour with
    its hollows darkened, and the relief's two directions with the height."""
    folder = SCANS / name
    open_ = lambda file: np.asarray(Image.open(folder / file))
    colour, normal, arm = calm.calm(name, *(open_(f"{kind}.jpg") for kind in ("colour", "normal", "arm")))
    colour, normal, arm, high = (a.astype("f4") for a in (colour, normal, arm, open_("height.png")))
    high = high if high.ndim == 2 else high[..., 0]
    low, top = np.percentile(high, (.5, 99.5))
    high = np.clip((high - low) / (top - low), 0, 1) * 255
    if name == "snow_02":                   # Its few dark cracks would show where the picture repeats.
        colour = np.maximum(colour, np.median(colour) * .96)
    shade = colour * (.25 + .75 * arm[..., :1] / 255)
    if name in EARTH:
        shade = as_earth(shade, EARTH[name])
    for kind, a in (("a", shade), ("b", np.dstack([normal[..., :2], high]))):
        Image.fromarray(a.round().astype("u1")).save(to / f"soil_{name}_{kind}.jpg", quality=92, subsampling=0)


def ripples(to, side=512):
    """Water's skin from above, without seams: red and green how it leans north and east, blue how high it stands,
    0 to 1 and every height as often. Three sizes of waves with narrow crests that meet and cross."""
    luck = np.random.default_rng(5)
    f = np.fft.fftfreq(side, 1 / side)
    fy, fx = np.meshgrid(f, f, indexing="ij")
    k = np.hypot(fy, fx)
    up = np.zeros((side, side))
    for middle, high in ((6, 1.0), (12, .42), (25, .16)):
        band = np.exp(-((k - middle) / (.33 * middle)) ** 2)
        one = np.real(np.fft.ifft2(band * np.exp(2j * np.pi * luck.random((side, side)))))
        up += high * -np.sqrt((one / one.std()) ** 2 + .12)
    up = np.real(np.fft.ifft2(np.fft.fft2(up) * np.exp(-(k / 75) ** 2)))
    # The picture is looked up with north to the right.
    north, east = (np.roll(up, -1, a) - np.roll(up, 1, a) for a in (1, 0))
    wide = 3.0 * max(north.std(), east.std())
    up = np.argsort(np.argsort(up, axis=None)).reshape(up.shape) / up.size
    look = np.stack([.5 + .5 * np.clip(north / wide, -1, 1), .5 + .5 * np.clip(east / wide, -1, 1), up], 2)
    Image.fromarray(np.round(look * 255).astype(np.uint8)).save(to)


def pictures(name, to):
    """colour, normal, orm of a scan; where leaves are cut out, the cut goes in the colour's alpha."""
    folder = SCANS / name
    if (folder / "colour.jpg").exists():
        colour, normal, arm = calm.calm(name, *(np.asarray(Image.open(folder / f"{kind}.jpg").convert("RGB")) for kind in ("colour", "normal", "arm")))
        for kind, a in (("colour", colour), ("arm", arm)):
            Image.fromarray(a).save(to / f"{name}_{kind}.jpg", quality=93, subsampling=0)
        # These come with green down, those of the models with green up; Unreal is told that all are green up.
        red, green, blue = Image.fromarray(normal).split()
        Image.merge("RGB", (red, green.point(lambda v: 255 - v), blue)).save(to / f"{name}_normal.jpg", quality=93, subsampling=0)
        # 16 bits are more than the blend of two layers needs.
        high = np.asarray(Image.open(folder / "height.png")).astype("f4")
        high = (high - high.min()) / (high.max() - high.min())
        Image.fromarray((high * 255).astype("u1")).save(to / f"{name}_height.png")
        return False
    find = lambda *ends: next(f for end in ends for f in (folder / "textures").glob(f"*_{end}_*.jpg"))
    colour, cut = Image.open(find("diff")).convert("RGB"), folder / "textures/alpha.png"
    if cut.exists():
        mask = Image.fromarray((np.asarray(Image.open(cut)).astype("f4") / 257).astype("u1"))
        colour = spread(colour, np.asarray(mask))
        colour.putalpha(mask)
    colour.save(to / f"{name}_colour.png")
    shutil.copyfile(find("nor_gl"), to / f"{name}_normal.jpg")
    rough = find("arm", "rough")
    if "_arm_" in rough.name:
        shutil.copyfile(rough, to / f"{name}_arm.jpg")
    else:
        grey = Image.open(rough).convert("L")
        Image.merge("RGB", (Image.new("L", grey.size, 255), grey, Image.new("L", grey.size, 0))).save(to / f"{name}_arm.jpg", quality=95)
    return cut.exists()


def spread(colour, mask):
    """Fills what is cut away with the colour next to it, or leaves get a dark rim from afar."""
    from scipy.ndimage import distance_transform_edt
    a = np.asarray(colour)
    _, (i, j) = distance_transform_edt(mask < 200, return_indices=True)
    return Image.fromarray(a[i, j])


def sheet(up, step, start, keep, colour):
    """A grid of heights as one shape: rows run north, columns east; `start` is its first corner."""
    rows, cols = up.shape
    n, e = np.meshgrid(start[0] + np.arange(rows) * step, start[1] + np.arange(cols) * step, indexing="ij")
    dn, de = np.gradient(up, step)
    q = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1))[keep]
    # Seen from above; x north, y up, z east is a right-handed set.
    tri = np.concatenate([np.stack([q, q + 1, q + cols], 1), np.stack([q + 1, q + cols + 1, q + cols], 1)])
    p = np.stack([n, up, e], -1).reshape(-1, 3)
    used, tri = np.unique(tri, return_inverse=True)
    normal = trees.unit(np.stack([-dn, np.ones_like(up), -de], -1).reshape(-1, 3))
    return dict(p=p[used], n=normal[used], uv=p[used][:, [2, 0]] * [1, -1], i=tri.reshape(-1, 3), c=colour.reshape(-1, 4)[used])


def places(data, file):
    """things.bin of version 2, see FFThingsFile.h. The old oak's shape is heavy and stands only once."""
    kinds = {k[2:]: list(data[k]) for k in data if k.startswith("s_")}
    for kind, shapes, size in ((k, *numbers.LAND[k][:2]) for k in ("oak", "birch", "pine")):
        for i, (n, e, up, yaw, s) in enumerate(data["t_" + kind]):
            mine = np.hypot(n - data["oak"][0], e - data["oak"][1]) < .1
            kinds.setdefault("oak_1" if mine else shapes[i % len(shapes)], []).append(
                [n, e, up - (0 if mine else .15), np.radians(yaw) + (2.2 if mine else 0), 1.0 if mine else size * min(s, 1.6), 0, 0])
    out = b"FFTH" + struct.pack("<II", 2, len(kinds))
    rng = np.random.default_rng(3)
    for name, rows in sorted(kinds.items()):
        r = np.asarray(rows, "f4")
        a = np.zeros(len(r), np.dtype([("p", "<f4", 5), ("t", "u1", 4), ("lean", "<f4", 2)]))
        a["p"] = np.stack([r[:, 0] * 100, r[:, 1] * 100, r[:, 2] * 100, np.degrees(r[:, 3]) % 360, r[:, 4]], 1)
        a["p"][:, 3] %= 360
        a["t"][:, :3] = rng.integers(170, 256, (len(r), 1))
        a["lean"] = np.degrees(r[:, 5:7])
        out += struct.pack("<I", len(name)) + name.encode() + struct.pack("<I", len(r)) + a.tobytes()
    file.write_bytes(out)
    return {k: len(v) for k, v in sorted(kinds.items())}


KINDS = {"oak": (trees.oak, trees.OAKS), "fir": (trees.fir, trees.FIRS), "birch": (trees.oak, trees.BIRCHES), "dead_oak": (trees.oak, trees.DEAD)}


def grown_tree(kind, which, step, single=False):
    make, many = KINDS[kind]
    parts = make(many[which], step=step, single=single)
    if kind == "dead_oak":                  # its bark and lichen only
        parts = {part: parts[part] for part in ("Bark", "Beard") if part in parts}
    return parts


def tree(kind, which, step, to, single=False):
    return trees.write(grown_tree(kind, which, step, single), to)


def linear(picture):
    a = np.asarray(picture.convert("RGB"), "f4") / 255
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


@lru_cache
def spray(kind, pictures):
    """The picture of leafy branches: its light and its cut."""
    picture = Image.open(pictures / f"spray_{kind}.png")
    return linear(picture)[..., 0], np.asarray(picture)[..., 3] >= .4 * 255


def looks(parts, pictures):
    """For every triangle of a tree: its corners, its colour as brook.py's materials give it in summer without a
    copy's tint, four numbers for the season: how much it dries, turns and takes snow (land_numbers.YEAR,
    with how upright it faces), and how much light comes through; then where its corners lie on a picture that cuts
    it, and that picture or None."""
    corners, colours, seasons, leafy, on, cut = [], [], [], [], [], None
    for name, part in parts.items():
        i = part["i"]
        p, c, n = part["p"][i], part["c"][i].mean(1), trees.unit(part["n"][i].mean(1))
        base, sheet_ = numbers.SPRAYS.get(name, (name, None))
        if base in numbers.TONES:
            stops, pictured, through = numbers.TONES[base]
            colour = np.tile(np.asarray(stops[0][1], float), (len(i), 1))
            for (a, _), (b, next_) in zip(stops, stops[1:]):
                t = smooth(a, b, c[:, 0])[:, None]
                colour = colour * (1 - t) + np.asarray(next_) * t
            if sheet_:
                light, cut = spray(sheet_, pictures)
                colour *= light[cut].mean() * numbers.SPRAY_LIGHT
            elif pictured:
                leaf = linear(Image.open(pictures / "leaf.png"))
                colour *= leaf[:, leaf.shape[1] // 4:leaf.shape[1] * 3 // 4].mean((0, 1)) + .35
            low = numbers.SPRAY_LOW if sheet_ else numbers.LOW.get(base, .75)
            colour *= (low + (1 - low) * c[:, 1])[:, None]
            kind, up = base, smooth(-.5, .8, n[:, 1])
        else:
            file = next(f for f in (pictures / f"{BARKS[name]}_colour.{end}" for end in ("jpg", "png")) if f.exists())
            colour = np.tile(linear(Image.open(file)).mean((0, 1)) * numbers.BARK[name], (len(i), 1))
            through, kind, up = 0, "solid", smooth(.45, .85, n[:, 1])
        dry, turned, snow = numbers.YEAR[kind]
        corners.append(p)
        on.append(part["uv"][i] if sheet_ else np.full((len(i), 3, 2), np.nan))
        colours.append(colour)
        seasons.append(np.stack([np.full(len(i), dry), np.full(len(i), turned), snow * up, np.full(len(i), through)], 1))
        leafy.append(np.full(len(i), base in numbers.TONES and name != "Beard"))
    corners, colours, seasons, leafy = (np.concatenate(a) for a in (corners, colours, seasons, leafy))
    colours *= shading(corners, leafy)[:, None]
    return corners, colours, seasons, np.concatenate(on), cut


def shading(corners, leafy, wide=.6):
    """1 in the open, down to SHADED under many leaves: by the area of leaves above each triangle."""
    middle = corners.mean(1)
    area = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1) / 2
    cell = np.floor((middle - middle.min(0)) / wide).astype(int)
    grid = np.zeros(cell.max(0) + 1)
    np.add.at(grid, tuple(cell[leafy].T), area[leafy])
    above = grid[:, ::-1].cumsum(1)[:, ::-1] - grid
    return SHADED + (1 - SHADED) * np.exp(-.5 * above[tuple(cell.T)] / wide ** 2)


def raster(at, depth, size, on=None, cut=None):
    """Which triangle each of `size` x `size` pixels shows, -1 for none. `at`: corners in pixels, n x 3 x 2;
    the larger `depth` is in front. With `cut`, a picture of what stays, `on` says where each corner lies on it;
    without a number there the triangle is whole."""
    front, shown = np.full(size * size, -np.inf), np.full(size * size, -1)
    low = np.clip(np.ceil(at.min(1) - .5).astype(int), 0, size)
    span = (np.clip(np.floor(at.max(1) - .5).astype(int) + 1, 0, size) - low).max(1)
    wide = 2 ** np.ceil(np.log2(np.maximum(span, 1))).astype(int)
    for k in np.unique(wide[span > 0]):
        of = np.flatnonzero((wide == k) & (span > 0))
        offset = np.stack(np.meshgrid(np.arange(k), np.arange(k)), -1).reshape(-1, 2)
        for some in np.array_split(of, max(1, len(of) * k * k // 2_000_000)):
            pixel = low[some][:, None] + offset[None]
            a, b, c = (at[some][:, j][:, None] for j in range(3))
            cross = lambda u, v: u[..., 0] * v[..., 1] - u[..., 1] * v[..., 0]
            twice = cross(b - a, c - a)
            point = pixel + .5 - a
            with np.errstate(divide="ignore", invalid="ignore"):
                v, w = cross(point, c - a) / twice, cross(b - a, point) / twice
            inside = (v >= 0) & (w >= 0) & (v + w <= 1) & (pixel < size).all(-1)
            t, s = np.nonzero(inside)
            if cut is not None:
                a, b, c = (on[some[t], j] for j in range(3))
                x, y = (a + v[t, s][:, None] * (b - a) + w[t, s][:, None] * (c - a)).T
                spot = lambda q, most: np.clip(np.nan_to_num(q) * most, 0, most - 1).astype(int)
                stays = np.isnan(x) | cut[spot(y, cut.shape[0]), spot(x, cut.shape[1])]
                t, s = t[stays], s[stays]
            z = depth[some]
            deep = z[t, 0] + v[t, s] * (z[t, 1] - z[t, 0]) + w[t, s] * (z[t, 2] - z[t, 0])
            index = pixel[t, s, 1] * size + pixel[t, s, 0]
            order = np.argsort(deep, kind="stable")
            index, deep, which = index[order], deep[order], some[t][order]
            nearer = deep > front[index]
            front[index[nearer]] = deep[nearer]
            shown[index[nearer]] = which[nearer]          # of one pixel the last, which is the nearest, stays
    return shown.reshape(size, size)


def facings(corners, colours, seasons):
    """Which way the light meets each triangle from afar: as on a round crown, and a little as the leaf itself lies."""
    cross = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    area, at = np.linalg.norm(cross, axis=1), corners.mean(1)
    much = area * (seasons[:, 3] > 0) if (seasons[:, 3] > 0).any() else area
    middle = np.average(at, axis=0, weights=much)
    wide = np.sqrt(np.average((at - middle) ** 2, axis=0, weights=much))
    crown = trees.unit((at - middle) / np.maximum(wide, .1))
    leaf = trees.unit(cross) * np.where((cross * crown).sum(1) < 0, -1, 1)[:, None]
    return trees.unit(crown * .7 + leaf * .55 + trees.UP * .15)


def card(parts, pictures):
    """A tree as flat pictures for the far view: its colour with the cut in alpha, the four numbers of the season
    at every point, which way each point faces, and the shape that shows them: crossed quads, a view each, with a face
    to either side. Only the quad that faces the eye is meant to be seen (brook.far_tree), or the trunk shows several
    times. What is seen leans out from the foot, as far as the crown reaches; the shadow is thrown by quads of their own on
    the tree's axis (0 in the corners' second colour). So the edge of the tree's shadow on itself falls where a round crown
    turns away from the sun, and not as a line down its middle."""
    from scipy.ndimage import distance_transform_edt
    corners, colours, seasons, on, holes = looks(parts, Path(pictures))
    faces = facings(corners, colours, seasons)
    points = corners.reshape(-1, 3)
    middle = (points.min(0) + points.max(0)) / 2 * [1, 0, 1]
    bottom, top = max(points[:, 1].min(), 0.0), points[:, 1].max()
    colour_sheet, season_sheet = np.zeros((2 * CELL, 2 * CELL, 4), "u1"), np.zeros((2 * CELL, 2 * CELL, 4), "u1")
    facing_sheet = np.zeros((2 * CELL, 2 * CELL, 3), "u1")
    # How far the tree reaches from its axis, by the height: it leans out where it is widest.
    reach = np.hypot(*(points - middle)[:, [0, 2]].T)
    bands = np.linspace(bottom, top, 13)
    wide = [np.percentile(reach[some], 88) if (some := (points[:, 1] >= a) & (points[:, 1] <= b)).any() else 0 for a, b in zip(bands, bands[1:])]
    fold = int(np.argmax(wide[2:10])) + 2
    lean = float(wide[fold]) * min(12 / (fold + .5), 1.6)
    shape = {key: [] for key in ("p", "n", "uv", "c", "i")}
    inner, size = CELL - 2 * FREE, CELL * FINE
    for view in range(VIEWS_OF_CARD):
        angle = np.pi * view / VIEWS_OF_CARD
        along, out = np.array([np.cos(angle), 0, np.sin(angle)]), np.array([-np.sin(angle), 0, np.cos(angle)])
        u = (corners - middle) @ along
        half = np.abs(u).max()
        at = np.stack([(u + half) / (2 * half), (top - corners[..., 1]) / (top - bottom)], -1)
        shown = raster((at * inner + FREE) * FINE, (corners - middle) @ out, size, on, holes)
        # Every pixel of the picture from the fine ones that it covers.
        blocks = lambda a: a.reshape(CELL, FINE, CELL, FINE, -1).sum((1, 3))
        hit = (shown >= 0)[..., None]
        covered = blocks(hit.astype("f4"))[..., 0]
        mean = lambda a: blocks(np.where(hit, a[shown], 0)) / np.maximum(covered, 1)[..., None]
        colour, season = mean(colours), mean(seasons)
        facing = mean(np.stack([faces @ along, faces[:, 1], faces @ out], 1))
        _, (i, j) = distance_transform_edt(covered == 0, return_indices=True)      # or leaves get a dark rim from afar
        colour, season, facing, cover = colour[i, j], season[i, j], facing[i, j], covered / FINE ** 2
        # The material cuts at .4. Choose that cut so that as much of the picture stays as the tree covers.
        full = np.sort(cover.ravel())[::-1]
        cut = max(full[min(int(round(cover.sum())), full.size - 1)], 1 / FINE ** 2)
        alpha = np.clip(cover * (.4 / cut), 0, 1)
        row, col = divmod(view, 2)
        cell = np.s_[row * CELL:(row + 1) * CELL, col * CELL:(col + 1) * CELL]
        srgb = np.where(colour <= .0031308, colour * 12.92, 1.055 * np.maximum(colour, 0) ** (1 / 2.4) - .055)
        colour_sheet[cell] = (np.clip(np.dstack([srgb, alpha]), 0, 1) * 255).round()
        season_sheet[cell] = (np.clip(season, 0, 1) * 255).round()
        facing_sheet[cell] = (np.clip(trees.unit(facing) * .5 + .5, 0, 1) * 255).round()
        # Unreal's import repaints what is wholly clear; here alpha is a number, so it is never quite 0.
        season_sheet[cell][..., 3] = np.maximum(season_sheet[cell][..., 3], 1)
        for face, stands in ((1, lean), (-1, lean), (1, 0), (-1, 0)):
            first = len(shape["p"])
            for x, y in ((-1, 0), (1, 0), (1, 1), (-1, 1)):
                shape["p"].append(middle + along * x * half + out * face * stands * y + [0, bottom + y * (top - bottom), 0])
                # Lit like a round crown, from either side the same way, and not like a flat board.
                shape["n"].append(trees.unit(along * x * .6 + out * face * .5 + trees.UP * (.3 + .6 * y)))
                shape["uv"].append([(col * CELL + FREE + (x + 1) / 2 * inner) / (2 * CELL), (row * CELL + FREE + (1 - y) * inner) / (2 * CELL)])
                shape["c"].append([face > 0, stands > 0, 1, 1])
            for one in ((0, 1, 2), (0, 2, 3)):
                shape["i"].append([first + k for k in (one if face > 0 else one[::-1])])
    shape = {key: np.asarray(a) for key, a in shape.items()}
    shape["c"] = shape["c"].astype(float)
    return Image.fromarray(colour_sheet, "RGBA"), Image.fromarray(season_sheet, "RGBA"), Image.fromarray(facing_sheet, "RGB"), shape


def write_card(kind, which, name, to, pictures):
    """The far step of a tree: its shape in `to`, its three pictures card_<name>_*.png in `pictures`."""
    # From the tree as it is seen close by, so that both have the same outline and colours.
    colour, season, facing, shape = card(grown_tree(kind, which, None if kind == "dead_oak" else 0), pictures)
    colour.save(Path(pictures) / f"card_{name}_colour.png")
    season.save(Path(pictures) / f"card_{name}_season.png")
    facing.save(Path(pictures) / f"card_{name}_facing.png")
    return trees.write({"Card": shape}, to)


def main():
    if OUT.exists():
        shutil.rmtree(OUT)
    for folder in ("shapes", "pictures"):
        (OUT / folder).mkdir(parents=True)
    patch.main(OUT)
    with np.load(OUT / "patch.npz") as packed:          # Windows can't delete a file that is still open
        data = dict(packed)
    about = {"scans": {}, "shapes": {}, "cut": [], "steps": {}, "cards": [], "from": trees.FROM}
    for name in (BARK, PINE, STONE):
        pictures(name, OUT / "pictures")
    for name in SOIL:
        soil_pictures(name, OUT / "pictures")
    trees.make_leaf(OUT / "pictures/leaf.png")
    ripples(OUT / "pictures/ripples.png")
    trees.make_birch(OUT / "pictures")
    for _, kind in numbers.SPRAYS.values():
        sprays.sheet(kind).save(OUT / f"pictures/spray_{kind}.png")
    grown = plants.main(OUT / "shapes", scanned)
    for name, (many, scan) in grown.items():
        about["shapes"][name] = many
        if scan:
            about["scans"][name] = scan
            if scan not in about["cut"] and pictures(scan, OUT / "pictures"):
                about["cut"].append(scan)
    gear.log_end(OUT / "pictures")
    for name, (many, scans) in gear.main(OUT / "shapes", whole).items():
        about["shapes"][name] = many
        for scan in scans:
            about["scans"][f"{name}/{scan}"] = scan
            if scan != gear.ENDS and not list((OUT / "pictures").glob(f"{scan}_colour.*")) and pictures(scan, OUT / "pictures"):
                about["cut"].append(scan)
    about["growth"] = plants.SHAPES
    wanted = {k[2:] for k in data if k.startswith("s_")} | {name for many in plants.SHAPES.values() for name in many} - set(grown) - set(gear.SHAPES)
    for scan in sorted(json.loads((HERE / "scans.json").read_text("utf-8"))):
        if (SCANS / scan / "colour.jpg").exists():      # a material, no shape
            continue
        parts = {name: part for name, part in scanned(scan).items() if name in wanted}
        for name, (p, n, uv, i) in parts.items():
            c = np.ones((len(p), 4))
            about["shapes"][name] = trees.write({"Scan": dict(p=p, n=n, uv=uv, i=i, c=c)}, OUT / f"shapes/{name}.glb")
            about["scans"][name] = scan
            wanted.discard(name)
        if parts and scan not in about["cut"] and pictures(scan, OUT / "pictures"):
            about["cut"].append(scan)
    leaf, uv, tri = trees.leaf_shape()
    about["shapes"]["fallen_leaf"] = trees.write({"Dead": dict(p=leaf, n=np.tile([0., 1, 0], (len(leaf), 1)), uv=uv, i=tri, c=np.ones((len(leaf), 4)))},
                                                 OUT / "shapes/fallen_leaf.glb")
    for name, make in guild.SHAPES.items():
        about["shapes"][name] = trees.write({"Guild": make()}, OUT / f"shapes/{name}.glb")
    for name in undergrowth.KINDS:
        about["steps"][name] = [trees.write(undergrowth.make(name, step), OUT / f"shapes/{name}{f'_far{step}' if step else ''}.glb") for step in range(3)]
        about["shapes"][name] = about["steps"][name][0]
        trees.write(undergrowth.make(name, None), OUT / f"shapes/{name}_shade.glb")
    # Growing trees takes most of the time, so all cores do it at once.
    with ProcessPoolExecutor() as pool:
        jobs, shades = {}, []
        for kind, many in ((kind, one[1]) for kind, one in KINDS.items()):
            for k in range(len(many)):
                name = f"{kind}_{k + 1}"
                # The great oak stands only once and has no lighter versions. The others end in a flat picture.
                # Bare wood keeps every branch close by.
                every = [None] if name == "oak_1" else [None if kind == "dead_oak" else 0, *range(1, len(trees.TREE))]
                shapes = [OUT / f"shapes/{name}{f'_far{step}' if step else ''}.glb" for step in range(len(trees.FROM))]
                jobs[name] = [pool.submit(tree, kind, k, step, to) for step, to in zip(every, shapes)]
                if name != "oak_1":
                    shades.append(pool.submit(tree, kind, k, len(trees.TREE) - 1, OUT / f"shapes/{name}_shade.glb", True))
                    jobs[name].append(pool.submit(write_card, kind, k, name, shapes[-1], OUT / "pictures"))
                    about["cards"].append(name)
        for job in shades:
            job.result()
        for name, many in jobs.items():
            many = [job.result() for job in many]
            about["shapes"][name] = many[0]
            if len(many) > 1:
                about["steps"][name] = many

    wanted -= set(about["shapes"]) | {f"{name}_far{k}" for name, many in about["steps"].items() for k in range(1, len(many))}
    assert not wanted, f"no shape for {wanted}"

    # The ground: every ten centimetres in the piece, every metre around it.
    up, shore, layers = data["g_up"][::2, ::2], data["g_shore"][::2, ::2], data["g_layers"][::2, ::2]
    # Wet earth is dark at the edge. Under water the water itself takes the light, so the bed stays lighter.
    damp = (1 - patch.smooth(shore, .05, .75)) * (.3 + .7 * patch.smooth(shore, -.6, -.05))
    start = (patch.MIDDLE[0] - patch.SIDE / 2, patch.MIDDLE[1] - patch.SIDE / 2)
    colour = np.concatenate([layers[..., 1:], damp[..., None]], -1)
    every = np.ones((up.shape[0] - 1, up.shape[1] - 1), bool)
    trees.write({"Soil": sheet(up, .1, start, every, colour)}, OUT / "shapes/ground.glb")
    wet = (shore < .9)[:-1, :-1]
    trees.write({"Water": sheet(np.full_like(up, patch.WATER), .1, start, wet, np.ones(up.shape + (4,)))}, OUT / "shapes/water.glb")
    far = np.arange(-280, 281, 1.0)
    n, e = np.meshgrid(patch.MIDDLE[0] + far, patch.MIDDLE[1] + far, indexing="ij")
    high = patch.height_at(patch.heights(), n, e) - .03
    away = np.maximum(abs(n - patch.MIDDLE[0] + .5), abs(e - patch.MIDDLE[1] + .5))[:-1, :-1] > patch.SIDE / 2 - 1.5
    cover = np.concatenate([patch.Around().layers(n, e), np.zeros(n.shape + (1,))], -1)
    trees.write({"Soil": sheet(high, 1.0, (n[0, 0], e[0, 0]), away, cover)}, OUT / "shapes/far.glb")

    about["things"] = places(data, OUT / "things.bin")
    about["soil"], about["bark"], about["stone"] = SOIL, BARKS, STONE
    (OUT / "patch.npz").unlink()
    # The views, for unreal/Source/FFLook's stage: x east, y up, z south.
    see = lambda v: [v[1], v[2] + 114, -v[0]]
    views = [{"name": name, "eye": see(eye), "on": see(on), "wide": round(2 * np.degrees(np.arctan(18 / lens)), 1)} for name, (eye, on, lens) in VIEWS.items()]
    (OUT / "stage.json").write_text(json.dumps({"things": [], "effects": [], "lamps": [], "views": views}, indent=1), "utf-8")
    light = json.loads((HERE.parents[1] / "unreal/Data/light.json").read_text("utf-8"))
    # From the west-north-west, as in preview.py: from the side, through the wood, and into the haze.
    light["sun"].update(height=20, colour=[1.0, .72, .46], **{"from": 292})
    light["sky"]["light"] *= 1.9
    light["fog"].update(colour=[.60, .56, .48], density=light["fog"]["density"] * 4.5, start=10)
    (OUT / "light.json").write_text(json.dumps(light, indent=1), "utf-8")
    (OUT / "brook.json").write_text(json.dumps(about, indent=1), "utf-8")
    size = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file())
    print(f"{OUT.name}: {size / 1e6:.0f} MB, {sum(about['things'].values())} things of {len(about['things'])} shapes")


if __name__ == "__main__":
    main()

"""Felled logs of oak, birch and pine for the pictures in the menus: bark with its own relief, and ends with rings, heartwood
and the cracks of drying. Every point of the surface gets its height and its colour here, so nothing is a scan."""
import math

import bpy
import numpy as np

pi = math.pi
AROUND, ALONG, DEEP = 540, 520, 130


def soft(t):
    return t * t * (3 - 2 * t)


def step(value, low, high):
    return soft(np.clip((value - low) / (high - low), 0, 1))


def noise(x, y, wide, seed):
    """Smooth noise from 0 to 1. `y` closes after `wide` whole steps."""
    table = np.random.default_rng(seed).random((257, wide))
    a, b = np.floor(x).astype(int), np.floor(y).astype(int)
    u, v = soft(x - a), soft(y - b)
    a, a1, b, b1 = a % 257, (a + 1) % 257, b % wide, (b + 1) % wide
    return (table[a, b] * (1 - u) + table[a1, b] * u) * (1 - v) + (table[a, b1] * (1 - u) + table[a1, b1] * u) * v


def layers(x, y, wide, seed, many=4):
    total, share = 0, 0
    for i in range(many):
        total = total + noise(x * 2 ** i, y * 2 ** i, wide * 2 ** i, seed + i) * .5 ** i
        share += .5 ** i
    return total / share


def cells(x, y, wide, seed):
    """Scattered points: how far to the nearest and to the second nearest, a number of the nearest one's own, and the way
    to it."""
    points = np.random.default_rng(seed).random((257, wide, 3))
    a, b = np.floor(x).astype(int), np.floor(y).astype(int)
    first, second, own, along, across = np.full(x.shape, 9.0), np.full(x.shape, 9.0), *(np.zeros(x.shape) for _ in range(3))
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            at = points[(a + i) % 257, (b + j) % wide]
            dx, dy = a + i + at[..., 0] - x, b + j + at[..., 1] - y
            far = np.hypot(dx, dy)
            nearer = far < first
            second = np.where(nearer, first, np.minimum(second, far))
            own, along, across = (np.where(nearer, new, old) for new, old in ((at[..., 2], own), (dx, along), (dy, across)))
            first = np.where(nearer, far, first)
    return first, second, own, along, across


def blend(share, a, b):
    share = np.asarray(share)[..., None]
    return np.asarray(a) * (1 - share) + np.asarray(b) * share


def oak(x, turn, seed):
    """Long ridges that part and meet again, with deep furrows between them and a little lichen on top."""
    y = turn * 26
    bend = layers(x * 9, turn * 8, 8, seed, 3) * 2.6
    first, second, own, *_ = cells(x * 7.5, (y + bend) % 26, 26, seed + 9)
    crack = step(second - first, .02, .42)
    fine = layers(x * 60, turn * 90, 90, seed + 20)
    height = .0085 * crack + .0022 * fine * crack
    colour = blend(crack, (.012, .008, .006), blend(own, (.062, .043, .029), (.100, .073, .050)))
    colour = colour * (.62 + .76 * fine)[..., None]
    lichen = step(layers(x * 14, turn * 12, 12, seed + 40), .57, .68) * crack
    return height, blend(lichen * .36, colour, (.105, .115, .070)), .92


def birch(x, turn, seed):
    """White paper with dark lines across, some of it peeled off, and black scars where branches were."""
    soft_ = layers(x * 6, turn * 5, 5, seed, 4)
    paper = blend(step(soft_, .35, .7), (.45, .405, .345), (.60, .565, .510))
    peeled = step(layers(x * 17, turn * 3, 3, seed + 5, 3), .60, .635)
    height = .0009 * (1 - peeled) + .0010 * soft_
    colour = blend(peeled * .85, paper, blend(noise(x * 110, turn * 9, 9, seed + 6), (.36, .185, .095), (.46, .290, .180)))
    # The lines through which it breathes: short, across the stem, no two alike.
    for close, many, long_, seed_ in ((34, 11, .42, 12), (15, 5, .46, 13)):
        _, _, own, along, across = cells(x * close, turn * many, many, seed + seed_)
        wavy = along + .10 * (layers(turn * 40, x * 9 % 8, 8, seed + seed_ + 5, 2) - .5)
        ends = 1 - (np.abs(across) / (long_ * (.25 + .75 * own))) ** 2
        line = step(-np.abs(wavy) / np.sqrt(np.clip(ends, 1e-4, 1)), -.085, -.045) * (ends > 0)
        colour = blend(line * .88, colour, (.080, .060, .050))
        height = height + .0008 * line
    # Scars, wide and dark, with a brow above.
    for at, side, big in np.random.default_rng(seed + 30).random((4, 3)):
        far = np.hypot((x - .08 - .5 * at) / (.016 + .012 * big), ((turn - side + .5) % 1 - .5) / (.045 + .03 * big))
        ragged = far + .5 * (layers(x * 50, turn * 40, 40, seed + 31, 3) - .5)
        scar = step(-ragged, -1.0, -.72)
        colour = blend(scar, colour, (.030, .027, .026))
        height = height - .0025 * scar + .0030 * step(-np.abs(ragged - 1.12), -.22, 0)
    dust = layers(x * 30, turn * 30, 30, seed + 50)
    return height, colour * (.86 + .24 * dust)[..., None], .62


def pine(x, turn, seed):
    """Plates that flake off in thin sheets, orange where a sheet has just gone, with dark cracks between."""
    bend = layers(x * 11, turn * 9, 9, seed, 3) * 1.4
    first, second, own, *_ = cells(x * 13 + bend * .4, (turn * 17 + bend) % 17, 17, seed + 3)
    crack = step(second - first, .015, .17)
    sheets = np.floor(layers(x * 30 + own * 40, turn * 24, 24, seed + 7, 3) * 7) / 7
    fine = layers(x * 90, turn * 80, 80, seed + 8, 3)
    height = crack * (.0050 + .0045 * sheets + .0020 * own) + .0008 * fine
    colour = blend(np.clip(sheets * 1.35 - .15 + .3 * own, 0, 1), (.235, .070, .020), (.135, .078, .046))
    colour = blend(crack, (.014, .006, .004), colour) * (.70 + .60 * fine)[..., None]
    return height, colour, .84


# Bark, how thick it is, rings to the metre, sapwood, heartwood, how far the heartwood goes, how dark a ring is.
KINDS = {"oak": (oak, .013, 210, (.27, .150, .062), (.125, .058, .022), .74, .55),
         "birch": (birch, .006, 230, (.43, .290, .145), (.32, .180, .080), .35, .34),
         "pine": (pine, .012, 165, (.43, .245, .085), (.25, .088, .025), .60, .60)}


def face(points, colours):
    """A sheet of points, one row after another, that closes on itself across the rows."""
    rows, many = points.shape[:2]
    a = np.arange(rows - 1)[:, None] * many + np.arange(many)
    b = np.arange(rows - 1)[:, None] * many + (np.arange(many) + 1) % many
    corners = np.stack([a, b, b + many, a + many], -1).reshape(-1)
    mesh = bpy.data.meshes.new("log")
    mesh.vertices.add(rows * many)
    mesh.vertices.foreach_set("co", points.reshape(-1).astype("f4"))
    mesh.loops.add(len(corners))
    mesh.loops.foreach_set("vertex_index", corners.astype("i4"))
    mesh.polygons.add(len(corners) // 4)
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(corners), 4, dtype="i4"))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(corners) // 4, "?"))
    layer = mesh.attributes.new("own", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", colours.reshape(-1).astype("f4"))
    mesh.update()
    return mesh


def material():
    """Colour and roughness as the points say."""
    made = bpy.data.materials.get("own_log")
    if made:
        return made
    made = bpy.data.materials.new("own_log")
    made.use_nodes = True
    tree = made.node_tree
    shade, own = tree.nodes["Principled BSDF"], tree.nodes.new("ShaderNodeAttribute")
    own.attribute_name = "own"
    tree.links.new(own.outputs["Color"], shade.inputs["Base Color"])
    tree.links.new(own.outputs["Alpha"], shade.inputs["Roughness"])
    return made


def log(kind, middle, radius, long, seed, turn=0.0, lean=0.0):
    """One log along x, sawn off at both ends."""
    bark, thick, many, sap, heart, to_heart, dark = KINDS[kind]
    x, turns = np.meshgrid(np.linspace(0, long, ALONG), np.arange(AROUND) / AROUND, indexing="ij")
    height, colour, rough = bark(x + seed * .37, turns, seed)
    # No stem is quite round or quite straight.
    out = 1 + .022 * np.cos(2 * pi * turns * 2 + seed) + .014 * np.cos(2 * pi * turns * 3 + 2 * seed) + .05 * (layers(x * 3, turns * 4, 4, seed + 70, 2) - .5)
    wide = radius * out * (1 - .05 * x / long) - thick * .5 + height
    bow = .010 * np.sin(x / long * pi)

    def placed(across, up, along):
        return np.stack([middle[0] + along - long / 2, middle[1] - across - lean * (along - long / 2), middle[2] + up], -1)
    angle = 2 * pi * turns + turn
    colours = np.concatenate([colour, np.full((*colour.shape[:2], 1), rough)], -1)
    meshes = [face(placed(wide * np.cos(angle) + bow, wide * np.sin(angle), x), colours)]

    for end in (0, -1):
        share, turns_ = np.meshgrid(np.linspace(1, .001, DEEP), np.arange(AROUND) / AROUND, indexing="ij")
        edge = wide[end]
        far = share * edge
        # The heart of the tree lies a little beside the middle, and no ring is round.
        ringed = far * (1 + .10 * np.cos(2 * pi * turns_ + seed)) + .0035 * (layers(share * 5, turns_ * 6, 6, seed + 80 + end, 3) - .5)
        year = ringed * many + 1.3 * (noise(ringed * 60, turns_ * 0, 1, seed + 81) - .5)
        late = step(year % 1, .45, .93) * (1 - step(year % 1, .95, 1.0))
        inner = step(-ringed / radius, -to_heart - .03, -to_heart + .03)
        grain = layers(turns_ * 400, share * 9 % 9, 9, seed + 82, 2)
        saw = noise((far * np.sin(2 * pi * turns_ + .5) + 1) * 230, turns_ * 0, 1, seed + 83)
        wood = blend(inner, sap, heart) * (1 - dark * late + .22 * (grain - .5) + .16 * (saw - .5))[..., None]
        # Drying opens cracks from the middle, and some from the edge.
        gap = np.zeros_like(share)
        rand = np.random.default_rng(seed + 90 + end)
        for _ in range(6):
            at, reach, from_edge = rand.random(), .30 + .55 * rand.random(), rand.random() < .4
            aside = ((turns_ - at + .012 * (noise(share * 14, turns_ * 0, 1, seed + 91) - .5) + .5) % 1 - .5) * 2 * pi * far
            grows = np.clip((share - (1 - reach * .6)) / (reach * .6), 0, 1) if from_edge else np.clip(1 - share / reach, 0, 1)
            gap = np.maximum(gap, step(-np.abs(aside), -.0012 * grows ** .6 - 1e-6, 0) * (grows > 0))
        wood = blend(gap, wood, (.012, .006, .003))
        rim = step(far, edge - thick - .0016, edge - thick + .0004)
        inside = {"oak": (.040, .021, .012), "birch": (.24, .110, .045), "pine": (.105, .034, .013)}[kind]
        wood = blend(rim, wood, np.asarray(inside) * (.7 + .6 * grain)[..., None])
        inwards = 1 if end == 0 else -1
        deep = inwards * (.0030 * gap + .0005 * late + .0004 * saw + .0022 * np.clip((share - .97) / .03, 0, 1) ** 2)
        along = (0 if end == 0 else long) + deep
        angle = 2 * pi * turns_ + turn
        colours = np.concatenate([np.clip(wood, 0, 1), np.full((*wood.shape[:2], 1), .66)], -1)
        meshes.append(face(placed(far * np.cos(angle) + bow[end], far * np.sin(angle), along), colours))
    for mesh in meshes:
        mesh.materials.append(material())
        bpy.context.scene.collection.objects.link(bpy.data.objects.new("log", mesh))


def stack(kind):
    """Three of them, as they lie in the bag."""
    seed = {"oak": 3, "birch": 14, "pine": 25}[kind]
    log(kind, (0, -.128, .122), .122, .66, seed, 0.4)
    log(kind, (.02, .124, .112), .112, .63, seed + 100, 2.1, .02)
    log(kind, (-.02, -.006, .318), .108, .65, seed + 200, 4.0, -.03)

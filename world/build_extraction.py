#!/usr/bin/env python3
"""Draft terrain layouts of the three extraction maps, 2 x 2 km each.

    python3 world/build_extraction.py OUT_FOLDER [--picture FILE] [--only abbey,salt_mine,kings_road] [--pack]

Writes per map a picture, the heights (cm, .npz) and the layout (.json), and one picture of all three.
Names, positions and ways out come from the lists in world/extraction/. Each map is a description below: land features, places, starts, ways out. The same code turns any
of them into land, paths, cover and loot, and then checks on a grid of half a metre that a body on
foot gets from every start to every place, way out and loot spot. With --pack each map is
also written as a map pack that the game loads. Needs numpy, scipy and Pillow.
"""
import argparse
import json
import math
import pathlib
import sys
import zlib

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from scipy.ndimage import binary_dilation, binary_erosion, distance_transform_edt, label
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra, minimum_spanning_tree
from scipy.spatial import cKDTree

import abbey_blocks
import build_map as land
import pack
from build_map import CELL, Noise, index, nearest, resampled_line, smooth

SIZE = 2048
HALF = SIZE / 2
FINE = .5                       # metres between the points that the walking check looks at
STEP = .5                       # a step is this long and rises less than this: below 45 degrees
WADE = 1.05                     # deeper water stops a body, as in build_map.Walks

# Name: half width, half depth, height (metres), stops a body, colour in the picture.
THINGS = {
    "oak": (.4, .4, 7, True, (52, 82, 40)), "pine": (.35, .35, 10, True, (34, 66, 44)),
    "dead_tree": (.35, .35, 5, True, (105, 92, 74)), "bush": (1.3, 1.1, 1.8, False, (86, 112, 52)),
    "boulder": (1.3, 1.1, 1.6, True, (128, 124, 116)), "crag": (3.5, 2.6, 4, True, (112, 108, 102)),
    "broken_wall": (4.5, .5, 1.4, True, (88, 74, 66)), "fence": (6, .25, 1.2, True, (122, 94, 58)),
    "hedge": (7, .9, 2.0, True, (66, 92, 38)), "cart": (1.7, .9, 1.5, True, (130, 82, 40)),
    "barrels": (1.1, 1.0, 1.2, True, (112, 70, 38)), "woodpile": (2.4, .9, 1.5, True, (140, 108, 66)),
    "way_stone": (.4, .4, 2.0, True, (170, 166, 152)), "salt_heap": (2.6, 2.6, 2.4, True, (214, 208, 196)),
    "wall": (0, 0, 3.2, True, (58, 46, 40)), "landmark": (0, 0, 20, True, (28, 20, 18)),
}


HERE = pathlib.Path(__file__).resolve().parent / "extraction"


# Everything below is in the metres of the place lists: x east, y north, from the south-west corner.
def pt(x, y):
    return (max(-1015, min(1015, x - 1000)), max(-1015, min(1015, y - 1000)))


def pts(*xy):
    return [pt(x, y) for x, y in xy]


def lake(x, y, rx, ry, level, depth=2.1):
    return (*pt(x, y), rx, ry, level, depth)


def dome(x, y, rx, ry, tall):
    return (*pt(x, y), rx, ry, tall)


def load(key, extra):
    """A map: names, positions and ways out from its list in extraction/, the rest from `extra`."""
    listed = json.loads((HERE / f"{key}.json").read_text())
    every, below = [], []
    for one in listed["places"]:
        kind, tier = extra["kinds"][one["name"]]
        x, z = pt(one["x"], one["y"])
        p = {"name": one["name"], "x": x, "z": z, "r": one["r"], "tier": tier, "kind": kind, "what": one["what"], "level": one.get("level", 0)}
        (below if p["level"] else every).append(p)
    for p in every:
        if p["name"] in extra.get("lips", {}):              # a hole: one walks to its lip, not its middle
            p["goal"] = pt(*extra["lips"][p["name"]])
    ways = [{"name": e["name"], **dict(zip(("x", "z"), pt(e["x"], e["y"])))} for e in listed["exits"]]
    return {**extra, "places": every, "below": below, "exits": ways}


# Twelve starts round the edge, as in the plan: solo all, duo and squad a subset.
STARTS = [(1250, 1935), (1690, 1790), (1935, 1330), (1940, 730), (1720, 210), (1260, 60),
          (740, 65), (290, 220), (65, 700), (70, 1290), (300, 1795), (730, 1930)]
STARTS_USED = {"solo": list(range(12)), "duo": [0, 2, 4, 6, 8, 10], "squad": [0, 3, 6, 9]}

ROAD_A = pts((0, 645), (140, 620), (290, 550), (420, 520), (600, 510), (820, 575), (1010, 610), (1180, 640), (1340, 715), (1500, 690), (1700, 720), (1850, 685), (2000, 690))
RIVER_A = [(0, 1540), (110, 1525), (235, 1470), (390, 1440), (560, 1380), (690, 1275), (790, 1170), (880, 1090), (1000, 1050)]
RIVER_B = [(1000, 1050), (1150, 985), (1225, 870), (1330, 730), (1420, 620), (1500, 520), (1585, 420), (1665, 300), (1700, 160), (1775, 0)]


def abbey_paths():
    listed = json.loads((HERE / "abbey.json").read_text())
    at = {p["id"]: (p["x"], p["y"]) for p in listed["places"]}
    ex = [(e["x"], e["y"]) for e in listed["exits"]]
    a = at
    ways = [(ex[0], (200, 590), a[18]), (a[18], (330, 440), a[14]), (a[14], (110, 210), ex[8]), (a[18], (440, 640), a[4]), (a[4], (520, 920), a[11]),
            (a[11], (450, 1090), a[20]), (a[20], (190, 1340), a[24]), (a[24], (130, 1525), ex[2]), (a[24], (230, 1640), a[8]), (a[8], (210, 1850), ex[4]),
            (a[11], (590, 1230), a[5]), (a[5], (640, 1560), a[15]), (a[15], (860, 1720), a[3]), (a[3], (930, 1850), ex[3]), (a[3], (1180, 1700), a[9]),
            (a[9], (1540, 1770), a[13]), (a[13], (1900, 1810), ex[5]), (a[13], (1680, 1640), a[6]), (a[6], (1420, 1430), a[19]), (a[19], (1040, 1530), a[3]),
            (a[19], (1210, 1320), a[10]), (a[10], (1520, 1080), a[7]), (a[6], (1760, 1300), ex[11]), (a[7], (1620, 860), a[21]), (a[21], (1500, 720), a[2]),
            (a[7], (1840, 800), a[22]), (a[22], (1780, 450), a[17]), (a[17], (1900, 120), ex[9]), (a[2], (1330, 420), a[16]), (a[16], (1040, 300), a[23]),
            (a[23], (830, 420), a[12]), (a[23], (930, 120), ex[10]), (a[2], (1560, 230), ex[7]), (a[22], (1950, 460), ex[6]), (a[12], (720, 850), a[11]),
            (a[22], (1930, 660), ex[1]), (a[14], (470, 230), a[23])]
    return [pts(*w) for w in ways]


ABBEY = load("abbey", {
    "name": "Abbey Valley", "seed": 71, "base": 30, "spacing": 13,
    "note": "A wooded valley: the abbey stands in its drowned lake, the river leaves south-east through a gorge under the Fallen Hand.",
    "kinds": {"Sunken Abbey": ("abbey", 5), "The Fallen Hand": ("ruin", 4), "Tolling Tower": ("tower", 4), "Drowned Foundry": ("works", 4),
              "Hanging Market": ("yard", 4), "Sleeping Giant": ("ruin", 4), "Rail Yard": ("yard", 3), "Gear Vault": ("tower", 3),
              "Pendulum Cut": ("quarry", 3), "Dial Mere": ("stones", 3), "Bellfounders' Village": ("village", 3), "Toll Bridge Inn": ("farm", 3),
              "Orrery Hill": ("stones", 3), "Charcoal Woods": ("camp", 2), "Broken Aqueduct": ("ruin", 3), "Keywinders' Graveyard": ("stones", 2),
              "Salt Caves": ("quarry", 2), "Gallows Crossroad": ("camp", 1), "Hour Stones": ("stones", 2), "Leaning Mill": ("works", 2),
              "Beast Pens": ("farm", 2), "Watch Ruin": ("tower", 2), "Tinkers' Camp": ("camp", 1), "Ferry Steps": ("camp", 1)},
    "flooded": {"Sunken Abbey": (30, .45), "Dial Mere": (31, .35), "Drowned Foundry": (31.5, .45)},      # water level, depth
    "ridges": [],
    "domes": [dome(x, y, r, r, 30 * t) for x, y, r, t in ((1900, 1700, 230, 1.0), (1580, 1500, 170, .9), (1780, 1400, 200, .6), (1500, 1900, 250, .9),
              (1150, 1880, 200, .7), (120, 1900, 260, 1.0), (430, 1850, 180, .5), (100, 900, 180, .6), (1900, 900, 180, .5), (1900, 450, 200, .8),
              (1350, 160, 210, .7), (560, 120, 200, .5), (1100, 1420, 120, .35), (720, 1750, 150, .4), (60, 400, 160, .5))],
    # Points, level at start and end, half width, depth.
    "rivers": [(pts(*RIVER_A), 33, 30, 18, 2.0), (pts(*RIVER_B), 30, 23, 18, 2.0),
               (pts((640, 0), (700, 160), (765, 330), (790, 470), (830, 560), (930, 650), (1050, 700), (1180, 760), (1255, 830)), 30, 28, 4, .5),
               (pts((690, 1275), (560, 1180), (400, 1175), (268, 1140), (300, 1000), (400, 860), (470, 780), (620, 700), (790, 480)), 32, 30, 3, .5)],
    "lakes": [lake(1000, 1050, 205, 170, 30, .8), lake(1330, 1180, 92, 80, 31, .5), lake(470, 735, 105, 62, 31.5, .6)],
    "gorge": {"points": pts(*RIVER_B[2:]), "half": 40, "depth": 15},
    "bridges": [("The Fallen Hand", pt(1401, 437), pt(1599, 603), 9)],
    "roads": [ROAD_A, pts((1870, 1720), (1830, 1580), (1770, 1420), (1790, 1230), (1720, 1070), (1720, 980), (1760, 860), (1880, 720), (1925, 560), (1940, 420), (2000, 330))],
    "paths": abbey_paths(),
    "woods": [(*pt(x, y), rx, ry, kinds) for x, y, rx, ry, kinds in (
        (350, 1700, 130, 100, "oak"), (620, 1350, 90, 70, "oak"), (640, 1450, 110, 90, "oak"), (330, 880, 150, 130, "oak"), (80, 1000, 90, 180, "oak"),
        (1420, 1480, 110, 90, "oak"), (1620, 1150, 130, 90, "oak"), (1400, 260, 120, 160, "oak"), (840, 900, 90, 60, "oak"), (1880, 560, 80, 140, "oak"),
        (250, 180, 260, 180, "pine"), (500, 80, 250, 120, "pine"), (1300, 1960, 420, 100, "pine"), (300, 1960, 330, 80, "pine"),
        (1930, 1000, 90, 380, "pine"), (1800, 120, 180, 120, "pine"), (60, 300, 90, 280, "pine"))],
    "crags": 14, "rim": 34, "swell": 2.2,
    "mix": {"oak": 26, "pine": 12, "bush": 28, "boulder": 7, "broken_wall": 8, "dead_tree": 6, "fence": 5, "cart": 2, "woodpile": 3, "way_stone": 2},
    "colour": {"low": (98, 112, 66), "high": (128, 122, 86)},
})

PONDS = [(230, 1330, 120, 80), (700, 1620, 110, 70), (260, 1650, 90, 65), (1150, 1620, 100, 60), (130, 720, 70, 110), (880, 190, 120, 70),
         (1700, 880, 90, 55), (430, 210, 100, 60), (1800, 1350, 80, 100), (1330, 250, 110, 60), (760, 1830, 120, 55)]

MINE = load("salt_mine", {
    "name": "The Drowned Salt Mine", "seed": 72, "base": 40, "spacing": 14,
    "note": "White salt flats, brine ponds, spoil heaps and headframes. Three levels of tunnels lie under the middle 1.2 x 1.2 km (red dashes).",
    "kinds": {"Great Headframe": ("works", 5), "Brine Works": ("works", 4), "Spoil Mountains": ("heaps", 3), "Miners' Town": ("village", 3),
              "Pump House": ("works", 4), "Sinkhole": ("hole", 3), "Rail Sidings": ("yard", 3), "Evaporation Pans": ("pans", 2),
              "Winding Shed": ("works", 3), "Salt Chapel": ("chapel", 4), "Stables Below": ("farm", 3), "Tool Halls": ("works", 3),
              "Cart Loops": ("yard", 3), "Crystal Cathedral": ("ruin", 5), "Black Lake": ("camp", 3), "Fungus Gardens": ("camp", 2),
              "Collapsed Face": ("quarry", 2), "The Drowned Escapement": ("works", 5), "Sealed Stores": ("tower", 4), "Brine Falls": ("camp", 2)},
    "lips": {"Sinkhole": (1000, 495)},
    "ridges": [],
    "domes": [dome(*d) for d in ((200, 1900, 200, 170, 9), (1850, 150, 220, 200, 11), (100, 150, 240, 220, 12), (1880, 1900, 200, 180, 10), (1750, 720, 130, 120, 6))],
    "rivers": [],
    "lakes": [lake(x, y, rx, ry, 39.6, .9) for x, y, rx, ry in PONDS],
    # White heaps: the big ones of the Spoil Mountains and small ones over the flats. Paths wind between them.
    "heaps": [dome(*h) for h in ((1470, 1590, 62, 55, 24), (1600, 1540, 55, 60, 20), (1520, 1440, 48, 44, 16), (1420, 1500, 40, 40, 12),
              (1640, 1650, 45, 40, 14), (1800, 1750, 40, 36, 12), (1700, 1820, 34, 30, 10), (1880, 1620, 36, 34, 11), (1550, 1870, 40, 34, 10),
              (740, 1330, 22, 20, 6), (1230, 1420, 26, 24, 7), (870, 1430, 20, 18, 5), (1420, 900, 30, 24, 8), (1100, 620, 22, 22, 6),
              (770, 560, 26, 22, 7), (650, 900, 18, 18, 5), (1800, 1180, 34, 30, 9), (90, 270, 36, 30, 9), (1250, 850, 20, 18, 5))],
    "bridges": [],
    "roads": [pts(*l) for l in (
        ((1000, 1070), (1180, 990), (1400, 960), (1590, 1035), (1760, 1070), (2000, 1080)), ((1590, 1035), (1560, 1200), (1500, 1380), (1505, 1500)),
        ((1000, 1070), (820, 1180), (640, 1330), (540, 1420)), ((1620, 1010), (1640, 860), (1560, 700), (1520, 660)),
        ((0, 520), (150, 540), (330, 590), (500, 610), (690, 720), (830, 900), (960, 1040)), ((500, 610), (640, 520), (880, 440), (1000, 495)),
        ((1000, 1100), (1000, 1320), (1060, 1620), (1000, 1800), (1000, 1990)))],
    "paths": [pts(*l) for l in (
        ((10, 1500), (200, 1450), (520, 1450)), ((150, 1900), (300, 1700), (520, 1450)), ((10, 900), (150, 940), (240, 940), (620, 1100), (960, 1090)),
        ((500, 620), (350, 800), (300, 950), (380, 1250), (520, 1450)), ((500, 620), (600, 330), (760, 10)), ((1000, 495), (1250, 500), (1500, 620)),
        ((1500, 620), (1700, 520), (1990, 400)), ((1500, 620), (1650, 400), (1850, 120)), ((1000, 495), (1300, 180), (1500, 10)),
        ((1520, 1520), (1760, 1660), (1990, 1800)), ((1000, 1100), (1180, 1300), (1520, 1520)), ((1180, 1300), (960, 1400), (520, 1450)),
        ((1620, 1050), (1700, 880), (1500, 620)), ((500, 620), (300, 450), (10, 520)))],
    "woods": [(*pt(x, y), rx, ry, kinds) for x, y, rx, ry, kinds in (
        (200, 200, 220, 160, "dead_tree"), (100, 1800, 90, 200, "dead_tree"), (1900, 500, 90, 200, "dead_tree"), (1150, 90, 200, 70, "dead_tree"),
        (650, 420, 100, 80, "salt_heap"), (1350, 1100, 130, 90, "salt_heap"), (750, 1050, 100, 90, "barrels"), (1200, 750, 120, 90, "woodpile"),
        (900, 1600, 160, 100, "salt_heap"), (1650, 250, 130, 100, "boulder"))],
    "crags": 7, "rim": 24, "swell": .9,
    "mix": {"dead_tree": 12, "bush": 14, "boulder": 16, "salt_heap": 18, "broken_wall": 8, "cart": 8, "barrels": 8, "woodpile": 8, "fence": 8},
    "colour": {"low": (188, 180, 166), "high": (232, 228, 218)},
})

ROAD_K = pts((0, 900), (120, 905), (250, 900), (380, 885), (480, 900), (640, 935), (800, 930), (890, 1010), (940, 1110), (1000, 1145), (1090, 1150),
             (1220, 1080), (1400, 1035), (1560, 1040), (1700, 1100), (1860, 1115), (2000, 1100))

KINGS = load("kings_road", {
    "name": "The King's Road", "seed": 73, "base": 34, "spacing": 17,
    "note": "Open rolling farmland, beech woods north. The road crosses the river on the toll bridge; hedges, fields and woods give the ambushes.",
    "kinds": {"Toll Bridge": ("yard", 4), "Inn Yard": ("farm", 4), "Customs House": ("works", 4), "Vineyard Terraces": ("farm", 4),
              "Hill Abbey Chapel": ("chapel", 3), "Old Watchtower": ("tower", 3), "The Long Farm": ("farm", 3), "Mill Weir": ("works", 3),
              "Gallows Bend": ("camp", 2), "Fair Field": ("yard", 4), "Stone Quarry": ("quarry", 3), "Beech Hollow": ("camp", 3),
              "Fallen Milestone Giant": ("stones", 1), "Charity Well": ("stones", 1), "Clockmaker's Waystation": ("works", 3),
              "Burnt Hamlet": ("village", 2), "Orchard Press": ("farm", 2), "Ferry House": ("chapel", 1), "Hunter's Blinds": ("tower", 1),
              "Cloth Barges": ("camp", 2)},
    "ridges": [],
    "domes": [dome(*d) for d in ((300, 1300, 190, 160, 22), (600, 1520, 170, 150, 18), (1400, 330, 260, 190, 16), (1700, 250, 180, 150, 18),
              (1650, 700, 190, 160, 12), (1600, 1380, 160, 130, 9), (150, 300, 220, 180, 12), (1100, 1900, 300, 160, 14),
              (250, 1850, 260, 180, 20), (1850, 1650, 180, 170, 10), (1100, 300, 160, 130, 9), (300, 700, 150, 110, 6))],
    "rivers": [(pts((790, 2000), (805, 1850), (760, 1650), (790, 1430), (815, 1250), (780, 1080), (800, 930), (850, 760), (880, 600), (850, 450), (800, 300), (790, 160), (770, 0)), 33, 25, 20, 2.0),
               (pts((2000, 1510), (1850, 1440), (1700, 1480), (1500, 1620), (1340, 1500), (1100, 1430), (960, 1360), (805, 1330)), 35, 30.5, 6, .5)],
    "lakes": [lake(880, 520, 66, 58, 27.6, 1.5)],
    "bridges": [("Toll Bridge", pt(752, 927), pt(852, 958), 12)],
    "roads": [ROAD_K],
    "wagon_halts": ["Toll Bridge", "Inn Yard"],
    "paths": [pts(*l) for l in (
        ((250, 900), (230, 1100), (300, 1300), (120, 1450), (10, 1600)), ((300, 1300), (450, 1400), (600, 1500), (650, 1750), (500, 1990)),
        ((600, 1500), (720, 1800), (800, 1990)), ((900, 1800), (820, 1810), (720, 1800)), ((900, 1800), (1050, 1720), (1200, 1650), (1300, 1990)),
        ((1200, 1650), (1450, 1700), (1750, 1650), (1990, 1850)), ((1750, 1650), (1600, 1350), (1400, 1040)), ((1600, 1350), (1850, 1200), (1860, 1115)),
        ((1200, 1650), (1100, 1400), (1000, 1145)), ((480, 900), (420, 700), (350, 450), (10, 250)), ((350, 450), (600, 420), (850, 450)),
        ((850, 450), (970, 560), (1100, 700), (1000, 900), (890, 1010)), ((1100, 700), (1280, 560), (1400, 420), (1450, 10)),
        ((1400, 420), (1600, 330), (1700, 250), (1990, 200)), ((1700, 720), (1990, 700)), ((1400, 1035), (1520, 860), (1650, 700), (1540, 520), (1400, 420)),
        ((850, 450), (720, 300), (790, 160), (760, 10)), ((350, 450), (400, 200), (700, 160)), ((800, 1250), (880, 1180), (940, 1110)),
        ((800, 1250), (560, 1150), (300, 1300)))],
    "woods": [(*pt(x, y), rx, ry, kinds) for x, y, rx, ry, kinds in (
        (250, 1850, 260, 150, "oak"), (620, 1900, 120, 100, "oak"), (1100, 1850, 220, 140, "oak"), (1400, 1880, 200, 110, "oak"),
        (1700, 1750, 130, 110, "oak"), (1000, 1550, 150, 130, "oak"), (1350, 1550, 120, 90, "oak"), (100, 1350, 110, 150, "oak"),
        (350, 1100, 110, 80, "oak"), (600, 700, 90, 80, "oak"), (1180, 800, 100, 70, "oak"), (1000, 350, 110, 90, "oak"),
        (150, 80, 200, 90, "pine"), (1200, 80, 260, 90, "pine"), (1920, 450, 90, 200, "pine"), (1900, 850, 80, 110, "pine"))],
    "fields": [pt(*f) for f in ((150, 1150), (220, 1620), (420, 1720), (550, 1100), (640, 1250), (130, 700), (300, 620), (180, 420), (520, 620),
               (560, 280), (620, 140), (470, 130), (1020, 1270), (1180, 1300), (1300, 1220), (1500, 1220), (1800, 1350), (1750, 950),
               (1550, 850), (1420, 700), (1250, 900), (1020, 1050), (1150, 560), (1200, 250), (1560, 180), (1850, 1000), (1050, 180),
               (600, 1000), (80, 180), (1870, 620))],
    "crags": 8, "rim": 24, "swell": 2.2,
    "mix": {"oak": 17, "bush": 26, "hedge": 18, "fence": 12, "boulder": 7, "way_stone": 4, "broken_wall": 7, "cart": 4, "woodpile": 4, "pine": 4},
    "colour": {"low": (124, 132, 70), "high": (156, 144, 94)},
})

MAPS = {"abbey": ABBEY, "salt_mine": MINE, "kings_road": KINGS}

axis = np.arange(SIZE // CELL, dtype=np.float32) * CELL - HALF
X, Z = axis[None, :], axis[:, None]


def along(points, step=4):
    line = resampled_line(points, step, 20)
    return line, np.linspace(0, 1, len(line))


def shape(d, noise):
    """The land alone, from the features of a description."""
    sw = d["swell"]
    h = d["base"] + sw * noise(140) + sw * .32 * noise(48) + sw * .09 * noise(14)
    warp = noise(110)
    hills = np.zeros_like(h)
    for points, tall, wide in d["ridges"]:
        line, _ = along(points)
        away, _ = nearest(line, np.zeros(len(line)), wide * 1.6)
        rise = tall * (1 - smooth(0, wide, np.minimum(away, 9999) * (1 + .18 * warp)))
        hills = np.maximum(hills, rise * (1 + .12 * noise(70)))
    for x, z, rx, rz, tall in d["domes"]:
        q = np.hypot((X - x) / rx, (Z - z) / rz) * (1 + .12 * warp)
        hills = np.maximum(hills, tall * (1 - smooth(0, 1.25, q)))
    h = h + hills
    # Hillsides break into steps of rock with ledges; where the rock is soft the slope stays whole.
    tall = d["crags"]
    gz, gx = np.gradient(pack.gaussian_filter(h, 4), CELL)
    step = h / tall + .4 * noise(130) + .1 * noise(28)
    cut = (np.floor(step) + smooth(.66, .94, step - np.floor(step)) - step) * tall
    h = h + cut * smooth(.12, .28, np.hypot(gx, gz)) * smooth(-.8, 0, noise(190))
    # Gullies on the flanks, so that no long slope is one clean plane.
    h = h - 2.6 * smooth(.55, .95, 1 - np.abs(noise(95))) * smooth(.1, .25, np.hypot(gx, gz))
    # The edge of the map is closed by high rock.
    edge = np.maximum(np.abs(X), np.abs(Z)) + 14 * noise(80)
    h = h + d["rim"] * smooth(HALF - 34, HALF - 6, edge) + 8 * smooth(HALF - 90, HALF - 40, edge)

    water = np.full(h.shape, np.nan, np.float32)
    wave = Noise(d["seed"] + 1000)                   # of its own, so that nothing else of the map moves
    for points, top, bottom, half, depth in d["rivers"]:
        line, share = along(points, 3)
        away, level = nearest(line, top + (bottom - top) * share, 140)
        away = np.maximum(0, away + 2.4 * wave(28) + 1.1 * wave(10))      # no bank is a ruled line
        banks = level + .7 + np.maximum(0, away - half - 3) * .16
        w = 1 - smooth(half + 12, half + 95, away)
        w = np.where(np.isfinite(water), 0, w)          # banks never fill an earlier river
        h = h * (1 - w) + np.clip(h, level + .7, banks) * w
        h = np.where(away < half, level - depth + (depth + .3) * smooth(half * .55, half, away), h)
        water = np.where(away < half + 1.5, level, water)
    river = np.isfinite(water)
    for x, z, rx, rz, level, depth in d["lakes"]:
        q = np.hypot((X - x) / rx, (Z - z) / rz) * (1 + .14 * noise(55))
        shore = level + .6 + np.maximum(0, q - 1) * min(rx, rz) * .12
        w = 1 - smooth(1.05, 1.7, q)
        w = np.where(river, 0, w)                   # neither shore nor shallows dam a river
        h = h * (1 - w) + np.clip(h, level + .5, shore) * w
        bed = level + .25 - (depth + .25) * smooth(0, .45, 1 - q)
        h = np.where(q < 1, np.where(river, np.minimum(h, bed), bed), h)
        water = np.where(q < 1.06, level, water)
    return h.astype(np.float32), water, river


def level_grounds(d, h, water, river):
    """A level ground under every place, with a long gentle foot. Flooded places lie just under their water."""
    for p in d["places"]:
        if p["kind"] in ("heaps", "hole"):
            continue
        dist = np.hypot(X - p["x"], Z - p["z"])
        flood = d.get("flooded", {}).get(p["name"])
        if flood:                                   # all of it at wading depth, the river too
            level, deep = flood
            w = 1 - smooth(p["r"] * .8, p["r"] * 1.1, dist)
            h = h * (1 - w) + (level - deep) * w
            water = np.where(dist < p["r"] * .95, level, water)
            continue
        core = dist < p["r"] * .8
        level = float(np.median(h[core & ~river])) if (core & ~river).any() else float(np.median(h[core]))
        wet = water[(dist < p["r"]) & ~river]
        if np.isfinite(wet).any():
            level = max(level, float(np.nanmax(wet)) + .7)
        near = water[(dist < p["r"]) & river]
        if np.isfinite(near).any():
            level = max(level, float(np.nanmax(near)) + .7)
        w = 1 - smooth(p["r"] * .7, p["r"] * 1.4, dist)
        w = np.where(river, 0, w)
        h = h * (1 - w) + level * w
        water = np.where((dist < p["r"] * .9) & ~river, np.nan, water)
    for p in d["exits"] + d["starts"]:
        dist = np.hypot(X - p["x"], Z - p["z"])
        r, c = index([(p["x"], p["z"])])
        wet = float(water[r, c][0])
        if wet > h[r, c][0]:                        # a way out on water: a landing
            w = 1 - smooth(12, 30, dist)
            h = h * (1 - w) + (wet + .4) * w
            water = np.where(dist < 14, np.nan, water)
        else:
            w = 1 - smooth(10, 42, dist)
            h = h * (1 - w) + float(np.median(h[dist < 14])) * w
    return h.astype(np.float32), water.astype(np.float32)


def lips(h, water):
    """No water stands higher than the land beside it: a low bank round it, which runs out gently."""
    dry = ~np.isfinite(water)
    away, (r, c) = distance_transform_edt(dry, sampling=CELL, return_indices=True)
    bank = water[r, c] + .1 - .16 * np.maximum(0, away - 6)
    return np.where(dry, np.maximum(h, bank), h).astype(np.float32)


def place_starts(d, water):
    """The twelve starts, each moved off any place and water that the list puts there."""
    out = []
    for sx, sy in STARTS:
        x, z = pt(sx, sy)
        for k in range(400):
            a, q = k * 2.4, 8 * math.sqrt(k)
            u, v = max(-960, min(960, x + q * math.cos(a))), max(-960, min(960, z + q * math.sin(a)))
            r, c = index([(u, v)])
            if not np.isfinite(water[r, c][0]) and all(math.hypot(u - p["x"], v - p["z"]) > p["r"] + 25 for p in d["places"]):
                break
        out.append({"x": float(round(u)), "z": float(round(v))})
    return out


def landforms(d, h, water, noise):
    """What is cut or heaped after the grounds are level: the gorge, the spoil heaps, the pans."""
    g = d.get("gorge")
    if g:
        line, share = along(g["points"], 3)
        levels = np.array([float(water[index([p])][0]) for p in line])
        levels = np.where(np.isfinite(levels), levels, np.nanmin(levels))
        away, level = nearest(line, levels, 190)
        _, part = nearest(line, share, 190)
        half = g["half"] * (1 + .12 * noise(60))
        deep = g["depth"] * smooth(0, .3, np.where(away < 190, part, 0))
        rim = level + .7 + deep
        w = np.where(away < 190, 1 - smooth(half + 14, half + 130, away), 0)
        high = h * (1 - w) + np.maximum(h, rim) * w
        wall = level + .7 + deep * smooth(half, half + 14, away)
        h = np.where((away < 20) & np.isfinite(water), h, np.where(away < half + 14, wall, high)).astype(np.float32)
        water = np.where((away >= 22) & (away < half + 14) & (part > .3), np.nan, water).astype(np.float32)
    for x, z, rx, rz, tall in d.get("heaps", []):
        q = np.hypot((X - x) / rx, (Z - z) / rz) * (1 + .1 * noise(40))
        h = (h + tall * np.clip(1 - q, 0, 1) ** .9).astype(np.float32)
    for p in d["places"]:
        if p["kind"] == "pans":                     # four by three flat ponds, ankle deep, dikes between
            r, c = index([(p["x"], p["z"])])
            base = float(h[r, c][0])
            w = 1 - smooth(130, 190, np.maximum(np.abs(X - p["x"]), np.abs(Z - p["z"])))
            h = (h * (1 - w) + base * w).astype(np.float32)
            water = np.where(w > .99, np.nan, water).astype(np.float32)
            for i in range(4):
                for j in range(3):
                    on = (np.abs(X - p["x"] - (i - 1.5) * 60) < 26) & (np.abs(Z - p["z"] - (j - 1) * 56) < 24)
                    h = np.where(on, base - .35, h).astype(np.float32)
                    water = np.where(on, base - .1, water).astype(np.float32)
    return h, water


def holes(d, h):
    """A collapse, cut after the paths: sheer sides, nothing walks down."""
    for p in d["places"]:
        if p["kind"] == "hole":
            q = np.hypot(X - p["x"], Z - p["z"]) / (p["r"] * .55)
            h = (h - 14 * (1 - smooth(.82, 1.0, q))).astype(np.float32)
    return h


def decks(d, h, water):
    """Bridges: the heights and water as a body on them finds them, and where they are."""
    walk, dry, on, listed = h.copy(), water.copy(), np.zeros(h.shape, bool), []
    for name, a, b, wide in d["bridges"]:
        ab = np.subtract(b, a)
        long = math.hypot(*ab)
        t = ((X - a[0]) * ab[0] + (Z - a[1]) * ab[1]) / long ** 2
        off = np.abs((X - a[0]) * ab[1] - (Z - a[1]) * ab[0]) / long
        deck = (off < wide / 2) & (t >= 0) & (t <= 1)
        ha, hb = (float(h[index([e])][0]) for e in (a, b))
        walk = np.where(deck, ha + (hb - ha) * t, walk).astype(np.float32)
        dry = np.where(deck, np.nan, dry).astype(np.float32)
        on |= deck
        listed.append({"name": name, "from": [*a, round(ha, 1)], "to": [*b, round(hb, 1)], "width": wide, "length_m": round(long)})
    return walk, dry, on, listed


def find_paths(d, h, water):
    """Ways that join every place, start and way out to its neighbours, over the gentlest ground."""
    step = 4
    low, wet = h[::step, ::step], np.isfinite(water[::step, ::step])
    n = len(low)
    keep_out = np.zeros((n, n), bool)
    for p in d["places"]:
        if p["kind"] == "hole":
            keep_out |= (np.hypot(X - p["x"], Z - p["z"]) < p["r"] * .65)[::step, ::step]
    at = np.arange(n * n).reshape(n, n)
    i, j, cost = [], [], []
    for a, b in ((0, 1), (1, 0), (1, 1), (1, -1)):
        one = np.s_[:n - a, max(0, -b):n - max(0, b)]
        two = np.s_[a:, max(0, b):n - max(0, -b)]
        far = step * CELL * math.hypot(a, b)
        slope = np.abs(low[one] - low[two]) / far
        price = far * (1 + 6 * slope + 60 * np.maximum(0, slope - .35) + 3 * (wet[one] | wet[two]))
        price += far * 40 * (keep_out[one] | keep_out[two])
        i.append(at[one].ravel()), j.append(at[two].ravel()), cost.append(price.ravel())
    i, j, cost = map(np.concatenate, (i, j, cost))
    net = coo_matrix((np.r_[cost, cost], (np.r_[i, j], np.r_[j, i])), shape=(n * n,) * 2).tocsr()
    ends = [tuple(p.get("goal", (p["x"], p["z"]))) for p in d["places"] + d["exits"] + d["starts"]]
    node = [int(at[min(n - 1, round((z + HALF) / CELL / step)), min(n - 1, round((x + HALF) / CELL / step))]) for x, z in ends]
    far, before = dijkstra(net, indices=node, return_predecessors=True)
    between = far[:, node]
    tree = minimum_spanning_tree(np.triu(between + 1e-3, 1)).toarray() > 0
    for k in range(len(node)):                      # a second and third way, so that one blocked path shuts nobody in
        for other in np.argsort(between[k])[1:4 if k < len(d["places"]) else 3]:
            tree[min(k, other), max(k, other)] = True
    lines = [resampled_line(road, 2, 25) for road in d["roads"]]
    main = len(lines)
    lines += [resampled_line(path, 2, 15) for path in d["paths"]]
    for a, b in zip(*np.nonzero(tree)):
        way, now = [], node[b]
        while now != node[a] and now >= 0:
            way.append((now % n * step * CELL - HALF, now // n * step * CELL - HALF))
            now = before[a, now]
        if len(way) > 1:
            lines.append(resampled_line([ends[b], *way, ends[a]], 2, 9))
    return lines, main


def grade(h, water, lines):
    """Makes every path walkable: nowhere steeper than 2 in 5, and a ford where it crosses water."""
    for steep in (.40, .36, .36):
        points, levels = [], []
        for line in lines:
            r, c = index(line)
            ground = pack.gaussian_filter1d(h[r, c].astype(float), 3, mode="nearest")
            ford = water[r, c] - .35
            ground = np.where(np.isfinite(ford), np.maximum(ford, np.minimum(ground, ford + .1)), ground)
            far = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
            under = np.minimum(np.minimum.accumulate(ground - steep * far) + steep * far,
                               np.minimum.accumulate((ground + steep * far)[::-1])[::-1] - steep * far)
            over = np.maximum(np.maximum.accumulate(ground + steep * far) - steep * far,
                              np.maximum.accumulate((ground - steep * far)[::-1])[::-1] + steep * far)
            points.append(line)
            levels.append((under + over) / 2)
        points, levels = np.concatenate(points), np.concatenate(levels)
        away, _ = nearest(points, np.zeros(len(points)), 16)
        r, c = np.nonzero(away < land.FAR)
        dist, k = cKDTree(points).query(np.stack([c, r], 1) * float(CELL) - HALF, k=6)
        weight = 1 / (dist + .5) ** 3
        level = (levels[k] * weight).sum(1) / weight.sum(1)
        w = 1 - smooth(3.5, 13, dist[:, 0])
        h[r, c] = h[r, c] * (1 - w) + level * w
    return h


def box_walls(x, z, turn, w, dp, tall, rng, gaps):
    """A room: four walls with doors and, in ruins, breaches."""
    cos, sin = math.cos(turn), math.sin(turn)
    out = []
    for side, (long, off) in enumerate(((w, dp), (w, -dp), (dp, w), (dp, -w))):
        door = rng.uniform(-long * .4, long * .4) if side in gaps else None
        parts = [(-long, long)] if door is None else [(-long, door - 1.3), (door + 1.3, long)]
        for a, b in parts:
            if b - a < .6:
                continue
            mid, half = (a + b) / 2, (b - a) / 2
            u, v, t = (mid, off, turn) if side < 2 else (off, mid, turn + math.pi / 2)
            out.append(("wall", x + u * cos - v * sin, z + u * sin + v * cos, t, half, .4, tall))
    return out


def furnish(d, h, water, rng):
    """In every place: houses, a landmark, the shape that its kind has, things left around and loot."""
    things, loot, floors, doors, rooms = [], [], [], [], []   # rooms of all places: neighbours may overlap
    plans = {"abbey": (16, 11, 9, 5), "village": (24, 8, 6, 3.6), "farm": (9, 10, 7, 3.6), "works": (8, 9, 7, 4),
             "camp": (7, 4.5, 4, 2), "ruin": (8, 9, 7, 2.4), "tower": (4, 6, 5, 3), "chapel": (4, 7, 5, 4),
             "yard": (6, 6, 5, 2.6), "stones": (3, 4.5, 4, 1.8), "quarry": (4, 6, 4.5, 2.6),
             "heaps": (3, 4.5, 4, 2), "hole": (0, 0, 0, 0), "pans": (0, 0, 0, 0)}
    wade = [0.0]                                    # how deep a house may stand: only in flooded places
    dry = lambda x, z: not water[index([(x, z)])][0] > h[index([(x, z)])][0] + wade[0]

    def clear(x, z, reach):
        return all(math.hypot(x - u, z - v) > s + reach for u, v, s in rooms)

    def thing(kind, x, z, turn=0.0):
        if dry(x, z) and clear(x, z, THINGS[kind][0] * .7):
            things.append((kind, x, z, turn, *THINGS[kind][:3]))

    def ring(kind, p, share, every, turn_by=math.pi / 2, gaps=4):
        """A circle of things round a place, open on `gaps` sides."""
        q = p["r"] * share
        n = max(6, int(2 * math.pi * q / every))
        for k in range(n):
            a = 2 * math.pi * k / n
            if (k * gaps * 2 // n) % 2 == 0 or gaps == 0 or k % 3:
                thing(kind, p["x"] + q * math.cos(a), p["z"] + q * math.sin(a), a + turn_by)

    for p in d["places"]:
        count, wide, deep, tall = plans[p["kind"]]
        wade[0] = .7 if p["name"] in d.get("flooded", {}) else 0.0
        high = {"tower": 26, "abbey": 24, "works": 16, "chapel": 14}.get(p["kind"], 11)
        half = 3 if high > 20 else 2
        if p["kind"] not in ("hole", "pans", "heaps") and p["name"] not in [b[0] for b in d["bridges"]]:
            things.append(("landmark", p["x"], p["z"], .2, half, half, high))  # what one steers by
        rooms.append((p["x"], p["z"], 5))
        before = len(rooms)
        turn0 = rng.uniform(0, math.pi)
        if p["kind"] == "abbey":                    # the broken nave: one great hall round its tower
            things += box_walls(p["x"], p["z"], 0, 17, 32, 12, rng, {0, 1, 2, 3})
            floors.append([(p["x"] + u, p["z"] + v) for u, v in ((-17, -32), (17, -32), (17, 32), (-17, 32))])
            doors += [(p["x"] + u, p["z"] + v) for u, v in ((0, 34), (0, -34), (19, 0), (-19, 0))]
            loot += [(p["x"] + u, p["z"] + v, p["tier"], p["name"]) for u, v in ((-11, 22), (11, -22), (-11, -14), (11, 14))]
            rooms[-1] = (p["x"], p["z"], 37)
        for _ in range(900):
            if len(rooms) - before >= count:
                break
            a, q = rng.uniform(0, 2 * math.pi), p["r"] * math.sqrt(rng.uniform(.03, .85))
            x, z = p["x"] + q * math.cos(a), p["z"] + q * math.sin(a)
            w, dp = wide * rng.uniform(.75, 1.25) / 2, deep * rng.uniform(.75, 1.25) / 2
            size = math.hypot(w, dp)
            reach = size + 1
            ground = [float(h[index([(x + a * size, z + b * size)])][0]) for a, b in ((0, 0), (1, 1), (1, -1), (-1, 1), (-1, -1))]
            if max(ground) - min(ground) > 2.5:
                continue
            if not all(dry(x + a * reach, z + b * reach) for a, b in ((0, 0), (1, 1), (1, -1), (-1, 1), (-1, -1))) or any(math.hypot(x - u, z - v) < size + s + 1.2 for u, v, s in rooms):
                continue
            rooms.append((x, z, size))
            turn = turn0 + rng.choice([0, math.pi / 2]) + rng.normal(0, .08)
            gaps = set(rng.choice(4, 2 if p["kind"] not in ("ruin", "camp", "stones") else 3, replace=False).tolist())
            things += box_walls(x, z, turn, w, dp, tall * rng.uniform(.8, 1.15), rng, gaps)
            cos, sin = math.cos(turn), math.sin(turn)
            doors += [(x + u * cos - v * sin, z + u * sin + v * cos) for u, v in ((0, dp + 1.5), (0, -dp - 1.5), (w + 1.5, 0), (-w - 1.5, 0))]
            floors.append([(x + u * cos - v * sin, z + u * sin + v * cos) for u, v in ((-w, -dp), (w, -dp), (w, dp), (-w, dp))])
            for _ in range(1 + (p["tier"] > 3)):
                u, v = rng.uniform(-w + 1.1, w - 1.1), rng.uniform(-dp + 1.1, dp - 1.1)
                loot.append((x + u * cos - v * sin, z + u * sin + v * cos, p["tier"], p["name"]))
        if p["kind"] in ("hole", "pans", "heaps"):  # no houses to hold the finds
            for k in range(5):
                a = k * 1.26 + turn0
                q = p["r"] * (.62 if p["kind"] != "heaps" else .2 + .12 * k)
                loot.append((p["x"] + q * math.cos(a), p["z"] + q * math.sin(a), p["tier"], p["name"]))
                thing("cart", p["x"] + (q + 6) * math.cos(a), p["z"] + (q + 6) * math.sin(a), a)
        if p["name"] == "Vineyard Terraces":       # rows of vines across the slope
            for k in range(9):
                for u in np.arange(-130 + 6 * k, 131 - 6 * k, 17):
                    thing("hedge", p["x"] + u, p["z"] - 90 + 22 * k + .0018 * u * u, .0036 * u)
        if p["kind"] == "stones":
            ring("way_stone", p, .8, 7, gaps=0)
        elif p["kind"] == "farm":
            ring("fence", p, 1.02, 13)
        elif p["kind"] in ("tower", "abbey"):
            ring("broken_wall", p, 1.0, 10)
        elif p["kind"] == "camp":
            ring("cart", p, .9, 9)
        elif p["kind"] == "quarry":
            ring("crag", p, 1.05, 8, gaps=3)
        if p["kind"] in ("abbey", "ruin"):          # rows of pillars
            long = p["r"] * .55
            for u in np.arange(-long, long + 1, 7):
                for v in (-7, 7):
                    cos, sin = math.cos(turn0), math.sin(turn0)
                    thing("way_stone", p["x"] + u * cos - v * sin, p["z"] + u * sin + v * cos)
        kinds = ["barrels", "cart", "woodpile", "broken_wall", "fence", "bush"]
        for _ in range(int(p["r"] ** 2 / (110 if p["kind"] == "pans" else 28))):
            a, q = rng.uniform(0, 2 * math.pi), p["r"] * 1.15 * math.sqrt(rng.uniform(0, 1))
            x, z = p["x"] + q * math.cos(a), p["z"] + q * math.sin(a)
            kind = kinds[rng.integers(len(kinds))]
            thing(kind, x, z, rng.uniform(0, math.pi))
    return things, loot, floors, doors


def scatter(d, h, water, noise, rng):
    """Cover over the whole land: woods, rock fields, hedges and remains, thicker in some parts than in others."""
    spacing = d["spacing"]
    m = int(SIZE / spacing)
    q, p = np.meshgrid(np.arange(m), np.arange(m))
    wood, stony = noise(120), noise(90)
    gz, gx = np.gradient(h, CELL)
    slope = np.hypot(gx, gz)
    x = ((q + rng.uniform(.1, .9, q.shape)) * spacing - HALF).ravel()
    z = ((p + rng.uniform(.1, .9, p.shape)) * spacing - HALF).ravel()
    r, c = index(np.stack([x, z], 1))
    keep = ~(np.nan_to_num(water, nan=-1e9)[r, c] > h[r, c] - .1)
    for one in d["places"]:
        keep &= np.hypot(x - one["x"], z - one["z"]) > one["r"] * (.95 if one["kind"] != "pans" else 1.3)
    names = list(d["mix"])
    chance = np.array([d["mix"][n] for n in names], float)
    chance /= chance.sum()
    things = []
    for k in np.flatnonzero(keep):
        here = [rng.choice(names, p=chance)]
        dense = wood[r[k], c[k]]
        if dense > .35:                             # a grove
            trees = [n for n in ("oak", "pine", "dead_tree") if n in names]
            here += [rng.choice(trees + ["bush"]) for _ in range(int(1 + 2.5 * min(dense, 2)))]
        if stony[r[k], c[k]] > .9 or slope[r[k], c[k]] > .55:
            here += ["crag" if slope[r[k], c[k]] > .4 else "boulder", "boulder"]
        if len(here) == 1 and rng.random() < .55:
            here.append("bush")
        for i, name in enumerate(here):
            u, v = (x[k], z[k]) if not i else (x[k] + rng.uniform(-6, 6), z[k] + rng.uniform(-6, 6))
            turn = rng.uniform(0, math.pi)
            if name in ("hedge", "fence"):           # along the contour
                turn = math.atan2(gz[r[k], c[k]], gx[r[k], c[k]]) + math.pi / 2
            things.append((str(name), u, v, turn, *THINGS[name][:3]))

    def put(name, u, v, turn):
        r, c = index([(u, v)])
        if abs(u) < HALF - 20 and abs(v) < HALF - 20 and not water[r, c][0] > h[r, c][0] - .1 and all(
                math.hypot(u - p["x"], v - p["z"]) > p["r"] * .9 for p in d["places"]):
            things.append((name, u, v, turn, *THINGS[name][:3]))

    for cx, cz, rx, rz, kind in d["woods"]:         # woods and yards of the drawn map
        for _ in range(int(rx * rz / (38 if kind in ("oak", "pine") else 130))):
            a, q = rng.uniform(0, 2 * math.pi), math.sqrt(rng.uniform(0, 1))
            put("bush" if rng.random() < .15 else kind, cx + rx * q * math.cos(a), cz + rz * q * math.sin(a), rng.uniform(0, math.pi))
    for cx, cz in d.get("fields", []):              # hedged and fenced fields, with stacks in them
        turn, w, deep = rng.uniform(-.35, .35), rng.uniform(34, 62), rng.uniform(24, 40)
        cos, sin = math.cos(turn), math.sin(turn)
        rim = [(u, side * deep, 0, "hedge") for u in np.arange(-w + 7, w, 17) for side in (-1, 1)]
        rim += [(side * w, v, math.pi / 2, "fence") for v in np.arange(-deep + 6, deep, 15) for side in (-1, 1)]
        rim += [(rng.uniform(-w, w) * .8, rng.uniform(-deep, deep) * .8, rng.uniform(0, 3), "woodpile") for _ in range(5)]
        for u, v, t, name in rim:
            put(name, cx + u * cos - v * sin, cz + u * sin + v * cos, turn + t)
    return things


def raster(things, res, grow=0.0):
    """Height of what stands on each square of `res` metres, and which squares a body can't enter."""
    n = int(SIZE / res)
    tall, solid, kind = np.zeros((n, n), np.float32), np.zeros((n, n), bool), np.zeros((n, n), np.uint8)
    names = list(THINGS)
    for name, x, z, turn, hw, hd, high in things:
        w, dp = hw + grow, max(hd + grow, res * .72)
        w = max(w, res * .72)
        k = int(math.hypot(w, dp) / res) + 2
        c0, r0 = int((x + HALF) / res), int((z + HALF) / res)
        cols, rows = np.arange(max(0, c0 - k), min(n, c0 + k + 1)), np.arange(max(0, r0 - k), min(n, r0 + k + 1))
        dx = (cols + .5) * res - HALF - x
        dz = ((rows + .5) * res - HALF - z)[:, None]
        cos, sin = math.cos(turn), math.sin(turn)
        on = (np.abs(dx * cos + dz * sin) <= w) & (np.abs(dz * cos - dx * sin) <= dp)
        if not on.any():
            continue
        where = np.ix_(rows, cols)
        tall[where] = np.where(on, np.maximum(tall[where], high), tall[where])
        kind[where] = np.where(on, names.index(name) + 1, kind[where])
        if THINGS[name][3]:
            solid[where] |= on
    return tall, solid, kind


def fine_heights(a):
    """The ground every half metre: two flat triangles per square of 2 m, as the simulation has it."""
    k = int(CELL / FINE)
    a = np.pad(a, ((0, 1), (0, 1)), mode="edge")
    low, east, north, far = a[:-1, :-1], a[:-1, 1:], a[1:, :-1], a[1:, 1:]
    n = len(low) * k
    out = np.empty((n, n), np.float32)
    for i in range(k):
        for j in range(k):
            v, u = (i + .5) / k, (j + .5) / k
            out[i::k, j::k] = (low + u * (east - low) + v * (far - east)) if u >= v else (low + u * (far - north) + v * (north - low))
    return out


def walkable(h, water, solid):
    """Which points are joined on foot. A step goes to one of the four neighbours, both ways: no drops, no jumps."""
    g = fine_heights(h)
    k = int(CELL / FINE)
    wet = np.repeat(np.repeat(np.nan_to_num(water, nan=-1e9), k, 0), k, 1)
    free = ~solid & (g > wet - WADE)
    n = len(g)
    net = np.zeros((2 * n - 1, 2 * n - 1), bool)
    net[::2, ::2] = free
    net[::2, 1::2] = free[:, :-1] & free[:, 1:] & (np.abs(np.diff(g, axis=1)) < STEP)
    net[1::2, ::2] = free[:-1] & free[1:] & (np.abs(np.diff(g, axis=0)) < STEP)
    groups, _ = label(net)
    return groups[::2, ::2].copy()


def at_fine(x, z):
    n = int(SIZE / FINE)
    return min(n - 1, max(0, int((z + HALF) / FINE))), min(n - 1, max(0, int((x + HALF) / FINE)))


def sight(h, water, tall, rng, count=1500, rays=16):
    """How far one sees a standing person, from random dry spots in every direction (metres)."""
    ground = np.repeat(np.repeat(np.maximum(h, np.nan_to_num(water, nan=-1e9)), 2, 0), 2, 1)   # every metre
    top = ground + tall
    n = len(ground)
    spots = rng.uniform(80, SIZE - 80, (count * 3, 2)).astype(int)
    spots = spots[tall[spots[:, 1], spots[:, 0]] == 0][:count]
    turn = np.linspace(0, 2 * math.pi, rays, endpoint=False)
    far = np.arange(2, 601, 2)
    c = np.clip(np.rint(spots[:, None, None, 0] + far[None, None] * np.cos(turn)[None, :, None]), 0, n - 1).astype(np.int32)
    r = np.clip(np.rint(spots[:, None, None, 1] + far[None, None] * np.sin(turn)[None, :, None]), 0, n - 1).astype(np.int32)
    eye = ground[spots[:, 1], spots[:, 0]][:, None, None] + 1.65
    block = np.maximum.accumulate((top[r, c] - eye) / far, axis=2)
    block = np.concatenate([np.full((*block.shape[:2], 1), -1e9), block[:, :, :-1]], 2)
    hidden = (ground[r, c] + 1.5 - eye) / far <= block
    first = np.where(hidden.any(2), far[hidden.argmax(2)], far[-1])
    return {"median_m": float(np.median(first)), "share_over_150_m": round(float((first > 150).mean()), 3)}


def nearby_things(things, groups, main, rng):
    """Share of walkable spots with three things or more within 20 m, the measure of the plan."""
    at = rng.uniform(-HALF + 60, HALF - 60, (12000, 2))
    rows, cols = ((at[:, 1] + HALF) / FINE).astype(int), ((at[:, 0] + HALF) / FINE).astype(int)
    at = at[groups[rows, cols] == main]
    found = cKDTree([(t[1], t[2]) for t in things]).query_ball_point(at, 20, return_length=True)
    return round(float((found >= 3).mean()), 3)


def build(key, d):
    land.measure(SIZE)
    noise, rng = Noise(d["seed"]), np.random.default_rng(d["seed"])
    h, water, river = shape(d, noise)
    d = {**d, "starts": place_starts(d, water)}
    h, water = level_grounds(d, h, water, river)
    h, water = landforms(d, h, water, noise)
    h = lips(h, water)
    walk, dry_water, deck, bridges = decks(d, h, water)
    lines, main_roads = find_paths(d, walk, dry_water)
    walk = grade(walk, dry_water, lines)
    h = np.where(deck, h, walk).astype(np.float32)
    h = np.round(lips(holes(d, h), water), 2)        # paths may have cut into a bank
    walk, dry_water, deck, bridges = decks(d, h, water)
    water, ground_water = dry_water, water
    ground, h = h, walk                              # from here on: what a body stands on
    things, loot, floors, doors = furnish(d, h, water, rng)
    things += scatter(d, h, water, noise, rng)

    # Paths stay open: what is scattered on one goes, and walls get a breach where a path meets them.
    path = np.concatenate(lines)
    tree = cKDTree(path)
    keep_clear = cKDTree([(x, z) for x, z, *_ in loot] + [(p["x"], p["z"]) for p in d["starts"] + d["exits"]] + doors)
    kept = []
    for t in things:
        if t[0] not in ("wall", "landmark"):
            reach = max(t[4], t[5])
            if tree.query((t[1], t[2]))[0] < 2.2 + reach or keep_clear.query((t[1], t[2]))[0] < 1.6 + reach:
                continue
        kept.append(t)
    things = kept
    tall, solid, kind = raster(things, FINE, .15)
    path_mask = np.zeros(solid.shape, bool)
    fine_path = np.concatenate([resampled_line(line, .4, 0) for line in lines])
    cells = np.clip(((fine_path + HALF) / FINE).astype(int), 0, len(solid) - 1)
    path_mask[cells[:, 1], cells[:, 0]] = True
    path_mask = binary_dilation(path_mask, iterations=3)
    path_mask |= binary_dilation(np.repeat(np.repeat(deck, 4, 0), 4, 1), iterations=1)
    solid &= ~path_mask
    tall[path_mask], kind[path_mask] = 0, 0

    # Loot lies on free ground; a spot under a wall or the landmark is left out.
    loot = [s for s in loot if not solid[at_fine(s[0], s[1])]]
    # The spot that stands for a place: the free point nearest its middle.
    stands = ~solid[::4, ::4] & ~(np.nan_to_num(water, nan=-1e9) - h > WADE - .1)
    free_r, free_c = np.nonzero(stands)
    free = cKDTree(np.stack([free_c, free_r], 1) * 4 * FINE - HALF + FINE / 2)

    def spot(x, z):
        u, v = free.data[free.query((x, z))[1]]
        return float(u), float(v)

    groups = walkable(h, water, solid)
    goals = [("place " + p["name"], *spot(*p.get("goal", (p["x"], p["z"])))) for p in d["places"]]
    moved = {p["name"]: round(math.dist(g[1:], (p["x"], p["z"]))) for p, g in zip(d["places"], goals)}
    moved = {k: v for k, v in moved.items() if v > 8}
    goals += [("way out " + p["name"], *spot(p["x"], p["z"])) for p in d["exits"]]
    goals += [(f"loot in {name}", x, z) for x, z, _, name in loot]
    starts = [groups[at_fine(*spot(p["x"], p["z"]))] for p in d["starts"]]
    main = int(np.bincount(groups[::8, ::8].ravel())[1:].argmax()) + 1
    lost = [name for name, x, z in goals if any(groups[at_fine(x, z)] != s or s == 0 for s in starts)]
    dry = np.repeat(np.repeat(~(np.nan_to_num(water, nan=-1e9) > h), 4, 0), 4, 1)
    open_land = dry & ~solid

    def apart(mode):
        at = [(d["starts"][i]["x"], d["starts"][i]["z"]) for i in STARTS_USED[mode]]
        return round(min(math.dist(a, b) for i, a in enumerate(at) for b in at[i + 1:]))

    # Sight is measured on the metre: a square is as high as what stands in any of its four halves.
    tall_m = tall.reshape(SIZE, 2, SIZE, 2).max((1, 3))
    check = {
        "starts": len(d["starts"]), "places": len(d["places"]), "ways_out": len(d["exits"]), "loot_spots": len(loot),
        "goals_checked_from_every_start": len(goals), "out_of_reach": lost, "place_reached_this_far_from_its_point_m": moved,
        "walkable_share_of_dry_open_ground_joined_to_starts": round(float((groups[open_land] == main).mean()), 3),
        "steepest_step_allowed_m": STEP,
        "three_things_within_20_m": nearby_things(things, groups, main, rng),
        "sight_of_a_person": sight(h, water, tall_m, np.random.default_rng(5)),
        "sight_over_bare_land": sight(h, water, np.zeros_like(tall_m), np.random.default_rng(5)),
        "nearest_other_start_m": {m: apart(m) for m in STARTS_USED},
        "height_m": [round(float(h.min()), 1), round(float(h.max()), 1)],
        "things": len(things), "path_km": round(sum(float(np.hypot(*np.diff(l, axis=0).T).sum()) for l in lines) / 1000, 1),
    }
    return {"d": d, "bridges": bridges, "ground": ground, "ground_water": ground_water, "h": ground, "water": ground_water, "lines": lines, "main_roads": main_roads, "things": things, "loot": loot,
            "kind": kind, "floors": floors, "check": check, "walk": h, "dry": water, "spot": spot}


def font(size, bold=False):
    try:
        return ImageFont.truetype(f"DejaVuSans{'-Bold' if bold else ''}.ttf", size)
    except OSError:
        return ImageFont.load_default(size)


def picture(d, m, px=2048):
    """Hillshaded view from above, north up, one pixel a metre."""
    big = lambda a: np.asarray(Image.fromarray(a.astype(np.float32), "F").resize((px, px), Image.BILINEAR))
    h = big(m["h"])
    water = np.repeat(np.repeat(np.nan_to_num(m["water"], nan=-1e9), 2, 0), 2, 1)
    gz, gx = np.gradient(h, SIZE / px)
    light = np.clip((1 + 1.6 * (gx * .6 - gz * .6)) / np.sqrt(1 + 2.56 * (gx * gx + gz * gz)), .25, 1.45)
    low, high = np.percentile(h, [3, 92])
    t = smooth(low, high, h)[..., None]
    colour = np.array(d["colour"]["low"]) * (1 - t) + np.array(d["colour"]["high"]) * t
    steep = smooth(.65, 1.0, np.hypot(gx, gz))[..., None]
    colour = colour * (1 - steep) + np.array((128, 118, 106)) * steep
    colour = colour * light[..., None]
    colour[(h / 4).astype(int) != (np.roll(h, 1, 0) / 4).astype(int)] *= .9
    deep = smooth(0, 2, water - h)[..., None]
    wet = water > h
    colour[wet] = (np.array((112, 150, 158)) * (1 - deep) + np.array((46, 88, 112)) * deep)[wet]
    img = Image.fromarray(np.clip(colour[::-1], 0, 255).astype(np.uint8))
    to = lambda x, z: ((x + HALF) * px / SIZE, (HALF - z) * px / SIZE)
    yards = Image.new("L", img.size, 0)
    draw = ImageDraw.Draw(yards)
    for p in d["places"]:
        u, v = to(p["x"], p["z"])
        q = p["r"] * px / SIZE
        draw.ellipse([u - q, v - q, u + q, v + q], fill=120)
    yards = np.asarray(yards.filter(ImageFilter.GaussianBlur(9)), float)[..., None] / 255
    yards[wet[::-1]] = 0
    img = Image.fromarray((np.array(img) * (1 - yards) + np.array((190, 158, 112)) * yards).astype(np.uint8))
    draw = ImageDraw.Draw(img)
    for i, line in enumerate(m["lines"]):
        main = i < m["main_roads"]
        draw.line([to(*p) for p in line], fill=(214, 182, 128) if main else (188, 158, 116), width=8 if main else 3, joint="curve")
    for b in m["bridges"]:
        draw.line([to(*b["from"][:2]), to(*b["to"][:2])], fill=(40, 30, 20), width=int(b["width"]) + 6)
        draw.line([to(*b["from"][:2]), to(*b["to"][:2])], fill=(196, 160, 92) if "Hand" in b["name"] else (170, 164, 150), width=int(b["width"]))
    if d["below"]:                                  # the ground that the tunnels lie under
        for a in range(-600, 600, 40):
            for line in ([(a, -600), (a + 22, -600)], [(a, 600), (a + 22, 600)], [(-600, a), (-600, a + 22)], [(600, a), (600, a + 22)]):
                draw.line([to(*p) for p in line], fill=(150, 40, 30), width=5)
    for floor in m["floors"]:
        draw.polygon([to(*p) for p in floor], fill=(138, 82, 58))
    # What stands on the land, from the same squares as the checks.
    names = list(THINGS)
    kind = np.asarray(Image.fromarray(m["kind"]).resize((px, px), Image.NEAREST))[::-1]
    pixels = np.array(img)
    for i, name in enumerate(names):
        pixels[kind == i + 1] = THINGS[name][4]
    img = Image.fromarray(pixels)
    draw = ImageDraw.Draw(img)
    for name, x, z, turn, *_ in m["things"]:        # crowns, which hide nothing from a walking body
        if name in ("oak", "pine"):
            u, v = to(x, z)
            q = (2.6 + turn % 1) * px / SIZE * (1 if name == "oak" else .8)
            draw.ellipse([u - q, v - q, u + q, v + q], fill=THINGS[name][4])
            draw.ellipse([u - q * .7, v - q * .8, u + q * .2, v + q * .1], fill=tuple(c + 22 for c in THINGS[name][4]))
    for x, z, tier, _ in m["loot"]:
        u, v = to(x, z)
        draw.ellipse([u - 2, v - 2, u + 2, v + 2], fill=(255, 214, 40) if tier < 4 else (255, 96, 40))
    for i, p in enumerate(d["starts"]):
        u, v = to(p["x"], p["z"])
        draw.ellipse([u - 17, v - 17, u + 17, v + 17], fill=(178, 34, 34), outline="white", width=3)
        draw.text((u, v), str(i + 1), fill="white", font=font(19, True), anchor="mm")
    taken = []

    def write(x, z, words, size, fill, below):
        u, v = to(x, z)
        f = font(size, True)
        for dy in (below, -below, below + 26, -below - 26, below + 52, -below - 52, below + 78):
            box = draw.textbbox((u, v + dy), words, font=f, anchor="mm")
            shift = max(0, 6 - box[0]) - max(0, box[2] - px + 6)
            box = (box[0] + shift, box[1], box[2] + shift, box[3])
            if not any(box[0] < b[2] and box[2] > b[0] and box[1] < b[3] and box[3] > b[1] for b in taken):
                break
        taken.append(box)
        draw.text((u + shift, v + dy), words, font=f, fill=fill, anchor="mm", stroke_width=3, stroke_fill=(20, 16, 12))

    for p in d["exits"]:
        u, v = to(p["x"], p["z"])
        draw.rectangle([u - 13, v - 13, u + 13, v + 13], fill=(36, 160, 88), outline="white", width=3)
        write(p["x"], p["z"], "OUT: " + p["name"], 21, (150, 255, 180), 30)
    for p in sorted(d["places"], key=lambda p: -p["tier"]):
        write(p["x"], p["z"], f"{p['name']} · {p['tier']}", 26 if p["tier"] >= 4 else 22,
              (255, 190, 140) if p["tier"] >= 4 else (255, 244, 216), min(p["r"], 40))
    # Title above the map, key and scale below it.
    top, foot = 84, 66
    sheet = Image.new("RGB", (px, px + top + foot), (24, 20, 16))
    sheet.paste(img, (0, top))
    draw = ImageDraw.Draw(sheet)
    c = m["check"]
    draw.text((20, 28), d["name"] + "   ·   2 × 2 km, draft", font=font(34, True), fill=(245, 232, 200), anchor="lm")
    draw.text((20, 64), d["note"], font=font(19), fill=(200, 190, 170), anchor="lm")
    words = ("red: start · green: way out · yellow / orange dot: loot (orange tier 4+) · number after a name: tier · contours 4 m")
    draw.text((20, px + top + 20), words, font=font(19), fill=(225, 215, 190), anchor="lm")
    words = (f"{c['places']} places, {c['loot_spots']} loot spots · median sight to a person {c['sight_of_a_person']['median_m']:.0f} m"
             f" (bare land {c['sight_over_bare_land']['median_m']:.0f} m)")
    draw.text((20, px + top + 47), words, font=font(19), fill=(225, 215, 190), anchor="lm")
    u, v = px - 240, px + top + 46
    draw.line([(u, v), (u + 200 * px / SIZE, v)], fill="white", width=6)
    draw.text((u + 100 * px / SIZE, v - 20), "200 m", font=font(20, True), fill="white", anchor="mm")
    return sheet


# The mine below: galleries from place to place, side chambers, shafts. Metres of the place list.
SHAFTS = [(1, 1000, 1100, (0, 1, 2, 3), "Main shaft (cage, 45 s)", False), (2, 1000, 420, (0, 2), "Sinkhole drop", True),
          (3, 1180, 1300, (0, 1), "Winder's winze", False), (4, 1500, 620, (0, 3), "Pump shaft", False),
          (5, 800, 930, (1, 2), "Chapel ladders", False), (6, 860, 640, (2, 3), "Lake incline", False)]
# A number is the place with that number in the list.
GALLERIES = {
    1: [(10, (800, 930), (760, 1080), 12), (10, (900, 990), (1000, 1100), (1100, 980), 11), (12, (900, 1330), (1040, 1330), (1180, 1300)),
        (12, (920, 1180), (1000, 1100)), ((1000, 1100), (1130, 1180), 13), ((1180, 1300), 13), (13, (1330, 1050), 11),
        (10, (1000, 820), (1150, 800), 11), (12, (620, 1340), (480, 1420)), (11, (1420, 760), (1520, 640))],
    2: [((1000, 1100), (1060, 1060), 14), ((1000, 420), (1060, 600), (1000, 760), (930, 900), 14), ((800, 930), (880, 960), 14),
        ((800, 930), (720, 860), 15), (15, (800, 690), (860, 640)), (14, (1180, 900), 16), (14, (1120, 1180), 17),
        (16, (1250, 600), (1000, 420)), (17, (1450, 1300), (1520, 1420)), (16, (1460, 900), (1420, 1100), 17), (15, (560, 900), (520, 1100), (640, 1180))],
    3: [((1000, 1100), (940, 1150), 19), ((1000, 1100), (1100, 1190), 20), (19, (700, 990), (760, 860), 18), (20, (1270, 1000), (1150, 840), 18),
        ((860, 640), (920, 680), 18), (18, (1200, 700), (1360, 640), (1500, 620)), ((1000, 1100), (1000, 920), 18), (19, (640, 1280), (520, 1300)),
        (20, (1340, 1300), (1460, 1400))]}
CHAMBERS = [(520, 520), (1470, 480), (520, 1500), (1480, 1520), (1520, 1000), (470, 900), (1000, 1500)]
POOLS = {1: [], 2: [(520, 520, 40, 28), (1480, 1520, 42, 28), (470, 900, 30, 38)],
         3: [(520, 520, 52, 40), (1470, 480, 48, 34), (520, 1500, 45, 33), (1520, 1000, 36, 46), (1000, 1500, 60, 34)]}
LEVEL_NAMES = {1: ("Level 1 · upper galleries", "stays dry", -30), 2: ("Level 2 · middle galleries", "floods at minute 34", -60),
               3: ("Level 3 · the deep", "floods at minute 24", -90)}


def tunnels(d, path):
    """Draws the three levels, checks on a 1 m grid that a body gets everywhere from the shafts, and returns their layout."""
    listed = json.loads((HERE / "salt_mine.json").read_text())["places"]
    xy = {p["id"]: (p["x"], p["y"]) for p in listed}
    n, x0 = 1240, 380                               # the grid covers the middle 1.2 km and a rim of 20 m
    out = {"levels": [], "shafts": [], "out_of_reach": []}
    panels, reach = [], {}
    for level in (1, 2, 3):
        rng = np.random.default_rng(d["seed"] * 10 + level)
        floor, rock, wet = (Image.new("L", (n, n), 0) for _ in range(3))
        fd, rd, wd = ImageDraw.Draw(floor), ImageDraw.Draw(rock), ImageDraw.Draw(wet)
        g = lambda x, y: (x - x0, n - 1 - (y - x0))
        lines, anchors = [], []

        def gallery(points, wide):
            line = resampled_line(points, 3, 8)
            line = np.clip(line, 405, 1595)
            fd.line([g(*p) for p in line], fill=255, width=wide, joint="curve")
            for p in line:
                fd.ellipse([g(*p)[0] - wide / 2, g(*p)[1] - wide / 2, g(*p)[0] + wide / 2, g(*p)[1] + wide / 2], fill=255)
            lines.append({"width": wide, "points": [[round(float(u - 1000)), round(float(v - 1000))] for u, v in line[::4]]})
            return line

        def room(cx, cy, rx, ry):
            ring = [(cx + math.cos(a) * rx * rng.uniform(.86, 1.08), cy + math.sin(a) * ry * rng.uniform(.86, 1.08)) for a in np.linspace(0, 2 * math.pi, 22)[:-1]]
            fd.polygon([g(*np.clip(p, 402, 1598)) for p in ring], fill=255)

        for t in GALLERIES[level]:
            anchors += list(gallery([xy[p] if isinstance(p, int) else p for p in t], 14)[::6])
        for x, y in [anchors[i] for i in rng.choice(len(anchors), 30, replace=False)]:     # old side workings
            a = rng.integers(4) * math.pi / 2 + rng.uniform(-.3, .3)
            mid = (x + math.cos(a) * rng.uniform(60, 130), y + math.sin(a) * rng.uniform(60, 130))
            end = (mid[0] + math.cos(a + 1.3) * rng.uniform(30, 80), mid[1] + math.sin(a + 1.3) * rng.uniform(30, 80))
            gallery([(x, y), mid, end], 7)
        for cx, cy in CHAMBERS:
            near = min(anchors, key=lambda q: math.dist(q, (cx, cy)))
            gallery([near, (cx, cy)], 9)
            room(cx, cy, 70, 56)
            for i in (-1, 0, 1):                    # pillars of salt left to hold the roof
                for j in (-1, 0, 1):
                    rd.rectangle([g(cx + i * 36 - 9, cy + j * 30 + 7), g(cx + i * 36 + 9, cy + j * 30 - 7)], fill=255)
        here = [p for p in d["below"] if p["level"] == level]
        for p in here:
            u, v = p["x"] + 1000, p["z"] + 1000
            room(u, v, p["r"] * .9, p["r"] * .75)
            if p["name"] == "Black Lake":
                wd.ellipse([g(u - 55, v + 40), g(u + 55, v - 40)], fill=255)
                continue
            if p["name"] == "Collapsed Face":
                for _ in range(60):
                    a, b, s_ = u + rng.normal(0, 18), v + rng.normal(0, 14), rng.uniform(3, 8)
                    rd.ellipse([g(a - s_, b + s_), g(a + s_, b - s_)], fill=255)
            for _ in range(int(p["r"] / 4)):        # what lies about: carts, stalls, gears, crystals
                a, q = rng.uniform(0, 2 * math.pi), p["r"] * rng.uniform(.25, .62)
                w, h_ = rng.uniform(2, 7), rng.uniform(2, 6)
                a, b = u + q * math.cos(a), v + q * .8 * math.sin(a)
                rd.rectangle([g(a - w, b + h_), g(a + w, b - h_)], fill=255)
        for x, y, rx, ry in POOLS[level]:
            wd.ellipse([g(x - rx, y + ry), g(x + rx, y - ry)], fill=255)
        floor, rock, wet = (np.asarray(a) > 0 for a in (floor, rock, wet))
        keep = Image.new("L", (n, n), 0)            # the middle of every gallery stays clear
        kd = ImageDraw.Draw(keep)
        for l in lines:
            kd.line([g(u + 1000, v + 1000) for u, v in l["points"]], fill=255, width=4)
        marks = [s for s in SHAFTS if level in s[3]]
        for _, x, y, *_ in marks:
            kd.ellipse([g(x - 9, y + 9), g(x + 9, y - 9)], fill=255)
        keep = np.asarray(keep) > 0
        floor |= keep
        stand = floor & ~(rock & ~keep) & ~(wet & ~keep)
        groups, _ = label(binary_erosion(stand))
        rows, cols = np.nonzero(groups)
        tree = cKDTree(np.stack([cols, rows], 1))

        def at(x, y):
            k = tree.query(g(x, y))[1]
            return int(groups[rows[k], cols[k]]), float(tree.query(g(x, y))[0])

        reach[level] = {f"S{num}": at(x, y)[0] for num, x, y, *_ in marks}
        for p in here:
            reach[level][p["name"]] = at(p["x"] + 1000, p["z"] + 1000)[0]
        # What can be reached on this level: from the shafts that lead up as well as down.
        ups = {reach[level][f"S{num}"] for num, _, _, lv, _, one_way in marks if not one_way}
        out["out_of_reach"] += [f"level {level}: {k}" for k, v in reach[level].items() if v not in ups or len(ups) > 1]
        loot = []
        for p in here:
            for k in range(p["tier"] + 2):
                a = k * 2.4
                q = p["r"] * (.35 + .09 * k % .4)
                k_ = tree.query(g(p["x"] + 1000 + q * math.cos(a), p["z"] + 1000 + q * .75 * math.sin(a)))[1]
                loot.append({"x": int(cols[k_]) + x0 - 1000, "z": n - 1 - int(rows[k_]) + x0 - 1000, "tier": p["tier"], "place": p["name"]})
        title, flood, depth = LEVEL_NAMES[level]
        out["levels"].append({"level": level, "floor_m": depth, "floods": flood, "galleries": lines, "loot": loot,
                              "places": [{k: p[k] for k in ("name", "x", "z", "r", "tier", "what")} for p in here],
                              "pools": [[x - 1000, y - 1000, rx, ry] for x, y, rx, ry in POOLS[level]]})

        img = np.full((n, n, 3), {1: (92, 74, 58), 2: (70, 64, 72), 3: (40, 52, 66)}[level], np.uint8)
        img = (img * (1 + .12 * Noise_(rng, n))[..., None]).clip(0, 255).astype(np.uint8)
        edge = binary_dilation(floor, iterations=3) & ~floor
        img[edge] = (22, 16, 12)
        img[floor] = {1: (214, 192, 148), 2: (200, 192, 180), 3: (164, 182, 180)}[level]
        img[rock & floor & ~keep] = (120, 104, 88)
        img[wet & floor & ~keep] = (44, 82, 100)
        img = Image.fromarray(img)
        draw = ImageDraw.Draw(img)
        for num, x, y, lv, _, one_way in marks:
            u, v = g(x, y)
            draw.rectangle([u - 17, v - 17, u + 17, v + 17], fill=(46, 66, 108), outline="white", width=3)
            draw.text((u, v), f"S{num}", fill="white", font=font(18, True), anchor="mm")
            to_ = " ".join("top" if a == 0 else f"L{a}" for a in lv if a != level)
            draw.text((u, v + 30), ("down only, from " if one_way else "to ") + to_, fill="white", font=font(19, True), anchor="mm", stroke_width=3, stroke_fill=(20, 16, 12))
        for p in loot:
            u, v = g(p["x"] + 1000, p["z"] + 1000)
            draw.ellipse([u - 3, v - 3, u + 3, v + 3], fill=(255, 190, 30), outline=(40, 20, 0))
        for p in here:
            u, v = g(p["x"] + 1000, p["z"] + 1000)
            draw.text((u, v - 28), f"{p['name']} · {p['tier']}", fill=(255, 244, 216), font=font(24, True), anchor="mm", stroke_width=4, stroke_fill=(20, 16, 12))
        sheet = Image.new("RGB", (n, n + 80), (24, 20, 16))
        sheet.paste(img, (0, 80))
        draw = ImageDraw.Draw(sheet)
        draw.text((20, 28), title, font=font(34, True), fill=(245, 232, 200), anchor="lm")
        draw.text((20, 62), f"{-depth} m down · {flood} · middle 1.2 × 1.2 km", font=font(21), fill=(200, 190, 170), anchor="lm")
        draw.line([(n - 240, 56), (n - 40, 56)], fill="white", width=6)
        draw.text((n - 140, 32), "200 m", font=font(20, True), fill="white", anchor="mm")
        panels.append(sheet)
    out["shafts"] = [{"id": f"S{num}", "name": name, "x": x - 1000, "z": y - 1000, "levels": list(lv), "one_way_down": one}
                     for num, x, y, lv, name, one in SHAFTS]
    all_of = Image.new("RGB", (panels[0].width * 3 + 24, panels[0].height), (240, 236, 226))
    for i, p in enumerate(panels):
        all_of.paste(p, (i * (p.width + 12), 0))
    all_of.save(path, optimize=True)
    return out


def Noise_(rng, n):
    """Mottle for the rock in the tunnel pictures."""
    return pack.gaussian_filter(rng.standard_normal((n, n)), 6) * 8


# What a thing of the draft is in a map pack: a tree or rock of the pack's own kinds, or boxes that stop a body.
PROPS_AS = {"oak": "oak", "pine": "pine", "dead_tree": "dead_tree", "boulder": "boulder"}
# The last four kinds are drawn as what they are (FFBlocks.cpp), not as boxes.
BLOCK_KINDS = [*abbey_blocks.KINDS, "crag", "salt", "rail", "hedge"]
BLOCK_AS = {"wall": "wall", "broken_wall": "stone", "crag": "crag", "salt_heap": "salt", "fence": "rail",
            "hedge": "hedge", "cart": "timber", "barrels": "cover", "woodpile": "timber", "way_stone": "pillar",
            "landmark": "pillar"}


def boxes_of(x, z, turn, hw, hd):
    """Upright boxes (west, south, east, north) that stand for a turned one: one box when it lies
    along an axis, else small squares along its long side, close enough that nobody slips between."""
    off = turn % (math.pi / 2)
    if min(off, math.pi / 2 - off) < .12 or max(hw, hd) < 1.6 * min(hw, hd):
        if round(turn / (math.pi / 2)) % 2:
            hw, hd = hd, hw
        return [(x - hw, z - hd, x + hw, z + hd)]
    if hd > hw:
        hw, hd, turn = hd, hw, turn + math.pi / 2
    half = max(hd, .6)
    n = max(1, math.ceil((hw - half) / half))
    cos, sin = math.cos(turn), math.sin(turn)
    at = [(-hw + half) + k * 2 * (hw - half) / n for k in range(n + 1)]
    return [(x + u * cos - half, z + u * sin - half, x + u * cos + half, z + u * sin + half) for u in at]


def packed_solid(blocks, props):
    """Where the packed boxes and things stop a body."""
    n = int(SIZE / FINE)
    solid = np.zeros((n, n), bool)

    def close(x, z, a, b):
        r, c = at_fine(x - .5, z - .5)
        end, right = at_fine(a + .5, b + .5)
        solid[r:end + 1, c:right + 1] = True

    for _, (x, _, z, a, _, b) in blocks:
        close(x / 1000, z / 1000, a / 1000, b / 1000)
    for kind, u, v, _, size in props:
        radius = pack.PROPS[kind][1] * size / 100_000
        x, z = u / 100 - HALF, v / 100 - HALF
        close(x - radius, z - radius, x + radius, z + radius)
    return solid


def wagon_way(h, water, solid, road):
    """The road as the king's wagons drive it: around whatever stands on it, with room on both sides."""
    every, reach, room = 2, 60, 1.6          # points a metre apart, not further from the road than this
    n = int(SIZE / FINE)
    g = fine_heights(h)
    k = int(CELL / FINE)
    wet = np.repeat(np.repeat(np.nan_to_num(water, nan=-1e9), k, 0), k, 1)
    clear = (distance_transform_edt(~solid) * FINE)[::every, ::every]
    g, wet = g[::every, ::every], wet[::every, ::every]
    line = np.asarray(road)
    side = np.arange(0, n, every) * FINE - HALF + FINE / 2
    x, z = np.meshgrid(side, side)
    away = cKDTree(line).query(np.stack([x.ravel(), z.ravel()], 1), distance_upper_bound=reach)[0].reshape(x.shape)
    free = np.isfinite(away) & (clear >= room) & (g > wet - .1)
    cost = 1 + away * .15 + 2 * np.clip(3 - clear, 0, None)
    number = np.full(free.shape, -1)
    number[free] = np.arange(free.sum())
    a, b, c = [], [], []
    m = len(side)
    for dr, dc in ((0, 1), (1, 0), (1, 1), (1, -1)):
        one = (slice(0, m - dr), slice(max(0, -dc), m - max(0, dc)))
        two = (slice(dr, m), slice(max(0, dc), m + min(0, dc)))
        good = free[one] & free[two] & (np.abs(g[one] - g[two]) < STEP)
        a.append(number[one][good])
        b.append(number[two][good])
        c.append(((cost[one] + cost[two]) / 2 * math.hypot(dr, dc))[good])
    size = int(free.sum())
    net = coo_matrix((np.concatenate(c), (np.concatenate(a), np.concatenate(b))), (size, size)).tocsr()
    points = np.stack([x[free], z[free]], 1)
    first, last = (int(cKDTree(points).query(p)[1]) for p in (line[0], line[-1]))
    far, before = dijkstra(net, directed=False, indices=first, return_predecessors=True)
    if not np.isfinite(far[last]):
        raise ValueError("the wagons don't get through")
    way = [last]
    while way[-1] != first:
        way.append(int(before[way[-1]]))
    # corners of a grid look like stairs; no further from the free way than there is room
    way = points[way[::-1]]
    soft = pack.gaussian_filter1d(way, 2, axis=0, mode="nearest")
    return soft[np.unique(np.r_[0:len(soft):3, len(soft) - 1])]


def packed_ground(h, water, solid, start):
    """The draft clears paths through landmarks. The packed boxes still stop
    a body there, so find guard posts and landings on the actual open ground."""
    groups = walkable(h, water, solid)
    connected = groups[at_fine(start["x"], start["z"])]
    if not connected:
        raise ValueError("the first entrance is blocked")
    rows, cols = np.nonzero(groups[::4, ::4] == connected)
    tree = cKDTree(np.stack([cols, rows], 1) * 4 * FINE - HALF + FINE / 2)

    def nearest_ground(x, z):
        return tree.data[tree.query((x, z))[1]]

    return nearest_ground


# Guards at a place by its tier. Of the places of tier 2 only every other one has one.
GUARDS_AT = {2: 1, 3: 2, 4: 3, 5: 4}
# No guard stands this near to a way in or out: further than its leash (40 m), so a player alone gets past.
GUARD_CLEAR = 55


def guard_posts(d, loot, stand):
    """Where the guards stand: one in the middle of a place, the others by its chests, well apart."""
    ways = [(p["x"], p["z"]) for p in d["starts"]] + [stand(p["x"], p["z"]) for p in d["exits"]]
    clear = lambda at: all(math.dist(at, way) >= GUARD_CLEAR for way in ways)
    posts, second = [], [p["name"] for p in d["places"] if p["tier"] == 2][::2]
    for p in d["places"]:
        if p["tier"] == 2 and p["name"] not in second:
            continue
        open_to = [stand(*p.get("goal", (p["x"], p["z"])))]
        open_to += [stand(x + 2.5, z) for x, z, _, name in loot if name == p["name"]]
        open_to = [at for at in open_to if clear(at)]
        chosen = open_to[:1]
        while chosen and len(chosen) < GUARDS_AT.get(p["tier"], 0):
            apart = lambda at: min(math.dist(at, other) for other in chosen)
            best = max(open_to, key=apart)
            if apart(best) < 10:
                break
            chosen.append(best)
        posts += [(p["name"], p["tier"], x, z) for x, z in chosen]
    return posts


def add_mine(places, blocks, spots, spot):
    """The three halls side by side south of the rim. Each adit doubles as a way
    back to daylight. Keep the two lists of stair ends in matching order."""
    from abbey import export
    mine, _ = export.salt_mine(models=False, surface=True)
    south = 1280_000
    for kind, (x, y, z, a, b, c) in mine.blocks:
        blocks.append((kind, [x, y, z - south, a, b, c - south]))
    for kind, name, tier, (x, y, z) in mine.spots:
        spots.append((kind, name, tier, [x, y, z - south]))
    for kind, x, z in mine.places:
        if kind == "adit":
            kind = "stairs_down"
            a, b = spot(x / 1000, z / 1000)
            places.append(("stairs", round(a * 1000), round(b * 1000)))
        places.append((kind, x, z - south))


def mountains(h, pad, rough):
    """Around the land a cliff that nobody gets up, and steep slopes behind it up to 140 m."""
    n = len(h)
    row, col = np.indices(h.shape)
    away = CELL * np.maximum.reduce([pad - row, row - (n - pad - 1), pad - col, col - (n - pad - 1), np.zeros_like(row)])
    rough = np.pad(rough, (n - len(rough)) // 2, mode="reflect") if len(rough) < n else rough[:n, :n]
    rise = 9 * (away > 2) + 1.4 * away + 5 * rough * np.clip(away / 20, 0, 1)
    return np.where(away > 0, np.minimum(np.maximum(h, 40) + rise, 140 + 3 * rough), h)


def map_pack(key, m):
    """The map as the game loads it (crates/terrain/PACK.md): the pack and its buildings alone.
    Players come in at the starts (`entrance`), leave at the ways out (`exit`), and the loot
    spots are `chest` spots."""
    d, h, water = m["d"], m["walk"], m["dry"]
    n = len(h)
    height = lambda x, z: float(h[index([(x, z)])][0])
    gz, gx = np.gradient(h, CELL)
    ground = np.full((n, n), land.GROUND["grass"], np.uint8)
    ground[Noise(d["seed"] + 1)(60) > .3] = land.GROUND["forest"]
    ground[np.hypot(gx, gz) > .7] = land.GROUND["rock"]
    away, _ = nearest(np.concatenate(m["lines"]), np.zeros(sum(map(len, m["lines"]))), 8)
    ground[away < 1.8] = land.GROUND["road"]
    ground[h < np.nan_to_num(water, nan=-1e9)] = land.GROUND["bed"]

    props, blocks = [], []
    names = [name for name, *_ in pack.PROPS]
    mm = lambda v: round(float(v) * 1000)
    for name, x, z, turn, hw, hd, tall in m["things"]:
        if not (abs(x) < HALF - 1 and abs(z) < HALF - 1):
            continue
        if name in PROPS_AS:
            kind = names.index(PROPS_AS[name])
            size = round(100 * min(2.0, max(.6, hw * 1000 / pack.PROPS[kind][1])))
            props.append((kind, round((x + HALF) * 100), round((z + HALF) * 100), int(turn * 40) % 256, size))
        elif name in BLOCK_AS:
            for west, south, east, north in boxes_of(x, z, turn, hw, hd):
                floors = [height(a, b) for a in (west, east) for b in (south, north)]
                blocks.append((BLOCK_KINDS.index(BLOCK_AS[name]),
                               [mm(west), mm(min(floors) - .3), mm(south), mm(east), mm(max(floors) + tall), mm(north)]))

    solid = packed_solid(blocks, props)
    stand = packed_ground(h, water, solid, d["starts"][0])
    spots = []
    for x, z, tier, name in m["loot"]:
        x, z = stand(x, z)
        spots.append(("chest", name, tier, [mm(x), mm(height(x, z)), mm(z)]))
    for name, tier, x, z in guard_posts(d, m["loot"], stand):
        spots.append(("guard", name, tier, [mm(x), mm(height(x, z)), mm(z)]))

    slug = lambda s: s.lower().replace("'", "").replace(" ", "_")
    places = [("entrance", mm(p["x"]), mm(p["z"])) for p in d["starts"]]
    places += [("exit", *(mm(v) for v in stand(p["x"], p["z"]))) for p in d["exits"]]
    places += [(slug(p["name"]), mm(p["x"]), mm(p["z"])) for p in d["places"]]
    places += [("wagon_halt", mm(p["x"]), mm(p["z"])) for p in d["places"] if p["name"] in d.get("wagon_halts", ())]
    first = d["starts"][0]
    roads = [line[::5] for line in m["lines"][:m["main_roads"]]]
    if "wagon_halts" in d:
        roads.append(wagon_way(h, water, solid, m["lines"][0]))
    head = {
        "regions": ["greatwood"], "resources": [], "site_kinds": ["expedition"],
        "sites": [(key, 0, 1, 0, 0, int(HALF)), ("first_entrance", 0, 1, mm(first["x"]), mm(first["z"]), 10)],
        "starts": [1], "deposits": [], "places": places,
        "roads": [[(mm(a), mm(b)) for a, b in line] for line in roads],
    }
    levels = np.where(np.isfinite(water[::4, ::4]), np.round(np.nan_to_num(water[::4, ::4]) * 100), pack.DRY)
    if key == "salt_mine":
        add_mine(places, blocks, spots, stand)
        # Pad symmetrically so world coordinates stay fixed. Only prop positions
        # are measured from the corner. Mountains separate land and galleries.
        pad = 256
        h = mountains(np.pad(h, pad, mode="edge"), pad, Noise(d["seed"] + 2)(24))
        h[16:240, pad:pad + n] = 40
        ground = np.pad(ground, pad, constant_values=land.GROUND["rock"])
        levels = np.pad(levels, pad // 4, constant_values=pack.DRY)
        offset = pad * CELL * 100
        props = [(k, x + offset, z + offset, turn, size) for k, x, z, turn, size in props]
        n = len(h)
    packed = (b"FFBL" + (1).to_bytes(2, "little") + pack.many(map(pack.text, BLOCK_KINDS))
              + pack.many(bytes([k]) + pack.signed(at) for k, at in blocks)
              + pack.many(pack.text(kind) + pack.text(name) + bytes([tier]) + pack.signed(at)
                          for kind, name, tier, at in spots))
    data = pack.write(head, np.round(h * 100).astype(np.int32), ground, np.ones((n // 8, n // 8), np.uint8),
                      levels.astype(np.int32), np.array(props, np.int64)) + packed
    return data, packed, len(blocks), len(spots)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("out", type=pathlib.Path)
    a.add_argument("--picture", type=pathlib.Path, help="where the picture of all maps goes")
    a.add_argument("--only", default=",".join(MAPS))
    a.add_argument("--pack", action="store_true", help="also write each map as KEY.ffmap and KEY.ffblocks")
    a.add_argument("--packs-only", action="store_true", help="build game files without the draft pictures and layouts")
    args = a.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    shots, bad, strip = [], [], None
    for key in args.only.split(","):
        d = MAPS[key]
        m = build(key, d)
        d = m["d"]
        if args.pack or args.packs_only:
            data, packed, boxes, spots = map_pack(key, m)
            (args.out / f"{key}.ffmap").write_bytes(data)
            (args.out / f"{key}.ffblocks").write_bytes(packed)
            print(json.dumps({"map": key, "bytes": len(data), "sha256": pack.sha256(data), "blocks": boxes, "spots": spots}))
        if args.packs_only:
            bad += [f"{key}: {name}" for name in m["check"]["out_of_reach"]]
            continue
        img = picture(d, m)
        img.save(args.out / f"{key}.png", optimize=True)
        shots.append(img)
        heights = np.round(m["h"] * 100).astype(np.int32)
        np.savez_compressed(args.out / f"{key}-heights.npz", height_cm=heights, water_m=m["water"], cell_m=CELL)
        r1 = lambda v: round(float(v), 1)
        layout = {
            "status": "draft", "name": d["name"], "size_m": SIZE, "places": d["places"], "exits": d["exits"],
            "starts": d["starts"], "starts_used": STARTS_USED, "bridges": m["bridges"],
            "loot": [{"x": r1(x), "z": r1(z), "tier": t, "place": p} for x, z, t, p in m["loot"]],
            "paths": [[[r1(x), r1(z)] for x, z in line[::3]] for line in m["lines"]],
            "things": [[t[0], r1(t[1]), r1(t[2]), round(float(t[3]), 2), r1(t[4]), r1(t[5]), r1(t[6])] for t in m["things"]],
            "check": m["check"],
        }
        if d["below"]:
            levels = tunnels(d, args.out / f"{key}-levels.png")
            layout["underground"] = levels
            strip = Image.open(args.out / f"{key}-levels.png").copy()
            m["check"]["underground_out_of_reach"] = levels["out_of_reach"]
            bad += [f"{key} underground: {name}" for name in levels["out_of_reach"]]
        (args.out / f"{key}.json").write_text(json.dumps(layout, separators=(",", ":")))
        print(key, json.dumps(m["check"]), f"heights crc {zlib.crc32(heights.tobytes()):08x}")
        bad += [f"{key}: {name}" for name in m["check"]["out_of_reach"]]
    if args.picture and shots:
        args.picture.parent.mkdir(parents=True, exist_ok=True)
        side, gap = 1400, 12
        tall = round(side * shots[0].height / shots[0].width)
        all_of = Image.new("RGB", (side * len(shots) + gap * (len(shots) - 1), tall), (240, 236, 226))
        for i, img in enumerate(shots):
            all_of.paste(img.resize((side, tall), Image.LANCZOS), (i * (side + gap), 0))
        if strip:                                   # the levels of the mine in a row below
            low = round(strip.height * all_of.width / strip.width)
            both = Image.new("RGB", (all_of.width, tall + gap + low), (240, 236, 226))
            both.paste(all_of, (0, 0))
            both.paste(strip.resize((all_of.width, low), Image.LANCZOS), (0, tall + gap))
            all_of = both
        all_of.save(args.picture, optimize=True)
    if bad:
        print("OUT OF REACH:", *bad, sep="\n  ")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

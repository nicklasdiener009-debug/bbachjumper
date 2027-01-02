"""What the land is made of, as plain values. Runs without Unreal, so tests can read it."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
FILES = ROOT / "unreal/Data/Made/world"
TO = "/Game/Made/World"
LEVEL = TO + "/L_World"

# Pictures: file, and whether it holds numbers that must not be squeezed or blended.
PICTURES = {"ground": True, "regions": False, "marks_soft": False, "marks_blades": False, "marks_slabs": False}

# Material by name: its text, then what each input is. "Kinds" and the like name a picture.
PICTURE_OF = {"Kinds": "ground", "Regions": "regions", "Soft": "marks_soft", "Blades": "marks_blades", "Slabs": "marks_slabs"}

# Which material a part of a shape wears: by the shape, else by the name of the part.
# The number is `Sort` in leaf.hlsl or solid.hlsl.
LEAVES = {"pine": 1, "grass": 2, "dry_grass": 2, "reed": 2, "flowers": 2, "fern": 2}
SOLIDS = {"Bark": 0, "Stone": 1, "Ore": 2}

# Plants that Unreal strews over the land, in the order of `What` in growth.hlsl:
# how many on 10 by 10 m where it grows thickest, size from and to, how far off it ends in m.
PLANTS = [
    ("grass", 520, (.75, 1.35), (45, 75)),
    ("dry_grass", 300, (.75, 1.30), (40, 70)),
    ("flowers", 90, (.80, 1.20), (35, 60)),
    ("fern", 60, (.70, 1.25), (45, 70)),
    ("reed", 160, (.70, 1.25), (50, 80)),
    ("bush", 9, (.70, 1.50), (70, 110)),
    ("pebble", 22, (.40, 1.60), (25, 45)),
]


def material_of(shape, part):
    """The name of the material for one part of a shape."""
    if part == "Leaf":
        return ("M_Leaf", LEAVES.get(shape, 0))
    return ("M_Solid", SOLIDS[part])


# The bushes that can be picked have shapes of their own only in the game's land (brook.py). Here each is the plain
# bush, and as many as they are they end as far off, in m.
BUSHES = ("hazel", "bramble", "shrub")
BUSH_REACH = 110


def shape_of(thing):
    """The shape that stands for one kind of thing on the map."""
    return "bush" if thing in BUSHES else thing


def shapes(land):
    """Every shape that is brought in: those on the map and those that are strewn."""
    return sorted({shape_of(name) for name in land["things"]} | {name for name, *_ in PLANTS})

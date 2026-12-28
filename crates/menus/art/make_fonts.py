#!/usr/bin/env python3
"""Makes the letters of the menus, Barlow Condensed: figures of equal height and width where the font has them as a
choice, and only the signs that European languages need. It is under the OFL, which stays beside them.

    python3 crates/menus/art/make_fonts.py FOLDER      needs fonttools; the folder holds BarlowCondensed-Medium.ttf,
                                                      -SemiBold.ttf and OFL.txt from github.com/google/fonts"""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
FROM = Path(sys.argv[1])
SIGNS = [*range(0x20, 0x7F), *range(0xA0, 0x180), 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x2212, 0x00D7, 0x20AC]


def figures(font):
    """Puts the glyphs of the features lnum and tnum in place of the plain figures."""
    table = font["GSUB"].table
    cmap = {c: g for t in font["cmap"].tables if t.isUnicode() for c, g in t.cmap.items()}
    names = {c: cmap[c] for c in range(0x30, 0x3A)}
    for tag in ("lnum", "tnum"):
        for record in table.FeatureList.FeatureRecord:
            if record.FeatureTag != tag:
                continue
            for index in record.Feature.LookupListIndex:
                for sub in table.LookupList.Lookup[index].SubTable:
                    swap = getattr(getattr(sub, "ExtSubTable", sub), "mapping", {})
                    names = {c: swap.get(g, g) for c, g in names.items()}
    for t in font["cmap"].tables:
        if t.isUnicode():
            t.cmap.update({c: g for c, g in names.items() if c in t.cmap})
    return font


def save(font, name):
    options = subset.Options(layout_features=["kern"], hinting=False)
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=SIGNS)
    cutter.subset(font)
    font.save(HERE / name)


for weight, name in (("Medium", "text-medium.ttf"), ("SemiBold", "text-bold.ttf")):
    save(figures(TTFont(FROM / f"BarlowCondensed-{weight}.ttf")), name)
(HERE / "BarlowCondensed-OFL.txt").write_bytes((FROM / "OFL.txt").read_bytes())

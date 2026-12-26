#!/usr/bin/env python3
"""The names of the measured line: IM Fell Double Pica with the figures of Alegreya, whose own
are hard to tell apart. Both are under the OFL, which stays beside the file. It gets another
name, as the licence asks for a changed font.

    python3 crates/menus/art/make_fell.py <folder>      needs fonttools and brotli

The folder holds `im-fell-double-pica-latin-400-normal.woff2`, `alegreya-latin-400-normal.woff2`
(both as fontsource.org gives them) and their licences `IM-Fell-OFL.txt` and `Alegreya-OFL.txt`."""
import sys
from pathlib import Path

from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
FROM = Path(sys.argv[1])
NAME = "Measured Line"

fell = TTFont(FROM / "im-fell-double-pica-latin-400-normal.woff2")
figures = TTFont(FROM / "alegreya-latin-400-normal.woff2")

# Figures of equal height, where the font has them as a choice.
cmap = figures.getBestCmap()
names = {c: cmap[c] for c in range(0x30, 0x3A)}
table = figures["GSUB"].table
for record in table.FeatureList.FeatureRecord:
    if record.FeatureTag == "lnum":
        for index in record.Feature.LookupListIndex:
            for sub in table.LookupList.Lookup[index].SubTable:
                swap = getattr(getattr(sub, "ExtSubTable", sub), "mapping", {})
                names = {c: swap.get(g, g) for c, g in names.items()}

scale = fell["head"].unitsPerEm / figures["head"].unitsPerEm
glyphs = figures.getGlyphSet()
for code, name in names.items():
    to = fell.getBestCmap()[code]
    pen = TTGlyphPen(None)
    glyphs[name].draw(TransformPen(pen, (scale, 0, 0, scale, 0, 0)))
    glyph = pen.glyph()
    glyph.recalcBounds(fell["glyf"])
    fell["glyf"][to] = glyph
    fell["hmtx"][to] = (round(figures["hmtx"][name][0] * scale), getattr(glyph, "xMin", 0))

for record in fell["name"].names:
    if record.nameID in (1, 4, 16):
        record.string = NAME
    elif record.nameID == 6:
        record.string = NAME.replace(" ", "")
    elif record.nameID == 3:
        record.string = NAME + " 1"
# The hinting was made for the old figures.
for tag in ("fpgm", "prep", "cvt ", "hdmx", "LTSH", "VDMX"):
    if tag in fell:
        del fell[tag]
for name in fell.getGlyphOrder():
    fell["glyf"][name].removeHinting()
fell.flavor = None
fell.save(HERE / "fell.ttf")
for licence in ("IM-Fell-OFL.txt", "Alegreya-OFL.txt"):
    (HERE / licence).write_bytes((FROM / licence).read_bytes())

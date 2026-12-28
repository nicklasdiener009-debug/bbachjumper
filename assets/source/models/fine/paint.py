"""What things are of in the pictures of the menus: metals as they come from the forge and from the grindstone, and scans of
wood, cloth and leather that run along a piece."""
import math

import numpy as np
from PIL import Image

import make


class Paint:
    """Shorter words for the nodes of a material."""
    def __init__(self, material):
        material.use_nodes = True
        self.tree = material.node_tree
        self.tree.nodes.clear()
        self.shade = self.node("BsdfPrincipled")
        self.link(self.shade.outputs[0], self.node("OutputMaterial").inputs[0])

    def node(self, kind, **sets):
        new = self.tree.nodes.new("ShaderNode" + kind)
        for key, value in sets.items():
            setattr(new, key, value)
        return new

    def link(self, a, b):
        self.tree.links.new(a, b)

    def put(self, slot, value):
        if hasattr(value, "is_output"):
            self.link(value, slot)
        else:
            slot.default_value = value

    def math(self, kind, a, b=0.0, c=0.0, tight=False):
        new = self.node("Math", operation=kind, use_clamp=tight)
        for slot, value in zip(new.inputs, (a, b, c)):
            self.put(slot, value)
        return new.outputs[0]

    def span(self, value, low, high, a=0.0, b=1.0):
        new = self.node("MapRange", interpolation_type="SMOOTHSTEP")
        for slot, one in zip(new.inputs, (value, low, high, a, b)):
            self.put(slot, one)
        return new.outputs[0]

    def mix(self, share, a, b, kind="MIX"):
        new = self.node("Mix", data_type="RGBA", blend_type=kind)
        for slot, value in ((0, share), (6, a), (7, b)):
            self.put(new.inputs[slot], (*value, 1) if isinstance(value, tuple) and len(value) == 3 else value)
        return new.outputs[2]

    def where(self, stretch=(1, 1, 1), turn=(0, 0, 0)):
        map_ = self.node("Mapping")
        self.link(self.node("TexCoord").outputs["Object"], map_.inputs[0])
        map_.inputs["Scale"].default_value, map_.inputs["Rotation"].default_value = stretch, turn
        return map_.outputs[0]

    def noise(self, size, detail=3.0, where=None, off=0.0, rough=.55):
        new = self.node("TexNoise")
        self.link(where or self.where(), new.inputs["Vector"])
        new.inputs["Scale"].default_value, new.inputs["Detail"].default_value = size, detail
        new.inputs["Roughness"].default_value, new.inputs["Distortion"].default_value = rough, off
        return new.outputs[0]

    def cells(self, size, where=None):
        new = self.node("TexVoronoi", feature="SMOOTH_F1")
        self.link(where or self.where(), new.inputs["Vector"])
        new.inputs["Scale"].default_value, new.inputs["Smoothness"].default_value = size, .55
        return new.outputs["Distance"]

    def near(self):
        """How close to a ground edge, 1 at it."""
        return self.node("Attribute", attribute_name="near").outputs["Fac"]

    def edge(self, wide):
        """1 where two faces meet outwards: there hands and use polish a thing. `wide` in metres."""
        round_, flat = self.node("Bevel", samples=6), self.node("NewGeometry")
        round_.inputs["Radius"].default_value = wide
        dot = self.node("VectorMath", operation="DOT_PRODUCT")
        self.link(round_.outputs[0], dot.inputs[0])
        self.link(flat.outputs["Normal"], dot.inputs[1])
        turned = self.span(self.math("SUBTRACT", 1.0, dot.outputs["Value"]), .01, .16)
        return self.math("MULTIPLY", turned, self.math("SUBTRACT", 1.0, self.math("MULTIPLY", self.hollow(wide * 2), 4.0, tight=True)))

    def hollow(self, far=.006):
        """1 where dirt stays, 0 on what sticks out."""
        new = self.node("AmbientOcclusion", samples=6)
        new.inputs["Distance"].default_value = far
        return self.math("SUBTRACT", 1.0, new.outputs["AO"], tight=True)

    def bump(self, *layers):
        """(height 0 to 1, metres)"""
        last = None
        for height, deep in layers:
            new = self.node("Bump")
            new.inputs["Strength"].default_value, new.inputs["Distance"].default_value = 1, deep
            self.link(height, new.inputs["Height"])
            if last:
                self.link(last, new.inputs["Normal"])
            last = new.outputs[0]
        self.link(last, self.shade.inputs["Normal"])

    def of(self, colour, rough, metal=1.0):
        self.put(self.shade.inputs["Base Color"], (*colour, 1) if isinstance(colour, tuple) else colour)
        self.put(self.shade.inputs["Roughness"], rough)
        self.shade.inputs["Metallic"].default_value = metal


# The metal as it comes from the fire, its ground edge, how rough each is, how deep the hammer went, what stays in hollows.
PLAIN = {
    "iron": ((.105, .100, .098), (.56, .55, .54), .40, .22, .00042, (.030, .024, .020)),
    "cast": ((.070, .072, .078), (.30, .30, .31), .52, .34, .00016, (.022, .020, .019)),
    "copper": ((.62, .235, .115), (.93, .50, .33), .27, .14, .00030, (.10, .035, .020)),
    "old_copper": ((.30, .135, .075), (.84, .46, .30), .42, .20, .00030, (.055, .135, .110)),
    "bronze": ((.42, .245, .085), (.86, .60, .29), .32, .16, .00010, (.045, .040, .022)),
    "steel": ((.34, .35, .365), (.74, .75, .77), .27, .13, .00006, (.05, .05, .055)),
    "cast_bronze": ((.335, .195, .080), (.80, .55, .28), .36, .18, .00012, (.040, .032, .018)),
    "forged": ((.060, .058, .060), (.50, .50, .50), .47, .24, .00034, (.024, .020, .018)),
    "brass": ((.74, .47, .135), (.95, .72, .33), .19, .10, .00005, (.16, .085, .020)),
    "silver": ((.80, .79, .76), (.95, .945, .93), .20, .10, .00022, (.09, .085, .085)),
    "gold": ((.93, .57, .155), (1.0, .74, .32), .18, .09, .00016, (.36, .15, .025)),
    "lead": ((.150, .158, .175), (.36, .37, .39), .52, .36, .00050, (.060, .062, .070)),
}


def metal(material, kind, ground, worn=0.0):
    """`ground`: the bright edge that the stone has left. `worn`: how wide the edges are polished by use, in metres."""
    p = Paint(material)
    near = p.edge(worn) if worn else p.near()
    scratch = p.noise(1, 2, p.where((900, 26, 900)))
    if kind in PLAIN:
        raw, bright, rough, smooth, deep, dirt = PLAIN[kind]
        cloud = p.noise(34, 4)
        colour = p.mix(p.span(cloud, .35, .70), tuple(c * (.90 if worn else .80) for c in raw), tuple(min(1, c * (1.10 if worn else 1.22)) for c in raw))
        if ground:
            colour = p.mix(p.span(scratch, .3, .75), tuple(c * .86 for c in bright), bright)
        else:
            colour = p.mix(p.math("MULTIPLY", p.span(near, .80 if not worn else .15, 1.0), .55), colour, bright)
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.5, tight=True), colour, dirt)
        p.of(colour, p.math("MULTIPLY_ADD", scratch if ground else cloud, .06 if worn else .12, (smooth if ground else rough) - (.03 if worn else .06)))
        if ground:
            p.bump((scratch, .000016))
        else:
            p.bump((p.cells(88), deep), (p.noise(420, 3), .000045), (scratch, .000012))
    elif kind == "crucible":
        # Tempered: straw at the edge, then purple, then blue, as the heat ran.
        run = p.math("ADD", near, p.math("MULTIPLY_ADD", p.noise(38, 2), .16, -.08))
        ramp = p.node("ValToRGB")
        ramp.color_ramp.interpolation = "B_SPLINE"
        for spot, colour in ((.0, (.075, .082, .100)), (.30, (.055, .085, .150)), (.50, (.050, .120, .330)), (.64, (.200, .070, .300)),
                             (.76, (.460, .170, .130)), (.88, (.720, .500, .210)), (1.0, (.78, .74, .62))):
            stop = ramp.color_ramp.elements.new(spot) if spot not in (0.0, 1.0) else ramp.color_ramp.elements[int(spot)]
            stop.color = (*colour, 1)
        p.link(run, ramp.inputs[0])
        p.of((.80, .79, .74) if ground else ramp.outputs[0], .10 if ground else p.math("MULTIPLY_ADD", scratch, .10, .12))
        p.bump((scratch, .000012))
    elif kind == "damask":
        # Hundreds of layers folded and twisted, etched so that they show.
        bend = p.node("VectorMath", operation="MULTIPLY_ADD")
        drift = p.node("TexNoise")
        p.link(p.where(), drift.inputs["Vector"])
        drift.inputs["Scale"].default_value, drift.inputs["Detail"].default_value = 44, 2.6
        p.link(drift.outputs[1], bend.inputs[0])
        bend.inputs[1].default_value = (.026,) * 3
        p.link(p.where(), bend.inputs[2])
        split = p.node("SeparateXYZ")
        p.link(bend.outputs[0], split.inputs[0])
        wave = p.math("SINE", p.math("MULTIPLY", p.math("ADD", split.outputs[1], p.math("MULTIPLY", split.outputs[0], .35)), 3100))
        fine = p.span(wave, -.95, .95)
        dark, light = ((.46, .47, .49), (.82, .83, .84)) if ground else ((.085, .088, .097), (.40, .41, .43))
        colour = p.mix(fine, dark, light)
        if not ground:
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.2, tight=True), colour, (.02, .02, .024))
        p.of(colour, p.math("MULTIPLY_ADD", fine, -.16, .34 if not ground else .26))
        p.bump((fine, .00006), (scratch, .000008))
    elif kind == "sky":
        # Iron from the sky cooled for a million years: long crystals cross in three ways.
        lines = None
        for way, off in ((8, 0), (68, 3), (128, 7)):
            map_ = p.where((1 / 16, 1 / 300, 1 / 90), (0, 0, math.radians(way)))
            map_.node.vector_type = "TEXTURE"
            map_.node.inputs["Location"].default_value = (off, off, off)
            band = p.noise(1, 0, map_, rough=.4)
            band = p.span(p.math("ABSOLUTE", p.math("SUBTRACT", band, .5)), .010, .030, 1.0, 0.0)
            lines = p.math("MAXIMUM", lines, p.math("MULTIPLY", band, .55 + off * .05)) if lines else band
        field = p.span(p.noise(70, 2), .35, .65)
        dark = p.mix(field, (.055, .075, .110), (.105, .130, .175))
        colour = p.mix(lines, dark, (.42, .50, .62))
        if ground:
            colour = p.mix(.72, colour, (.80, .86, .93))
        else:
            colour = p.mix(p.math("MULTIPLY", p.hollow(), 1.2, tight=True), colour, (.012, .016, .026))
        p.of(colour, p.math("MULTIPLY_ADD", lines, -.14, .30 if not ground else .20))
        p.bump((lines, .00005), (scratch, .000010))


def scanned(material, name, metres, tint=(1, 1, 1), flat=0.0, contrast=1.0, rough=None, sheen=0.0, deep=.6, bare=None, soot=.7):
    """A scan along the piece, with its own colour bent to another."""
    p = Paint(material)
    map_ = p.node("Mapping")
    p.link(p.node("UVMap", uv_map="UVMap").outputs[0], map_.inputs[0])
    map_.inputs["Scale"].default_value = (1 / metres, 1 / metres, 1)
    scan, normal, orm = (p.node("TexImage", image=make.picture(name, end)) for end in ("colour", "normal", "orm"))
    for one in (scan, normal, orm):
        p.link(map_.outputs[0], one.inputs[0])
    small = np.asarray(Image.open(make.SURFACES / f"{name}_colour.png").convert("RGB").resize((64, 64)), "f4").reshape(-1, 3) / 255
    mean = (np.where(small <= .04045, small / 12.92, ((small + .055) / 1.055) ** 2.4)).mean(0)
    own = p.node("Mix", data_type="RGBA", clamp_factor=False)
    own.inputs[0].default_value = contrast
    own.inputs[6].default_value = (*map(float, mean), 1)
    p.link(scan.outputs[0], own.inputs[7])
    colour = p.mix(1.0, own.outputs[2], tint, "MULTIPLY")
    if bare:
        colour = p.mix(flat, colour, bare)
    colour = p.mix(p.math("MULTIPLY", p.hollow(.004), soot, tight=True), colour, p.mix(1.0, colour, (.18, .13, .10), "MULTIPLY"))
    p.of(colour, rough if rough is not None else p.node("SeparateColor").outputs[1], 0.0)
    if rough is None:
        p.link(orm.outputs[0], next(n for n in p.tree.nodes if n.type == "SEPARATE_COLOR").inputs[0])
    lift = p.node("NormalMap")
    lift.inputs["Strength"].default_value = deep
    p.link(normal.outputs[0], lift.inputs["Color"])
    p.link(lift.outputs[0], p.shade.inputs["Normal"])
    p.shade.inputs["Sheen Weight"].default_value = sheen
    p.shade.inputs["Sheen Roughness"].default_value = .4


WOODS = {"oak": ((1.30, .92, .60), 1.35, .42), "birch": ((2.55, 2.15, 1.62), .62, .40), "pine": ((2.30, 1.52, .72), 1.0, .46),
         "carved": ((.62, .36, .21), 1.2, .30)}

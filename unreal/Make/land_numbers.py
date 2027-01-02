"""The numbers of the land's look that need no Unreal: used by brook.py for the materials and by
world/unreal/valley.py for test pictures, so that both show the same land."""

# For each layer of the ground: metres that its picture covers, its tint, its turn, how rough it is.
SOIL = [(2.0, (.64, .92, .44), 0.0, .92), (3.0, (.36, .32, .25), .7, .90), (2.3, (.80, .74, .68), 1.4, .86), (2.2, (.42, .41, .38), 2.1, .72),
        (5.4, (.76, .77, .81), .4, .80), (3.6, (1.02, 1.04, 1.08), 1.1, .60)]
# Bare rock is seen on whole mountains. From here on (metres, all of it at the second) its picture gives way to the
# same relief so many times larger, or it would repeat all over the slope. And there are bands of harder and softer stone, which show at any distance:
# each a wave along the height with its length in metres and its strength.
# Close by, its cracks are darker by this much, and humps lighter.
ROCK_CRACKS = .55, .88
# Its picture is bent by this part of its size, or it would stand on the walls in rows.
ROCK_BEND = .14
# And so much of the cracks seen close by stays there, or a mountain looks like clay.
ROCK_CRISP = .75
# How trodden the ground is comes as a picture from FFLand: it covers so many cm and is made anew around the eyes. It fades
# out from here to there (cm from the eyes), before it begins again.
FEET, FEET_FAR = 25600, (9000, 11000)
# Where the grass has burnt, from FFFire: 128 points of a square of 8 m, in cm.
BURNT = 102400
# How level the ground is (1 is level) where rock begins to be earth and gravel, and where it is nothing else.
ROCK_WORN = .84, .95
# From afar the hollows of that relief are as dark as the first number and its humps so much lighter.
ROCK_DEPTH = .05, 1.9
ROCK, ROCK_MEAN, ROCK_FAR, ROCK_WIDE = 4, (.150, .141, .133), (18, 130), 19
# From afar that relief is bent by so much of its size, in waves of so many metres, or one would see it repeat.
ROCK_SWAY, ROCK_WAVE = .15, (710, 330)
BANDS = ((38.0, .07), (12.5, .07), (4.3, .05))
# The bands differ in colour too: a cold grey stone and a warm one, by turns over so many metres of height.
STONE_COLD, STONE_WARM, STONE_TURN = (.94, .98, 1.04), (1.06, 1.00, .93), 64.0
# On the mountains snow lies all year: from this height on, all of it so many metres higher, where the ground is no
# steeper than between these two (1 is level, 0 a wall).
SNOWLINE, SNOWFULL, SNOWHOLDS = 240, 60, (.46, .60)
DAMP = (.42, .40, .38)
# The seasons on the land. What dried and turned green looks like, as parts of its own lightness, and snow.
DRY = (1.60, 1.12, .42)
TURNED = (2.30, .88, .24)
SNOW = (.72, .77, .85)
# How much of the dry summer, the turned autumn and the snow each kind of thing takes on: by the part
# of a leaf, else "turf" for low growth, "plant" for larger ones, "solid" for rock, bark and walls.
YEAR = {"Leaf": (.25, 1.0, .65), "Hazel": (.25, 1.0, .65), "Gold": (.25, .80, .65), "Needle": (0, .10, .75), "Beard": (0, 0, .5), "Dead": (0, 0, .8), "Herb": (.8, .8, .8), "Fruit": (0, 0, .5),
        "turf": (1.0, .75, .85), "plant": (.6, .9, .7), "solid": (0, 0, 1.0)}
# How much lighter a meadow is with its blades than its bare ground, for where they are too far to draw.
MEADOW = (1.38, 1.36, 1.22)
# What stands for the bed under water that nobody can look into.
POOL = (.030, .027, .014)
# The same water where it is hardly deeper than a hand, seen from far.
SHALLOW = (.062, .054, .030)
# What water takes from the light and what it throws back, for each cm: clear over the stones of a brook, green and
# then dark where a lake gets deep.
ABSORBS, SCATTERS = (.0054, .0031, .0044), (.00022, .00036, .00019)
FOAM = (.62, .64, .60)
# How wide the picture of ripples is that a brook carries along. Then those the wind drives over the water: turned by,
# metres a second, metres wide.
WAVE = 3.6
WAVES = {"C": (.4, .55, 6.1), "D": (-1.1, .34, 2.7)}
BARK = {"Bark": (1, 1, 1), "Pine": (1, 1, 1), "Birch": (.80, .78, .74)}
# Tar in its pools: colour, how rough, how much it mirrors.
TAR = ((.006, .005, .004), .12, .24)
# The water of a spring, that nobody can look into.
WELL = ((.020, .028, .022), .06, .30)
# Grass: its colour at the root and at the tip, the tip's height in cm, how much of the picture's light and dark and
# how much of its own hue is left. Then how light each picture is on the whole.
GRASS = ((.026, .038, .010), (.170, .212, .046), 34, .70)
# What world/unreal/surfaces.py paints has its colours already; a saw's cut is pale, and in the open it greys.
TINT = {"log_end": (.74, .68, .58)}
# Leaves of our own: colours by the tone of the corner (place, colour), whether leaf.png lies on them,
# and how much light comes through.
HERBS = [(.030, .050, .016), (.085, .120, .032), (.300, .235, .095), (.075, .036, .016), (.200, .060, .135), (.420, .270, .020), (.070, .095, .260), (.300, .035, .025), (.560, .520, .420), (.460, .330, .110), (.012, .010, .009), (.150, .140, .125)]
TONES = {
    "Leaf": ([(0, (.056, .086, .018)), (.80, (.112, .152, .030)), (.95, (.24, .19, .035)), (1, (.34, .15, .03))], True, .34),
    # The single leaves of a bush close by, as light as its branches of leaves are from afar.
    "Hazel": ([(0, (.105, .155, .034)), (.80, (.205, .270, .056)), (.95, (.42, .33, .064)), (1, (.60, .27, .055))], True, .34),
    "Gold": ([(0, (.14, .13, .020)), (.45, (.36, .24, .025)), (1, (.52, .33, .035))], True, .50),
    "Needle": ([(0, (.046, .066, .017)), (1, (.094, .124, .027))], False, .40),
    "Beard": ([(0, (.07, .085, .06)), (1, (.17, .19, .13))], False, .30),
    "Dead": ([(0, (.10, .045, .015)), (1, (.34, .17, .05))], True, .20),
    "Herb": ([(k / 11, colour) for k, colour in enumerate(HERBS)], False, .40),
    # What can be picked from a bush: a ripe blackberry, one that is still red, a nut, its husk, a dry stick.
    "Fruit": ([(0, (.022, .010, .034)), (.25, (.34, .030, .028)), (.5, (.23, .105, .034)), (.75, (.17, .22, .055)), (1, (.26, .185, .12))], False, 0),
}
# How rough leaves and needles are and how much they mirror. Hardly at all: a crown is lit as one round thing, and with
# more of it the sun lays a white sheen over all of it, that turns deep green into mint and whole trees white against the light.
LEAF_DULL, LEAF_SHINE = .8, .03
# Fruit shines a little, so that one sees it among the leaves. No light comes through it: it would look like paper.
DULL, SHINE, SOLID = {"Fruit": .50}, {"Fruit": .25}, {"Fruit"}
# The colour of the light that comes through a leaf, as parts of its own.
THROUGH = (1.2, 1.3, .6)
# Leafy branches (world/unreal/sprays.py): whose colours they have, and which picture. Then what evens out that the
# picture is not white, and how light the inside of a crown is.
SPRAYS = {"Twig": ("Leaf", "oak"), "Sprig": ("Gold", "birch"), "Bough": ("Needle", "fir"), "Bush": ("Leaf", "hazel")}
SPRAY_LIGHT, SPRAY_LOW = 2.4, .62
# The wind before the game says anything, see Blow in breeze.py: a light breeze to the east-north-east.
BLOW = (.18, .30, 0, 0)
# No place where something is about to be built, see Site in breeze.py: it ends before it begins.
NO_SITE = (1e7, 1e7, -1e7, -1e7)
# How much stalks give way: by the material.
STIFF = {"M_Grass": .55, "M_Herb": .30}
# Up to how many metres things and plants are seen to move; what isn't named stands still and costs nothing more.
SWAY = {"oak": 45, "birch": 45, "pine": 45, "sapling": 40, "hazel": 40, "bramble": 26, "young_tree": 45, "turf": 26, "turf_high": 32, "turf_small": 16, "turf_high_small": 20, "tuft": 22, "weed": 26, "fern": 26, "nettle": 26, "celandine": 16,
        "blossom": 26, "heather": 22, "reed": 45, "spring_reed": 45, "shrub": 32, "barley": 45, "flax": 40, "herbs": 26, "poppy": 32, "woad": 32,
        "madder": 32, "daisy": 16, "clover": 12, "butterfly": 40, "dragonfly": 40, "firefly": 40}
# Plants of FFGrowth.h that are animals in the air, and their materials.
FLIES = {"butterfly": "Butterfly", "dragonfly": "Dragonfly", "firefly": "Firefly"}
# How light the shaded corners of a leaf are.
LOW = {"Herb": .25}
# What stands for each sort of thing in the map, wherever the game draws its own land: shapes, the size
# for a thing of size 1, how many cm are in the ground, and what of the region it takes its colour from.
# The boxes that stop a body are in world/pack.py.
ROCKS = [f"rock_{k}" for k in range(1, 8)]
LAND = {"oak": (["oak_2", "oak_3", "oak_4", "oak_5"], .66, 15, "leaf"), "birch": (["birch_1", "birch_2"], .85, 15, "leaf"), "pine": (["fir_1", "fir_2", "fir_3"], .8, 15, "needle"),
        "dead_tree": (["dead_oak_1", "dead_oak_2"], .75, 15, None), "ore": (["ore_1", "ore_2", "ore_3"], 1.0, 9, None),
        "boulder": (ROCKS, 1.45, 14, "rock"), "stone": (ROCKS, .68, 14, "rock")}
# At ore places: the tint of the bare rock, and how rough the ore itself is.
ORE = ((.52, .50, .48), .38)
# Metres after which two thirds of a thing are lost in the haze.
HAZE = 420.0
# The kinds of boxes that stand in for buildings: timber or else stone, and their colour; FFBlocks.cpp has the same.
BOXES = {"wall": (False, (1, .96, .88)), "stone": (False, (.80, .82, .84)), "pillar": (False, (1.1, 1.06, .98)), "stairs": (False, (.95, .92, .86)),
         "fence": (False, (.72, .74, .72)), "floor": (True, (.80, .72, .62)), "roof": (True, (.42, .40, .40)), "cover": (True, (1, .90, .76)),
         "timber": (True, (.86, .72, .58)), "ledge": (True, (.62, .54, .46))}
# The materials of the abbey's models (world/abbey), by their names there: the scan of the stone or of the timber
# with a tint on top, or a plain metal or glowing colour of its own.
ABBEY = {"rubble": ("stone", (.85, .83, .78)), "stone_cut": ("stone", (1, .96, .88)), "ashlar": ("stone", (1.05, 1, .92)),
         "lime": ("stone", (1.5, 1.45, 1.3)), "paving": ("stone", (.70, .70, .68)), "cobble": ("stone", (.62, .60, .56)),
         "slate": ("stone", (.40, .43, .50)), "slate_laid": ("stone", (.44, .47, .53)), "brick_fire": ("stone", (.90, .45, .32)),
         "thatch": ("timber", (1.1, .95, .55)), "shingle_old": ("timber", (.55, .52, .48)), "oak": ("timber", (.86, .72, .58)),
         "oak_dark": ("timber", (.50, .40, .32)), "rope": ("timber", (1.1, .95, .70)), "leather": ("timber", (.60, .35, .22)),
         "iron_forged": ("metal", (.09, .09, .10)), "iron_cast": ("metal", (.06, .06, .07)), "bronze": ("metal", (.35, .22, .09)),
         "brass": ("metal", (.55, .40, .14)), "copper": ("metal", (.55, .24, .12)),
         "amber": ("glow", (1.6, .75, .18)), "fire": ("glow", (6, 2.2, .4)), "pale_glow": ("glow", (.9, 1.3, 1.6))}

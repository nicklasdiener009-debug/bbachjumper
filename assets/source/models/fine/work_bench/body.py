"""A bench for one pair of hands, who stand in the south. Its top of three thick planks lies on four splayed legs, held by rails
with tusks that go through. West a vise with a wooden screw, east a small anvil on its plate, between them free wood. Hammer,
saw and file hang on pegs under the front edge. Everything stays below 1 m.
"""
import random

from parts.machine import *

TOP = .84


def make():
    top()
    frame_()
    vise()
    anvil()
    tools()
    mark("way_work_1", (.05, -.1, TOP))


def top():
    d = random.Random(2)
    for k, (y, w) in enumerate(((-.315, .27), (-.045, .26), (.225, .27))):
        timber("oak", (-.94 + d.uniform(0, .015), y, TOP - .045), (.94 - d.uniform(0, .015), y, TOP - .045), w - .006, .09, .009, .03)
        for x in (-.72, .72):
            for q in (-.06, .06):
                peg((x, y + q, TOP), (0, 0, 1), .013, .004)
    box("oak", (1.86, .035, .10), (0, .385, TOP + .012), edge=.006)            # an edge at the back keeps things on it
    for x in (-.8, 0, .8):
        nail((x, .366, TOP + .03), (0, -1, 0), .012)


def frame_():
    for sx in (-1, 1):
        for sy in (-1, 1):
            timber("oak", (sx * .80, sy * .37, 0), (sx * .70, sy * .29, TOP - .09), .105, .105, .012, .07)
        timber("oak", (sx * .775, -.42, .20), (sx * .775, .42, .20), .07, .09, .009, .05)
        timber("oak", (sx * .705, -.36, TOP - .13), (sx * .705, .36, TOP - .13), .07, .08, .009, .05)
        for y in (-.40, .40):                       # the tusk through the end of the rail
            box("oak_dark", (.022, .030, .13), (sx * .775, y * 1.03, .20), turned(.06 * (1 if y > 0 else -1), 0, 0), edge=.004)
    timber("oak", (-.86, 0, .20), (.86, 0, .20), .075, .10, .010, .05)
    for s in (-1, 1):
        box("oak_dark", (.030, .024, .15), (s * .835, 0, .20), edge=.004)
    timber("oak", (-.70, -.325, TOP - .135), (.70, -.325, TOP - .135), .035, .09, .007, .05)
    for k in range(4):                              # a board on the rails for what waits
        box("oak", (.30, .58, .022), (-.47 + .313 * k, 0, .262), edge=.004)
    for k, (x, y) in enumerate(((-.46, .10), (-.30, .12), (-.38, .11))):       # wood for the next piece
        beam("oak", (x, y - .24, .30 + .05 * (k == 2)), (x + .02, y + .15, .30 + .05 * (k == 2)), .07, .045, edge=.005)
    lathe("oak", [(0, .273), (.085, .273), (.10, .42), (.092, .42), (.078, .285), (0, .285)], (.38, .08, 0), sides=20)
    tube("iron_forged", (.38, .08, .375), (.38, .08, .395), .101, .09, 20)
    for k in range(9):
        a = k * 2.4
        rod("iron_forged", (.38 + .05 * math.cos(a), .08 + .05 * math.sin(a), .30), (.38 + .075 * math.cos(a), .08 + .07 * math.sin(a), .455), .006, 6)


def vise():
    x = -.58
    timber("oak", (x, -.455, .34), (x, -.455, TOP + .045), .20, .055, .010, .05)      # the moving jaw, in front of the leg
    box("iron_forged", (.19, .008, .05), (x, -.424, TOP + .015), edge=.002)
    lathe("oak_dark", [(0, 0), (.030, 0), (.030, .20), (0, .20)], (x, -.45, .66), towards((0, 1, 0)), sides=20)
    for k in range(7):                              # the thread of the screw
        tube("oak_dark", (x, -.415 + .024 * k, .66), (x, -.405 + .024 * k, .66), .036, .025, 20, .002)
    lathe("oak_dark", [(0, 0), (.052, 0), (.058, .012), (.050, .045), (.034, .050), (0, .050)], (x, -.532, .66), towards((0, 1, 0)), sides=24)
    rod("iron_forged", (x - .13, -.510, .66), (x + .13, -.510, .66), .009, 10)
    for s in (-1, 1):
        lathe("oak", [(0, -.017), (.015, -.010), (.015, .010), (0, .017)], (x + s * .135, -.510, .66), Y90, sides=12)
    beam("oak_dark", (x, -.47, .40), (x, -.22, .40), .045, .03, edge=.004)
    for k in range(4):
        peg((x - .024, -.40 + .05 * k, .40), (-1, 0, 0), .007, .003)


def anvil():
    x, y = .66, -.08
    box("iron_forged", (.42, .34, .014), (x, y, TOP + .007), edge=.003)
    for sx in (-1, 1):
        for sy in (-1, 1):
            nail((x + sx * .185, y + sy * .145, TOP + .014), (0, 0, 1), .014)
    solid_ = [[(x - w, y - q, z), (x + w, y - q, z), (x + w, y + q, z), (x - w, y + q, z)] for w, q, z in ((.085, .070, TOP + .014), (.080, .065, TOP + .030), (.045, .035, TOP + .058), (.050, .036, TOP + .078), (.095, .044, TOP + .100), (.095, .044, TOP + .140))]
    from parts.craft import solid
    solid("steel", solid_, sharp=30, edge=.002)
    lathe("steel", [(0, 0), (.026, 0), (.021, .05), (.010, .10), (0, .115)], (x - .094, y, TOP + .116), towards((-1, 0, .05)), sides=18)


def tools():
    y = -.366
    for x in (-.30, .02, .30):
        rod("oak_dark", (x, y + .03, TOP - .125), (x, y - .035, TOP - .117), .009, 10)
    # the hammer hangs by its head
    with placed((-.30, y - .012, TOP - .105)):
        box("steel", (.125, .038, .038), (0, 0, .012), edge=.006)
        lathe("steel", [(0, 0), (.021, 0), (.023, .012), (.019, .022), (0, .022)], (.060, 0, .012), Y90, sides=14)
        sweep("oak", [(0, 0, .035), (0, 0, -.06), (.004, 0, -.18), (0, 0, -.30)], [(-.011, -.008), (.011, -.008), (.014, 0), (.011, .008), (-.011, .008), (-.014, 0)], edge=.002)
    # the saw in its frame
    with placed((.02, y - .016, TOP - .130)):
        sweep("oak", [(-.19, 0, -.20), (-.17, 0, -.06), (-.12, 0, .002), (.12, 0, .002), (.17, 0, -.06), (.19, 0, -.20)], rect(.020, .024), edge=.003)
        teeth = [(-.188, -.172)] + [p for k in range(30) for p in ((-.188 + .01253 * k, -.196), (-.188 + .01253 * (k + 1), -.204))]
        plate("steel", flat(teeth + [(.188, -.172)])[::1], .002, turn=FRONT, edge=0)
        for s in (-1, 1):
            rod("bronze", (s * .188, -.016, -.186), (s * .188, .016, -.186), .006, 8)
    # the file on a loop of cord
    with placed((.30, y - .014, TOP - .125)):
        sweep("rope", [(0, .0, .008), (-.012, 0, -.02), (0, 0, -.05), (.012, 0, -.02), (0, .0, .008)], .0025, round_=0)
        lathe("oak", [(0, -.15), (.009, -.15), (.012, -.13), (.016, -.09), (.012, -.05), (0, -.045)], sides=14)
        plate("steel", [(-.010, -.15), (.010, -.15), (.013, -.22), (.011, -.33), (.005, -.36), (-.005, -.36), (-.011, -.33), (-.013, -.22)][::-1], .006, turn=FRONT, edge=.001)

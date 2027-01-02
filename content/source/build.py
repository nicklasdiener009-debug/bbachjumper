#!/usr/bin/env python3
"""Turns the short text tables in this folder into content data (format version 1) in ../data."""
import json, os, pathlib, re, shutil, sys
H = pathlib.Path(__file__).resolve().parent; OUT = pathlib.Path(os.environ.get("CONTENT_OUT", H.parent / "data"))
def rows(name):
    sec = None
    for n, l in enumerate((H / name).read_text().splitlines(), 1):
        l = l.rstrip()
        if l.startswith("## "): sec = l[3:]
        elif l and not l.startswith("#"): yield sec, [c.strip() for c in l.split("|")], n
def parts(t):
    out = []
    for p in filter(None, (x.strip() for x in t.split(","))):
        a, i = p.split() if " " in p else ("1", p); liquid = i[0] == "~"
        out.append({"item": i.lstrip("~"), "amount": int(a) * (10 if liquid else 1)})
    return out
def sid(name): return re.sub(r"[^a-z0-9]+", "_", name.lower().replace("'", "")).strip("_")
# Playtime knobs: per stage, how much bigger the deliveries and the unlock costs are than the base numbers in the tables.
SCALE = json.loads(os.environ.get("CONTENT_SCALE", (H / "scale.json").read_text()))
def scaled(ps, f):
    for p in ps:
        n = p["amount"]*f; step = 10**max(0, len(str(int(n)))-2); p["amount"] = max(1, int(n/step+0.5)*step)
    return ps
STAGES = [r[1] for r in rows("stages.txt")]; SID = [r[0] for r in STAGES]

RAW = """iron_ore Iron Ore,1,ore,vein;copper_ore Copper Ore,1,ore,vein;limestone Limestone,1,ore,vein;clay Clay,1,ore,vein;sand Sand,1,ore,vein;oak_log Oak Log,1,wood,grove;flax Flax,1,crop,field;barley Barley,1,crop,field;wild_herb Wild Herbs,2,crop,field;poppy Poppy Heads,2,crop,field;coal Coal,2,ore,vein;water Water,2,liquid,spring;tin_ore Tin Ore,2,ore,vein;lead_ore Lead Ore,2,ore,vein;hide Raw Hide,2,crop,pasture;rock_oil Rock Oil,3,liquid,seep;brimstone Brimstone,3,ore,vein;wool Wool,3,crop,pasture;madder Madder Root,3,crop,field;woad Woad Leaf,3,crop,field;silk_cocoon Silk Cocoon,3,crop,pasture;gold_ore Gold Ore,4,ore,vein;calamine Calamine,4,ore,vein;cinnabar Cinnabar,4,ore,vein;marble Marble,4,ore,vein;rough_garnet Rough Garnet,5,ore,vein;amber Raw Amber,5,ore,vein;sky_iron Sky Iron,5,ore,vein;rock_salt Rock Salt,5,ore,vein"""
items, resources = {}, []
# Picked up off the land, never made or bought from a vein: eaten as it is (fare in trades.json).
FORAGE = {"wild_mushroom": "Wild Mushrooms", "blackberries": "Blackberries", "hazelnuts": "Hazelnuts", "bird_eggs": "Bird Eggs", "millcap": "Millcap"}
# Any such tree or rock on the map gives this, and falls after so many pieces.
FELLED = {"oak_log": {"oak": 9, "dead_tree": 4}, "limestone": {"boulder": 10, "stone": 4}}
for i, name in FORAGE.items():
    items[i] = {"id": i, "name": name, "form": "solid", "stage": SID[0], "category": "food", "raw": True, "value": 1, "stack": 20}
# Cut off the land as it is: no meal, but a horse takes it. So no start is without feed for a first mill.
items["meadow_grass"] = {"id": "meadow_grass", "name": "Meadow Grass", "form": "solid", "stage": SID[0], "category": "crop", "raw": True, "value": 1, "stack": 50}
# Any such bush on the map gives this, and is bare after so many pieces.
PICKED = {"hazelnuts": {"hazel": 6}, "blackberries": {"bramble": 6}, "stick": {"shrub": 4}}
for i in FORAGE.keys() & PICKED.keys():
    items[i]["falls_after"] = PICKED[i]
# Felled by hand like any tree, but never bought from a grove: what the smith wants of them is their wood.
WOODS = {"birch_log": ("Birch Log", {"birch": 6}), "pine_log": ("Pine Log", {"pine": 8})}
for i, (name, trees) in WOODS.items():
    items[i] = {"id": i, "name": name, "form": "solid", "stage": SID[0], "category": "wood", "raw": True, "value": 1, "stack": 100, "falls_after": trees}
# What hands alone can't get: which kind of tool, of which level at least, and what comes loose without it.
HARD = {i: ("pick", 1) for i in "iron_ore copper_ore limestone".split()} | {i: ("pick", 2) for i in "coal tin_ore lead_ore brimstone".split()} | {i: ("pick", 3) for i in "gold_ore calamine cinnabar marble rough_garnet amber sky_iron rock_salt".split()}
HARD |= {i: ("axe", 1) for i in ("oak_log", *WOODS)}
LOOSE = {"axe": "stick", "pick": "loose_stone"}
# The best one in the bag is used by itself: kind, level, and how fast it is.
TOOLS = {"stone_axe": ("axe", 1, 60), "iron_axe": ("axe", 2, 100), "steel_axe": ("axe", 3, 160), "stone_pick": ("pick", 1, 60), "iron_pick": ("pick", 2, 100), "steel_pick": ("pick", 3, 160), "felling_hatchet": ("axe", 2, 125), "miners_pick": ("pick", 2, 125), "field_sickle": ("sickle", 2, 125), "digging_spade": ("spade", 2, 125),
    "hazel_rod": ("rod", 1, 60), "copper_rod": ("rod", 2, 100), "silver_rod": ("rod", 3, 150), "star_rod": ("rod", 4, 220), "tuned_rod": ("rod", 1, 80)}
# From so many metres off somebody who walks by sees what stands in the open. What lies in the ground: 35.
SEEN = {"grove": 90, "field": 90, "pasture": 90, "spring": 70, "seep": 50}
# How often a lode deep down is of this, against the others.
LODES = {"iron_ore": 10, "copper_ore": 10, "coal": 8, "tin_ore": 6, "lead_ore": 6, "brimstone": 4, "gold_ore": 4, "calamine": 3, "cinnabar": 3, "rough_garnet": 2, "amber": 2, "sky_iron": 2, "rock_salt": 2}
for r in RAW.split(";"):
    head, st, cat, place = r.split(","); i, name = head.split(" ", 1); st = int(st)
    e = {"id": i, "name": name, "form": "liquid" if cat == "liquid" else "solid", "stage": SID[st-1], "category": cat, "raw": True, "value": 1}
    if cat == "liquid": del e["value"]
    else: e["stack"] = 100
    items[i] = e
    resources.append({"id": f"{i}_{place}", "name": f"{name} {place.title()}", "item": i, "basic": st <= 2, "purity_pct": [50, 100, 200]})
    if i in FELLED: resources[-1]["falls_after"] = FELLED[i]
    if place in SEEN: resources[-1]["seen_m"] = SEEN[place]
    if i in LODES: resources[-1]["lode"] = LODES[i]
GROUP = {p: [r["id"] for r in resources if r["id"].endswith("_"+p)] for p in ("vein","grove","field","spring","pasture","seep")}

# id: name, stage, kind, size cm, watts, solid in, liquid in, solid out, liquid out, build cost, extra
G = lambda **k: k
MACH = {
"work_bench": ("Work Bench",1,"special",(200,100,100),0,0,0,0,0,"4 plank, 6 peg",G(note="Needs no power and has no belts: small parts, tools and plain armour are made at it by hand.")),
"clay_hearth": ("Clay Hearth",1,"special",(200,150,200),0,0,0,0,0,"10 loose_stone, 8 clay",G(note="Metal and charcoal are made at it by hand, a little at a time.")),
"camp_chest": ("Camp Chest",1,"storage",(100,100,100),0,0,0,0,0,"4 plank, 4 peg",G(slots=8,note="Filled and emptied by hand only.")),
"hearth": ("Smelting Hearth",1,"crafter",(600,700,500),5000,1,0,1,0,"12 plank, 8 iron_strap, 20 limestone",{}),
"shaping_bench": ("Shaping Bench",1,"crafter",(500,500,700),3000,1,0,1,0,"15 plank, 5 iron_bar",{}),
"mill": ("Trip Mill",1,"crafter",(700,800,700),6000,1,0,2,0,"25 plank, 20 nail, 6 iron_strap",{}),
"kiln": ("Draught Kiln",1,"crafter",(600,900,600),6000,2,0,1,1,"60 cut_stone, 40 wet_brick",{}),
"joiner_bench": ("Joiner's Bench",1,"crafter",(900,600,1000),12000,2,0,1,0,"30 plank, 12 iron_strap, 6 rope",{}),
"weaving_shed": ("Weaving Shed",1,"crafter",(900,700,1200),10000,2,0,1,0,"4 timber_frame, 6 pulley, 20 peg",{}),
"charcoal_clamp": ("Charcoal Clamp",1,"crafter",(900,500,900),0,2,0,1,0,"40 wet_brick, 20 timber_beam",{}),
"tunnel_oven": ("Tunnel Oven",2,"crafter",(700,700,1800),18000,2,0,1,1,"30 brick_panel, 10 braced_frame, 20 belt_roller",G(warms={"seconds":240,"cold_pct":80,"hot_pct":300})),
"waste_heat_forge": ("Waste-Heat Forge",2,"crafter",(600,600,600),2000,2,0,1,0,"10 brick_panel, 10 steel_plate, 10 iron_fitting",G(neighbours={"kinds":["hearth","kiln","crucible","tunnel_oven","blast_works"],"speed_pct":30,"most":3,"reach_cm":150})),
"glasshouse": ("Glasshouse",3,"crafter",(1200,800,1600),8000,2,1,1,0,"60 glass_pane, 10 steel_frame, 20 lead_sheet",{}),
"crucible": ("Crucible Furnace",2,"crafter",(1100,1200,1100),24000,3,0,2,0,"10 brick_panel, 6 braced_frame, 20 iron_fitting",{}),
"boiling_vat": ("Boiling Vat",2,"crafter",(900,1100,1600),26000,2,1,1,1,"10 braced_frame, 30 copper_foil, 8 brick_panel",{}),
"cooperage": ("Cooper's Filling House",2,"crafter",(700,600,1100),8000,1,1,1,1,"10 steel_plate, 30 copper_foil, 20 plank",{}),
"ore_washer": ("Ore Washer",2,"crafter",(800,600,1200),8000,1,1,2,0,"10 braced_frame, 20 copper_foil, 20 cut_stone",{}),
"weathering_yard": ("Weathering Yard",2,"crafter",(1200,500,1200),0,1,1,1,0,"20 braced_frame, 40 cut_stone, 20 rope",{}),
"rendering_vat": ("Rendering Vat",2,"crafter",(600,700,700),20000,1,2,1,1,"20 brick_panel, 20 copper_foil, 10 braced_frame",{}),
"grand_workshop": ("Grand Workshop",2,"crafter",(2200,1000,1600),42000,4,1,1,0,"20 gear_pair, 20 braced_frame, 20 steel_plate, 10 woven_belting",{}),
"still": ("Alchemist's Still",3,"crafter",(1500,1700,1500),60000,2,2,1,2,"20 gearbox, 40 glass_pane, 30 lead_sheet, 10 steel_frame",{}),
"blast_works": ("Great Blast Works",4,"crafter",(3000,3200,2600),300000,3,1,2,1,"40 steel_frame, 100 brick_panel, 40 bellows, 20 piston_pump",{}),
"printing_house": ("Printing House",3,"crafter",(1200,900,1400),24000,2,1,1,0,"2 printing_press, 10 steel_frame, 30 glass_pane",{}),
"carving_shop": ("Carving Shop",4,"crafter",(1000,800,900),22000,1,0,2,0,"15 steel_frame, 10 gearbox, 40 crucible_steel",{}),
"masters_hall": ("Masters' Hall",4,"crafter",(3800,1800,3000),800000,4,1,1,1,"60 steel_frame, 40 gilded_panel, 20 clock_movement, 60 stained_panel",{}),
"fractionating_tower": ("Fractionating Tower",3,"crafter",(900,2400,900),80000,1,1,1,2,"10 steel_frame, 30 lead_sheet, 20 glass_pane",{}),
"clockwork_assembler": ("Clockwork Assembler",4,"crafter",(1800,1000,1800),150000,4,0,1,0,"40 steel_frame, 20 gear_train, 20 crucible_steel",{}),
"pattern_loom": ("Pattern Loom",4,"crafter",(900,900,1400),40000,3,0,1,0,"20 steel_frame, 10 gearbox, 20 linen_cloth",G(pattern=3)),
"mine_head_1": ("Timber Mine Head",1,"extractor",(700,900,700),4000,0,0,1,0,"20 timber_beam, 6 iron_strap, 4 rope",G(extracts=GROUP["vein"],extract_per_min=50)),
"mine_head_2": ("Winch Mine Head",2,"extractor",(700,1200,900),11000,0,0,1,0,"10 braced_frame, 10 steel_bar, 6 windlass",G(extracts=GROUP["vein"],extract_per_min=110)),
"mine_head_3": ("Deep Mine Head",4,"extractor",(900,1800,1200),36000,0,0,1,0,"20 steel_frame, 20 crucible_steel, 10 gearbox",G(extracts=GROUP["vein"],extract_per_min=220)),
"deep_shaft": ("Deep Shaft",3,"extractor",(1000,2000,1000),26000,0,0,1,1,"24 steel_frame, 30 iron_chain, 12 piston_pump, 20 brick_panel",G(extracts=GROUP["vein"],extract_per_min=180,floods={"item":"water","litres_per_item":4,"deep_cm":500},note="Water runs in while it digs. A pump has to lift it out, or the digging stops.")),
"foresters_lodge": ("Forester's Lodge",1,"extractor",(900,600,900),5000,0,0,1,0,"20 timber_beam, 20 nail, 4 iron_strap",G(extracts=GROUP["grove"],extract_per_min=80)),
"farmstead": ("Farmstead",1,"extractor",(1200,600,1200),4000,0,0,1,0,"30 plank, 20 nail",G(extracts=GROUP["field"],extract_per_min=60)),
"garden_plot": ("Garden Plot",1,"crafter",(600,200,600),0,2,0,1,0,"6 stick",{}),
"seed_field": ("Bedded Field",2,"crafter",(1200,300,1200),3000,2,1,1,0,"20 plank, 10 copper_foil, 8 cut_stone",{}),
"kitchen": ("Copper Kitchen",2,"crafter",(900,600,900),6000,3,1,2,0,"12 brick_panel, 10 copper_foil, 6 iron_fitting",{}),
"stock_pen": ("Stock Pen",2,"crafter",(900,500,900),5000,1,0,2,0,"20 timber_frame, 20 nail, 20 cut_stone",{}),
"pasture": ("Pasture Yard",2,"extractor",(1600,500,1600),4000,0,0,1,0,"20 timber_frame, 20 iron_fitting, 20 fodder",G(extracts=GROUP["pasture"],extract_per_min=60)),
"water_intake": ("Water Intake",2,"extractor",(1000,800,1000),15000,0,0,0,1,"10 windlass, 20 copper_foil, 8 brick_panel",G(extracts=GROUP["spring"],extract_per_min=1000)),
"oil_well": ("Rock Oil Well",3,"extractor",(1000,2000,1200),32000,0,0,0,1,"10 steel_frame, 10 gearbox, 20 lead_sheet",G(extracts=GROUP["seep"],extract_per_min=900)),
"horse_mill": ("Horse Mill",1,"generator",(1000,500,1000),0,1,0,0,0,"30 plank, 20 peg",G(source="fuel",generates_w=24000,fuels=[("barley",6000),("meadow_grass",3000),("chaff",4000),("fodder",20000)])),
"hand_crank": ("Hand Crank",1,"generator",(200,200,200),0,0,0,0,0,"12 plank, 6 peg",G(source="hand",generates_w=3000)),
"wood_engine": ("Wood Fire Engine",1,"generator",(500,500,600),0,1,0,0,0,"15 plank, 10 peg, 6 iron_bar, 20 limestone",G(source="fuel",generates_w=15000,fuels=[("oak_log",8000),("birch_log",7000),("pine_log",6000),("charcoal",9000)])),
"water_wheel": ("Water Wheel",1,"generator",(300,900,900),0,0,0,0,0,"10 timber_frame, 8 cog_wheel, 4 iron_axle, 40 brick",G(source="water",generates_w=40000)),
"windmill": ("Windmill",2,"generator",(1200,2600,1200),0,0,0,0,0,"12 linen_cloth, 6 gear_pair, 20 cut_stone, 10 braced_frame",G(source="wind",generates_w=60000,min_w=20000,max_w=100000,high={"from_m":200,"speed_pct":25})),
"coal_engine": ("Coal Fire Engine",2,"generator",(1000,1800,2400),0,1,1,0,0,"12 brick_panel, 10 braced_frame, 30 copper_foil",G(source="fuel",generates_w=140000,fuels=[("coal",4000),("coke",5500),("charcoal",3000)],needs=[{"item":"water","per_min":300}])),
"oil_engine": ("Oil Fire Engine",3,"generator",(1800,2000,1800),0,0,1,0,0,"15 gearbox, 10 steel_frame, 30 bronze_bar, 20 lead_sheet",G(source="fuel",generates_w=320000,fuels=[("lamp_oil",200),("heavy_oil",100)])),
"great_engine": ("Blackfire Engine",4,"generator",(3000,4000,4200),0,1,1,1,0,"100 steel_frame, 60 piston_pump, 200 crucible_steel, 20 clock_movement",G(source="fuel",generates_w=1800000,fuels=[("blackfire_cake",3000)],needs=[{"item":"water","per_min":1000}])),
"chest": ("Goods Chest",1,"storage",(300,300,300),0,1,0,1,0,"10 plank, 10 peg",G(slots=20,for_hands=True)),
"trencher_table": ("Trencher Table",1,"storage",(200,200,200),0,1,0,0,0,"6 plank, 6 peg",G(slots=6,serves=True,note="Belts or players bring food and drink. Who of the team is hungry or thirsty close by takes a serving, and company makes it go further.")),
"storehouse": ("Storehouse",1,"storage",(600,600,1000),0,2,0,2,0,"10 timber_frame, 40 brick",G(slots=60,for_hands=True)),
"cistern": ("Cistern",2,"storage",(600,600,600),0,0,1,0,1,"8 brick_panel, 10 copper_foil",G(tank_l=5000)),
"great_cistern": ("Great Cistern",3,"storage",(1400,1200,1400),0,0,1,0,1,"20 lead_sheet, 10 steel_frame, 20 brick_panel",G(tank_l=30000)),
"flywheel": ("Flywheel",2,"power_storage",(300,300,200),0,0,0,0,0,"8 timber_beam, 4 iron_axle, 2 cog_wheel, 40 brick",G(stores_kj=60,max_in_w=20000,max_out_w=20000,shaft="both")),
"millpond_wheel": ("Millpond Wheel",2,"power_storage",(400,900,900),0,0,0,0,0,"16 timber_frame, 8 cog_wheel, 4 iron_axle, 80 brick",G(source="water",generates_w=30000,stores_kj=36000,max_in_w=0,max_out_w=90000,shaft="both")),
"weight_tower": ("Weight Tower",3,"power_storage",(600,2400,600),0,0,0,0,0,"20 steel_frame, 20 iron_chain, 10 gearbox",G(stores_kj=300000,max_in_w=80000,max_out_w=160000,shaft="both")),
"market_hall": ("Market Hall",1,"special",(1600,1200,1300),20000,1,0,0,0,"20 braced_frame, 40 brick, 10 linen_cloth",G(note="Takes any product that has a value. The way to get rid of surplus.")),
"cart_stop": ("Cart Yard",2,"storage",(1100,600,1700),0,1,0,1,0,"10 braced_frame, 20 cut_stone, 4 gear_shaft",G(slots=80,note="Two full carts. Horses do the work, so it needs no shaft.")),
"rail_station": ("Rail Yard",3,"storage",(1600,1500,3400),30000,2,1,2,1,"20 steel_frame, 20 gearbox, 20 brick_panel",G(slots=88,tank_l=32000,note="Two full wagons, goods and liquid. It loads by force, so it needs a shaft.")),
"river_dock": ("River Dock",4,"storage",(2400,1000,3000),30000,2,1,2,1,"40 steel_frame, 100 tarred_rope, 20 piston_pump",G(slots=240,tank_l=120000,note="Two full barges, goods and liquid. It stands at the water, and its cranes need a shaft.")),
"stud_fold": ("Stud Fold",1,"storage",(600,200,600),0,1,0,0,0,"20 plank, 10 rope, 10 fodder",G(slots=1,note="Two grown horses beside it and fodder in it give a foal.")),
"wall_store": ("Wall Store",1,"storage",(400,400,400),0,2,0,0,0,"8 brick_panel, 10 iron_fitting, 20 cut_stone",G(slots=24,upkeep_range_cm=6000,note="Belts or players fill it. Walls in its range use it up; when it is empty they crumble.")),
"keepsake_house": ("Keepsake House",1,"storage",(600,700,600),0,2,0,0,0,"6 braced_frame, 20 brick, 4 linen_cloth",G(slots=30,gives_for_worth="keepsake",note="Belts or players bring any goods. Every minute it turns what they are worth into keepsakes.")),
"expedition_gate": ("Expedition Gate",1,"special",(600,600,300),0,0,0,0,0,"10 braced_frame, 20 cut_stone, 10 rope",G(note="Suggestion: start of expeditions, at about 10 hours.")),
"raid_gate": ("Raid Gate",3,"special",(800,900,400),0,0,0,0,0,"4 pumped_heart, 20 steel_frame, 10 vault_rib",G(note="Suggestion: raids start here, at about 30 hours.")),
"goose_pen": ("Goose Pen",3,"storage",(500,200,500),0,1,0,0,0,"20 timber_frame, 20 iron_wire, 20 fodder",G(slots=1,note="Geese call when a stranger comes near. They eat fodder.")),
"kennel": ("Guard Kennel",4,"storage",(600,300,600),0,1,0,0,0,"20 carved_oak, 10 iron_grate, 20 leather",G(slots=1,note="Two hounds come out for raiders and hold them. They smell whoever carries a key part, and eat fodder.")),
"clockwork_guard": ("Clockwork Guard",3,"special",(120,220,120),0,0,0,0,0,"1 guard_body, 4 bronze_bar",G(note="Fights raiders who come into its sight, and in peace the strays of the night.")),
"homing_stone": ("Homing Stone",5,"special",(150,200,150),0,0,0,0,0,"1 homing_core, 2 marble_slab",G(note="Brings a defender home from a raid at once.")),
"portal": ("World Portal",5,"special",(1800,2000,600),2000000,0,0,0,0,"12 portal_keystone, 40 steel_frame",G(shaft="in")),
}
# flasks and the vat that fills them: one file, read here
BREWS = json.loads((H/"brews.json").read_text())
MACH |= {i: (v["name"], v["stage"], "storage", tuple(v["size_cm"]), 0, v["belts_in"], 0, 0, 0, v["cost"], G(**v["more"])) for i, v in BREWS["machines"].items()}
CURVE = [[25,20],[50,44],[100,100],[150,165],[200,240],[250,330]]
def ports(size, si, li, so, lo, shaft):
    x, y, z = size; out = []
    def row(n, kind, flow, side, h, tag):
        for k in range(n):
            pos = -x/2 + (x*(2*k+1)/(2*n) if kind == "belt" else x*(4*k+1)/(4*n))
            pos = int(abs(pos)/50+.5)*50*(1 if pos > 0 else -1)   # every opening sits on the 50 cm building grid
            out.append({"id": f"{tag}_{k+1}", "kind": kind, "flow": flow, "pos_cm": [pos, h, side*z//2], "facing": "north" if side > 0 else "south"})
    row(si,"belt","in",-1,100,"belt_in"); row(li,"pipe","in",-1,250,"pipe_in")
    row(so,"belt","out",1,100,"belt_out"); row(lo,"pipe","out",1,250,"pipe_out")
    if shaft == "both": out.append({"id":"feed","kind":"shaft","flow":"in","pos_cm":[x//2,min(150,y//2),0],"facing":"east"}); shaft = "out"
    if shaft: out.append({"id":"drive","kind":"shaft","flow":shaft,"pos_cm":[-(x//2),min(150,y//2),0],"facing":"west"})
    if shaft == "in": out.append({"id":"drive_2","kind":"shaft","flow":"in","pos_cm":[x//2,min(150,y//2),0],"facing":"east"})   # force passes through, so one shaft drives a row
    return out
# Each tier is paid in the materials it shows: iron-bound oak and brick; carved stone and bronze; gilding and stained glass; blue enamel and moving planets.
TIERS = [("Geared",2,130,140,"workshop_heart","2 steel_frame, 20 iron_strap, 10 brick_panel"),("Pumped",3,170,200,"pumped_heart","4 steel_frame, 4 vault_rib, 10 bronze_valve"),("Striking",4,220,290,"striking_heart","20 crucible_steel, 4 gear_train, 4 gilded_panel, 2 stained_panel"),("Star",5,300,440,"star_heart","20 damask_steel, 10 jewel_bearing, 10 enamel, 2 planet_arm")]
# Engines: name, stage, force %, fuel and water %, cost.
ENGINE_TIERS = [("Pumped",3,170,150,"20 steel_frame, 20 piston_pump, 20 bronze_valve"),("Striking",4,240,200,"30 steel_frame, 60 crucible_steel, 10 clock_movement"),("Star",5,340,270,"40 steel_frame, 80 damask_steel, 40 jewel_bearing, 20 brass_mirror")]
FARMS = "farmstead foresters_lodge pasture seed_field stock_pen kitchen glasshouse garden_plot".split()   # placing them, and gathering what they bring, is practice in farming
# Machines that are louder or quieter than their force says.
LOUD = {"hand_crank":1, "mill":15, "crucible":60, "grand_workshop":90, "blast_works":500, "deep_shaft":90, "coal_engine":80, "oil_engine":150, "great_engine":500,
        "weaving_shed":3, "pattern_loom":8, "kitchen":2, "seed_field":0, "garden_plot":0, "stock_pen":1, "pasture":1, "farmstead":1, "glasshouse":1}
# What stops a walking body where that is less than the whole size, read off the models (tools/content-format/walk_boxes.py).
WALK = json.loads((H/"walk.json").read_text())
machines = []
for i,(name,st,kind,size,w,si,li,so,lo,cost,x) in MACH.items():
    x = dict(x); shaft = x.pop("shaft", "out" if kind == "generator" else "in" if w else None)
    e = {"id":i,"name":name,"stage":SID[st-1],"kind":kind,"size_cm":list(size),"ports":ports(size,si,li,so,lo,shaft),"build_cost":parts(cost)}
    if w or kind == "crafter": e["power_w"] = w
    if i in WALK: e["walk_cm"] = WALK[i]
    if "fuels" in x: x["fuels"] = [{"item":a,"duration_ms":b, **({"leaves":[{"item":"clinker","amount":1,"per_fuel":4}]} if a == "blackfire_cake" else {})} for a,b in x["fuels"]]
    e.update(x)
    # How loud it is at work, heard by strays and neighbours: a kilowatt drawn is 1, ten kilowatts given are 1; some differ.
    loud = max(1, (w+500)//1000) if kind in ("crafter","extractor") else x.get("generates_w",0)//10000 if kind == "generator" else 0
    loud = LOUD.get(i, loud)
    if loud: e["loudness"] = loud
    if i in FARMS: e["farm"] = True
    if kind in ("crafter","extractor") and w: e["speed_curve"] = CURVE
    if kind in ("crafter","extractor"):  # better tiers, each run by a key part
        e["tiers"] = [{"name":f"{t} {name}","stage":SID[n-1],"speed_pct":sp,"power_pct":pw,"build_cost":parts(c),"key_part":k} for t,n,sp,pw,k,c in TIERS if n > st]
        if not e["tiers"]: del e["tiers"]
    if kind == "generator" and "fuels" in x and i not in ("horse_mill", "wood_engine"):   # engines are rebuilt with better materials. No key part: a raid must never stop a whole factory
        e["tiers"] = [{"name":f"{t} {name}","stage":SID[n-1],"speed_pct":sp,"power_pct":fu,"build_cost":parts(c)} for t,n,sp,fu,c in ENGINE_TIERS if n > st]
        if not e["tiers"]: del e["tiers"]
    machines.append(e)
MST = {m["id"]: SID.index(m["stage"])+1 for m in machines}

PARTS = {c[0]: c for _, c, _ in rows("parts.txt")} | {"speed_spring": None}   # parts for machine slots; extras.py adds the speed part
RAID = "wire_cutters soft_boots grappling_hook clockwork_spider clapper_felt smoke_pot drowsy_bait iron_wedge winding_key touchstone hollow_heart".split()   # used by hand in raids, see the raid rules
TREAT = "linen_bandage splint tourniquet boiled_bandage herbal_salve strong_wine poppy_brew surgeon_kit".split()   # what each heals is the combat area's data
FARE = [f["id"] for f in json.loads((H/"trades.json").read_text())["fare"]]   # eaten and drunk, see trades.json
recipes = []
def recipe(i, name, st, mach, t, ins, outs, **k):
    e = {"id":i,"name":name,"stage":SID[st-1],"machines":mach,"inputs":ins,"outputs":[dict(o, **({"by_product":True} if n else {})) for n,o in enumerate(outs)],"duration_ms":t*1000}
    e.update(k); recipes.append(e)
HAND = "millcap_bite nut_bite mushroom_bite egg_bite hazel_rod copper_rod stick loose_stone stone_axe stone_pick iron_axe iron_pick steel_axe steel_pick seed_tray iron_bar plank timber_beam peg nail iron_strap flax_fibre oak_bast linen_thread rope copper_bar charcoal wet_brick cut_stone linen_cloth cog_wheel linen_bandage splint felling_hatchet miners_pick field_sickle digging_spade arrow iron_axle iron_fitting pulley belt_roller gear_shaft padded_cap padded_jack padded_hose".split()
# Three ways to make things: anywhere out of the bag; by hand at a small bench without power; and by machine, which needs no hands.
AT = {i: "work_bench" for i in "iron_axe iron_pick steel_axe steel_pick felling_hatchet miners_pick field_sickle digging_spade copper_rod arrow nail iron_strap iron_axle iron_fitting linen_thread linen_cloth cog_wheel pulley belt_roller gear_shaft padded_cap padded_jack padded_hose".split()}
AT.update({i: "clay_hearth" for i in "iron_bar copper_bar charcoal".split()})
HAND += "padded_mantle padded_sleeves padded_gloves padded_belt padded_shoes".split()
AT.update({i: "work_bench" for i in "padded_mantle padded_sleeves padded_gloves padded_belt padded_shoes".split()})
# Birch and pine do by hand what oak does.
HAND += "birch_plank pine_plank birch_charcoal pine_charcoal".split()
AT.update({i: "clay_hearth" for i in "birch_charcoal pine_charcoal".split()})
GEAR = ("padded_", "riveted_", "plate_helm", "plate_breast", "plate_legs", "plate_pauldrons", "plate_bracers", "plate_gauntlets", "plate_tassets", "plate_sabatons", "fine_longsword", "fine_axe", "fine_mace", "fine_dagger", "fine_bow", "fine_shield", "repeating_crossbow", "spring_gauntlet", "sprint_greaves", "gale_staff", "frost_staff", "ember_staff", "felling_hatchet", "miners_pick", "field_sickle", "digging_spade", "tuned_rod", "arm_")
# What the weathering yard makes comes out right only in one country, or only high up.
RIPENS = {"bog_oak": {"region": "tar_marsh"}, "hone_stone": {"region": "iron_hills"}, "fullers_earth": {"region": "stonevale"},
    "sun_linen": {"region": "dyers_meadow"}, "knee_timber": {"region": "greatwood"}, "cold_set_steel": {"from_m": 200}}
CAT = {"weathering_yard":"material","hearth":"metal","crucible":"metal","blast_works":"metal","shaping_bench":"part","joiner_bench":"part","mill":"material","kiln":"material","weaving_shed":"textile","boiling_vat":"material","still":"alchemy","fractionating_tower":"alchemy","pattern_loom":"textile","clockwork_assembler":"assembly","grand_workshop":"assembly","masters_hall":"masterwork","printing_house":"material","carving_shop":"part","ore_washer":"material","rendering_vat":"material","stock_pen":"material","seed_field":"crop","garden_plot":"crop","kitchen":"material","charcoal_clamp":"material","tunnel_oven":"material","waste_heat_forge":"part","glasshouse":"crop"}
for sec, c, n in rows("recipes.txt"):
    st = int(sec.split()[1])
    if c[0].startswith("="):
        i = c[0][1:].strip(); liq = i[0]=="~"; i=i.lstrip("~")
        items[i] = {"id":i,"name":c[1],"form":"liquid" if liq else "solid","stage":SID[st-1],"category":"by_product"}
        if not liq: items[i]["stack"]=100
        continue
    i, name, mt, a, b = c; m, t = mt.split(); liq = name[0]=="~"; name = name.lstrip("~"); outs = parts(b)
    if outs[0]["item"] == i:
        items[i] = {"id":i,"name":name,"form":"liquid" if liq else "solid","stage":SID[st-1],"category":"liquid" if liq else CAT[m]}
        if not liq: items[i]["stack"] = 1 if m=="masters_hall" else 50 if m=="grand_workshop" or i=="goods_cart" else 100
        if i=="folded_hound": items[i]["stack"] = 1
        if i in TREAT: items[i].update(category="treatment", stack=20)
        if i in TOOLS: items[i].update(category="tool", stack=5, tool=dict(zip(("kind", "level", "pace_pct"), TOOLS[i])))
        if i in FARE or i == "millcap_bite": items[i].update(category="food", stack=20)   # the bite is no meal: eating it makes small
        if i == "casting_salt": items[i].update(category="reagent")   # used up by spells
        if i == "arrow": items[i].update(category="ammunition")   # used up by bows
        if i.startswith(GEAR): items[i].update(category="gear", stack=10)   # a player's own piece once it is put on
        if i in PARTS: items[i].update(category="machine_part", stack=20)
    k = {"by_hand":True} if i in HAND else {}
    if i in AT: k["hand_at"] = AT[i]
    k.update(RIPENS.get(i, {}))
    recipe(i,name,st,[m],int(t),parts(a),outs,**k)
items["stick"]["falls_after"] = PICKED["stick"]
# The loom weaves what the shed weaves, up to three kinds in turn.
for r in recipes:
    if r["machines"] == ["weaving_shed"] and not r.get("alternate") and items[r["outputs"][0]["item"]]["category"] == "textile": r["machines"] = ["weaving_shed", "pattern_loom"]
# How a liquid looks in the slit of a pipe and on the gauge of a tank.
COLOR = dict(x.split(":") for x in """water:3f7fa6 coal_tar:17120f tannin:7a3b17 dirty_water:6b6248 paper_pulp:d8cdb0 kings_water:c98a1c
polishing_paste:a8543a amber_oil:e0962a star_varnish:5a5fc0 varnish:b5722b quicksilver:c5ccd2 gilding_amalgam:d9bf6a rock_oil:2b2118
lamp_oil:d8b34a heavy_oil:3d2a14 vitriol:8fb0a0 madder_dye:9e2b25 woad_dye:27407f ink:15182b purple_dye:5e2a6e barley_mash:c2a05e""".split())
for i in items.values():
    if i["form"] == "liquid": i["color"] = "#" + COLOR.pop(i["id"])
assert not COLOR, COLOR
FILL = "water coal_tar tannin rock_oil lamp_oil heavy_oil vitriol madder_dye woad_dye ink varnish kings_water purple_dye quicksilver amber_oil".split()
for l in FILL:
    st = max(2, SID.index(items[l]["stage"])+1); nm = items[l]["name"]
    items["barrel_of_"+l] = {"id":"barrel_of_"+l,"name":"Barrel of "+nm,"form":"solid","stage":SID[st-1],"category":"barrel","stack":50}
    recipe("fill_"+l,"Fill "+nm,st,["cooperage"],4,[{"item":"barrel","amount":2},{"item":l,"amount":40}],[{"item":"barrel_of_"+l,"amount":2}])
    recipe("empty_"+l,"Empty "+nm,st,["cooperage"],3,[{"item":"barrel_of_"+l,"amount":2}],[{"item":l,"amount":40},{"item":"barrel","amount":2}])
for i in RAID: items[i].update(category="raid_tool", stack=20)
# Only ever found in a chest of an expedition, and gone once it is home: the map shows the team places it has not been
# to, the drawing teaches it one found recipe or plan.
items["survey_map"] = {"id":"survey_map","name":"Survey Map","form":"solid","stage":SID[0],"category":"find","stack":5}
items["old_drawing"] = {"id":"old_drawing","name":"Old Drawing","form":"solid","stage":SID[0],"category":"find","stack":5}
# Only the Keepsake House gives these, for the worth of any goods.
items["keepsake"] = {"id":"keepsake","name":"Keepsake","form":"solid","stage":SID[0],"category":"find","stack":100}
for i, v in BREWS["goods"].items():
    items[i] = {"id":i,"name":v["name"],"form":"solid","stage":SID[v["stage"]-1],"category":"gear","stack":v["stack"]}
    recipe(i,v["name"],v["stage"],v["machines"],v["seconds"],parts(v["inputs"]),[{"item":i,"amount":v["amount"]}])
for i, (kind, level) in HARD.items(): items[i]["by_tool"] = {"kind": kind, "level": level, "without": LOOSE[kind]}
found = []
for sec, c, n in rows("alternates.txt"):
    name, mt, a, b = c; m, t = mt.split(); m, _, kw = m.partition("@"); ins, outs = parts(a), parts(b)
    st = max([int(sec.split()[1]), MST[m]] + [SID.index(items[p["item"]]["stage"])+1 for p in ins+outs])
    recipe("alt_"+sid(name),name,st,[m],int(t),ins,outs,alternate=True,**({"power_w": int(kw)*1000} if kw else {})); found.append((sid(name),name,st))

T = [] # id,name,stage,kind,rate field+value,cost,extra
def tr(i,name,st,kind,cost,**k): T.append({"id":i,"name":name,"stage":SID[st-1],"kind":kind,"build_cost":parts(cost),**k})
B = [("Rope Belt",1,60,"1 plank, 1 rope"),("Roller Belt",1,100,"1 belt_roller, 1 woven_belting"),("Steel Belt",2,150,"1 steel_plate, 1 belt_roller"),("Chain Belt",3,300,"1 leather_belting, 1 iron_chain, 1 steel_plate"),("Bronze-Link Belt",4,400,"1 crucible_steel, 1 bronze_bearing, 1 leather_belting"),("Master Belt",5,600,"1 damask_steel, 1 jewel_bearing, 1 leather_belting")]
for n,(nm,st,r,cost) in enumerate(B,1):
    tr(f"belt_{n}",nm,st,"belt",cost,per_min=r,max_length_cm=5000,max_slope_pct=65,cost_per_cm=200)
    tr(f"lift_{n}",nm.replace("Belt","Lift"),st,"lift",cost,per_min=r,max_length_cm=4500,cost_per_cm=200)
tr("splitter","Goods Splitter",1,"splitter","2 cog_wheel, 4 plank",per_min=1200)
tr("merger","Goods Merger",1,"merger","2 cog_wheel, 4 plank",per_min=1200)
tr("goods_post","Belt Post",1,"post","1 timber_beam, 1 plank",per_min=1200)
tr("sorter","Sorting Gate",2,"sorter","2 gear_pair, 4 steel_plate, 1 bronze_bearing",per_min=1200,rules_per_exit=1,note="One rule per exit: a product, everything else, or only when the others are full.")
tr("programmable_sorter","Clerk's Sorting Gate",3,"sorter","1 gearbox, 4 movable_type, 4 steel_spring",per_min=1200,rules_per_exit=24)
tr("priority_merger","Toll Merger",3,"merger","1 gearbox, 4 steel_spring",per_min=1200,priority=True)
for n,(nm,st,r,cost) in enumerate([("Copper Pipe",2,3000,"2 copper_foil"),("Lead Pipe",3,6000,"2 lead_sheet, 1 bronze_bar")],1): tr(f"pipe_{n}",nm,st,"pipe",cost,litres_per_min=r,max_length_cm=5000,cost_per_cm=200)
tr("pipe_cross","Pipe Cross",2,"pipe_cross","4 copper_foil",note="Joins up to four pipes. Liquid runs through it either way.")
tr("pump_1","Bellows Pump",2,"pump","2 bellows, 4 copper_foil",litres_per_min=3000,power_w=4000,lift_cm=1500)
tr("pump_2","Piston Lift Pump",3,"pump","2 piston_pump, 4 lead_sheet",litres_per_min=6000,power_w=8000,lift_cm=4000)
tr("signal_lever","Signal Lever",2,"lever","2 plank, 1 iron_strap, 2 rope",note="Switches what hangs on its ropes. Nothing runs through it.")
tr("signal_sensor","Signal Watcher",2,"sensor","1 cog_wheel, 1 copper_foil, 2 rope",note="Watches one store, tank, belt or machine.")
tr("signal_gate","Signal Gate",2,"gate","2 cog_wheel, 1 iron_strap, 2 rope",note="On when all, any or none of its inputs are.")
tr("clutch","Shaft Clutch",2,"clutch","2 cog_wheel, 2 iron_axle, 1 pulley",max_power_w=20000000)
for n,(nm,st,w,cost,gc) in enumerate([("Oak Driveshaft",1,200000,"2 plank, 1 peg","2 cog_wheel, 1 iron_axle"),("Steel Driveshaft",2,2000000,"1 steel_shaft","4 gear_pair, 2 bronze_bearing"),("Line Driveshaft",4,20000000,"1 crucible_steel, 1 bronze_bearing","4 gearbox, 4 crucible_steel")],1):
    tr(f"shaft_{n}",nm,st,"shaft",cost,max_power_w=w,cost_per_cm=400); tr(f"gearbox_{n}",nm.replace("Driveshaft","Shaft Coupling"),st,"gearbox",gc,max_power_w=w)
tr("cargo_rope","Hand Cart",1,"hand_cart","10 plank, 4 peg, 2 iron_strap",speed_cm_per_s=400,slots=24,note="Pushed by a player. A chest on wheels.")
tr("riding_horse","Riding Horse",1,"mount","4 linen_cloth, 8 rope, 2 iron_strap, 10 fodder",speed_cm_per_s=1400,slots=12,note="One player rides it, and this is its gallop. The places are its saddlebags. Riding costs no fodder.")
tr("skiff","River Skiff",1,"skiff","20 plank, 8 peg, 4 rope, 2 iron_strap",speed_cm_per_s=700,slots=30,note="Rowed by one player, and set down on water. On land it is only pushed.")
tr("clockwork_hound","Clockwork Hound",4,"hound","1 folded_hound",speed_cm_per_s=850,slots=8,note="Walks by itself with whoever set it down, carries a little, fetches what lies around and growls at foes.")
tr("cart","Horse Cart",2,"cart","1 goods_cart, 10 rope",speed_cm_per_s=800,slots=40)
tr("rail_cart","Rail Cart",3,"rail","2 goods_cart, 4 steel_frame, 4 gearbox",speed_cm_per_s=1800,slots=44,tank_l=16000,note="Per wagon.")
tr("boat","River Barge",4,"boat","10 steel_frame, 40 sealed_canvas, 20 tarred_rope, 40 carved_oak",speed_cm_per_s=1000,slots=120,tank_l=60000)
tr("steam_wagon","Steam Wagon",2,"steam_wagon","8 steel_plate, 4 gear_pair, 2 bronze_bearing, 2 bellows, 40 plank",speed_cm_per_s=900,slots=64,fuels=[{"item":"charcoal","duration_ms":30000},{"item":"coal","duration_ms":45000},{"item":"coke","duration_ms":60000}],note="Driven by one player, and it carries what no horse can. It needs charcoal, coal or coke in its load to move.")
tr("airship","Airship",3,"airship","40 silk_cloth, 20 sealed_canvas, 20 tarred_rope, 6 bellows, 6 gear_pair, 4 bronze_bearing, 10 steel_plate, 60 plank",speed_cm_per_s=800,slots=16,fuels=[{"item":"charcoal","duration_ms":20000},{"item":"coal","duration_ms":30000},{"item":"coke","duration_ms":40000}],note="Flown by one player, over walls, rivers and hills, though never over another team's site. It needs charcoal, coal or coke in its load to stay up.")

STRUCT = {  # kind, stage, health, pieces a day from the Wall Store. Building pieces share a 4 m storey and a 50 cm grid.
 "plank_floor": ("Plank Floor","floor",1,(400,20,400),400,"4 plank, 4 peg",{},""),
 "timber_foundation": ("Timber Foundation","floor",1,(400,100,400),600,"6 plank, 2 timber_beam",{},"A level base. It sinks into rising land."),
 "timber_foundation_stairs": ("Timber Foundation Steps","stairs",1,(400,100,400),300,"3 plank, 2 peg",{},"Walk up onto a foundation."),
 "timber_stairs": ("Timber Stairs","stairs",1,(400,400,400),400,"6 plank, 2 timber_beam",{},"Rises one storey."),
 "timber_ladder": ("Timber Ladder","ladder",1,(100,400,20),200,"1 timber_beam, 2 peg",{},""),
 "timber_post": ("Timber Post","support",1,(40,400,40),400,"1 timber_beam",{},""),
 "timber_wall": ("Boarded Wall","wall",1,(400,400,20),350,"5 plank, 3 peg",{},"Keeps out the weather, not a raider."),
 "timber_door": ("Boarded Door","gate",1,(400,400,60),350,"6 plank, 4 peg, 1 iron_bar",{},"A wall with a door in it."),
 "timber_belt_wall": ("Boarded Wall with Opening","wall",1,(400,400,20),300,"4 plank, 3 peg",{},"A belt passes through it."),
 "plank_belt_floor": ("Plank Floor with Opening","floor",1,(400,20,400),350,"4 plank, 4 peg",{},"A lift passes through it."),
 "shingle_roof": ("Shingle Roof","roof",1,(400,400,400),300,"6 plank, 4 peg, 1 timber_beam",{},"Rises one storey."),
 "shingle_ridge": ("Shingle Ridge","roof",1,(400,200,400),300,"5 plank, 4 peg, 1 timber_beam",{},"The top of a roof."),
 "timber_gable": ("Boarded Gable","wall",1,(400,200,20),300,"2 plank, 2 peg",{},"Closes the end of a ridge."),
 "timber_gable_half": ("Boarded Half Gable","wall",1,(400,400,20),300,"3 plank, 2 peg",{},"Closes the side of a roof."),
 "stone_floor": ("Stone Floor","floor",2,(400,20,400),900,"4 cut_stone, 1 mortar",{},""),
 "stone_foundation": ("Stone Foundation","floor",2,(400,100,400),1500,"6 cut_stone, 2 mortar",{},"A level base. It sinks into rising land."),
 "stone_foundation_stairs": ("Stone Foundation Steps","stairs",2,(400,100,400),900,"4 cut_stone, 1 mortar",{},"Walk up onto a foundation."),
 "stone_stairs": ("Stone Stairs","stairs",2,(400,400,400),900,"8 cut_stone, 2 mortar",{},"Rises one storey."),
 "stone_post": ("Stone Pillar","support",2,(40,400,40),900,"2 cut_stone, 1 mortar",{},""),
 "stone_wall": ("Workshop Wall","wall",2,(400,400,20),700,"8 brick, 2 mortar",{},"For buildings. Defence needs a thicker wall."),
 "stone_door": ("Workshop Door","gate",2,(400,400,60),700,"8 brick, 2 mortar, 2 iron_fitting",{},"A wall with a door in it."),
 "stone_belt_wall": ("Workshop Wall with Opening","wall",2,(400,400,20),600,"7 brick, 2 mortar",{},"A belt passes through it."),
 "stone_belt_floor": ("Stone Floor with Opening","floor",2,(400,20,400),800,"4 cut_stone, 1 mortar",{},"A lift passes through it."),
 "tile_roof": ("Tiled Roof","roof",2,(400,400,400),600,"8 roof_tile, 3 plank, 2 timber_beam",{},"Rises one storey."),
 "tile_ridge": ("Tiled Ridge","roof",2,(400,200,400),600,"6 roof_tile, 2 plank, 1 timber_beam",{},"The top of a roof."),
 "stone_gable": ("Workshop Gable","wall",2,(400,200,20),600,"3 brick, 1 mortar",{},"Closes the end of a ridge."),
 "stone_gable_half": ("Workshop Half Gable","wall",2,(400,400,20),600,"4 brick, 1 mortar",{},"Closes the side of a roof."),
 "palisade": ("Timber Palisade","wall",1,(400,400,60),1200,"6 timber_beam, 4 iron_strap",{'timber_beam': 2},"One 4 m piece."),
 "brick_wall": ("Mortared Wall","wall",2,(400,500,100),1500,"2 brick_panel, 2 iron_strap",{'brick': 6, 'iron_strap': 2},"One 4 m piece."),
 "bound_wall": ("Iron-Bound Wall","wall",3,(400,600,140),2400,"4 brick_panel, 3 steel_plate, 4 cut_stone",{'brick': 12, 'steel_plate': 3},"One 4 m piece."),
 "bastion_wall": ("Bastion Wall","wall",4,(400,800,200),2800,"6 brick_panel, 1 steel_frame, 2 crucible_steel",{'cut_stone': 6, 'crucible_steel': 1},"One 4 m piece."),
 "battlement": ("Battlement","wall",2,(400,180,40),900,"6 cut_stone, 2 mortar",{},"Chest high, with two gaps to shoot through. Makes the top of a tower."),
 "spike_bed": ("Spike Bed","trap",3,(200,10,200),100,"2 plank, 8 nail, 2 iron_strap",{},"Wounds a raider or a stray who steps on it. A plank laid over it makes it harmless."),
 "snare": ("Snare","trap",3,(100,10,100),100,"4 rope, 2 iron_strap",{},"Holds a raider or a stray where they stand. Wire cutters open it."),
 "gravel_path": ("Gravel Path","floor",3,(400,10,400),500,"12 slag, 4 mortar",{},"Steps on it can be heard."),
 "portcullis": ("Portcullis","gate",4,(400,500,60),2400,"4 iron_grate, 2 gearbox, 6 iron_chain",{'iron_bar': 2},""),
 "tripwire": ("Tripwire with Bells","alarm",3,(400,50,20),50,"1 tripwire_set",{},""),
 "alarm_bell": ("Great Alarm Bell","alarm",4,(500,1200,500),4000,"1 alarm_works, 6 steel_frame",{},"Can be heard on the other side of a Raid Gate."),
 "mirror_tower": ("Mirror Watchtower","alarm",4,(500,1800,500),6000,"6 brass_mirror, 8 steel_frame, 4 oil_lantern",{},"Shows which site is under attack."),
 # Decoration: what makes a factory one's own. Nothing depends on it.
 "name_board": ("Name Board","decoration",1,(200,250,20),100,"2 plank, 2 nail",{},""),
 "fingerpost": ("Fingerpost","decoration",1,(100,250,100),100,"1 timber_beam, 2 plank",{},""),
 "bedroll": ("Bedroll","decoration",1,(90,20,200),80,"6 linen_thread, 10 flax_fibre",{},"Whoever is struck down can wake beside it."),
 "lamp_post": ("Lamp Post","decoration",1,(80,270,80),150,"1 iron_bar, 2 plank",{},""),
 "brazier": ("Brazier","decoration",1,(80,130,80),150,"2 iron_strap",{},""),
 "banner": ("Banner","decoration",1,(100,360,40),100,"1 timber_beam, 1 linen_cloth",{},""),
 "pennant_line": ("Pennant Line","decoration",1,(200,260,20),50,"2 rope, 1 linen_cloth",{},""),
 "rail_fence": ("Rail Fence","decoration",1,(200,100,20),150,"2 plank, 2 peg",{},""),
 "iron_railing": ("Iron Railing","decoration",2,(220,120,30),400,"3 iron_bar",{},""),
 "hedge": ("Hedge","decoration",1,(200,80,60),100,"2 plank, 2 peg",{},""),
 "flower_box": ("Flower Box","decoration",1,(150,70,50),100,"3 plank, 2 nail",{},""),
 # Paid with keepsakes, which only surplus goods bring: crates/world/src/keepsakes.rs.
 "hand_cart": ("Old Hand Cart","decoration",1,(200,110,100),100,"4 keepsake, 4 plank",{},""),
 "vine_trellis": ("Vine Trellis","decoration",1,(180,230,40),100,"6 keepsake, 6 plank",{},""),
 "sundial": ("Sundial","decoration",1,(90,130,90),300,"10 keepsake, 6 cut_stone",{},""),
 "weather_vane": ("Weather Vane","decoration",2,(120,310,120),300,"15 keepsake, 4 cut_stone, 2 bronze_bar",{},""),
 "fountain": ("Wheel Fountain","decoration",2,(340,330,340),900,"40 keepsake, 24 cut_stone, 4 gear_pair",{},""),
 "street_clock": ("Street Clock","decoration",3,(120,420,120),600,"60 keepsake, 6 steel_frame, 2 gearbox",{},""),
 "founders_statue": ("Founder's Statue","decoration",4,(260,480,260),1500,"100 keepsake, 1 marble_statue, 24 cut_stone",{},""),
 "great_orrery": ("Great Orrery","decoration",4,(520,560,520),1500,"250 keepsake, 20 crucible_steel, 4 clock_movement",{},""),
 # Copies what stands: crates/world/src/raising.rs.
 "raising_crane": ("Raising Crane","support",1,(300,600,300),500,"12 oak_log, 20 plank, 20 nail",{},"Lifts the largest machines at once, near it."),
 # Learns a round of work and repeats it: crates/world/src/apprentice.rs.
 "apprentice_stand": ("Clockwork Apprentice","support",2,(160,220,160),300,"10 timber_frame, 10 steel_bar, 6 gear_pair, 2 bronze_bearing",{},"Show it a round of work once, wind it up, and it does the same again and again."),
 # Work a vein by hand, or a river: crates/world/src/veins.rs, river.rs.
 "fire_stack": ("Fire Stack","support",1,(200,140,120),100,"6 oak_log, 2 plank",{},"Heats the rock of a vein. Throw water on it while it glows."),
 "flood_gate": ("Flood Gate","support",1,(440,220,160),200,"10 oak_log, 20 plank, 10 nail",{},"Fills by itself beside clay, sand, tin, gold or amber. Open it, and the flood washes the vein out."),
 "log_slide": ("Log Slide","support",1,(220,160,600),200,"10 oak_log, 10 plank",{},"Lets the logs you carry go down the river."),
 "log_boom": ("Log Boom","support",1,(800,80,120),200,"8 oak_log, 8 nail",{},"Catches the logs that come down the river."),
 "mill_dam": ("Mill Dam","support",1,(900,350,300),2000,"6 timber_frame, 20 cut_stone, 40 brick, 4 iron_axle",{},"Holds a river back: the wheels in its pond turn harder, everybody's below get less."),
 "sounding_stake": ("Sounding Stake","support",1,(30,150,30),50,"1 plank, 1 peg",{},"Rings how far off the heart of a vein lies."),
 "bench": ("Bench","decoration",1,(180,100,60),100,"3 plank, 4 peg",{},""),
 "trestle_table": ("Trestle Table","decoration",1,(220,110,100),100,"4 plank, 4 peg",{},""),
 "rain_barrel": ("Rain Barrel","decoration",1,(100,120,80),150,"4 plank, 1 iron_strap",{},""),
 "boardwalk": ("Boardwalk","floor",1,(400,20,200),300,"3 plank, 2 peg",{},""),
}
def battlement(size, low, gap):   # a breast wall over the whole width, and three merlons with a gap between each two
    w, h, d = size; m = (w-2*gap)//3; xs = [-w//2, -w//2+m+gap, w//2-m]
    return [((-w//2, 0, -d//2), (w//2, low, d//2))]+[((x, low, -d//2), (x+m, h, d//2)) for x in xs]
def steps(size, n): w, h, d = size; return [((-w//2, 0, d*k//n-d//2), (w//2, h*(k+1)//n, d*(k+1)//n-d//2)) for k in range(n)]   # up to the north
def shell(size, n, tops): w, h, d = size; return [((-w//2, max(0, t-50), d*k//n-d//2), (w//2, t, d*(k+1)//n-d//2)) for k, t in enumerate(tops)]   # a roof: 50 cm thick, hollow below
def gable(size, n, tops): w, h, d = size; return [((w*k//n-w//2, 0, -d//2), (w*(k+1)//n-w//2, t, d//2)) for k, t in enumerate(tops)]
UP = [25*(k+1) for k in range(16)]; TENT = UP[:8]+UP[7::-1]   # one storey up to the north or east; up and down again
def doorway(size, wide, high): w, h, d = size; return [((-w//2, 0, -d//2), (-wide//2, h, d//2)), ((wide//2, 0, -d//2), (w//2, h, d//2)), ((-wide//2, high, -d//2), (wide//2, h, d//2))]
# Openings for belts and lifts. Too low for a person to get through a wall: 1.6 m against 1.8 m of body.
def window(size, wide, low, high): w, h, d = size; return doorway(size, wide, high) + [((-wide//2, 0, -d//2), (wide//2, low, d//2))]
def pierced(size, wide): w, h, d = size; return [((-w//2, 0, -d//2), (-wide//2, h, d//2)), ((wide//2, 0, -d//2), (w//2, h, d//2)), ((-wide//2, 0, -d//2), (wide//2, h, -wide//2)), ((-wide//2, 0, wide//2), (wide//2, h, d//2))]
BOXES = {"timber_foundation_stairs": steps((400,100,400), 4), "stone_foundation_stairs": steps((400,100,400), 4),
 "timber_stairs": steps((400,400,400), 16), "stone_stairs": steps((400,400,400), 16),
 "timber_door": doorway((400,400,60), 120, 250), "stone_door": doorway((400,400,60), 120, 250), "portcullis": doorway((400,500,60), 200, 300), "battlement": battlement((400,180,40), 110, 50)}
for made_of in ("timber", "stone"):
    BOXES[f"{made_of}_belt_wall"] = window((400,400,20), 120, 60, 220)
for made_of in ("plank", "stone"):
    BOXES[f"{made_of}_belt_floor"] = pierced((400,20,400), 110)
for made_of, wall in (("shingle", "timber"), ("tile", "stone")):
    BOXES |= {f"{made_of}_roof": shell((400,400,400), 16, UP), f"{made_of}_ridge": shell((400,200,400), 16, TENT),
              f"{wall}_gable": gable((400,200,20), 16, TENT), f"{wall}_gable_half": gable((400,400,20), 16, UP)}
# What shuts the opening: 10 cm thick, in the middle.
def leaf(wide, high): return {"from": [-wide//2, 0, -5], "to": [wide//2, high, 5]}
LEAF = {"timber_door": leaf(120, 250), "stone_door": leaf(120, 250), "portcullis": leaf(200, 300)}
structures=[]
for i,(nm,k,st,sz,h,c,u,n) in STRUCT.items():
    e={"id":i,"name":nm,"stage":SID[st-1],"kind":k,"size_cm":list(sz),"build_cost":parts(c),"health":h}
    if i in BOXES: e["boxes_cm"]=[{"from":list(a),"to":list(b)} for a,b in BOXES[i]]
    if i in LEAF: e["leaf_cm"]=LEAF[i]
    if u: e["upkeep"]=[{"item":a,"per_day":b} for a,b in u.items()]
    if n: e["note"]=n
    structures.append(e)
LESSON={c[0]:c[1] for _,c,_ in rows("lessons.txt")}
MAKE_S={}
for r in recipes:
    if not r.get("alternate") and not r["id"].startswith(("fill_","empty_")):
        for p in r["outputs"]: MAKE_S.setdefault(p["item"], r["duration_ms"]/1000/p["amount"])
def capped(cost):
    """No step asks one machine for more than SCALE["step_minutes"] of one good, so that nobody waits on the same part."""
    most = SCALE.get("step_minutes", 0)*60
    return [{"item":p["item"],"amount":min(p["amount"], max(10, int(most/MAKE_S[p["item"]])//10*10))} if most and p["item"] in MAKE_S else p for p in cost]
unlocks=[]; order={}; seen=set(); prev=None
for sec,c,n in rows("charters.txt"):
    name,cost,rs,ms,ts,like=(c+[""]*6)[:6]; built=[x.strip() for x in ms.split(",") if x.strip() in STRUCT]; ms=",".join(x for x in ms.split(",") if x.strip() not in STRUCT); sp=lambda t:[x.strip() for x in t.split(",") if x.strip()]
    st=1 if sec=="start" else int(sec.split()[1]); rl=[]
    for r in sp(rs): rl += ["fill_"+r[8:],"empty_"+r[8:]] if r.startswith("barrels:") else [r]
    u={"id":sid(name),"name":name,"stage":SID[st-1],"how":"start" if sec=="start" else "milestone","gives":{k:v for k,v in (("recipes",rl),("machines",sp(ms)),("transports",sp(ts)),("structures",built)) if v}}
    if sec!="start": order[st]=order.get(st,0)+1; u["order"]=order[st]; u["cost"]=capped(scaled(parts(cost),SCALE["unlocks"][st-1]))
    if like: u["like"]=like
    if name in LESSON: u["note"]=LESSON[name]
    prev=u["id"]; unlocks.append(u)
for u in unlocks:
    if u["id"] == BREWS["unlock"]:
        u["gives"].setdefault("machines", []).extend(BREWS["machines"]); u["gives"].setdefault("recipes", []).extend(BREWS["goods"])
giver = {}
for u in unlocks:
    for k in ("recipes", "machines"):
        for x in u["gives"].get(k, []): giver.setdefault(x, u["id"])
RB = {r["id"]: r for r in recipes}; MB = {m["id"]: m for m in machines+structures}; TB = {t["id"]: t for t in T}
makes = {}
for r in recipes:
    if not r.get("alternate") and not r["id"].startswith(("fill_", "empty_")):
        for p in r["outputs"]: makes.setdefault(p["item"], r)
mines = {rs["item"]: m["id"] for rs in resources for m in reversed(machines) if rs["id"] in m.get("extracts", [])}
EARLY = {"first_camp", "first_tools", "the_first_field", "fire_and_iron", "first_mine", "moving_goods"}
def direct(u):
    """The unlocks whose recipes and machines this one cannot do without."""
    want = [p["item"] for p in u.get("cost", [])]+[w.split()[2] for r in u["gives"].get("recipes", []) if PARTS.get(r) for w in PARTS[r][3].split(", ") if w.startswith("supply")]; own = set(u["gives"].get("recipes", [])); out = set()
    for r in own: want += [p["item"] for p in RB[r]["inputs"]]; out.add(giver[RB[r]["machines"][0]]) if not RB[r].get("by_hand") else None
    for m in u["gives"].get("machines", [])+u["gives"].get("structures", []): want += [p["item"] for p in MB[m]["build_cost"]]
    for t in u["gives"].get("transports", []): want += [p["item"] for p in TB[t]["build_cost"]]
    for i in want:
        r = makes.get(i)
        if r: out.add(giver[r["id"]]) if r["id"] in giver else None
        elif mines.get(i) in giver and u["id"] not in EARLY: out.add(giver[mines[i]])
        if r and not r.get("by_hand"): out.add(giver[r["machines"][0]])
    return {x for x in out if x != u["id"]}
pos = {u["id"]: n for n, u in enumerate(unlocks)}; closure = {}
for u in unlocks:
    if u["how"] == "start": closure[u["id"]] = set(); continue
    d = {x for x in direct(u) if pos[x] < pos[u["id"]]} or {unlocks[0]["id"]}
    if u["id"] in EARLY - {"first_camp"}: d = {unlocks[pos[u["id"]]-1]["id"]}   # the first steps are one path
    if u["id"] == "fire_and_iron": d = {"first_tools"}   # farming is its own way beside industry, never a gate
    closure[u["id"]] = set().union(d, *(closure[x] for x in d))
    u["needs"] = sorted((x for x in d if not any(x in closure[y] for y in d if y != x)), key=pos.get)
FINDS = [("tripwire",3),("goose_pen",3),("alarm_bell",4),("mirror_tower",4),("portcullis",4),("kennel",4),("clockwork_guard",3),("homing_stone",5)]
PLAN = {"tripwire":["iron_wire","hand_bell","tripwire_set"],"alarm_bell":["alarm_works"],"mirror_tower":["brass_mirror"],"portcullis":["iron_grate"],"kennel":["iron_grate"],"clockwork_guard":["guard_body"],"homing_stone":["homing_core"]}
PART_FINDS = ["open_hub", "storm_sails", "reefed_sails", "racing_gears", "hub_bell"]   # expeditions bring these plans long before the milestone does
for i in PART_FINDS: unlocks.append({"id": "plan_"+i, "name": "Plan: "+items[i]["name"], "stage": items[i]["stage"], "how": "found", "gives": {"recipes": [i]}, "note": "A part for a machine slot. Found on expeditions, before the milestone that also gives it. The factory makes it."})
for m, st in FINDS:
    g = {"structures" if m in STRUCT else "machines": [m]}
    if m in PLAN: g["recipes"] = PLAN[m]
    unlocks.append({"id": "plan_"+m, "name": "Plan: "+MB[m]["name"], "stage": SID[st-1], "how": "found", "gives": g, "note": "Found on expeditions, before the milestone that also gives it. The factory still has to make the parts."})
unlocks.append({"id": "plan_clockwork_spider", "name": "Plan: "+items["clockwork_spider"]["name"], "stage": SID[2], "how": "found", "gives": {"recipes": ["clockwork_spider", "iron_wire"]}, "note": "Also learned from a spider that was caught. The factory makes it."})
# The id is from when the hollow heart still built a machine of its own; saves and loot name it.
unlocks.append({"id": "plan_false_heart", "name": "Plan: "+items["hollow_heart"]["name"], "stage": SID[4], "how": "found", "gives": {"recipes": ["hollow_heart"]}, "note": "Found on expeditions, before the milestone that also gives it. The factory makes it."})
for i,name,st in found: unlocks.append({"id":"find_"+i,"name":name,"stage":SID[st-1],"how":"found","gives":{"recipes":["alt_"+i]}})

# Regions: a suggestion, not confirmed. regions.json has the switch and the deal.
REG = json.loads((H / "regions.json").read_text()); regions = []
TRADE = {"on": True, "off": False}[os.environ.get("CONTENT_TRADE", "on" if REG["trade_needed"] else "off")]
basic = {r["item"] for r in resources if r["basic"]}; owner = {i: k for k, v in REG["regions"].items() for i in v["only_here"]}
assert set(owner) == {r["item"] for r in resources} - basic, set(owner) ^ ({r["item"] for r in resources} - basic)
for i, v in REG["regions"].items():
    rr = []
    for r in resources:
        it = r["item"]; rich = [k for k, w in REG["regions"].items() if it in w["rich_in"]]
        if it in basic: share = 20 if not rich else 40 if i in rich else 15
        else: share = (100 if TRADE else 60) if owner[it] == i else 0 if TRADE else 10
        if share: rr.append({"resource": r["id"], "share_pct": share})
    regions.append({"id": i, "name": v["name"], "special": next(r["id"] for r in resources if r["item"] == v["special"]), "resources": rr, "favours": {"machines": v["favours"], "speed_pct": REG["favours_pct"]}, "note": "Suggestion, not confirmed."})
stages=[{"id":r[0],"name":r[1],"order":n,"planned_hours":int(r[2]),"delivery":scaled(parts(r[3]),SCALE["delivery"][n-1])} for n,r in enumerate(STAGES,1)]

# Sale value: raw and machine time put into a product, from its standard recipe.
val={i:1000 if items[i].get("raw") else 200 for i in items if items[i].get("raw") or items[i]["category"] in ("by_product", "find")}
for _ in range(60):
    for r in recipes:
        o=r["outputs"][0]
        if not r.get("alternate") and not r["id"].startswith("empty_") and o["item"] not in val and all(p["item"] in val for p in r["inputs"]):
            tot=sum(val[p["item"]]*p["amount"]//(10 if items[p["item"]]["form"]=="liquid" else 1) for p in r["inputs"])
            val[o["item"]]=(tot*115//100+r["duration_ms"]//10)*(10 if items[o["item"]]["form"]=="liquid" else 1)//o["amount"]
for i,e in items.items():
    assert i in val, f"no value for {i}"
    if e["form"]=="solid": e["value"]=max(1,val[i]//1000)
    elif e["category"]=="by_product": pass
balance=[]; rarities=[]
balance+=[{"id":"wall_store_full_hours","value":24,"unit":"hours","min":12,"max":72},
 {"id":"market_special_price_pct","value":400,"unit":"percent_of_value","min":200,"max":1000,"note":"The market always sells every special raw material, so no team gets stuck. Liquids are sold in barrels."},
 *({"id":f"market_special_per_day_stage_{n}","value":v,"unit":"items_per_team","min":v//4,"max":v*5,"note":"For each special raw material while the team is in this stage. Liquids are sold in barrels, and a barrel counts as one."} for n,v in ((3,3000),(4,6000),(5,20000))),
 {"id":"expedition_special_crate","value":200,"unit":"items","min":50,"max":1000,"note":"One crate of a special raw material found on an expedition."},
 {"id":"water_wheels_per_river_site","value":8,"unit":"wheels","min":2,"max":30,"note":"Keeps horse mills, windmills and engines useful."}]
TEAMS=json.loads((H/"team_sizes.json").read_text())
balance+=[{"id":f"team_delivery_pct_{s['players']}","value":s["delivery_pct"],"unit":"percent","min":10,"max":100,"note":"What a team of this size delivers of the full amount for a stage."} for s in TEAMS["sizes"]]
balance+=[b for s in TEAMS["sizes"] for b in (
 {"id":f"village_goods_start_{s['players']}","value":s["village_goods_start"],"unit":"goods","min":0,"max":20,"note":"So many goods the villages make for a team of this size from the start, so that few players need not plan every line."},
 {"id":f"village_goods_pct_{s['players']}","value":s["village_goods_pct"],"unit":"percent","min":0,"max":300,"note":"And so many more with every 100 milestones and great deliveries."})]
balance+=[{"id":f"village_machines_stage_{n}","value":v,"unit":"machines","min":1,"max":100,"note":"As much of each of these goods as so many plain machines make, while the team is in this stage."} for n,v in enumerate(TEAMS["village_machines_per_stage"],1)]
balance+=[{"id":"village_stacks","value":TEAMS["village_stacks"],"unit":"stacks","min":1,"max":20,"note":"The villages fill a chest up to so many stacks of their goods."},
 {"id":"village_rest_minutes","value":TEAMS["village_rest_minutes"],"unit":"minutes","min":0,"max":240,"note":"So long a village that already brought something needs before it makes something else."}]
balance+=[{"id":"alternate_choices_per_find","value":3,"unit":"recipes","min":2,"max":4,"note":"A find shows this many recipes, the player keeps one."}]
balance+=[{"id":"blueprint_search_seconds","value":30,"unit":"seconds","min":5,"max":600,"note":"So long one stays by an old machine to work out its plan. Each more member of the team there counts as much."},
          {"id":"blueprint_reach_m","value":8,"unit":"metres","min":2,"max":30,"note":"So near the old machine one has to be."},
          {"id":"blueprint_most_helpers","value":4,"unit":"players","min":1,"max":8,"note":"More than this don't search faster."}]
balance+=[{"id":"sites_per_team","value":5,"unit":"sites","min":1,"max":20,"note":"The one where the team begins counts."},
 {"id":"bedrolls_per_team","value":4,"unit":"bedrolls","min":0,"max":16,"note":"One for each of a full team."},
 {"id":"traps_per_site","value":4,"unit":"traps","min":1,"max":12,"note":"Spike beds and snares together."},
 {"id":"spike_wound_pct","value":20,"unit":"percent_of_life","min":5,"max":40,"note":"It never takes the last of anybody's life."},
 {"id":"fall_safe_mm_per_s","value":11000,"unit":"mm_per_second","min":7000,"max":50000,"note":"A fall of about 4 metres hurts nobody."},
 {"id":"fall_wound_pct","value":6,"unit":"percent_of_life","min":0,"max":100,"note":"For each metre per second above that: 10 metres take a good third, 26 metres all."},
 {"id":"creep_notice_pct","value":55,"unit":"percent","min":10,"max":100,"note":"From so much of the usual distance guards notice somebody who crouches. They hear nothing of them."},
 {"id":"snare_hold_seconds","value":5,"unit":"seconds","min":2,"max":15},
 {"id":"site_lapse_hours","value":24,"unit":"hours","min":1,"max":720,"note":"So long the empty start site of a team stays its own when no machine works there."}]

# when each task of a lesson counts as done
FIELDS={"hold":("item","amount"),"make":("item","amount"),"by_hand":("item","amount"),"build":("machine","amount"),"join":("from","to"),"run":("machine","recipe","runs"),"feed":("machine","item"),"drive":("like","amount"),"driven":("machine","like")}
for l in (H/"first_hour.txt").read_text().splitlines():
    if not l or l.startswith("#"): continue
    u,n,cs=l.split(" | "); tasks=next(x for x in unlocks if x["id"]==u).setdefault("tasks",[])
    if int(n)!=len(tasks)+1: sys.exit(f"first_hour.txt: task {n} of {u} is out of order")
    tasks.append([{"kind":c[0],**{k:v.split("/") if k=="to" else int(v) if v.isdigit() else v for k,v in zip(FIELDS[c[0]],c[1:],strict=True)}} for c in (w.split() for w in cs.split(", "))])

# the stopped guild clocks: the goods of the grade, and one local product for a share of their value
GC=json.loads((H/"guild_clocks.json").read_text()); clocks=[]
worth=lambda goods: sum(n*items[i]["value"] for n,i in goods)
def nice(n):   # two digits, so that amounts read well
    d=10**max(0,len(str(round(n)))-2); return max(1,round(n/d)*d)
for l in (H/"guild_clocks.txt").read_text().splitlines():
    if not l or l.startswith("#"): continue
    i,name,region,grade,at,local=l.split(" | "); g=GC["grades"][int(grade)-1]
    goods=[(int(w.split()[0]),w.split()[1]) for w in g["goods"].split(", ")]
    goods.append((nice(worth(goods)*GC["local_goods_pct"]/100/items[local]["value"]),local))
    clocks.append({"id":i,"name":name,"region":region,"stage":SID[g["stage"]-1],"at_m":[int(v) for v in at.split()],"reach_m":g["reach_m"],"strength_pct":g["strength_pct"],"goods":[{"item":k,"amount":n} for n,k in goods]})
balance+=[{"id":"clock_new_bonus_pct","value":GC["new_bonus_pct"],"unit":"percent_of_goods","min":0,"max":100,"note":"What a team pays again to give a mended guild clock another bonus."}]

strangers={f.stem for f in (OUT/"balance").glob("*.json")}-{"animals","content","expeditions","factory","fights","orders","players","raids"}
if strangers: raise SystemExit(f"data/balance has {sorted(strangers)}, but no source: this script would delete it. Put it into source/ and name it below.")
# trades, and the meals and drinks that the factory makes
TF=json.loads((H/"trades.json").read_text())
balance.append({"id":"fare_minutes","value":TF["fare_minutes"],"unit":"count","min":1,"max":600,"note":"Minutes for which one meal or drink lasts."})
# what players learn by doing
SK=json.loads((H/"skills.json").read_text()); balance+=SK["balance"]
for s in SK["skills"]: s["stage"]=SID[s["stage"]-1]
# what gear is put together from: a file for each area, in short forms that are spelled out here
GEAR={k:[] for k in ("traits","patterns","components","reactions","habits","tool_parts")}; gear_files={k:{} for k in GEAR}
def strengths(t): return {w.split()[0]:int(w.split()[1]) for w in filter(None,(x.strip() for x in t.split(",")))} if isinstance(t,str) else t
def gear_act(t):
    if not isinstance(t,str): return t
    w=t.split(); more=dict(zip(w[3::2],map(int,w[4::2])))
    if set(more)-{"for","rest"} or len(w)%2==0: raise SystemExit(f"an act reads 'hit burn 20 for 3 rest 8', not {t!r}")
    return {"when":w[0],"does":w[1],"amount":int(w[2]),**({"seconds":more["for"]} if "for" in more else {}),**({"rest_s":more["rest"]} if "rest" in more else {})}
def gear_while(t):
    if not isinstance(t,str): return t
    when,stats=t.split(":"); return {"while":when.strip(),"stats":strengths(stats)}
def gear_gives(e):
    for k in ("traits","stats","needs","eats"):
        if k in e: e[k]=strengths(e[k])
    if "acts" in e: e["acts"]=[gear_act(a) for a in e["acts"]]
    if "whiles" in e: e["whiles"]=[gear_while(a) for a in e["whiles"]]
    return e
for f in sorted((H/"gear").glob("*.json")):
    one=json.loads(f.read_text()); balance+=one.get("balance",[])
    if strange:=set(one)-set(GEAR)-{"note","balance"}: raise SystemExit(f"gear/{f.name}: {sorted(strange)}?")
    for k in GEAR:
        for e in one.get(k,[]):
            if k=="patterns": e["sockets"]=[{"id":x} if isinstance(x,str) else x for x in e["sockets"]]
            if k=="components":
                e["stage"]=SID[e["stage"]-1]; e.setdefault("name",e["id"].replace("_"," ").title())
                if "cost" in e: e["cost"]=parts(e["cost"])
                if not e.get("cost"): e.pop("cost",None)
            if k in ("components","reactions"): gear_gives(e)
            if k=="tool_parts":
                e["stage"]=SID[e["stage"]-1]
                if "tool" in e: e["tools"]=[e.pop("tool")]
            if k=="habits": e["levels"]=[gear_gives(l) for l in e["levels"]]
        if one.get(k): gear_files[k][f.stem]=one[k]
# what heals wounds
TR=json.loads((H/"treatments.json").read_text())["treatments"]
if sorted(t["id"] for t in TR)!=sorted(TREAT): raise SystemExit("treatments.json and TREAT differ")
# what each guild gives, what its master works give and are made of, and what changing to it costs
TOUCH={"speed":"speed_pct","power":"power_pct","force":"force_pct","fuel":"fuel_pct","waste":"waste_pct","room":"room_pct","noise":"noise_pct","pull":"pull_pct","free":"free_every","extra":"extra_every"}
def gives(text):
    """The words of guild_works.txt as fields of format 1."""
    e,touches={},[]
    for group in text.split(";"):
        t={}; touches.append(t)
        for one in (x.strip() for x in group.split(",")):
            while True:
                first,_,rest=one.partition(" ")
                if first[0]=="@": t["machines"]=first[1:].split("+")
                elif first=="each": t["each"],_,rest=rest.partition(" ")
                elif first=="bare": t["each"]="bare"
                else: break
                one=rest
            if first=="can": e["ability"]=rest
            elif first=="make": e["by_hand"]=rest.split()
            elif first.startswith("me."): e[first[3:]+"_pct"]=int(rest)
            elif first in ("carry","gap"): e[{"carry":"carry_pct","gap":"belt_gap_pct"}[first]]=int(rest)
            elif first in TOUCH: t[TOUCH[first]]=int(rest)
            else: raise SystemExit(f"guild_works.txt: {first!r} in {text!r} is unknown")
    if any(touches): e["touches"]=[t for t in touches if t]
    return e
WORKS={}
for line in (H/"guild_works.txt").read_text().splitlines():
    if line.startswith("["): own=WORKS.setdefault(line.strip("[]").split()[0],[]); continue
    if not line.strip() or line[0]=="#": continue
    i,name,like,cost,what=(x.strip() for x in line.split("|"))
    if like not in items: raise SystemExit(f"guild_works.txt: {i} looks like {like!r}, which is no item")
    own.append({"id":i,"name":name,"like":like,"price":parts(cost),**gives(what)})
guilds=[]
GU=json.loads((H/"guilds.json").read_text()); balance+=GU["balance"]
for g in GU["guilds"]:
    g["change_cost"]=parts(g["change_cost"])
    guilds.append({**{k:v for k,v in g.items() if k!="gives"},**gives(g["gives"]),"works":WORKS[g["id"]]})
# the lines in which machines are refined
refining=[{k:parts(v) if k.startswith("stage_") else v for k,v in e.items()} for e in json.loads((H/"refining.json").read_text())["refining"]]

# What a step is about, and what goods weigh (subjects.txt).
TABLE, part = {"subjects": [], "weights": [], "goods": []}, None
for line in (H/"subjects.txt").read_text().splitlines():
    if line.startswith("["): part = TABLE[line.strip("[]")]
    elif line.strip() and line[0] != "#": part.append(line.split())
SUBJECT = {u: line[0].rstrip(":") for line in TABLE["subjects"] for u in line[1:]}
for i in set(SUBJECT) - {u["id"] for u in unlocks}: raise SystemExit(f"subjects.txt: {i!r} is no step")
KINDS = ("recipes", "machines", "structures", "transports")
by_thing = {x: SUBJECT[u["id"]] for u in unlocks if u["id"] in SUBJECT for k in KINDS for x in u["gives"].get(k, [])}
made = {r["id"]: r["outputs"][0]["item"] for r in recipes}
for u in unlocks:
    gives = [x for k in KINDS for x in u["gives"].get(k, [])]
    u["subject"] = SUBJECT.get(u["id"]) or next((by_thing.get(x) or by_thing.get(made.get(x)) for x in gives if by_thing.get(x) or by_thing.get(made.get(x))), None)
    if not u["subject"]: raise SystemExit(f"subjects.txt: no subject for the step {u['id']!r}")
WEIGHT, OWN = dict(TABLE["weights"]), dict(TABLE["goods"])
for i in set(OWN) - set(items): raise SystemExit(f"subjects.txt: {i!r} is no goods")
for i, e in items.items():
    if e["form"] == "solid": e["weight_g"] = int(OWN.get(i) or WEIGHT[e["category"]])
if OUT.exists(): shutil.rmtree(OUT)
def put(kind,name,lst):
    p=OUT/kind/(name+".json"); p.parent.mkdir(parents=True,exist_ok=True)
    p.write_text("[\n"+",\n".join("  "+json.dumps(e,ensure_ascii=False) for e in lst)+"\n]\n")
OUT.mkdir(parents=True); (OUT/"format.json").write_text('{"format": 1}\n')
for kind,l in (("items",list(items.values())),("recipes",recipes),("machines",machines),("transports",T),("structures",structures),("unlocks",unlocks)):
    for n,s in enumerate(SID,1):
        sub=[e for e in l if e["stage"]==s]
        if not sub: continue
        if kind=="recipes": 
            put(kind,f"stage_{n}",[e for e in sub if not e.get("alternate")]); put(kind,f"stage_{n}_alternates",[e for e in sub if e.get("alternate")])
        else: put(kind,f"stage_{n}",sub)
# The colours of weapons. What they do to a fight is small on purpose: one colour higher wins 56 to 59%, royal against worn 69%.
for n,(i,nm,col,dealt,taken) in enumerate((("worn","Worn","#8a8a86",100,100),("forged","Forged","#4f9a4a",104,97),("fine","Fine","#3a7bd5",108,94),("masterwork","Masterwork","#8b4fc4",112,91),("royal","Royal","#e0a526",116,88)),1):
    rarities.append({"id":i,"name":nm,"order":n,"color":col})
    balance+=[{"id":f"weapon_dealt_pct_{i}","value":dealt,"unit":"percent","min":100,"max":150,"note":"Damage that a weapon of this colour deals."},
              {"id":f"weapon_taken_pct_{i}","value":taken,"unit":"percent","min":60,"max":100,"note":"Damage that its owner takes."}]
for one in ("animals","expeditions","factory","fights","orders","players","raids"): put("balance",one,json.loads((H/f"{one}.json").read_text()))
WF=json.loads((H/"world_finds.json").read_text()); finds=WF["finds"]; calls=WF["calls"]; balance+=WF["balance"]
for k,l in (("resources",resources),("regions",regions),("stages",stages),("clocks",clocks),("finds",finds),("calls",calls),("rarities",rarities),("guilds",guilds),("refining",refining),("trades",TF["trades"]),("fare",TF["fare"]),("skills",SK["skills"]),("treatments",TR),("balance",balance)): put(k,"all" if k!="balance" else "content",l)
for k,files in gear_files.items():
    for name,l in files.items(): put(k,name,l)
print({k:len(v) for k,v in dict(items=items,recipes=recipes,machines=machines,transports=T,unlocks=unlocks).items()})

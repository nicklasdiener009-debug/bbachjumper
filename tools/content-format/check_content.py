#!/usr/bin/env python3
"""Checks a content folder against data format 1. Standard library only.

    python3 check_content.py <content folder>

Exit code 0 = correct, 1 = problems (all are listed). This file answers "is the
data well-formed?": fields, types, units, references, ports. Whether every
product can be made and how many hours it takes is the job of the progress
check in the test tools.
"""
import json
import re
import sys
from pathlib import Path

FORMAT = 1
TICK_MS = 50          # one simulation tick
TICKS_PER_MIN = 1200
MOST_BOXES = 32       # solid boxes of one structure
KINDS = ("items", "recipes", "machines", "transports", "structures", "resources",
         "regions", "stages", "unlocks", "clocks", "rarities", "balance", "parts", "finds", "trades", "fare", "skills", "treatments", "guilds", "refining", "halls", "calls",
         "traits", "patterns", "components", "reactions", "habits", "tool_parts")
ID = re.compile(r"[a-z][a-z0-9]*(_[a-z0-9]+)*\Z")
FORMS = ("solid", "liquid", "gas")
TOOLS = ("axe", "pick", "rod", "spade", "sickle")
FACINGS = ("north", "east", "south", "west", "up", "down")


class Bad(Exception):
    pass


def integer(low=0, high=2**53 - 1):
    def check(v):
        if type(v) is not int or not low <= v <= high:
            raise Bad(f"must be a whole number from {low} to {high}, got {v!r}")
    return check


def text(v):
    if not isinstance(v, str) or not v.strip():
        raise Bad(f"must be non-empty text, got {v!r}")


def boolean(v):
    if not isinstance(v, bool):
        raise Bad(f"must be true or false, got {v!r}")


def duration(v):
    integer(TICK_MS)(v)
    if v % TICK_MS:
        raise Bad(f"must be a multiple of {TICK_MS} ms, got {v}")


def one_of(*options):
    def check(v):
        if v not in options:
            raise Bad(f"must be one of {', '.join(map(str, options))}, got {v!r}")
    return check


def color(v):
    if not isinstance(v, str) or not re.fullmatch(r"#[0-9a-f]{6}", v):
        raise Bad(f"must be a colour such as #3a7bd5, got {v!r}")


def identifier(v):
    if not isinstance(v, str) or not ID.match(v) or len(v) > 48:
        raise Bad(f"must be a snake_case id of at most 48 characters, got {v!r}")


def colour(v):
    if not isinstance(v, str) or not re.fullmatch("#[0-9a-f]{6}", v):
        raise Bad(f"must be a colour like #1e90ff, got {v!r}")


def felled(v):
    if not isinstance(v, dict) or not v:
        raise Bad("must name sorts of trees or rocks, each with how many pieces it gives")
    for sort, pieces in v.items():
        identifier(sort)
        integer(1, 1000)(pieces)


def list_of(check, low=0, unique=None):
    def run(v):
        if not isinstance(v, list) or len(v) < low:
            raise Bad(f"must be a list with at least {low} entries")
        for i, entry in enumerate(v):
            try:
                check(entry)
            except Bad as e:
                raise Bad(f"[{i}] {e}") from None
        if unique:
            keys = [unique(e) for e in v]
            for k in keys:
                if keys.count(k) > 1:
                    raise Bad(f"names {k!r} more than once")
    return run


def record(required, optional=None):
    optional = optional or {}

    def run(v):
        if not isinstance(v, dict):
            raise Bad("must be an object")
        for key in required:
            if key not in v:
                raise Bad(f"{key}: is missing")
        for key, value in v.items():
            check = required.get(key) or optional.get(key)
            if check is None:
                raise Bad(f"{key}: is not a field of format {FORMAT}")
            try:
                check(value)
            except Bad as e:
                raise Bad(f"{key}: {e}") from None
    return run


def vector(low, high):
    def run(v):
        list_of(integer(low, high))(v)
        if len(v) != 3:
            raise Bad("must hold exactly 3 whole numbers: x, y, z")
    return run


def triple(high):
    """How much light, air and calm: something of one at least."""
    def run(v):
        list_of(integer(0, high))(v)
        if len(v) != 3 or not any(v):
            raise Bad("must hold exactly 3 whole numbers, and not only 0: light, air, calm")
    return run


def condition(v):
    """One thing that has to be true before a task of a lesson counts as done."""
    kinds = {"hold": ("item", "amount"), "make": ("item", "amount"), "by_hand": ("item", "amount"),
             "build": ("machine", "amount"), "join": ("from", "to"), "run": ("machine", "recipe", "runs"),
             "feed": ("machine", "item")}
    one_of(*kinds)(v.get("kind") if isinstance(v, dict) else v)
    numbers = {"amount": integer(1, 1_000_000), "runs": integer(1, 1_000_000), "to": list_of(identifier, 1, unique=str)}
    record({"kind": text, **{f: numbers.get(f, identifier) for f in kinds[v["kind"]]}})(v)


def curve(v):
    list_of(list_of(integer(1, 10000), 2), 2)(v)
    if any(len(p) != 2 for p in v):
        raise Bad("each point is [speed percent, power percent]")
    speeds = [p[0] for p in v]
    if speeds != sorted(set(speeds)):
        raise Bad("speeds must rise from point to point")
    if [100, 100] not in v:
        raise Bad("must contain the point [100, 100]")


stack = record({"item": identifier, "amount": integer(1, 1_000_000)})
stacks = list_of(stack, 1, unique=lambda s: s["item"])
products = list_of(record({"item": identifier, "amount": integer(1, 1_000_000)},
                          {"by_product": boolean}), 1, unique=lambda s: s["item"])
port = record({"id": identifier, "kind": one_of("belt", "pipe", "shaft"),
               "flow": one_of("in", "out"),
               "pos_cm": vector(-10000, 10000), "facing": one_of(*FACINGS)})
ports = list_of(port, unique=lambda p: p["id"])
solid_box = record({"from": vector(-5000, 10000), "to": vector(-5000, 10000)})
leftovers = list_of(record({"item": identifier, "amount": integer(1), "per_fuel": integer(1)}), 1,
                    unique=lambda x: x["item"])
COMMON_OPT = {"note": text}
# What a trade, a meal or a drink changes, in percent of the same thing without.
# what a skill can let a player do, `Ability` in crates/content
ABILITIES = ("answer", "cry", "hurl", "last_chance", "up_again", "armful", "share_fare", "tracks", "soft_step",
             "long_arm", "raise_wall", "all_pins", "quick_study", "sense_raiders", "more_traps", "mend_round",
             "hold_walls", "steady_treating", "sense_chests", "long_whistle", "scan", "homing", "thorough",
             "read_traits", "second_process", "keep_flaw", "recast", "overwind", "quick_wind",
             "twin_heads", "fourth_measure", "long_fuse", "sure_brew", "catch_plate",
             "dowse", "deep_ear", "assay", "bearing", "extra_point", "wide_drive",
             "second_wind", "red_thread", "last_word", "blood_price", "sense_strays", "slow_mending", "sally", "overseer",
             "feed_round", "any_craft", "no_scar", "broth", "farm_hand", "old_maps", "rally", "reset_traps", "salvage",
             "beast_friend", "forage")
KNACK = {f"{n}_pct": integer(50, 300) for n in ("walk", "breath", "knock", "heal", "tend", "hand", "ride", "wall", "gather", "fare", "game",
                                                  "drive", "stay", "brew", "trap", "keep", "refine", "reach", "sharp", "find", "lift")}
LESS = ("knock_pct", "refine_pct")   # of these less is better
BRANCHES = ("fighting", "farming", "building", "defending", "exploring", "tinkering")
GRADES = 3   # how often a skill gets better while it is worn
KNACK["bag_pct"] = integer(100, 250)
# What a craft or a refined line makes of a machine, in percent of the same machine without, and how often.
TOUCH = {**{f"{n}_pct": integer(40, 200) for n in ("speed", "power", "force", "fuel", "waste", "room", "noise", "pull")},
         "free_every": integer(2, 250), "extra_every": integer(2, 250)}
GIFT = {**KNACK, "touches": list_of(record({}, {**TOUCH, "each": one_of("once", "tier", "part", "point", "bare"),
                                                "machines": list_of(identifier, 1, unique=str)}), 1),
        "ability": one_of(*ABILITIES), "by_hand": list_of(identifier), "carry_pct": integer(100, 200), "belt_gap_pct": integer(50, 100)}
GUILDS = ("smiths", "weavers", "millwrights", "carters", "alchemists", "prospectors", "masons", "clockmakers", "growers", "wardens")


# The words that gear is described in: the lists of the program itself, so that they stand in one place only.
_WORDS = (Path(__file__).resolve().parents[2] / "crates/content/src/works.rs").read_text("utf-8").split("words! {")[1].split("\n}\n")[0]
STATS, WHENS, DOES, WHILES, HABITS = (
    tuple(re.findall(r'^        [A-Z]\w* "(\w+)"', _WORDS.split(f" {name} {{")[1].split("\n    }")[0], re.M))
    for name in ("STATS", "WHENS", "DOES", "WHILES", "HABITS"))
OF_THE_PIECE = ("cut", "blunt", "stab", "weight", "wear", "charge", "wind", "keep", "learn", "radius", "lasting", "fuse", "power")


def table(names, low, high):
    """Names with whole numbers, none of them 0."""
    def run(v):
        if not isinstance(v, dict):
            raise Bad("must be an object")
        for k, n in v.items():
            if names is None:
                identifier(k)
            elif k not in names:
                raise Bad(f"{k}: must be one of {', '.join(names)}")
            integer(low, high)(n)
            if n == 0:
                raise Bad(f"{k}: must not be 0")
    return run


def pairs(v):
    """Names, each with another name."""
    if not isinstance(v, dict) or not v:
        raise Bad("must be an object with something in it")
    for k, other in v.items():
        identifier(k)
        identifier(other)


def tunes(v):
    """Balance numbers, each with how many percent it is changed at once and with every grade."""
    if not isinstance(v, dict):
        raise Bad("must be an object")
    for k, pair in v.items():
        identifier(k)
        list_of(integer(-90, 300), 2)(pair)
        if len(pair) != 2 or not -30 <= pair[1] <= 100 or pair == [0, 0]:
            raise Bad(f"{k}: must be [percent at once, percent for every grade], not both 0")


def tasks(v):
    list_of(list_of(condition, 1), 1)(v)
    if len(v) > 32:
        raise Bad("holds more than 32 tasks")


def place(v):
    list_of(integer(-100_000, 100_000))(v)
    if len(v) != 2:
        raise Bad("must hold exactly 2 whole numbers: x, z")


# What a component, a reaction or a habit gives and takes.
GIVES = {
    "traits": table(None, 1, 9), "stats": table(STATS, -60, 60),
    "acts": list_of(record({"when": one_of(*WHENS), "does": one_of(*DOES), "amount": integer(1, 1000)},
                           {"seconds": integer(0, 600), "rest_s": integer(0, 3600)})),
    "whiles": list_of(record({"while": one_of(*WHILES), "stats": table(STATS, -60, 60)})),
}

# What a head does that no other does: the fields of each trick.
TRICKS = {
    "makes": {"into": identifier}, "crown": {"pct": integer(1, 200)}, "notch": {"pct": integer(10, 99)},
    "deeper": {"levels": integer(1, 3), "pace_pct": integer(10, 400)}, "twice": {"upto": integer(1, 9)},
    "finds": {"every": integer(2, 1000), "what": pairs},
    "swing": {"to_pct": integer(101, 400), "pieces": integer(1, 100)}, "needle": {"reach_pct": integer(10, 400)},
    "fine": {"ring_pct": integer(10, 100), "time_pct": integer(10, 400)},
}


def trick(v):
    if not isinstance(v, dict) or v.get("does") not in TRICKS:
        raise Bad(f"does must be one of {', '.join(TRICKS)}")
    record({"does": text, **TRICKS[v["does"]]})(v)


FIELDS = {
    "items": record(
        {"id": identifier, "name": text, "form": one_of(*FORMS),
         "stage": identifier, "category": identifier},
        {**COMMON_OPT, "description": text, "stack": integer(1, 10000),
         "tags": list_of(identifier, unique=str), "raw": boolean, "falls_after": felled,
         "rarity": identifier, "disposable": boolean, "value": integer(1),
         "tool": record({"kind": one_of(*TOOLS), "level": integer(1, 9), "pace_pct": integer(10, 1000)}),
         "by_tool": record({"kind": one_of(*TOOLS), "level": integer(1, 9), "without": identifier}),
         "color": colour}),
    "recipes": record(
        {"id": identifier, "name": text, "stage": identifier,
         "machines": list_of(identifier, 1, unique=str),
         "inputs": stacks, "outputs": products, "duration_ms": duration},
        {**COMMON_OPT, "by_hand": boolean, "hand_at": identifier, "region": identifier, "from_m": integer(1, 2000), "alternate": boolean,
         "power_w": integer()}),
    "machines": record(
        {"id": identifier, "name": text, "stage": identifier,
         "kind": one_of("extractor", "crafter", "generator", "storage",
                        "power_storage", "special"),
         "size_cm": vector(1, 10000), "ports": ports, "build_cost": stacks},
        {**COMMON_OPT, "description": text, "power_w": integer(0),
         "speed_curve": curve,
         "extracts": list_of(identifier, 1, unique=str),
         "extract_per_min": integer(1, TICKS_PER_MIN),
         "floods": record({"item": identifier, "litres_per_item": integer(1, 1000),
                           "deep_cm": integer(0, 10000)}),
         "warms": record({"seconds": integer(1, 3600), "cold_pct": integer(10, 400), "hot_pct": integer(10, 400)}),
         "neighbours": record({"kinds": list_of(identifier, 1, unique=str), "speed_pct": integer(1, 90),
                               "most": integer(1, 4), "reach_cm": integer(0, 2000)}),
         "high": record({"from_m": integer(1, 2000), "speed_pct": integer(1, 50)}),
         "generates_w": integer(1), "source": one_of("fuel", "water", "wind", "animal"),
         "fuels": list_of(record({"item": identifier, "duration_ms": duration},
                                 {"leaves": leftovers}), 1, unique=lambda f: f["item"]),
         "needs": list_of(record({"item": identifier, "per_min": integer(1)}), 1,
                          unique=lambda n: n["item"]),
         "min_w": integer(), "max_w": integer(1),
         "stores_kj": integer(1), "max_in_w": integer(0), "max_out_w": integer(1),
         "tiers": list_of(record({"name": text, "stage": identifier,
                                  "speed_pct": integer(1, 10000), "power_pct": integer(1, 10000),
                                  "build_cost": stacks}, {"key_part": identifier}), 1),
         "slots": integer(1, 1000), "tank_l": integer(1), "pattern": integer(2, 3), "farm": boolean,
         "upkeep_range_cm": integer(1), "gives_for_worth": identifier, "serves": boolean, "loudness": integer(1),
         "hall": triple(3)}),
    "structures": record(
        {"id": identifier, "name": text, "stage": identifier,
         "kind": one_of("floor", "wall", "ladder", "gate", "roof", "stairs", "support", "alarm", "trap", "decoration"),
         "size_cm": vector(1, 10000), "build_cost": stacks},
        {**COMMON_OPT, "description": text, "health": integer(1),
         "boxes_cm": list_of(solid_box, 1), "leaf_cm": solid_box,
         "upkeep": list_of(record({"item": identifier, "per_day": integer(1)}), 1,
                           unique=lambda u: u["item"]), "hall": triple(100)}),
    "transports": record(
        {"id": identifier, "name": text, "stage": identifier,
         "kind": one_of("belt", "lift", "splitter", "merger", "sorter", "pipe",
                        "pump", "shaft", "gearbox", "clutch", "cart", "rail", "boat", "mount", "hand_cart", "skiff",
                        "pipe_cross", "post", "hound", "steam_wagon", "airship",
                        "lever", "sensor", "gate"),
         "build_cost": stacks},
        {**COMMON_OPT, "description": text,
         "cost_per_cm": integer(1), "per_min": integer(1),
         "litres_per_min": integer(1), "max_power_w": integer(1),
         "max_length_cm": integer(1), "max_slope_pct": integer(0, 1000),
         "power_w": integer(1), "ports": ports, "slots": integer(1, 1000),
         "tank_l": integer(1), "speed_cm_per_s": integer(1),
         "fuels": list_of(record({"item": identifier, "duration_ms": duration}), 1, unique=lambda f: f["item"]),
         "lift_cm": integer(1), "rules_per_exit": integer(1, 100), "priority": boolean}),
    "resources": record(
        {"id": identifier, "name": text, "item": identifier, "basic": boolean,
         "purity_pct": list_of(integer(1, 1000), 1)},
        {**COMMON_OPT, "falls_after": felled, "seen_m": integer(1, 1000), "lode": integer(0, 100)}),
    "regions": record(
        {"id": identifier, "name": text,
         "resources": list_of(record({"resource": identifier,
                                      "share_pct": integer(1, 100)}), 1,
                              unique=lambda r: r["resource"]),
         "special": identifier},
        {**COMMON_OPT, "favours": record({"machines": list_of(identifier, 1, unique=str), "speed_pct": integer(1, 50)})}),
    "stages": record(
        {"id": identifier, "name": text, "order": integer(1, 100),
         "planned_hours": integer(1, 1000), "delivery": stacks},
        {**COMMON_OPT, "description": text}),
    "unlocks": record(
        {"id": identifier, "name": text, "stage": identifier,
         "how": one_of("start", "milestone", "research", "found"),
         "gives": record({}, {"recipes": list_of(identifier, 1, unique=str),
                              "machines": list_of(identifier, 1, unique=str),
                              "transports": list_of(identifier, 1, unique=str),
                              "structures": list_of(identifier, 1, unique=str)})},
        {**COMMON_OPT, "description": text, "cost": stacks, "order": integer(1, 1000),
         "needs": list_of(identifier, 1, unique=str), "like": identifier,
         "tasks": tasks}),
    "clocks": record(
        {"id": identifier, "name": text, "region": identifier, "stage": identifier,
         "at_m": place, "reach_m": integer(1, 10000), "strength_pct": integer(1, 1000), "goods": stacks},
        COMMON_OPT),
    "rarities": record(
        {"id": identifier, "name": text, "order": integer(1, 20), "color": color}, COMMON_OPT),
    "parts": record(
        {"id": identifier, "slot": one_of("tool", "drive", "mount", "boost", "works"),
         "fits": list_of(record({"machine": identifier, "from_tier": integer(0, 10)}), 1)},
        {"speed_pct": integer(1, 1000), "power_pct": integer(1, 1000), "free_run_every": integer(2, 250),
         "max_setting_pct": integer(1, 1000), "by_product_pct": integer(0, 200),
         "buffer_pct": one_of(*range(100, 1001, 100)), "key_part_pull_pct": integer(10, 1000), "bell": boolean,
         "output_pct": integer(10, 1000), "fuel_time_pct": integer(10, 1000),
         "supply": record({"item": identifier, "per_min": integer(1, 60)})}),
    "finds": record(
        {"id": identifier, "name": text, "parts": integer(0, 100), "drawings": integer(0, 100),
         "stays_minutes": integer(1, 10000)}, {**COMMON_OPT, "description": text}),
    "calls": record(
        {"id": identifier, "name": text, "wants": identifier, "amount": integer(1, 100000),
         "drawings": integer(0, 100), "parts": integer(0, 100), "coins": integer(0, 1000000),
         "gift_parts": integer(0, 100), "stays_minutes": integer(1, 10000)},
        {**COMMON_OPT, "description": text, "pauses_raids": boolean}),
    "trades": record(
        {"id": one_of("porter", "scout", "surgeon", "mason", "smith", "rider", "duellist", "warden"), "name": text},
        {"description": text, **KNACK}),
    "fare": record({"id": identifier}, {"drink": boolean, "food": integer(1, 100), "water": integer(1, 100), **KNACK}),
    "skills": record(
        {"id": identifier, "number": integer(1, 250), "name": text, "stage": identifier, "branch": one_of(*BRANCHES), "like": identifier},
        {"description": text, "with": one_of(*BRANCHES), "ring": integer(1, 5), "rank": integer(1, 8), "needs": identifier,
         "one_of": list_of(list_of(identifier, 1, unique=str), 1), "not_with": identifier, "ability": one_of(*ABILITIES),
         "by_hand": list_of(identifier), "later": list_of(list_of(identifier, unique=str), 1),
         "tunes": tunes, "grows": table(tuple(KNACK), -30, 100), **KNACK}),
    "treatments": record(
        {"id": identifier, "seconds": integer(1, 60), "life_pct": integer(0, 100), "part_pct": integer(0, 100),
         "most_pct": integer(1, 100)},
        {"limbs": boolean, "all_parts": boolean, "stops": integer(1, 2), "sets_bone": boolean, "numbs_s": integer(1, 600)}),
    "guilds": record(
        {"id": one_of(*GUILDS), "name": text, "change_cost": stacks,
         "works": list_of(record({"id": identifier, "name": text, "like": identifier, "price": stacks}, GIFT), 15, unique=lambda w: w["id"])},
        {"description": text, "machines": list_of(identifier), "every_machine": boolean, "hand": list_of(identifier),
         "hand_speed_pct": integer(100, 200), **GIFT}),
    "refining": record(
        {"id": identifier, "number": integer(1, 7), "name": text, **{f"stage_{n}": stacks for n in range(1, 6)}},
        {**COMMON_OPT, **TOUCH}),
    "halls": record(
        {"id": one_of("light", "air", "calm"), "number": integer(1, 3), "name": text,
         "from_pct": list_of(integer(1, 100), 4), "steps": list_of(record({}, TOUCH), 4)}),
    "traits": record({"id": identifier, "name": text}, {**COMMON_OPT, "description": text, "against": identifier}),
    "patterns": record(
        {"id": identifier, "name": text, "goods": list_of(identifier, unique=str), "sockets": list_of(record(
            {"id": identifier}, {"takes": identifier, "skill": one_of(*ABILITIES)}), 0, unique=lambda s: s["id"])},
        {**COMMON_OPT, "description": text, "plates": integer(0, 8),
         "place": one_of("weapon", "head", "body", "limbs", "hands", "feet", "back", "belt", "tool")}),
    "components": record(
        {"id": identifier, "number": integer(1, 65535), "name": text, "socket": identifier, "stage": identifier},
        {**COMMON_OPT, "description": text, "fits": list_of(identifier, unique=str), "skill": one_of(*ABILITIES),
         "cost": stacks, "look": text, **GIVES}),
    "reactions": record(
        {"id": identifier, "number": integer(1, 65535), "name": text, "scope": one_of("piece", "worn"),
         "needs": table(None, 1, 9)},
        {**COMMON_OPT, "description": text, "without": list_of(identifier, unique=str), "eats": table(None, 1, 9), **GIVES}),
    "habits": record(
        {"id": one_of(*HABITS), "name": text, "levels": list_of(record({"at": integer(1, 65535)}, GIVES), 1)},
        {**COMMON_OPT, "description": text}),
    "tool_parts": record(
        {"id": identifier, "name": text, "part": one_of("head", "metal", "haft", "binding"), "number": integer(0, 15),
         "stage": identifier},
        {**COMMON_OPT, "description": text, "tools": list_of(one_of(*TOOLS), unique=str), "item": identifier,
         "amount": integer(1, 100), "level": integer(1, 9), "good_for": list_of(identifier, unique=str), "trick": trick,
         "base": identifier, **{f"{n}_pct": integer(10, 400) for n in ("pace", "wear", "luck", "learn")},
         "hears": record({"level": integer(1, 9), "reach_pct": integer(10, 400), "calls": list_of(identifier, unique=str)})}),
    "balance": record(
        {"id": identifier, "value": integer(-2**53 + 1), "unit": text,
         "min": integer(-2**53 + 1), "max": integer(-2**53 + 1)}, COMMON_OPT),
}


def no_duplicate_keys(pairs):
    seen = {}
    for key, value in pairs:
        if key in seen:
            raise ValueError(f"field {key!r} appears twice")
        seen[key] = value
    return seen


def tool_parts(data, ref, problems):
    """Every tool from parts has its plain ones, and no part is simply better than the plain one of its slot."""
    parts, items = data["tool_parts"].values(), data["items"]
    slots = ("head", "metal", "haft", "binding")
    for p in parts:
        where = f"tool_parts/{p['id']}"
        slot, tools, does = p["part"], p.get("tools", TOOLS), p.get("trick", {})
        item = ref(where, "items", p["item"]) if "item" in p else None
        if item and item["form"] != "solid":
            problems.append(f"{where}: {p['item']} must be solid")
        if "base" in p:
            ref(f"{where}.base", "components", p["base"])
        for i in (*p.get("good_for", ()), *p.get("hears", {}).get("calls", ())):
            ref(where, "items", i)
        whole = {"head": len(tools) == 1 and "item" not in p and "amount" in p,
                 "metal": "item" in p and "level" in p and "amount" not in p}.get(slot, ("item" in p) == ("amount" in p))
        if not whole or p["number"] >= (16 if slot == "metal" else 8) or slot != "head" and (does or "good_for" in p):
            problems.append(f"{where}: isn't whole: a head is of one tool and takes an amount, a metal is of goods and has a level")
        for other in parts:
            if other is not p and other["part"] == slot and other["number"] == p["number"] and set(tools) & set(other.get("tools", TOOLS)):
                problems.append(f"{where}: has the number of {other['id']}")
        for of, found in does.get("what", {}).items():
            ref(f"{where}.trick", "items", of)
            ref(f"{where}.trick", "items", found)
        if "into" in does:
            ref(f"{where}.trick", "items", does["into"])
        numbers = [p.get(f"{n}_pct", 100) - 100 for n in ("pace", "wear", "luck", "learn")]
        if slot in ("haft", "binding") and p["number"] and not min(numbers) < 0 < max(numbers):
            problems.append(f"{where}: must give and take")
    kinds = {items[g]["tool"]["kind"]: g for p in data["patterns"].values() for g in p["goods"] if "tool" in items.get(g, {})}
    for kind, item in kinds.items() if parts else ():
        for slot in slots:
            if not any(p["part"] == slot and p["number"] == 0 and kind in p.get("tools", TOOLS) for p in parts):
                problems.append(f"items/{item}: there is no plain {slot} for a tool of its kind, one with the number 0")


def gear(data, ref, problems):
    """What is said about gear fits together, and every strength costs something."""
    patterns, traits = data["patterns"].values(), data["traits"]
    for t in traits.values():
        if "against" in t and (t["against"] == t["id"] or traits.get(t["against"], {}).get("against") != t["id"]):
            problems.append(f"traits/{t['id']}: its opposite must name it too")
    seen = {}
    for p in patterns:
        for item in p["goods"]:
            ref(f"patterns/{p['id']}", "items", item)
            if seen.setdefault(item, p["id"]) != p["id"]:
                problems.append(f"patterns/{p['id']}: {item} belongs to {seen[item]} already")
        if len(p["sockets"]) > 10:
            problems.append(f"patterns/{p['id']}: has more than 10 sockets")

    def number(key):
        return data["balance"].get(key, {}).get("value", 0)

    def fair(where, e, low, high):
        for field in ("traits", "needs", "eats"):
            for t in e.get(field, ()):
                ref(f"{where}.{field}", "traits", t)
        for t in e.get("without", ()):
            ref(f"{where}.without", "traits", t)
        always = [n * number(f"works_point_{k}") for k, n in e.get("stats", {}).items()]
        times = [n * number(f"works_point_{k}") for w in e.get("whiles", ()) for k, n in w["stats"].items()]
        acts = [a["amount"] * number(f"works_point_act_{a['does']}") for a in e.get("acts", ())]
        # rounded towards zero each time, as the program does
        rests = sum(cut(n * 100, 10 + a.get("rest_s", 0)) for n, a in zip(acts, e.get("acts", ())))
        worth = cut(100 * sum(always) + 50 * sum(times) + rests, 100)
        signs = {n > 0 for n in always + times + acts if n}
        if (low == -high and len(signs) == 1) or not low <= worth <= high:
            problems.append(f"{where}: must give and take, worth {low} to {high} points in all; it is {worth}")

    usual, flaw = number("works_budget"), number("works_budget_flaw")
    for kind in ("components", "reactions"):
        numbers = {}
        for e in data[kind].values():
            where = f"{kind}/{e['id']}"
            if numbers.setdefault(e["number"], e["id"]) != e["id"]:
                problems.append(f"{where}: same number as {numbers[e['number']]}")
            flawed = e.get("socket") == "flaw"
            fair(where, e, -flaw if flawed else -usual, 0 if flawed else usual)
    for c in data["components"].values():
        for p in c.get("fits", ()):
            ref(f"components/{c['id']}.fits", "patterns", p)
        fits = [p for p in patterns if p["id"] in c.get("fits", (p["id"],))
                and any(s.get("takes", s["id"]) == c["socket"] for s in p["sockets"])]
        if c["socket"] != "base" and not fits:
            problems.append(f"components/{c['id']}: fits nowhere")
    for r in data["reactions"].values():
        if not r["needs"]:
            problems.append(f"reactions/{r['id']}: needs nothing")
        if r["scope"] == "worn" and set(r.get("stats", ())) & set(OF_THE_PIECE):
            problems.append(f"reactions/{r['id']}: all pieces together can't change what is about one piece")
    for h in data["habits"].values():
        starts = [level["at"] for level in h["levels"]]
        if starts != sorted(set(starts)):
            problems.append(f"habits/{h['id']}: levels must rise")
        for level in h["levels"]:
            fair(f"habits/{h['id']} from {level['at']}", level, -usual, usual)


def skills_hang_together(data, ref, problems):
    """The web of skills: what each one gives, what it needs, and that nothing hangs on itself."""
    skills, numbers = data["skills"], {}
    order = lambda s: data["stages"].get(s["stage"], {"order": 0})["order"]
    branches = lambda s: {s["branch"], s.get("with", s["branch"])}
    before = lambda s: ([[s["needs"]]] if "needs" in s else []) + s.get("one_of", [])
    worse = lambda s: any((s[k] <= 100) != (k in LESS) for k in KNACK if k in s)
    for s in skills.values():
        where = f"skills/{s['id']}"
        if s["number"] in numbers:
            problems.append(f"{where}: same number as {numbers[s['number']]}")
        numbers[s["number"]] = s["id"]
        if s["like"] not in data["items"] and s["like"] not in data["machines"]:
            problems.append(f"{where}.like: {s['like']} is neither an item nor a machine")
        if s.get("with") == s["branch"]:
            problems.append(f"{where}: with is no second branch")
        for r in [r for made in [s.get("by_hand", []), *s.get("later", [])] for r in made]:
            ref(f"{where}.by_hand", "recipes", r)
        for number in s.get("tunes", ()):
            ref(f"{where}.tunes", "balance", number)
        for k, more in s.get("grows", {}).items():
            if not 50 <= s.get(k, 100) + GRADES * more <= 300:
                problems.append(f"{where}.grows: {k} grows out of range")
        given = [k for k in KNACK if k in s and s[k] != 100 and (s[k] < 100) == (k in LESS)]
        gives = given or "ability" in s or s.get("by_hand") or any(at_once for at_once, _ in s.get("tunes", {}).values())
        if not gives or any(s.get(k) == 100 for k in KNACK) or worse(s) and "not_with" not in s or len(s.get("later", ())) > GRADES:
            problems.append(f"{where}: a skill gives something and takes nothing, unless it is one of two that exclude each other")
        if "not_with" in s and (other := ref(f"{where}.not_with", "skills", s["not_with"])):
            if other.get("not_with") != s["id"] or other is s:
                problems.append(f"{where}: {other['id']} does not exclude it in turn")
        for group in before(s):
            others = [o for o in (ref(f"{where}.needs", "skills", name) for name in group) if o]
            if any(not branches(o) & branches(s) for o in others) or all(order(o) > order(s) for o in others):
                problems.append(f"{where}: needs an earlier skill of its own branch")
    # From the middle outwards: whatever never gets a ring hangs on itself.
    rings = {}
    for _ in skills:
        for name, s in skills.items():
            inner = [o for group in before(s) for o in group if o in skills]
            if name not in rings and all(o in rings for o in inner):
                rings[name] = max([s.get("ring", 1), *(rings[o] + 1 for o in inner)])
    for name, s in skills.items():
        if rings.get(name) != s.get("ring", rings.get(name, 0)):
            problems.append(f"skills/{name}: needs one that lies no further in")


def cut(n, by):
    """Division that rounds towards zero."""
    return n // by if n >= 0 else -(-n // by)


def load(root, problems):
    root = Path(root)
    data = {kind: {} for kind in KINDS}

    def read(path):
        try:
            return json.loads(path.read_text("utf-8"),
                              object_pairs_hook=no_duplicate_keys)
        except (OSError, ValueError) as e:
            problems.append(f"{path.relative_to(root)}: {e}")

    head = read(root / "format.json")
    if head is not None and head != {"format": FORMAT}:
        problems.append(f'format.json: must be exactly {{"format": {FORMAT}}}')
    for path in sorted(root.rglob("*.json")):
        rel = path.relative_to(root)
        if str(rel) == "format.json":
            continue
        kind = rel.parts[0]
        if kind not in KINDS or len(rel.parts) != 2:
            problems.append(f"{rel}: expected <kind>/<file>.json, kind one of {', '.join(KINDS)}")
            continue
        entries = read(path)
        if entries is None:
            continue
        if not isinstance(entries, list):
            problems.append(f"{rel}: must be a list of entries")
            continue
        for i, entry in enumerate(entries):
            name = entry.get("id", f"[{i}]") if isinstance(entry, dict) else f"[{i}]"
            try:
                FIELDS[kind](entry)
            except Bad as e:
                problems.append(f"{rel}: {name}: {e}")
                continue
            if name in data[kind]:
                problems.append(f"{rel}: {name}: this id already exists in {kind}")
                continue
            data[kind][name] = entry
    return data


def possible(c, data):
    """Whether a condition of a task can come true at all. What doesn't exist is reported elsewhere."""
    recipes = data["recipes"].values()
    made = lambda rs: any(p["item"] == c["item"] for r in rs for p in r["outputs"])
    if c["kind"] == "make":
        return made(recipes)
    if c["kind"] == "by_hand":
        return made(r for r in recipes if r.get("by_hand"))
    machine = data["machines"].get(c.get("machine"), {})
    if c["kind"] == "run" and c["recipe"] in data["recipes"]:
        return c["machine"] in data["recipes"][c["recipe"]]["machines"]
    if c["kind"] == "feed" and machine:
        eats = {f["item"] for f in [*machine.get("fuels", ()), *machine.get("needs", ())]}
        eats |= {p["item"] for r in recipes if c["machine"] in r["machines"] for p in r["inputs"]}
        if c["machine"] == "wall_store":  # it takes what walls eat
            eats |= {p["item"] for s in data["structures"].values() for p in s.get("upkeep", ())}
        return c["item"] in eats
    return True


def check_links(data, problems):
    def ref(where, kind, target):
        if target not in data[kind]:
            problems.append(f"{where}: {target!r} is not in {kind}")
            return None
        return data[kind][target]

    def solid(where, target):
        item = ref(where, "items", target)
        if item and item["form"] != "solid":
            problems.append(f"{where}: {target} must be solid")

    for kind in KINDS:
        for entry in data[kind].values():
            where = f"{kind}/{entry['id']}"
            if "stage" in entry:
                ref(where, "stages", entry["stage"])
            if kind == "parts":
                for fit in entry["fits"]:
                    ref(f"{where}.fits", "machines", fit["machine"])
                if entry["slot"] != "works" and {"output_pct", "fuel_time_pct"} & entry.keys():
                    problems.append(f"{where}: output_pct and fuel_time_pct are only for the slot works")
                for other in data["parts"].values():
                    if (other["slot"] != entry["slot"] and "supply" in entry and entry["supply"]["item"] == other.get("supply", {}).get("item")
                            and {f["machine"] for f in entry["fits"]} & {f["machine"] for f in other["fits"]}):
                        problems.append(f"{where}: eats the same as {other['id']} beside it")
                eats = ref(f"{where}.supply", "items", entry["supply"]["item"]) if "supply" in entry else None
                if eats and eats["form"] != "solid":
                    problems.append(f"{where}: the supply {entry['supply']['item']} must be solid")
            for field in ("inputs", "outputs", "build_cost", "delivery", "cost", "fuels", "goods", "change_cost"):
                for s in entry.get(field, ()) if kind != "patterns" else ():
                    item = ref(f"{where}.{field}", "items", s["item"])
                    if item and item["form"] != "solid" and field in ("build_cost", "cost", "delivery", "goods", "change_cost"):
                        problems.append(f"{where}.{field}: {s['item']} must be solid")

    skills_hang_together(data, ref, problems)
    gear(data, ref, problems)
    tool_parts(data, ref, problems)

    for g in data["guilds"].values():
        craft = g.get("machines", ())
        for m in craft:
            ref(f"guilds/{g['id']}.machines", "machines", m)
        for i in g.get("hand", ()):
            ref(f"guilds/{g['id']}.hand", "items", i)
        if len(g["works"]) != 15:
            problems.append(f"guilds/{g['id']}: needs three master works for each of five ranks")
        for w in (g, *g["works"]):
            where = f"guilds/{g['id']}" + (f": {w['id']}" if w is not g else "")
            for r in w.get("by_hand", ()):
                ref(f"{where}.by_hand", "recipes", r)
            touches = w.get("touches", ())
            if not g.get("every_machine") and any(m not in craft for t in touches for m in t.get("machines", ())):
                problems.append(f"{where}: touches a machine that is not of the craft")
            for x in w.get("price", ()):
                solid(f"{where}.price", x["item"])
            if not all(any(k in t for k in TOUCH) for t in touches) or not any(k in w for k in ("touches", *KNACK, "ability", "by_hand", "carry_pct", "belt_gap_pct")):
                problems.append(f"{where}: gives nothing")
            if any((w[k] <= 100) != (k in LESS) or w[k] == 100 for k in KNACK if k in w):
                problems.append(f"{where}: a guild takes nothing from its members")
    for r in data["refining"].values():
        for x in (x for n in range(1, 6) for x in r[f"stage_{n}"]):
            solid(f"refining/{r['id']}", x["item"])
    if sorted(r["number"] for r in data["refining"].values()) != list(range(1, len(data["refining"])+1)):
        problems.append("refining: the numbers have to go from 1 on")

    for h in data["halls"].values():
        if len(h["from_pct"]) != 4 or len(h["steps"]) != 4 or h["from_pct"] != sorted(set(h["from_pct"])):
            problems.append(f"halls/{h['id']}: needs four steps, each from a larger share on")
        if any(set(a) != set(h["steps"][0]) or not a for a in h["steps"]):
            problems.append(f"halls/{h['id']}: every step gives more of the same")
    if data["halls"] and [h["number"] for h in data["halls"].values()] != [1, 2, 3]:
        problems.append("halls: light, air and calm have the numbers 1 to 3")
    for kind, allowed in (("structures", ("wall", "gate", "roof", "floor")), ("machines", ("crafter", "generator"))):
        for x in data[kind].values():
            if "hall" in x and x["kind"] not in allowed:
                problems.append(f"{kind}/{x['id']}: is nothing that a hall can have")

    order_of = {}
    for x in data["rarities"].values():
        if x["order"] in order_of:
            problems.append(f"rarities/{x['id']}: same order as {order_of[x['order']]}")
        order_of[x["order"]] = x["id"]

    for item in data["items"].values():
        if "rarity" in item:
            ref(f"items/{item['id']}", "rarities", item["rarity"])
        if (item["form"] == "solid") != ("stack" in item):
            problems.append(f"items/{item['id']}: stack is for solid items, and every solid item needs it")
        if (item["form"] == "liquid") != ("color" in item):
            problems.append(f"items/{item['id']}: color is for liquids, and every liquid needs it")

    for r in data["recipes"].values():
        where = f"recipes/{r['id']}"
        for side, flow in (("inputs", "in"), ("outputs", "out")):
            need = {"belt": 0, "pipe": 0}
            for s in r[side]:
                item = data["items"].get(s["item"])
                if item:
                    need["belt" if item["form"] == "solid" else "pipe"] += 1
            if "region" in r:
                ref(f"recipes/{r['id']}.region", "regions", r["region"])
            if "hand_at" in r:
                ref(f"recipes/{r['id']}.hand_at", "machines", r["hand_at"])
            for m_id in r["machines"]:
                m = data["machines"].get(m_id)
                if not m:
                    if side == "inputs":
                        ref(where, "machines", m_id)
                    continue
                if m["kind"] not in ("crafter", "special") and side == "inputs":
                    problems.append(f"{where}: {m_id} is a {m['kind']}, it can't run recipes")
                for p_kind, count in need.items():
                    have = sum(p["kind"] == p_kind and p["flow"] == flow for p in m["ports"])
                    if have < count:
                        problems.append(f"{where}: {side} need {count} {p_kind} port(s), "
                                        f"{m_id} has {have}")

        if all(s.get("by_product") for s in r["outputs"]):
            problems.append(f"{where}: at least one output must be the main product")

    for s in data["structures"].values():
        (w, h, d), where = s["size_cm"], f"structures/{s['id']}"
        # Doubled, so that an odd size has its middle at a whole number too.
        low, high = (-w, 0, -d), (w, 2 * h, d)
        if len(s.get("boxes_cm", ())) > MOST_BOXES:
            problems.append(f"{where}: more than {MOST_BOXES} boxes")
        solids = {f"box {i}": b for i, b in enumerate(s.get("boxes_cm", ()))}
        if "leaf_cm" in s:
            solids["leaf"] = s["leaf_cm"]
            if "boxes_cm" not in s:
                problems.append(f"{where}: a leaf needs boxes_cm with an opening")
        for name, b in solids.items():
            if any(a >= z for a, z in zip(b["from"], b["to"])):
                problems.append(f"{where}: {name} has no room between from and to")
            if any(2 * a < l or 2 * z > r for a, z, l, r in zip(b["from"], b["to"], low, high)):
                problems.append(f"{where}: {name} reaches out of size_cm")

    for m in data["machines"].values():
        where = f"machines/{m['id']}"
        needed = {"extractor": ("extracts", "extract_per_min"),
                  "generator": ("generates_w", "source"),
                  "crafter": ("power_w",), "storage": (), "special": (),
                  "power_storage": ("stores_kj", "max_in_w", "max_out_w")}[m["kind"]]
        for field in needed:
            if field not in m:
                problems.append(f"{where}: a {m['kind']} needs {field}")
        if "floods" in m:
            item = ref(f"{where}.floods", "items", m["floods"]["item"])
            pipe = any(p["kind"] == "pipe" and p["flow"] == "out" for p in m["ports"])
            if m["kind"] != "extractor" or not pipe or (item and item["form"] != "liquid"):
                problems.append(f"{where}: floods needs an extractor, a liquid and a pipe port out")
        for field in ("warms", "neighbours"):
            if field in m and m["kind"] != "crafter":
                problems.append(f"{where}: {field} is only for a crafter")
        if "high" in m and m.get("source") != "wind":
            problems.append(f"{where}: high is only for what the wind drives")
        if "warms" in m and m["warms"]["cold_pct"] >= m["warms"]["hot_pct"]:
            problems.append(f"{where}: warms needs cold_pct below hot_pct")
        for kind in m.get("neighbours", {}).get("kinds", ()):
            ref(f"{where}.neighbours", "machines", kind)
        if m.get("neighbours", {}).get("speed_pct", 0) * m.get("neighbours", {}).get("most", 0) > 90:
            problems.append(f"{where}: neighbours give at most 90 percent in all")
        if m.get("power_w") == 0 and any(p["kind"] == "shaft" for p in m["ports"]):
            problems.append(f"{where}: with a shaft it needs power_w above 0")
        if m["kind"] == "storage" and not ("slots" in m or "tank_l" in m):
            problems.append(f"{where}: a storage needs slots or tank_l")
        if (m.get("source") == "fuel") != ("fuels" in m):
            problems.append(f"{where}: fuels goes with source fuel, and the other way round")
        def ports_for(items, flow, what):
            for port_kind in ("belt", "pipe"):
                count = sum((data["items"][i]["form"] == "solid") == (port_kind == "belt")
                            for i in items if i in data["items"])
                have = sum(p["kind"] == port_kind and p["flow"] == flow for p in m["ports"])
                if have < count:
                    problems.append(f"{where}: {what} need {count} {port_kind} port(s) {flow}, it has {have}")

        left = set()
        for fuel in m.get("fuels", ()):
            for x in fuel.get("leaves", ()):
                ref(f"{where}.leaves", "items", x["item"])
                left.add(x["item"])
        for n in m.get("needs", ()):
            ref(f"{where}.needs", "items", n["item"])
        ports_for(left, "out", "burnt fuels")
        ports_for({n["item"] for n in m.get("needs", ())}, "in", "running supplies")
        if "needs" in m and m.get("source") != "fuel":
            problems.append(f"{where}: needs is for generators that burn fuel; other machines use recipes")
        for item in {n["item"] for n in m.get("needs", ())} & {f["item"] for f in m.get("fuels", ())}:
            problems.append(f"{where}: {item} is a fuel, so it can't be in needs too")
        if ("min_w" in m) != ("max_w" in m):
            problems.append(f"{where}: min_w and max_w go together")
        elif "min_w" in m and not m["min_w"] <= m.get("generates_w", -1) <= m["max_w"]:
            problems.append(f"{where}: generates_w is the average, so it must lie between min_w and max_w")
        if m["kind"] == "power_storage":
            for flow in ("in", "out"):
                if not any(p["kind"] == "shaft" and p["flow"] == flow for p in m["ports"]):
                    problems.append(f"{where}: stores power but has no shaft port {flow}")
        speeds = [100] + [t["speed_pct"] for t in m.get("tiers", ())]
        if any(a >= b for a, b in zip(speeds, speeds[1:])):
            problems.append(f"{where}: every tier must be faster than the one before (the plain machine is 100)")
        for tier in m.get("tiers", ()):
            ref(f"{where}.tiers", "stages", tier["stage"])
            for x in tier["build_cost"]:
                ref(f"{where}.tiers", "items", x["item"])
            if "key_part" in tier:
                item = ref(f"{where}.tiers", "items", tier["key_part"])
                if item and item["form"] != "solid":
                    problems.append(f"{where}: key part {tier['key_part']} must be solid")
        for resource in m.get("extracts", ()):
            ref(f"{where}.extracts", "resources", resource)
        if m.get("power_w") and not any(p["kind"] == "shaft" and p["flow"] == "in" for p in m["ports"]):
            problems.append(f"{where}: uses power but has no shaft port in")
        if "generates_w" in m and not any(p["kind"] == "shaft" and p["flow"] == "out" for p in m["ports"]):
            problems.append(f"{where}: makes power but has no shaft port out")

    need_by_kind = {"belt": "per_min", "lift": "per_min", "splitter": "per_min",
                    "merger": "per_min", "sorter": "per_min", "pipe": "litres_per_min",
                    "pump": "litres_per_min", "shaft": "max_power_w", "gearbox": "max_power_w", "clutch": "max_power_w",
                    "cart": "speed_cm_per_s", "rail": "speed_cm_per_s", "boat": "speed_cm_per_s",
                    "mount": "speed_cm_per_s", "hand_cart": "speed_cm_per_s",
                    "hound": "speed_cm_per_s", "steam_wagon": "speed_cm_per_s", "airship": "speed_cm_per_s"}
    for t in data["transports"].values():
        where = f"transports/{t['id']}"
        if t["kind"] in need_by_kind and need_by_kind[t["kind"]] not in t:
            problems.append(f"{where}: a {t['kind']} needs {need_by_kind[t['kind']]}")
        if (t["kind"] in ("steam_wagon", "airship")) != ("fuels" in t):
            problems.append(f"{where}: fuels belong to a steam_wagon or airship, and they need them")
        for fuel in t.get("fuels", ()):
            ref(f"{where}.fuels", "items", fuel["item"])
        if t["kind"] == "pump" and not (t.get("litres_per_min", 0) >= 60 and "power_w" in t and "lift_cm" in t):
            problems.append(f"{where}: a pump needs litres_per_min from 60, power_w and lift_cm")
        if "per_min" in t and TICKS_PER_MIN % t["per_min"]:
            problems.append(f"{where}: per_min must divide {TICKS_PER_MIN} evenly "
                            "(60, 80, 100, 120, 150, 200, 240, 300, 400, 600, 1200)")

    for w in data["structures"].values():
        for u in w.get("upkeep", ()):
            item = ref(f"structures/{w['id']}.upkeep", "items", u["item"])
            if item and item["form"] != "solid":
                problems.append(f"structures/{w['id']}.upkeep: {u['item']} must be solid")
        if "upkeep" in w and "health" not in w:
            problems.append(f"structures/{w['id']}: upkeep only makes sense with health")
        if "upkeep" in w and not any("upkeep_range_cm" in m for m in data["machines"].values()):
            problems.append(f"structures/{w['id']}: needs upkeep, but no storage has upkeep_range_cm")
    for f in data.get("fare", {}).values():
        if "food" not in f and "water" not in f:
            problems.append(f"fare/{f['id']}: gives neither food nor water")
    for m in data["machines"].values():
        if "upkeep_range_cm" in m and m["kind"] != "storage":
            problems.append(f"machines/{m['id']}: upkeep_range_cm is for storages")
        if m.get("serves") and (m["kind"] != "storage" or "slots" not in m):
            problems.append(f"machines/{m['id']}: serves is for a storage with slots")
        if "gives_for_worth" in m:
            item = ref(f"machines/{m['id']}.gives_for_worth", "items", m["gives_for_worth"])
            if m["kind"] != "storage" or "slots" not in m or (item and item["form"] != "solid"):
                problems.append(f"machines/{m['id']}: gives_for_worth is a solid, given by a storage with slots")

    for r in data["resources"].values():
        item = ref(f"resources/{r['id']}", "items", r["item"])
        if item and not item.get("raw"):
            problems.append(f"resources/{r['id']}: item {r['item']} must have raw: true")

    basics = {r["id"] for r in data["resources"].values() if r["basic"]}
    for region in data["regions"].values():
        where = f"regions/{region['id']}"
        have = {r["resource"] for r in region["resources"]}
        for resource in sorted(have):
            ref(where, "resources", resource)
        if region["special"] not in have:
            problems.append(f"{where}: special {region['special']!r} is not among its resources")
        for kind in region.get("favours", {}).get("machines", ()):
            m = ref(f"{where}.favours", "machines", kind)
            if m and m["kind"] not in ("crafter", "extractor"):
                problems.append(f"{where}: favours only crafters and extractors, not {kind}")
        for missing in sorted(basics - have):
            problems.append(f"{where}: lacks the basic resource {missing}")

    orders = {}
    for s in data["stages"].values():
        if s["order"] in orders:
            problems.append(f"stages/{s['id']}: same order as {orders[s['order']]}")
        orders[s["order"]] = s["id"]

    places = {}
    given = {"recipes": set(), "machines": set(), "transports": set(), "structures": set()}
    for u in data["unlocks"].values():
        where = f"unlocks/{u['id']}"
        for kind, ids in u["gives"].items():
            for target in ids:
                ref(f"{where}.gives", kind, target)
                given[kind].add(target)
        for other in u.get("needs", ()):
            ref(f"{where}.needs", "unlocks", other)
        for i, task in enumerate(u.get("tasks", ()), 1):
            for c in task:
                for field, kind in (("item", "items"), ("machine", "machines"), ("recipe", "recipes"), ("from", "machines")):
                    if field in c:
                        ref(f"{where}.tasks {i}", kind, c[field])
                for target in c.get("to", ()):
                    ref(f"{where}.tasks {i}", "machines", target)
                if not possible(c, data):
                    problems.append(f"{where}.tasks {i}: {c} can never come true")
        if "like" in u and not any(u["like"] in ids for ids in u["gives"].values()):
            problems.append(f"{where}.like: it doesn't give {u['like']}")
        if u["how"] == "start" and ("cost" in u or "needs" in u):
            problems.append(f"{where}: a start unlock has no cost and needs nothing")
        if (u["how"] == "milestone") != ("order" in u):
            problems.append(f"{where}: every milestone needs an order, other unlocks have none")
        elif u["how"] == "milestone":
            place = (u["stage"], u["order"])
            if place in places:
                problems.append(f"{where}: same stage and order as {places[place]}")
            places[place] = u["id"]
    for kind, ids in given.items():
        for missing in sorted(data[kind].keys() - ids):
            problems.append(f"{kind}/{missing}: no unlock gives this")

    for c in data["clocks"].values():
        ref(f"clocks/{c['id']}", "regions", c["region"])

    for c in data["calls"].values():
        ref(f"calls/{c['id']}", "items", c["wants"])

    for b in data["balance"].values():
        if not b["min"] <= b["value"] <= b["max"]:
            problems.append(f"balance/{b['id']}: value lies outside min and max")


def check(root):
    problems = []
    data = load(root, problems)
    # Links are only meaningful once every entry has the right shape.
    if not problems:
        check_links(data, problems)
    return data, problems


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    found, trouble = check(sys.argv[1])
    for line in trouble:
        print(line)
    counts = ", ".join(f"{len(v)} {k}" for k, v in found.items())
    print(f"{'FAILED' if trouble else 'OK'}: {counts}; {len(trouble)} problem(s)")
    sys.exit(bool(trouble))

"""The fixed ways that measure every picture a player gets: the factories for FFAct and FFPrepare, and the table
of what FFFrames wrote down. Needs no Unreal. Used by `make.py route --out=FOLDER`; the ways stand in Data/routes.json.

`make.py costs` tells what a picture costs in the middle while standing still. Here somebody walks, turns, opens the
bag and builds, and the slowest pictures count as much as the middle one.
"""
import csv
import datetime
import json
import re

# Metres from one hearth to the next, and how far from a hearth's own corner the lane past it runs.
APART_EAST, APART_NORTH = 20, 24
LANE = -4


def factory(hearths, across):
    """Steps for FFPrepare: so many iron hearths, each with its chests, belts, horse mill and shaft, `across` in a
    row. The player walks past them as one has to, since ore and fodder only go where a hand reaches."""
    steps = []
    rows = (hearths + across - 1) // across
    for row in range(rows):
        north = row * APART_NORTH
        columns = [c for c in range(across) if row * across + c < hearths]
        for column in columns if row % 2 == 0 else columns[::-1]:
            n, east = row * across + column, column * APART_EAST

            def go(x, z, east=east):
                return {"go": True, "east": east + x, "north": north + z}

            steps += [
                go(0, LANE),
                {"build": "chest", "as": f"ore{n}", "east": east + 4, "north": north - 1},
                {"build": "hearth", "as": f"hearth{n}", "east": east + 4, "north": north + 8},
                {"build": "chest", "as": f"bars{n}", "east": east + 4, "north": north + 16},
                {"build": "horse_mill", "as": f"mill{n}", "east": east + 13, "north": north + 8},
                {"line": "belt_1", "from": f"ore{n}.1", "to": f"hearth{n}.0"},
                {"line": "belt_1", "from": f"hearth{n}.1", "to": f"bars{n}.0"},
                {"line": "shaft_1", "from": f"mill{n}.1", "to": f"hearth{n}.3"},
                {"recipe": "iron_bar", "in": f"hearth{n}"},
                {"put": "iron_ore", "in": f"ore{n}", "amount": 1000},
                go(11, LANE), go(11, 0),
                {"put": "fodder", "in": f"mill{n}", "amount": 100},
                go(11, LANE), go(0, LANE),
            ]
    return steps


def scripts(about):
    """Every way as a file for FFAct and FFPrepare, by its name. Ways through a factory come once for each size."""
    found = {}
    middle = about["factory"]
    for route in about["routes"]:
        begin = {"stand": "map", **route["stand"]}
        for hearths in route.get("hearths", [0]):
            steps = []
            if hearths:
                steps = [{"stand": "map", "east": middle["east"], "north": middle["north"]}, *factory(hearths, middle["across"])]
            # Standing there again counts the places of what follows anew, and puts the player at the beginning.
            steps += [begin, *route.get("yard", [])]
            name = f"{route['name']}-{hearths}" if hearths else route["name"]
            found[name] = {"seconds": route["seconds"], "yard": {"ahead": 20 if hearths else 1, "steps": steps}, "do": route["do"],
                           "bar": route.get("bar", []), "parts": route["parts"]}
    return found


def bar(things):
    """The lines of GameUserSettings.ini that put things on the player's bar, as FFHands keeps them."""
    return "\n[FactoryFighter.Bar]\n" + "".join(f"Slot{n}={thing}\n" for n, thing in enumerate(things)) if things else ""


def seconds(stamp):
    return stamp.replace(tzinfo=datetime.timezone.utc).timestamp()


def began(log):
    """When the player's way began, from the first line in which FFPlayerController says how far it is."""
    for line in log.splitlines():
        found = re.match(r"\[(\d{4}\.\d\d\.\d\d-\d\d\.\d\d\.\d\d):(\d{3})\].*\bact: (\d+) s, feet", line)
        if found:
            stamp = datetime.datetime.strptime(found[1], "%Y.%m.%d-%H.%M.%S")
            return seconds(stamp) + int(found[2] + "000") / 1e6 - int(found[3])
    return None


def read(text, log):
    """The pictures, with `at` in seconds of the player's way, and the name of the graphics card."""
    lines = text.splitlines()
    about = dict(line[2:].split(" ", 1) for line in lines if line.startswith("# "))
    way = began(log)
    if way is None:
        raise ValueError("the log doesn't say when the way began")
    start = seconds(datetime.datetime.strptime(about["utc"], "%Y-%m-%d %H:%M:%S.%f")) - way
    rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(line for line in lines if not line.startswith("#"))]
    for row in rows:
        row["at"] += start
    return rows, about["card"]


def part_of(values, share):
    """The value that this share of the pictures stays under."""
    values = sorted(values)
    return values[min(len(values) - 1, int(share * len(values)))]


HEAD = ("way", "level", "run", "part", "pictures", "middle", "p95", "p99", "worst", "over 16.7", "game", "render", "gpu", "calls", "MB")


def rows(name, level, run, script, pictures):
    """A row of the table for each part of the way, all times in ms."""
    found = []
    for part in script["parts"]:
        mine = [p for p in pictures if part["from"] <= p["at"] < part["to"]]
        if not mine:
            continue
        frame = [p["frame_ms"] for p in mine]

        def middle(field, mine=mine):
            return part_of([p[field] for p in mine], 0.5)

        found.append((name, level, run, part["name"], len(mine), *(f"{part_of(frame, s):.1f}" for s in (0.5, 0.95, 0.99)), f"{max(frame):.1f}",
                      sum(ms > 1000 / 60 for ms in frame), *(f"{middle(f):.1f}" for f in ("game_ms", "render_ms", "gpu_ms")),
                      f"{middle('calls'):.0f}", f"{mine[-1]['memory_mb']:.0f}"))
    return found


def table(found):
    lines = ["| " + " | ".join(HEAD) + " |", "|" + "---|" * len(HEAD)]
    return "\n".join(lines + ["| " + " | ".join(map(str, row)) + " |" for row in found]) + "\n"


def sheet(found):
    """The same for a spreadsheet."""
    return "\n".join("\t".join(map(str, row)) for row in (HEAD, *found)) + "\n"

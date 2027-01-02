"""Two players build one factory on the real server, drop out and come back.

    python3 tools/bots/together.py [--connection mobile] [--seed 1] [--folder keep/it/here]

Anna brings wood, Bert iron. Neither has everything a machine line needs, so it only works
together. Bert drops out in the middle of building, the server loses its power while both
play, and after that Anna drops out. In the end the line runs, both see the same, nothing was
built twice, two who want a floor in one place get one, every save adds up, and every log gives the same world again.

The content is the real one, but hurried: small costs and quick recipes, so that it takes a
minute instead of an evening.
"""
import argparse
import json
import shutil
import tempfile
import time
from pathlib import Path

from real import ROOT, BadLine, Broken, RealClient, Server, build

COSTS = {"mine_head_1": {"plank": 6}, "horse_mill": {"plank": 6}, "chest": {"plank": 4}, "hearth": {"iron_bar": 4},
         "belt_1": {"plank": 1}, "shaft_1": {"plank": 1}, "plank_floor": {"plank": 2},
         "clay_hearth": {"iron_ore": 2}}


def hurried(folder):
    """A copy of the content in which the first line can be built at once."""
    shutil.copytree(ROOT / "content/data", folder)

    def change(kind, how):
        for file in (folder / kind).glob("*.json"):
            entries = json.loads(file.read_text("utf-8"))
            for entry in entries:
                how(entry)
            file.write_text(json.dumps(entries), "utf-8")

    def stacks(amounts):
        return [{"item": i, "amount": n} for i, n in amounts.items()]

    def cheap(entry):
        if entry["id"] in COSTS:
            entry["build_cost"] = stacks(COSTS[entry["id"]])
        if entry["id"] == "horse_mill":
            entry["fuels"] = [{"item": "oak_log", "duration_ms": 60000}]

    def quick(entry):
        if entry["id"] in ("plank", "iron_bar"):
            entry["duration_ms"] = 500
        if entry["id"] == "plank":
            entry["outputs"] = stacks({"plank": 20})

    def early(entry):
        if entry["id"] == "first_tools":
            entry["cost"] = stacks({"plank": 5, "iron_bar": 2})
            entry["gives"]["machines"] = ["horse_mill", "mine_head_1", "chest", "hearth"]
            entry["gives"]["transports"] = ["shaft_1", "belt_1"]
            entry["like"] = "hearth"     # its picture is of something that it gives

    def at_once(entry):
        """Raising and tools have tests of their own: here a wish that counts once must build once."""
        if entry["id"] in ("raise_by_hand", "tools_needed"):
            entry["value"] = 0

    change("machines", cheap)
    change("transports", cheap)
    change("structures", cheap)
    change("recipes", quick)
    change("unlocks", early)
    change("balance", at_once)
    return folder


def need(so, what):
    if not so:
        raise Broken(what)


def of(seen, kind):
    return [int(e) for e, t in seen["things"].items() if t["kind"] == kind]


def play(folder, programs, connection=None, seed=1, say=print):
    begin = time.monotonic()
    say = (lambda tell: lambda what: tell(f"{time.monotonic() - begin:5.1f} s  {what}"))(say)
    server = Server(programs, folder / "world", hurried(folder / "content"))
    line = BadLine(server, connection, seed) if connection else None
    players = []
    try:
        for name in ("anna", "bert"):
            players.append(RealClient(programs, server, name, address=line and line.address, patience=3 if line else 1))
        story(server, *players, say)
        for player in players:
            player.crash()
        server.stop()
        say(server.check())
    finally:
        for process in [server.process, *(p.process for p in players), *([line.process] if line else [])]:
            process.kill()
            process.wait()


def story(server, anna, bert, say):
    first = anna.look()
    home = first["pos"]

    def near(item):
        found = [d for d in first["deposits"] if d["item"] == item]
        return min(found, key=lambda d: (d["pos"][0] - home[0]) ** 2 + (d["pos"][2] - home[2]) ** 2)

    ore, oak = near("iron_ore"), near("oak_log")
    x, y, z = ore["pos"]

    def gather(who, place, item, n):
        who.do("Mine", deposit=place["id"])
        who.until(lambda s: s["bag"].get(item, 0) >= n, 5 + 2 * n, f"{n} {item}")

    def craft(who, recipe, times, n):
        who.do("CraftByHand", recipe=recipe, times=times)
        who.until(lambda s: s["bag"].get(recipe, 0) >= n, 20, recipe)

    # Both walk at the same time.
    anna.ask(walk=[oak["pos"][0], oak["pos"][2]], near=3000)
    bert.go([x, z - 12000], 1000)
    bert.go([x, z], 3000)
    gather(bert, ore, "iron_ore", 14)
    bert.go([x + 9000, z + 4000], 500)                     # bars are made by hand only at a clay hearth
    bert.do("Place", machine="clay_hearth", pos=[x + 11000, y, z + 5000], turn=0)
    craft(bert, "iron_bar", 4, 8)
    bert.go([x, z], 3000)                                  # back to where the line goes up
    anna.until(lambda s: s["arrived"], 60, "oaks")
    gather(anna, oak, "oak_log", 10)
    craft(anna, "plank", 4, 80)
    say("both have gathered and made their parts")

    anna.do("GiveForUnlock", unlock="first_tools", item="plank", amount=5)
    bert.do("GiveForUnlock", unlock="first_tools", item="iron_bar", amount=2)
    for who in (anna, bert):
        who.until(lambda s: any(e.get("unlock") == "first_tools" for e in who.events), 10, "news of the unlock")
    say("unlocked together")

    # The ore lies under the south-western part of the mine, so that all fits on the flat ground.
    mine_at, hearth_at, chest_at = [x - 3400, y, z - 3000], [x - 3400, y, z + 6000], [x - 3400, y, z + 12000]
    bert.go([x + 3000, z + 8000], 1000)
    bert.send("Place", machine="hearth", pos=hearth_at, turn=0)
    bert.crash()
    say("bert dropped out while building")

    anna.go([x + 3000, z + 5000], 1500)
    anna.do("Place", machine="mine_head_1", pos=mine_at, turn=0)
    anna.do("Place", machine="chest", pos=chest_at, turn=0)
    anna.do("Place", machine="horse_mill", pos=[x + 7000, y, z - 3000], turn=0)

    bert.start()
    seen = bert.until(lambda s: of(s, "horse_mill"), 20, "sight of what anna built")
    if not of(seen, "hearth"):                  # the wish didn't reach the server
        bert.go([x + 3000, z + 8000], 1000)     # and perhaps the last steps didn't either
        bert.do("Place", machine="hearth", pos=hearth_at, turn=0)
    seen = anna.until(lambda s: of(s, "hearth"), 20, "sight of what bert built")
    say("bert is back, and each sees what the other built")

    mine, hearth, chest, mill = (of(seen, k)[0] for k in ("mine_head_1", "hearth", "chest", "horse_mill"))
    # Ports in the order of the content: belts in and out, then shafts.
    anna.do("PlaceLine", transport="belt_1", **{"from": [mine, 0]}, to=[hearth, 0])
    server.kill()
    lost = anna.send("PlaceLine", transport="belt_1", **{"from": [hearth, 1]}, to=[chest, 0])
    server.start()
    need(anna.answer(lost, 40) is None, "the belt that was wished while the server was down was refused")
    bert.until(lambda s: len(of(s, "belt_1")) == 2, 40, "both belts after the server came back")
    say("the server lost its power and came back")

    anna.do("PlaceLine", transport="shaft_1", **{"from": [mill, 1]}, to=[mine, 2])
    west = x - 3400 - 5000
    anna.do("PlaceLine", transport="shaft_1", **{"from": [mine, 1]}, to=[hearth, 2],
            via=[[west, y + 1500, z - 3000], [west, y + 1500, z + 6000]])
    bert.do("SetRecipe", entity=hearth, recipe="iron_bar")
    anna.go([x + 1500, z + 1500], 1000)
    anna.do("Put", entity=mill, item="oak_log", amount=2)
    anna.crash()
    anna.start()
    say("the line is complete, anna dropped out and came back")

    def bars(seen):
        return seen["things"].get(str(chest), {}).get("inside", {}).get("iron_bar", 0)

    for who in (bert, anna):
        who.until(lambda s: bars(s) >= 4, 60, "iron bars in the chest")
    had = bert.look()["bag"].get("iron_bar", 0)
    bert.do("Take", entity=chest, item="iron_bar", amount=3)
    bert.until(lambda s: s["bag"].get("iron_bar", 0) == had + 3, 10, "bars in the bag")
    # The server compares both copies of the factory with its own now and then.
    for who in (anna, bert):
        who.until(lambda s: s["sites"] and all(site["confirmed"] for site in s["sites"]), 40, "confirmed factory")
    say("the line makes iron bars, and both compute the same factory as the server")
    for who in (anna, bert):
        kinds = sorted(t["kind"] for t in who.look()["things"].values())
        need(kinds == ["belt_1", "belt_1", "chest", "clay_hearth", "hearth", "horse_mill", "mine_head_1", "shaft_1", "shaft_1"],
             f"{who.name} sees {kinds}: something is missing or was built twice")
    floors(anna, bert, [x + 2000, y, z + 11000])
    say("both see each other's floors, stand on them, and two wishes for one place gave one floor")


def floors(anna, bert, at):
    """Anna lays two floors. Bert takes one up, and then both want to lay it again at the same moment."""
    beside = [at[0] + 4000, at[1], at[2]]

    def planks():
        return sum(who.look()["bag"].get("plank", 0) for who in (anna, bert))

    def both_see(n):
        for who in (anna, bert):
            who.until(lambda s: len(of(s, "plank_floor")) == n, 20, f"sight of {n} floors")

    for who, aside in ((anna, 0), (bert, 4000)):
        who.go([at[0] + aside, at[2] - 4000], 1000)
    had = planks()
    for place in (at, beside):
        anna.do("Place", structure="plank_floor", pos=place, turn=0)
    both_see(2)
    need(planks() == had - 4, "two floors did not cost their planks")

    second = next(int(e) for e, t in bert.look()["things"].items() if t["kind"] == "plank_floor" and t["pos"] == beside)
    bert.do("Remove", entity=second)
    both_see(1)
    bert.until(lambda s: s["bag"].get("plank", 0) == 2, 10, "planks of the floor that was taken up")

    wishes = [(who, who.send("Place", structure="plank_floor", pos=beside, turn=0)) for who in (anna, bert)]
    refused = [why for who, wish in wishes if (why := who.answer(wish))]
    need(len(refused) == 1, f"two wishes for one place were answered with {refused}")
    both_see(2)
    need(planks() == had - 4, "planks were lost or came from nowhere")

    bert.go([at[0], at[2]], 500)
    top = at[1] + 200
    bert.until(lambda s: s["pos"][1] == top, 10, "floor under the feet")
    anna.until(lambda s: any(o["pos"][1] == top for o in s["others"]), 10, "sight of bert on the floor")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--connection", help="a name from tools/netsim/profiles.json")
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--folder", type=Path, help="an empty folder that is kept, with the world and the server's log")
    a = p.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        play(a.folder or Path(folder), build(), a.connection, a.seed)

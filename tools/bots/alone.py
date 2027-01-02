"""One player in the real world of the server, with nothing to wait for: hours pass in seconds.

    python3 tools/bots/alone.py [--until great_foundations] [--stage]

It gathers by hand and makes what hands can make. For the rest it has a workshop: one machine
of a kind, each with its own horse mill, which it loads and empties itself. So this measures no
good factory. It proves that the real rules let one player go from an empty bag to the end of
the first stage, and what that costs in hours when nothing is automated.
"""
import argparse
import json
import math
import subprocess
from collections import Counter

from real import ROOT, Broken, build
from standin import amounts, tables

SECOND, HOUR = 60, 216_000         # steps
FURTHEST = 300 * HOUR
LIES = 9 * SECOND                  # whoever is struck down gets up again within this
MOST_BY_HAND = 90                  # times one recipe is queued
KINDS = ("shaping_bench", "mill", "kiln", "joiner_bench", "weaving_shed", "hearth")
BENCHES = ("work_bench", "clay_hearth")   # small ones, for work by hand: they stand between the two rows of the workshop


class Alone:
    """The program with the world in it."""

    def __init__(self, programs, content=ROOT / "content/data", program="ff-alone", more=()):
        self.process = subprocess.Popen([programs / program, "--content", str(content), *map(str, more)],
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.step = 0

    def ask(self, **what):
        self.process.stdin.write(json.dumps(what) + "\n")
        self.process.stdin.flush()
        back = json.loads(self.process.stdout.readline() or '{"wrong": "the program ended"}')
        if isinstance(back, dict) and "wrong" in back:
            raise Broken(f"{what}: {back['wrong']}")
        return back

    def wait(self, steps, **until):
        back = self.ask(wait=int(steps), **({"until": until} if until else {}))
        self.step += back["waited"]
        if self.step > FURTHEST:
            raise Broken("this takes for ever")
        return back["so"]

    def close(self):
        self.process.kill()
        self.process.wait()


class Player:
    def __init__(self, world, data, name="anna", say=lambda what: None, team=0):
        self.w, self.d, self.say = world, data, say
        self.me = world.ask(join=name, team=team)["player"]
        seen = self.look()
        self.home, self.deposits = seen["pos"], seen["deposits"]
        self.goal, self.falls = None, 0         # where it went last and how near, and how often it was struck down
        self.kept, self.shop, self.time = Counter(), {}, Counter()
        mine = [r for r in data["recipes"].values() if r["stage"] == "settlement" and not r["id"].startswith("alt_")
                and (r.get("by_hand") or set(r["machines"]) & set(KINDS))]        # only machines this player has a place for
        mine.sort(key=lambda r: r["id"] == r["outputs"][0]["item"])               # the usual way last, so it is the one kept
        self.by_hand = {r["outputs"][0]["item"]: r for r in mine if r.get("by_hand")}
        # The main product of one recipe wins over the by-product of another.
        self.recipes = {o["item"]: r for main in (False, True) for r in mine for k, o in enumerate(r["outputs"]) if main == (k == 0)}

    # ---- hands and feet ----
    def look(self):
        return self.w.ask(player=self.me, look=True)

    def wish(self, what, **body):
        return self.w.ask(player=self.me, send=what, **body)["refused"]

    def do(self, what, **body):
        end = self.w.step + 300 * SECOND
        while (why := self.wish(what, **body)) == "Blocked" and what == "Place" and self.w.step < end:
            self.w.wait(10 * SECOND)        # another player may stand there; what was built twice stays in the way
        for _ in range(5):
            if not why or not self.back_after_a_fall(lies=why == "Busy"):
                break
            why = self.wish(what, **body)
        if why:
            raise Broken(f"{what} {body} was refused: {why}, standing at {self.look()['pos']}")
        if what == "Place":
            size = (self.d["machines"].get(body.get("machine")) or self.d["structures"][body["structure"]])["size_cm"]
            self.raise_outlines(5 * math.hypot(size[0], size[2]), body["pos"])

    def raise_outlines(self, half, at):
        """Walks to what was set out at `at`, fits the goods and hammers until it stands, and comes back. What
        others of the team have set out is theirs to raise: its goods are in their bags."""
        came, begin = self.look()["pos"], self.w.step
        mine = {e: p for e, p in self.look().get("outlines", {}).items() if (p[0], p[2]) == (at[0], at[2])}
        for outline, (x, _, z) in mine.items():
            end = self.w.step + 300 * SECOND
            for near in (None, half + 5000, half + 3500, half + 2000):          # beside it, not in the way of it
                if near:
                    self.go(x, z, near)
                while True:
                    why = self.wish("Raise", outline=int(outline))
                    if why == "Blocked" and self.w.step < end:
                        self.w.wait(10 * SECOND)        # another player may stand there
                        continue
                    if why:
                        break
                    self.w.wait(SECOND // 2)
                    if outline not in self.look()["outlines"]:
                        break
                if why == "Busy" and self.back_after_a_fall(lies=True):
                    continue
                if why not in ("TooFar", "Blocked"):
                    break
            if outline in self.look()["outlines"]:
                raise Broken(f"what was set out at {x}, {z} can't be raised: {why}, standing at {self.look()['pos']}")
            if self.look()["pos"] != came:
                self.go(came[0], came[2], 500)
            self.time["raising"] += self.w.step - begin

    def back_after_a_fall(self, lies=False):
        """Strays strike down who is outside at night, and that one wakes at home. Like a person it walks back
        to where it was. False: it was not struck down."""
        if lies:
            self.w.wait(LIES)
        pos = self.look()["pos"]
        if not self.goal or math.dist((pos[0], pos[2]), self.goal[:2]) <= self.goal[2] + 3000:
            return lies
        self.falls += 1
        self.go(*self.goal)
        return True

    def go(self, x, z, near=1500):
        begin, self.goal = self.w.step, (x, z, near)
        self.w.ask(player=self.me, walk=[x, z], near=near)
        if not self.w.wait(300 * SECOND, arrived=self.me):
            raise Broken(f"no way to {x}, {z}: stands at {self.look()['pos']}")
        self.w.wait(SECOND // 2)                # comes to a stand
        self.time["walking"] += self.w.step - begin

    def have(self, item):
        """What is in the bag and not put aside for something else."""
        return self.look()["bag"].get(item, 0) - self.kept[item]

    def obtain(self, item, n):
        if (short := n - self.have(item)) <= 0:
            return
        place = [d for d in self.deposits if d["item"] == item]
        if place:
            self.gather(min(place, key=self.far), short)
        elif item in self.by_hand and not self.is_better_in_shop(self.by_hand[item]):
            self.craft(self.by_hand[item], item, n)
        else:
            self.make(self.recipes[item], item, n)

    def arm(self, item):
        """Hands get logs and ore only with a tool in the bag. Makes the simplest one that does."""
        items, bag = self.d["items"], self.look()["bag"]
        if not (needs := items[item].get("by_tool")):
            return
        same = sorted((t for t in items.values() if t.get("tool", {}).get("kind") == needs["kind"]), key=lambda t: t["tool"]["level"])
        good = [t["id"] for t in same if t["tool"]["level"] >= needs["level"]]
        if any(bag.get(t) for t in good):
            return
        recipe, loose = self.by_hand[good[0]], {t["by_tool"]["without"]: t["id"] for t in items.values() if "by_tool" in t}
        for part, n in amounts(recipe["inputs"]).items():
            # What comes loose of a tree or rock while there is no tool for it.
            source = items.get(loose.get(part))
            if source and self.have(part) < n and not any(bag.get(t["id"]) for t in items.values() if t.get("tool", {}).get("kind") == source["by_tool"]["kind"]):
                places = [d for d in self.deposits if items[d["item"]].get("by_tool", {}).get("without") == part]
                self.gather(min(places, key=self.far), n - self.have(part), part)
        self.craft(recipe, good[0], 1)
        self.kept[good[0]] += 1                 # never handed in or built with

    def far(self, place):
        return abs(place["pos"][0] - self.home[0]) + abs(place["pos"][2] - self.home[2])

    def gather(self, place, n, loose=None):
        """`loose`: what comes off there without a tool, instead of what the place holds."""
        item, begin = loose or place["item"], None
        if not loose:
            self.arm(item)
        self.go(place["pos"][0], place["pos"][2], 3000)
        begin, want = self.w.step, self.look()["bag"].get(item, 0) + n
        self.do("Mine", deposit=place["id"])
        while not self.w.wait((n + 10) * 2 * SECOND, bag=[self.me, item, want]):
            if not self.back_after_a_fall():
                raise Broken(f"gathering {n} {item} takes too long: {self.look()['bag']}")
            self.do("Mine", deposit=place["id"])
        self.time["gathering"] += self.w.step - begin

    def with_inputs(self, recipe, times):
        """Everything for so many runs, put aside. Whoever calls this takes it from `kept` again."""
        needs = amounts(recipe["inputs"], times)
        for item, n in needs.items():
            self.obtain(item, n)
            self.kept[item] += n
        return needs

    def runs(self, recipe, item, n):
        each = amounts(recipe["outputs"])[item]
        return -(-(n - self.have(item)) // each)

    def craft(self, recipe, item, n):
        while (times := self.runs(recipe, item, n)) > 0:
            times = min(times, MOST_BY_HAND)
            needs = self.with_inputs(recipe, times)
            if kind := recipe.get("hand_at"):
                self.to_bench(kind)
            self.kept -= Counter(needs)
            begin, want = self.w.step, self.look()["bag"].get(item, 0) + times * amounts(recipe["outputs"])[item]
            self.do("CraftByHand", recipe=recipe["id"], times=times)
            end = self.w.step + times * recipe["duration_ms"] * 0.2 + 120 * SECOND
            while not self.w.wait(10 * SECOND, bag=[self.me, item, want]):
                if self.w.step < end:
                    if kind:
                        self.to_bench(kind)          # work at a bench waits for whoever was taken away from it
                    continue
                raise Broken(f"making {times} times {recipe['id']} by hand takes too long: {self.look()['bag']}")
            self.time["making by hand"] += self.w.step - begin

    # ---- the workshop ----
    def is_better_in_shop(self, recipe):
        return any(m in self.shop for m in recipe["machines"])

    def spot(self, kind):
        """Six places on the flat ground around the start: two beside each other, three behind each other."""
        x, y, z = self.home
        if kind in BENCHES:
            return [x - 8_000, y, z - 18_000 + 8_000 * BENCHES.index(kind)]
        k = KINDS.index(kind)
        return [x - 21_000 + 26_000 * (k % 2), y, z - 18_000 + 17_000 * (k // 2)]

    def standing(self, kind, spot=None):
        """(number, thing) of a machine of this kind that already stands, at `spot` if given. Or None."""
        for e, t in self.look()["things"].items():
            if t["kind"] == kind and (spot is None or (t["pos"][0], t["pos"][2]) == (spot[0], spot[2])):
                return int(e), t

    def place(self, kind, costs):
        """Pays for and places a machine at its spot, unless it stands there already, with whatever else `costs`
        names. Gives the numbers of the new things by their kind, the machine's among them."""
        for item, n in costs.items():
            self.obtain(item, n)
            self.kept[item] += n
        self.kept -= costs
        x, y, z = self.spot(kind)
        self.go(x + 2000, z - 8500)
        before = set(self.look()["things"])
        if there := self.standing(kind, (x, y, z)):     # also put up by whoever plays alongside
            return {kind: there[0]}
        self.do("Place", machine=kind, pos=[x, y, z], turn=0)
        return {t["kind"]: int(e) for e, t in self.look()["things"].items() if e not in before}

    def to_bench(self, kind):
        """Some things are made by hand only at their bench: puts one up if none stands, and goes to stand beside it."""
        if not self.standing(kind):
            self.place(kind, Counter(amounts(self.d["machines"][kind]["build_cost"])))
        x, _, z = self.standing(kind)[1]["pos"]
        half = self.d["machines"][kind]["size_cm"][2] * 5
        self.go(x + 2000, z - half - 1500, 700)

    def set_up(self, kind):
        machine, mill = self.d["machines"][kind], self.d["machines"]["horse_mill"]
        cost = Counter(amounts(mill["build_cost"])) + Counter({"plank": 10, "peg": 10})
        x, y, z = self.spot(kind)
        if not self.standing(kind, (x, y, z)):
            cost += Counter(amounts(machine["build_cost"]))
        mill_x = x + 10 * (machine["size_cm"][0] // 2 + 200 + mill["size_cm"][0] // 2)
        new = self.place(kind, cost)
        before = set(self.look()["things"])
        self.do("Place", machine="horse_mill", pos=[mill_x, y, z], turn=0)
        new.update({t["kind"]: int(e) for e, t in self.look()["things"].items() if e not in before})
        port = {k: next(i for i, p in enumerate(self.d["machines"][k]["ports"]) if p["id"] == name)
                for k, name in ((kind, "drive_2"), ("horse_mill", "drive"))}
        self.do("PlaceLine", transport="shaft_1", **{"from": [new["horse_mill"], port["horse_mill"]]}, to=[new[kind], port[kind]])
        self.shop[kind] = (new[kind], new["horse_mill"], [x, z], mill_x, machine["size_cm"][2] * 5)
        self.hours(f"{kind} stands")

    def make(self, recipe, item, n):
        kind = recipe["machines"][0]
        if kind not in self.shop:
            self.set_up(kind)
        machine, mill, (x, z), mill_x, half = self.shop[kind]
        while (times := self.runs(recipe, item, n)) > 0:
            seconds = recipe["duration_ms"] / 1000
            times = min(times, 40)
            needs = self.with_inputs(recipe, times)
            fuel = int(times * seconds / 6) + 3
            self.obtain("barley", fuel)
            self.kept -= Counter(needs)
            self.go((x + mill_x) / 2, z - half - 2500, 1000)
            self.w.ask(player=self.me, walk=[x + 2000, z - half - 1500], near=700)
            self.w.wait(20 * SECOND, arrived=self.me)
            begin = self.w.step
            self.empty(machine)
            self.do("SetRecipe", entity=machine, recipe=recipe["id"])
            left, out = dict(needs), amounts(recipe["outputs"], times)
            end = self.w.step + (times * seconds * 6 + 120) * SECOND
            while any(out.values()):
                if self.w.step > end:
                    raise Broken(f"{recipe['id']} does not get done: {self.look()['things'][str(machine)]}, left {left}, to come {out}")
                fuel -= self.put(mill, "barley", fuel)
                for i in left:
                    left[i] -= self.put(machine, i, left[i])
                self.w.wait(seconds * SECOND)
                for i, k in self.empty(machine, out).items():
                    out[i] = max(0, out[i] - k)
            self.time["at a machine"] += self.w.step - begin

    def put(self, entity, item, n):
        """As much of it as goes in."""
        done, part = 0, n
        while part > 0:
            why = self.wish("Put", entity=entity, item=item, amount=part)
            if why is None:
                done += part
                part = min(part, n - done)
            elif why == "NoRoom":
                part //= 2
            elif why in ("Busy", "TooFar") and self.back_after_a_fall(lies=why == "Busy"):
                pass                        # struck down: walked back to the machine
            else:
                raise Broken(f"putting {part} {item} into {entity}: {why}")
        return done

    def empty(self, entity, only=None):
        taken = {}
        for item, n in self.look()["things"][str(entity)].get("inside", {}).items():
            if only is None or item in only:
                self.do("Take", entity=entity, item=item, amount=n)
                taken[item] = n
        return taken

    # ---- a line that works by itself ----
    def port(self, kind, name):
        return next(i for i, p in enumerate(self.d["machines"][kind]["ports"]) if p["id"] == name)

    def plank_line(self):
        """Trees to planks in a chest, on the flat ground of the oaks. Gives the chest and the horse mill."""
        oaks = next(d for d in self.deposits if d["item"] == "oak_log")
        x, y, z = oaks["pos"]
        stands = {"foresters_lodge": (-3000, -4000), "shaping_bench": (-3000, 6000), "chest": (-3000, 12500), "horse_mill": (8500, -4000)}
        cost = Counter({"plank": 40, "peg": 20, "rope": 10})         # for belts and shafts
        for kind in stands:
            cost += Counter(amounts(self.d["machines"][kind]["build_cost"]))
        for item in sorted(cost, key=lambda i: i != "peg"):
            self.obtain(item, cost[item])
            self.kept[item] += cost[item]
        self.kept -= cost
        self.go(x + 2000, z + 1000, 700)
        before, made = set(self.look()["things"]), {}
        for kind, (east, north) in stands.items():
            self.do("Place", machine=kind, pos=[x + east, y, z + north], turn=0)
        for e, t in self.look()["things"].items():
            if e not in before:
                made[t["kind"]] = int(e)
        end = lambda kind, port: [made[kind], self.port(kind, port)]
        for a, b in (("foresters_lodge", "shaping_bench"), ("shaping_bench", "chest")):
            self.do("PlaceLine", transport="belt_1", **{"from": end(a, "belt_out_1")}, to=end(b, "belt_in_1"))
        self.do("PlaceLine", transport="shaft_1", **{"from": end("horse_mill", "drive")}, to=end("foresters_lodge", "drive_2"))
        west = x - 9500
        self.do("PlaceLine", transport="shaft_1", **{"from": end("foresters_lodge", "drive")}, to=end("shaping_bench", "drive"),
                via=[[west, y + 1500, z - 4000], [west, y + 1500, z + 6000]])
        self.do("SetRecipe", entity=made["shaping_bench"], recipe="plank")
        self.hours("the plank line stands")
        return made["chest"], made["horse_mill"], [x + 2000, z + 1000]

    def planks_a_minute(self, minutes=5):
        """What the line really makes, once it is full, with enough barley for the horse."""
        chest, mill, stand = self.plank_line()
        self.obtain("barley", 10 * (minutes + 4))
        self.go(*stand, 700)
        self.put(mill, "barley", 10 * (minutes + 4))
        inside = lambda: self.look()["things"][str(chest)].get("inside", {}).get("plank", 0)
        self.w.wait(120 * SECOND)
        had = inside()
        self.w.wait(minutes * 60 * SECOND)
        return (inside() - had) / minutes

    # ---- the plan ----
    def hours(self, what):
        self.say(f"{self.w.step / HOUR:6.2f} h  {what}")

    def unlock(self, unlock):
        while wants := self.w.ask(player=self.me, wants=unlock["id"]):
            self.give(wants, "GiveForUnlock", unlock=unlock["id"])
            if unlock["id"] in self.look()["unlocked"]:
                break
        self.hours(f"unlocked {unlock['id']}")

    def give(self, wants, what, **body):
        item, n = max(wants.items(), key=lambda w: (self.have(w[0]) >= min(w[1], 100), w[0]))
        n = min(n, 100)
        self.obtain(item, n)
        self.do(what, item=item, amount=n, **body)

    def play(self, until="great_foundations", stage=False):
        steps = sorted((u for u in self.d["unlocks"].values() if u["how"] == "milestone" and u["stage"] == "settlement"), key=lambda u: u["order"])
        while until not in (done := self.look()["unlocked"]):
            self.unlock(next(u for u in steps if u["id"] not in done and all(n in done for n in u.get("needs", ()))))
        while stage and "settlement" == stage and (wants := self.w.ask(player=self.me, wants=None)) and not self.over(wants):
            self.give(wants, "GiveForStage")
        if wrong := self.w.ask(check=True):
            raise Broken(f"items came from nowhere or were lost: {wrong}")

    def over(self, wants):
        """The next stage wants other things."""
        return not set(wants) <= set(amounts(self.d["stages"]["settlement"]["delivery"]))


def line(say=print):
    """Builds the plank line as soon as belts are unlocked. Gives planks a minute, and what the recipe promises."""
    world = Alone(build())
    try:
        player = Player(world, tables(ROOT / "content/data"), say=say)
        player.play("moving_goods")
        real, recipe = player.planks_a_minute(), player.recipes["plank"]
        if wrong := world.ask(check=True):
            raise Broken(f"items came from nowhere or were lost: {wrong}")
        return real, amounts(recipe["outputs"])["plank"] * 60_000 / recipe["duration_ms"]
    finally:
        world.close()


def play(until="great_foundations", stage=False, say=print):
    world = Alone(build())
    try:
        player = Player(world, tables(ROOT / "content/data"), say=say)
        player.play(until, "settlement" if stage else False)
        return world.step / HOUR, player
    finally:
        world.close()


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--until", default="great_foundations", help="the last unlock")
    p.add_argument("--stage", action="store_true", help="the great delivery of the first stage too")
    p.add_argument("--line", action="store_true", help="only build a line from trees to planks, and measure it")
    a = p.parse_args()
    if a.line:
        print("%.1f planks a minute, the recipe promises %.1f" % line())
        raise SystemExit
    hours, player = play(a.until, a.stage)
    print(f"done after {hours:.1f} hours: " + ", ".join(f"{what} {t / HOUR:.1f}" for what, t in player.time.most_common()))

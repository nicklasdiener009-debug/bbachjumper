"""A bot that plays the first two stages the way a player would: by hand first, then with lines of machines.

It knows only the content data and a client (client.py): what it sees and the commands it may
send. Every method that takes time is a generator that yields the number of ticks to wait.

A line makes one product from raw goods: one machine for every step, one belt to every
entrance, and a chest at the end. Long ways get posts in between. All machines share one
power network. Every by-product gets its own way out: solids are sold or burned, coal tar becomes pitch,
and dirty water is cleaned and used up by a coal engine.
"""
from collections import Counter

from standin import ASSUMED, TICKS, amounts, delivery, distance

HAND_LIMIT_S = 240          # more hand work than this for one product, and a line is worth it
FIRST_LINES = ["plank", "peg", "nail", "timber_beam", "iron_strap", "rope"]     # needed for every building
POWER_SHARE = 0.4           # power for this part of all machines, because they rarely all work
GAP_CM = 200
TIDY_AT = 34                 # full slots of 40 at which a bag is emptied
YARD_CM = 4200               # a square that stays free for the chests of all lines
KIT = {"plank": 200, "rope": 200, "peg": 50}         # of this much, for the belts and shafts of a whole line
LOAD = 28                    # slots of the bag for one trip with the price of an unlock
AT_ONCE = 6                 # machines whose materials are fetched in one go
BUILDS_MIN = 20             # what a long line takes to build
CROWD_CM = 150              # every machine nearby makes a building site this much less attractive


class Stuck(Exception):
    pass


class NoPlace(Stuck):
    """The map has no free ore place of a kind left."""


class Job:
    """A line under construction. Whoever carries on goes through the same steps, and gets the
    results of those that are done already."""

    def __init__(self, item, tree, owner):
        self.item, self.tree, self.owner = item, tree, owner
        self.done, self.at, self.trying = [], 0, None


class Team:
    """What the players of a team tell each other. It outlives a player who drops out."""

    def __init__(self, habits=()):
        # "yard": all lines end in one place, over long belts, once there is something to build it with.
        # "horse": everybody rides as soon as they may. "kit": take belts for a whole line along.
        self.habits = set(habits)
        self.yard = None
        self.moving = {}                     # chest that gets a belt to the yard or the market -> who lays it
        self.lines = {}                      # item -> chests at the end of its lines
        self.booked = set()                  # ore places that a line under construction will use
        self.jobs = []
        self.power = None                    # who builds a power station
        self.payer = None                    # who collects the price of the next unlock
        self.home = None
        self.players = set()
        self.stores = []                     # chests for whatever fills somebody's bag

    def left(self, name):
        """Somebody is gone: others may carry on with what they were doing."""
        for job in self.jobs:
            if job.owner == name:
                job.owner = None
        self.moving = {chest: who for chest, who in self.moving.items() if who != name}
        self.payer = None if self.payer == name else self.payer
        self.power = None if self.power == name else self.power


class StageBot:
    def __init__(self, client, data, stage, log=None, team=None):
        self.c, self.d, self.stage = client, data, stage
        self.log = log or (lambda *a: None)
        self.team = team or Team()
        self.team.left(client.name)          # what I did before a crash is up for grabs
        self.team.players.add(client.name)
        self.lines, self.booked = self.team.lines, self.team.booked
        self.crowded = set()                 # items for which the map has no room for one more line
        self.making = []                     # items whose line I am building right now
        self.job = None
        self.time = Counter()                # ticks spent on each kind of work
        self.refusals = Counter()
        self.raw = {r["item"]: r["id"] for r in data["resources"].values()}
        self.depths, self.known = {}, None

    # ---- seeing and doing ----
    @property
    def v(self):
        return self.c.view

    @property
    def bag(self):
        return self.v["me"]["bag"]

    def wait(self, ticks, why):
        self.time[why] += ticks
        yield ticks

    def do(self, do, **body):
        """Sends one command, waits for its answer and until the hands are free again."""
        number = self.c.send({"do": do, **body})
        while number not in self.c.answers:
            yield from self.wait(1, "answers")
        answer = self.c.answers.pop(number)
        if "refused" in answer:
            self.refusals[f"{do}: {answer['refused']}"] += 1
            return None
        done = answer["done"]
        until = done.get("ready") or done.get("arrives")
        if until:
            while (left := until - self.v["tick"]) > 0:
                yield from self.wait(left, "walking" if do == "Move" else "hands")
        return done

    def must(self, do, **body):
        done = yield from self.do(do, **body)
        if done is None:
            raise Stuck(f"{do} {body}: {list(self.refusals)[-1]}")
        return done

    def go(self, pos):
        for _ in range(3):
            if distance(self.v["me"]["pos"], pos) <= ASSUMED["reach_cm"] * 0.8:
                return
            yield from self.do("Move", to=[int(pos[0]) + 300, int(pos[1])])

    # ---- what the content says ----
    def is_open(self, kind, i):
        return f"{kind}/{i}" in self.v["open"]

    def recipe(self, item):
        """The open recipe for this item: its own one, else one that has it as a by-product."""
        makes = [r for r in self.d["recipes"].values() if self.is_open("recipes", r["id"]) and any(o["item"] == item for o in r["outputs"])
                 and not any(self.comes_from(s["item"], item) for s in r["inputs"])]
        return min(makes, key=lambda r: (r["id"] != item, r["outputs"][0]["item"] != item), default=None)

    def comes_from(self, other, item):
        """Can the other thing only be made with this item, such as a barrel filled with it?"""
        ways = [r for r in self.d["recipes"].values() if any(o["item"] == other for o in r["outputs"])]
        return bool(ways) and all(any(s["item"] == item for s in r["inputs"]) for r in ways)

    @staticmethod
    def makes(r, item):
        return next(o["amount"] for o in r["outputs"] if o["item"] == item)

    def liquid(self, item):
        return self.d["items"][item]["form"] != "solid"

    def depth(self, item):
        if self.known != len(self.v["open"]):            # new recipes, perhaps bought by a teammate
            self.known, self.depths = len(self.v["open"]), {}
        if item not in self.depths:
            r = None if item in self.raw else self.recipe(item)
            if r is None:
                return 0
            self.depths[item] = 1 + max(self.depth(s["item"]) for s in r["inputs"])
        return self.depths[item]

    def hand_seconds(self, item, n):
        """Hand work for n of an item from nothing, or None when it takes a machine."""
        if item in self.raw:
            return n * ASSUMED["gather_ticks"] / TICKS if self.d["items"][item]["form"] == "solid" else None
        r = self.recipe(item)
        if not r or not r.get("by_hand"):
            return None
        times = n / self.makes(r, item)
        parts = [self.hand_seconds(s["item"], s["amount"] * times) for s in r["inputs"]]
        return None if None in parts else times * r["duration_ms"] / 1000 + sum(parts)

    def machine_for(self, item):
        """(machine kind, recipe or None) that makes an item, if it can be built now."""
        if item in self.raw:
            kinds = [m for m in self.d["machines"].values() if self.raw[item] in m.get("extracts", ())]
            r = None
        else:
            r = self.recipe(item)
            kinds = [self.d["machines"][m] for m in r["machines"]] if r else []
        m = next((m for m in kinds if self.is_open("machines", m["id"])), None)
        return (m, r) if m else None

    def tree(self, item):
        """Everything needed for a line: {item, machine, recipe, parts}, or None."""
        found = self.machine_for(item)
        if not found:
            return None
        m, r = found
        parts = [self.tree(s["item"]) for s in r["inputs"]] if r else []
        return None if None in parts else {"item": item, "machine": m, "recipe": r, "parts": parts}

    def can_line(self, item):
        # Belts come with the first tools. These players hand-feed their first machines until Moving Goods all the same:
        # they can't yet keep a line's fire fed while they gather the price of the next step.
        return "moving_goods" in self.v["done"] and self.is_open("transports", "belt_1") \
            and self.is_open("machines", "chest") and item not in self.making and not self.is_made(item) \
            and self.tree(item) is not None

    def is_made(self, item):
        """Is somebody else building a line for it?"""
        return any(j.item == item and j.owner for j in self.team.jobs)

    @staticmethod
    def nodes(tree):
        for part in tree["parts"]:
            if "comes" not in part:
                yield from StageBot.nodes(part)
        yield tree

    def per_minute(self, tree):
        """What a line with one machine a step makes: the slowest step or belt decides."""
        def most(t):
            if not t["recipe"]:
                return min(3000 if self.liquid(t["item"]) else 60, t["machine"]["extract_per_min"])
            r = t["recipe"]
            cycles = 60000 / r["duration_ms"]
            for s, part in zip(r["inputs"], t["parts"]):
                cycles = min(cycles, most(part) / s["amount"])
            return min(3000 if self.liquid(t["item"]) else 60, cycles * self.makes(r, t["item"]))
        return most(tree)

    # ---- getting things ----
    def missing(self, needs):
        bag = self.bag
        return {i: n - bag.get(i, 0) for i, n in needs.items() if bag.get(i, 0) < n}

    def obtain(self, needs):
        """Gets everything into the bag at once, by whatever way is quickest."""
        for _ in range(10000):
            short = self.missing(needs)
            if not short:
                return
            yield from self.tidy(needs)
            # The most complex first, because making it uses up the simple ones.
            for item in sorted(short, key=lambda i: (-self.depth(i), i)):
                if (yield from self.get(item, short[item])):
                    break
            else:
                yield from self.keep_going()
                yield from self.wait(5 * TICKS, "waiting for lines")
        raise Stuck(f"could not get {needs}")

    def full_slots(self):
        return sum(-(-n // self.d["items"][i]["stack"]) for i, n in self.bag.items())

    def tidy(self, keep):
        """Puts away what is not needed now when the bag is nearly full. Somebody who drops out
        often collects a lot of parts for work that others have finished."""
        if self.full_slots() < TIDY_AT:
            return
        for item, n in sorted(self.bag.items(), key=lambda x: (x[0] not in self.lines, x)):
            if item in keep or self.full_slots() < TIDY_AT - 8:
                continue
            for chest in [*self.lines.get(item, ()), *self.team.stores]:
                yield from self.go(self.v["things"][chest]["pos"])
                if (yield from self.do("Put", thing=chest, item=item, amount=n)):
                    break
            else:
                cost = amounts(self.d["machines"]["chest"]["build_cost"])
                if self.is_open("machines", "chest") and not self.missing(cost):
                    self.team.stores.append((yield from self.build("chest", [self.home])))

    def get(self, item, n):
        """One step towards n more of an item. False when only waiting helps."""
        for chest in self.team.stores:
            if have := self.v["things"][chest]["store"].get(item, 0):
                yield from self.go(self.v["things"][chest]["pos"])
                if (yield from self.do("Take", thing=chest, item=item, amount=min(n, have))):
                    return True
        chests = self.lines.get(item, [])
        stock = {c: self.v["things"][c]["store"].get(item, 0) for c in chests}
        if chests and sum(stock.values()) >= min(n, 50 * len(chests)):
            chest = max(stock, key=stock.get)
            yield from self.go(self.v["things"][chest]["pos"])
            extra = 100 if item in FIRST_LINES else 0
            return bool((yield from self.do("Take", thing=chest, item=item, amount=n + extra)))
        seconds = self.hand_seconds(item, n)
        # Building a line pays only for things that are needed often or in numbers.
        if not chests and not self.making and seconds is not None and seconds > HAND_LIMIT_S and self.can_line(item) or not chests and seconds is None and self.can_line(item):
            yield from self.build_line(item)
            return True
        if chests and (seconds is None or seconds > 60 * (n - sum(stock.values())) / self.per_minute(self.tree(item)) / len(chests)):
            return False
        if seconds is None:
            if self.is_made(item) and item not in self.making:
                return False
            raise Stuck(f"no way to get {item}")
        if item in self.raw:
            yield from self.gather(item, n)
            return True
        r = self.recipe(item)
        times = min(-(-n // self.makes(r, item)), 50)
        cost = amounts(r["inputs"], times)
        yield from self.obtain(cost)
        yield from self.do("CraftByHand", recipe=r["id"], times=times)
        return True

    def gather(self, item, n):
        here = self.v["me"]["pos"]
        spots = [p for p in self.v["places"].values() if p["resource"] == self.raw[item] and p["taken"] is None]
        if not spots:
            raise Stuck(f"no free place with {item}")
        spot = min(spots, key=lambda p: (distance(p["pos"], here), p["id"]))
        yield from self.go(spot["pos"])
        yield from self.do("Mine", place=spot["id"], amount=min(n, 50))

    # ---- building ----
    def free_spot(self, spec, ends):
        """The free place nearest to the given points, first close by, then
        against other machines, then further away."""
        for far, step, gap in ((6000, 200, GAP_CM), (6000, 100, 20), (20000, 500, GAP_CM), (60000, 1000, GAP_CM)):
            if spot := self.free_within(spec, ends, far, step, gap):
                return spot
        raise Stuck(f"no free place to build a {spec['id']}")

    def free_within(self, spec, ends, far, step, gap):
        w, _, d = spec["size_cm"]
        cx, cz = (sum(e[k] for e in ends) // len(ends) // 100 * 100 for k in (0, 1))
        boxes = [t["box"] for t in self.v["things"].values() if "box" in t]
        boxes += [(p["pos"][0] - 600, p["pos"][0] + 600, p["pos"][1] - 600, p["pos"][1] + 600) for p in self.v["places"].values() if p["taken"] is None]
        if self.team.yard and spec["id"] != "chest":
            x, z = self.team.yard
            boxes.append((x - YARD_CM // 2, x + YARD_CM // 2, z - YARD_CM // 2, z + YARD_CM // 2))
        boxes = [b for b in boxes if b[0] < cx + far + w and b[1] > cx - far - w and b[2] < cz + far + d and b[3] > cz - far - d]
        steps = range(-far, far + 1, step)
        spots = sorted(((max(distance((cx + a, cz + b), e) for e in ends), cx + a, cz + b) for a in steps for b in steps))
        for _, x, z in spots:
            x0, x1, z0, z1 = x - w // 2 - gap, x + w // 2 + gap, z - d // 2 - gap, z + d // 2 + gap
            if all(x1 <= b[0] or b[1] <= x0 or z1 <= b[2] or b[3] <= z0 for b in boxes):
                return [x, z]
        return None

    def build(self, kind, ends=None, pos=None):
        spec = self.d["machines"][kind]
        job = self.job
        if job and job.trying:               # was it built just before somebody dropped out?
            for i, t in self.v["things"].items():
                if (t["kind"], t.get("pos")) == job.trying and kind == t["kind"] and pos in (None, t["pos"]):
                    job.trying = None
                    return i
        yield from self.obtain(amounts(spec["build_cost"]))
        for _ in range(5):
            spot = pos or self.free_spot(spec, ends)
            yield from self.go(spot)
            if job:
                job.trying = (kind, spot)
            done = yield from self.do("Place", kind=kind, pos=spot)
            if job:
                job.trying = None
            if done:
                return done["id"]
            # A teammate took the spot, or the last planks: look again.
            yield from self.obtain(amounts(spec["build_cost"]))
        raise Stuck(f"could not place {kind}: {self.refusals}")

    def port_at(self, thing, port):
        t = self.v["things"][thing]
        q = next(q for q in self.d["machines"][t["kind"]]["ports"] if q["id"] == port)
        return [t["pos"][0] + q["pos_cm"][0], t["pos"][1] + q["pos_cm"][2]]

    def ports(self, thing, kind, flow):
        return [q["id"] for q in self.d["machines"][self.v["things"][thing]["kind"]]["ports"] if q["kind"] == kind and q["flow"] == flow]

    def lay(self, kind, a, b):
        spec = self.d["transports"][kind]
        if any(t.get("ends") == [list(a), list(b)] for t in self.v["things"].values()):
            return                           # laid just before somebody dropped out
        xa, xb = self.port_at(*a), self.port_at(*b)
        long = abs(xa[0] - xb[0]) + abs(xa[1] - xb[1])
        cost = amounts(spec["build_cost"], max(1, -(-long // spec["cost_per_cm"])))
        if "kit" in self.team.habits and self.missing(cost) and self.full_slots() < 25:
            cost = {i: max(n, KIT[i]) if self.stock(i) > 2 * KIT.get(i, 10 ** 9) else n for i, n in cost.items()}
        yield from self.obtain(cost)
        yield from self.go(xb)
        # Posts where it is longer than one stretch may be: first along x, then along z.
        posts, stretch = [], spec.get("max_length_cm", 10 ** 9)
        for far in range(stretch, long, stretch):
            along = min(far, abs(xa[0] - xb[0]))
            posts.append([xa[0] + (along if xb[0] > xa[0] else -along), xa[1] + (far - along if xb[1] > xa[1] else along - far)])
        yield from self.must("Place", kind=kind, path=[list(a), *posts, list(b)])

    def belt(self, a, b, kind="belt_1"):
        yield from self.lay(kind, a, b)

    def carry(self, item, a, b):
        """A belt for a solid, a pipe for a liquid."""
        yield from self.belt(a, b, "pipe_1" if self.liquid(item) else "belt_1")

    def exit_of(self, node, item=None):
        """The port at which a machine of a line gives an item."""
        item = item or node["item"]
        kind = "pipe" if self.liquid(item) else "belt"
        made = [o["item"] for o in node["recipe"]["outputs"]] if node["recipe"] else [item]
        same = [i for i in made if self.liquid(i) == self.liquid(item)]
        return node["id"], self.ports(node["id"], kind, "out")[same.index(item)]

    def on_power(self):
        out = set()
        for t in self.v["things"].values():
            if "ends" in t and self.d["transports"][t["kind"]]["kind"] == "shaft":
                out |= {e[0] for e in t["ends"]}
        return out

    def join_power(self, thing):
        """A shaft to the nearest machine that has power already."""
        me = self.port_at(thing, "drive")
        others = [i for i in self.on_power() if i != thing]
        others = others or [i for i, t in self.v["things"].items() if i != thing and self.d["machines"].get(t["kind"], {}).get("kind") == "generator"]
        near = min(others, key=lambda i: (distance(self.port_at(i, "drive"), me), i))
        yield from self.lay("shaft_1", (near, "drive"), (thing, "drive"))

    def capacity(self):
        """(power of all generators, power of all machines)"""
        have = use = 0
        joined = self.on_power()
        for i, t in self.v["things"].items():
            if i not in joined:
                continue
            m = self.d["machines"].get(t["kind"], {})
            have += m.get("generates_w", 0) if t["kind"] != "coal_engine" else 0        # those run only now and then
            use += m.get("power_w", 0)
        return have, use

    def ensure_power(self, more):
        """Only one of the team builds power at a time, else each starts a network of its own."""
        while True:
            have, use = self.capacity()
            if have and have >= POWER_SHARE * (use + more):
                return
            if self.team.power is None:
                self.team.power = self.c.name
                yield from self.more_power(more)
                self.team.power = None
                return
            if self.team.power == self.c.name:
                yield from self.more_power(more)
                return
            yield from self.wait(5 * TICKS, "waiting for others")

    def more_power(self, more):
        while True:
            have, use = self.capacity()
            if have and have >= POWER_SHARE * (use + more):
                return
            wheel = self.d["machines"]["water_wheel"]
            easy = all(i in self.lines or self.hand_seconds(i, 1) is not None for i in amounts(wheel["build_cost"]))
            mill = self.d["machines"]["windmill"]
            if self.is_open("machines", "windmill") and all(i in self.lines for i in amounts(mill["build_cost"])):
                yield from self.join_power((yield from self.build("windmill", [self.home])))
                continue
            rivers = [p for p in self.v["places"].values() if p["resource"] == "river" and p["taken"] is None]
            if self.is_open("machines", "water_wheel") and easy and rivers and have:
                spot = min(rivers, key=lambda p: (distance(p["pos"], self.home), p["id"]))
                yield from self.join_power((yield from self.build("water_wheel", pos=spot["pos"])))
            else:
                yield from self.horse_power()

    def horse_power(self):
        """A barley field that feeds one horse mill, which drives the field and more."""
        fields = [p for p in self.v["places"].values() if p["resource"] == self.raw["barley"] and p["taken"] is None and p["id"] not in self.booked]
        if not fields:
            raise Stuck("no barley field left for power")
        spot = min(fields, key=lambda p: (distance(p["pos"], self.home), p["id"]))
        self.booked.add(spot["id"])
        first = not self.on_power()
        farm = yield from self.build("farmstead", pos=spot["pos"])
        mill = yield from self.build("horse_mill", [spot["pos"]])
        yield from self.join_power(farm)
        if not first:
            yield from self.join_power(mill)
        yield from self.belt((farm, "belt_out_1"), (mill, "belt_in_1"))
        yield from self.feed(mill)

    def feed(self, mill):
        yield from self.obtain({"barley": 15})
        yield from self.go(self.v["things"][mill]["pos"])
        yield from self.do("Put", thing=mill, item="barley", amount=15)

    def keep_going(self):
        """Starts the horses again when the whole network has come to a stop."""
        mills = [t for t in self.v["things"].values() if t["kind"] == "horse_mill"]
        if mills and not any(t["busy"] or t["in"] for t in mills) and not any(t["kind"] == "water_wheel" for t in self.v["things"].values()):
            self.log("power had stopped", self.v["tick"])
            yield from self.feed(mills[0]["id"])

    def choose_places(self, tree):
        """Books an ore place for every extractor, and says where they are."""
        places = self.find_places(tree)
        self.booked |= set(places)
        return [self.v["places"][p]["pos"] for p in places]

    def find_places(self, tree):
        """The nearest free ore place for every extractor, around the best middle. Books nothing."""
        leaves = [n for n in self.nodes(tree) if not n["recipe"]]
        boxes = [t["box"] for t in self.v["things"].values() if "box" in t]
        free = []
        for p in self.v["places"].values():
            m = next((n["machine"] for n in leaves if p["taken"] is None and p["id"] not in self.booked and self.raw[n["item"]] == p["resource"]), None)
            if m:
                (x, z), (w, _, d) = p["pos"], m["size_cm"]
                if all(x + w // 2 <= b[0] or b[1] <= x - w // 2 or z + d // 2 <= b[2] or b[3] <= z - d // 2 for b in boxes):
                    free.append(p)
        best = None
        for middle in [p["pos"] for p in free if p["resource"] == self.raw[leaves[0]["item"]]]:
            # Every line gets room of its own: a crowded place counts as further away.
            crowd = sum(abs(b[0] - middle[0]) < 5000 and abs(b[2] - middle[1]) < 5000 for b in boxes)
            used, total = {}, distance(middle, self.home) * 0.3 + crowd * CROWD_CM
            for k, leaf in enumerate(leaves):
                spots = [p for p in free if p["resource"] == self.raw[leaf["item"]] and p["id"] not in used.values()]
                if not spots:
                    raise NoPlace(f"no free place left with {leaf['item']}")
                spot = min(spots, key=lambda p: (distance(p["pos"], middle), p["id"]))
                used[k] = spot["id"]
                total += distance(spot["pos"], middle)
            if best is None or total < best[0]:
                best = (total, used)
        if best is None:
            raise NoPlace(f"no free place left with {leaves[0]['item']}")
        return [best[1][k] for k in range(len(leaves))]

    def once(self, step):
        """Does one step of the line, or gives its result if it was done before."""
        job, k = self.job, self.job.at
        job.at += 1
        if k == len(job.done):
            job.done.append((yield from step))
        return job.done[k]

    @staticmethod
    def quick(decide):
        """A decision as a step, so that it stays the same for whoever carries on."""
        return decide()
        yield

    def build_line(self, item):
        started = self.v["tick"]
        job = next((j for j in self.team.jobs if j.item == item and not j.owner), None)
        if job is None:
            job = Job(item, self.tree(item), self.c.name)
            self.team.jobs.append(job)
        job.owner, job.at = self.c.name, 0
        before, self.job = self.job, job
        self.making.append(item)
        tree = job.tree
        nodes = list(self.nodes(tree))
        yield from self.ensure_power(sum(n["machine"].get("power_w", 0) for n in nodes))
        try:
            yield from self.build_tree(tree)
        except NoPlace:
            # Somebody else, or the power for this line, took the last ones since `room_for_another` looked.
            if job.done or not self.lines.get(item):
                raise
            self.team.jobs.remove(job)
            self.making.remove(item)
            self.job = before
            self.no_room(item)
            return
        yard = yield from self.once(self.quick(lambda: self.team.yard))
        chest = yield from self.once(self.build("chest", [yard or self.port_at(*self.exit_of(tree))]))
        yield from self.once(self.belt(self.exit_of(tree), (chest, "belt_in_1")))
        self.lines.setdefault(item, []).append(chest)
        self.team.jobs.remove(job)
        self.making.remove(item)
        self.job = before
        self.log(f"line for {item}: {len(nodes)} machines, {self.per_minute(tree):.0f} a minute, built in {(self.v['tick'] - started) / TICKS / 60:.0f} min", self.v["tick"])

    def build_tree(self, tree):
        """Builds and joins all machines of a tree, with a way out for every by-product."""
        nodes = list(self.nodes(tree))
        places = iter((yield from self.once(self.quick(lambda: self.choose_places(tree) if any(not n["recipe"] for n in nodes) else []))))
        spot_of = {id(n): next(places) for n in nodes if not n["recipe"]}
        extras = []
        for k, n in enumerate(nodes):
            if k % AT_ONCE == 0:         # the materials for all of them together would not fit in the bag
                cost = Counter()
                for m in nodes[k:k + AT_ONCE]:
                    cost.update(amounts(m["machine"]["build_cost"]))
                yield from self.once(self.obtain(cost))
            if n["recipe"]:
                n["id"] = yield from self.once(self.build(n["machine"]["id"], [self.port_at(*self.exit_of(p)) for p in n["parts"] if "id" in p]
                                             + ([self.port_at(*n["near"])] if "near" in n else []) or [self.home]))
                if self.v["things"][n["id"]]["recipe"] != n["recipe"]["id"]:
                    yield from self.go(self.v["things"][n["id"]]["pos"])
                    yield from self.must("SetRecipe", machine=n["id"], recipe=n["recipe"]["id"])
                entrances = {k: iter(self.ports(n["id"], k, "in")) for k in ("belt", "pipe")}
                for part in n["parts"]:
                    port = next(entrances["pipe" if self.liquid(part["item"]) else "belt"])
                    if "comes" in part:
                        part["comes"] = (n["id"], port)          # whoever asked for this tree connects it
                    else:
                        yield from self.once(self.carry(part["item"], self.exit_of(part), (n["id"], port)))
                extras += [(n, o["item"]) for o in n["recipe"]["outputs"] if o["item"] != n["item"]]
            else:
                n["id"] = yield from self.once(self.build(n["machine"]["id"], pos=spot_of[id(n)]))
            yield from self.once(self.join_power(n["id"]))
        for n, item in extras:
            yield from self.get_rid(n, item)

    def get_rid(self, node, item):
        """A way out for a by-product, so that it never stops the line."""
        out = self.exit_of(node, item)
        opened = yield from self.once(self.quick(lambda: frozenset(self.v["open"])))
        for by, more in (("coal_tar", "pitch"), ("heavy_oil", "heavy_oil_boil"), ("dirty_water", "settled_water")):
            r = self.d["recipes"][more]
            if item == by and f"recipes/{more}" in opened:
                other = yield from self.once(self.quick(lambda r=r, by=by: [self.tree(s["item"]) for s in r["inputs"] if s["item"] != by]))
                given = {"item": by, "comes": None, "recipe": None, "machine": None, "parts": []}
                m = self.d["machines"][r["machines"][0]]
                after = {"item": r["outputs"][0]["item"], "machine": m, "recipe": r, "parts": [*other, given], "near": out}
                yield from self.ensure_power(m["power_w"])
                yield from self.build_tree(after)
                yield from self.once(self.carry(by, out, given["comes"]))
                yield from self.use_up(after)
                return
        if self.liquid(item):
            tank = yield from self.once(self.build("cistern", [self.port_at(*out)]))
            yield from self.once(self.carry(item, out, (tank, "pipe_in_1")))
        elif "machines/market_hall" in opened and "value" in self.d["items"][item]:
            hall = yield from self.once(self.build("market_hall", [self.port_at(*out)]))
            yield from self.once(self.belt(out, (hall, "belt_in_1")))
        elif burner := next((m for m in self.d["machines"].values() if f"machines/{m['id']}" in opened and not m.get("needs")
                             and any(f["item"] == item for f in m.get("fuels", ()))), None):
            mill = yield from self.once(self.build(burner["id"], [self.port_at(*out)]))      # chaff feeds horses
            yield from self.once(self.belt(out, (mill, "belt_in_1")))
            yield from self.once(self.join_power(mill))
        else:
            chest = yield from self.once(self.build("chest", [self.port_at(*out)]))
            yield from self.once(self.belt(out, (chest, "belt_in_1")))

    def use_up(self, node):
        """The end of a by-product's way: water drives an engine, the rest is sold."""
        if node["item"] != "water":
            yield from self.get_rid(node, node["item"])
            return
        coal = yield from self.once(self.quick(lambda: self.tree("coal")))
        yield from self.ensure_power(coal["machine"]["power_w"])
        yield from self.build_tree(coal)
        engine = yield from self.once(self.build("coal_engine", [self.port_at(*self.exit_of(coal)), self.port_at(*self.exit_of(node))]))
        yield from self.once(self.belt(self.exit_of(coal), (engine, "belt_in_1")))
        yield from self.once(self.carry("water", self.exit_of(node), (engine, "pipe_in_1")))
        yield from self.once(self.join_power(engine))

    # ---- the plan ----
    def run(self):
        if self.team.home is None:
            self.team.home = list(self.v["me"]["pos"])
        self.home = self.team.home
        while self.v["me"]["busy"] > self.v["tick"]:         # my hands still finish what I began before I dropped out
            yield from self.wait(20, "hands")
        steps = sorted((u for u in self.d["unlocks"].values() if u["how"] == "milestone" and u["stage"] == self.stage), key=lambda u: u["order"])
        while left := [u for u in steps if u["id"] not in self.v["done"]]:
            u = next(u for u in left if all(n in self.v["done"] for n in u.get("needs", ())))
            yield from self.first_lines()
            yield from self.better_ways()
            yield from self.sell_leftovers()
            if self.team.payer not in (None, self.c.name):
                yield from self.help(left)
                continue
            self.team.payer = self.c.name
            yield from self.obtain(self.one_load(amounts(u["cost"]), self.v["paid"].get(u["id"], {})))
            if ((yield from self.do("BuyUnlock", unlock=u["id"])) or {}).get("unlocked"):
                self.log(f"unlocked {u['id']}", self.v["tick"])
            self.team.payer = None
        want = delivery(self.d, self.stage, self.v["delivery_pct"])
        while self.stage not in self.v["stages_done"]:
            short = self.short(want)
            while item := self.too_few(short):
                yield from self.build_line(item)
            short = self.short(want)
            if not short:
                continue
            # Everybody carries what there is most of; a teammate may have brought the rest meanwhile.
            item = max(short, key=lambda i: (self.stock(i) + self.bag.get(i, 0), i))
            n = min(short[item], 50)
            if self.bag.get(item, 0) < n and not (yield from self.get(item, n - self.bag.get(item, 0))):
                yield from self.keep_going()
                yield from self.wait(20 * TICKS, "waiting for lines")
                continue
            if have := self.bag.get(item, 0):
                yield from self.do("Deliver", stage=self.stage, item=item, amount=min(short[item], have))
        self.log("stage finished", self.v["tick"])

    def sell_leftovers(self):
        """By-products of the first lines went into chests, because there was no market yet. Such a chest
        is full one day, and then its line stops. From there they go to the market now."""
        if not self.is_open("machines", "market_hall"):
            return
        ends = {chest for chests in self.lines.values() for chest in chests}
        fed = {t["ends"][1][0] for t in self.v["things"].values() if "travel" in t}
        empties = {t["ends"][0][0] for t in self.v["things"].values() if "travel" in t}
        for chest in sorted(fed - ends - empties - set(self.team.moving)):
            t = self.v["things"][chest]
            if t["kind"] == "chest" and t["store"] and all("value" in self.d["items"][i] for i in t["store"]):
                self.team.moving[chest] = self.c.name
                hall = yield from self.build("market_hall", [t["pos"]])
                yield from self.belt((chest, "belt_out_1"), (hall, "belt_in_1"))
                del self.team.moving[chest]

    def better_ways(self):
        """A horse, and a goods yard in which every line ends, those that stand already too."""
        horse = next((t for t in self.d["transports"].values() if t["kind"] == "mount" and self.is_open("transports", t["id"])), None)
        if "horse" in self.team.habits and horse and not self.v["me"].get("rides"):
            yield from self.obtain(amounts(horse["build_cost"]))
            yield from self.must("Place", kind=horse["id"])
            self.log("rides", self.v["tick"])
        if "yard" not in self.team.habits or "splitting_and_joining" not in self.v["done"]:
            return
        if self.team.yard is None:
            square = {"id": "yard", "size_cm": [YARD_CM, 0, YARD_CM]}
            try:
                self.team.yard = self.free_spot(square, [self.home])
            except Stuck:
                self.team.habits.discard("yard")
                self.log("no room left for a goods yard", self.v["tick"])
                return
        # Looks again every time, because somebody may have dropped out halfway through moving.
        for item in sorted(self.lines):
            for k, old in list(enumerate(self.lines[item])):
                if distance(self.v["things"][old]["pos"], self.team.yard) <= YARD_CM or old in self.team.moving:
                    continue
                self.team.moving[old] = self.c.name
                new = yield from self.build("chest", [self.team.yard])
                yield from self.belt((old, "belt_out_1"), (new, "belt_in_1"))
                self.lines[item][k] = new
                del self.team.moving[old]
                self.log(f"{item} now ends in the goods yard", self.v["tick"])

    def one_load(self, cost, paid):
        """As much of what is still to be paid as goes into the bag beside the rest."""
        load, room = {}, LOAD
        for item, n in cost.items():
            stack = self.d["items"][item]["stack"]
            n = min(n - paid.get(item, 0), room * stack)
            if n > 0:
                load[item] = n
                room -= -(-n // stack)
        return load

    def short(self, want):
        got = self.v["delivered"].get(self.stage, {})
        return {i: n - got.get(i, 0) for i, n in want.items() if n > got.get(i, 0)}

    def too_few(self, short):
        """Something to deliver that is worth one more line. Side by side they make everything in about two hours, for a
        team in less, and a line has to save more time than it takes to build."""
        hands = len(self.team.players)
        for item, n in short.items():
            alone, lines = n / self.per_minute(self.tree(item)), self.count_lines(item)       # minutes of one line
            enough = lines >= min(3 * hands, alone / 120 * hands) or alone / lines - alone / (lines + 1) < BUILDS_MIN \
                if lines else False
            if lines and (enough or "lean" in self.team.habits):
                continue
            if self.room_for_another(item):
                return item
        return None

    def count_lines(self, item):
        """Lines that work, and those that somebody builds."""
        return len(self.lines.get(item, ())) + sum(j.item == item and j.owner is not None for j in self.team.jobs)

    def room_for_another(self, item):
        """Without free places for one more line, the lines that stand already have to do."""
        if not self.count_lines(item):
            return True
        if item not in self.crowded:
            try:
                self.find_places(self.tree(item))
                return True
            except NoPlace:
                self.no_room(item)
        return False

    def no_room(self, item):
        self.crowded.add(item)
        self.log(f"no places left for another line of {item}", self.v["tick"])

    def help(self, steps):
        """What to do while a teammate collects the price of the next unlock: build lines for the ones after it."""
        for u in steps:
            for item, n in amounts(u["cost"]).items():
                if item not in self.lines and self.can_line(item):
                    seconds = self.hand_seconds(item, n)
                    if seconds is None or seconds > HAND_LIMIT_S:
                        yield from self.build_line(item)
                        return
        # Then for the stage itself, so that they fill their chests meanwhile.
        want = self.short(delivery(self.d, self.stage, self.v["delivery_pct"]))
        if item := self.too_few({i: n for i, n in want.items() if i in self.lines}):
            yield from self.build_line(item)
            return
        yield from self.keep_going()
        yield from self.wait(5 * TICKS, "waiting for others")

    @classmethod
    def through(cls, client, data, stages, log=None, team=None):
        """One player who plays these stages one after the other and keeps the lines."""
        team = team or Team()
        for stage in stages:
            if stage not in client.view["stages_done"]:
                yield from cls(client, data, stage, log, team).run()

    def stock(self, item):
        return sum(self.v["things"][c]["store"].get(item, 0) for c in self.lines.get(item, ()))

    def first_lines(self):
        for item in FIRST_LINES:
            if item not in self.lines and self.can_line(item):
                yield from self.build_line(item)

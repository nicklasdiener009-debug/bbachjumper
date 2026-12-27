"""One player builds a factory for the first great delivery by the real rules of the server.

    python3 tools/bots/works.py

All unlocks come from the workshop of `alone.py`. Then every recipe of the delivery gets a cell:
a chest for each ingredient, belts, the machine, a belt, a chest. Machines stand in rows, and a
few of them share one horse mill through shafts. Extractors stand on the ore. The player walks
round, carries goods from chest to chest and brings barley to the horses.
"""
import json
from collections import Counter
from itertools import groupby

from alone import HOUR, SECOND, Alone, Player
from real import ROOT, Broken, build
from standin import amounts, tables

M = 1000
PITCH = 13 * M                              # from one machine of a row to the next
ROWS = (-36 * M, -12 * M, 12 * M, 36 * M)   # north of the start; the aisles are 12 m beside them
FIRST, SLOTS = 36 * M, 7                    # east and west of the start, where the workshop is
CORRIDOR = 27_500
MILL_W = 20_000
LOAD = 1                                    # times what a mill can turn. With more it strains, and its pin breaks
BARLEY = 700                                # with less than this the player harvests by hand
FEED_S = 1200                               # so long a cell can go on with what one visit brings
BAG_SLOTS = 40
MOST_CARRIED = 300                          # of one ingredient
RAW = {"oak_log": "foresters_lodge", "flax": "farmstead", "barley": "farmstead", "iron_ore": "mine_head_1",
       "limestone": "mine_head_1", "clay": "mine_head_1", "sand": "mine_head_1"}


class Cell:
    def __init__(self, recipe, runs):
        self.recipe, self.runs = recipe, runs           # how often this cell works in all
        self.fed = dict.fromkeys(amounts(recipe["inputs"]), 0)
        self.chests, self.outs = {}, []
        self.front = self.back = None                   # where to stand for the ingredients and for the products


class Works(Player):
    raw, rows_z = RAW, ROWS

    # ---- what is needed ----
    def needs(self, delivery):
        """How often each recipe has to run for the delivery."""
        made, runs = Counter(), {}

        def add(item, n):
            made[item] += n
            if item in self.raw:
                return
            recipe = self.recipes[item]
            each = amounts(recipe["outputs"])[item]
            before = runs.get(recipe["id"], 0)
            runs[recipe["id"]] = max(before, -(-made[item] // each))
            for i, k in amounts(recipe["inputs"], runs[recipe["id"]] - before).items():
                add(i, k)

        for item, n in delivery.items():
            add(item, n)
        return runs, made

    def plan(self, runs, hours):
        """Groups of cells that share a horse mill, each with at most LOAD times what it can turn."""
        cells = []
        for name, n in runs.items():
            recipe = self.d["recipes"][name]
            count = -(-n * recipe["duration_ms"] // int(hours * 36_000 * self.speed(recipe["machines"][0])))
            for k in range(count):
                cells.append(Cell(recipe, n // count + (k < n % count)))
        watts = lambda c: self.watts(c.recipe["machines"][0], self.speed(c.recipe["machines"][0]))
        groups = []
        for cell in sorted(cells, key=watts, reverse=True):
            group = next((g for g in groups if len(g) < SLOTS - 1 and sum(map(watts, g)) + watts(cell) <= LOAD * MILL_W), None)
            if group is None:
                groups.append(group := [])
            group.append(cell)
        return groups

    def rows(self, groups):
        """Which group goes where: a list of (side, row, first slot), a mill after every group."""
        strips = []                                     # slots beside each other that are flat enough for a mill
        for z in sorted(self.rows_z, key=abs):
            for side in (1, -1):
                flat = [k for k in range(SLOTS) if self.is_flat(self.first_slot(side) + k * PITCH, self.home[2] + z)]
                strips += [[side, z, [k for _, k in run]] for _, run in groupby(enumerate(flat), lambda p: p[1] - p[0])]
        places = []
        for g in sorted(groups, key=len, reverse=True):
            strip = next((s for s in strips if len(s[2]) > len(g)), None)
            if strip is None:
                raise Broken("not enough room for all cells")
            places.append((g, *strip[:2], strip[2][0]))
            del strip[2][:len(g) + 1]
        return places

    def first_slot(self, side):
        return self.home[0] + (FIRST if side > 0 else -FIRST - (SLOTS - 1) * PITCH)

    def is_flat(self, x, z):
        spots = [[x + i * M, z + j * M] for i in range(-6, 7, 2) for j in range(-6, 7, 2)]
        ground = self.w.ask(ground=spots)
        return max(ground) - min(ground) < 2900

    # ---- building ----
    def level(self, kind, x, z, like=None):
        """As low as something can stand there without being in the ground, or as high as `like` where the land allows it."""
        w, _, d = (10 * v // 2 for v in self.d["machines"][kind]["size_cm"])
        spots = [[x + i * w // 3, z + j * d // 3] for i in range(-3, 4) for j in range(-3, 4)]
        ground = self.w.ask(ground=spots)
        return max(ground) if like is None else max(max(ground), min(like, min(ground) + 2900))

    def put_up(self, kind, x, z, like=None):
        at = [x, self.level(kind, x, z, like), z]
        self.do("Place", machine=kind, pos=at, turn=0)
        # The other player may have built something as well in the meantime.
        return next(int(e) for e, t in self.look()["things"].items() if t["kind"] == kind and t.get("pos") == at)

    def spot_of(self, kind, name):
        p = next(p for p in self.d["machines"][kind]["ports"] if p["id"] == name)["pos_cm"]
        return 10 * p[0], 10 * p[2]

    def belts(self, kind, flow):
        return [p["id"] for p in self.d["machines"][kind]["ports"] if p["kind"] == "belt" and p["flow"] == flow]

    def begin(self, machine, cell):
        self.do("SetRecipe", entity=machine[1], recipe=cell.recipe["id"])
        if (speed := self.speed(machine[0])) < 100:
            self.do("SetSpeed", entity=machine[1], speed=speed)

    def speed(self, kind):
        """In percent: as fast as one horse mill can turn it."""
        return next(v for v in range(100, 0, -1) if self.watts(kind, v) <= MILL_W)

    def watts(self, kind, speed):
        m = self.d["machines"][kind]
        if "speed_curve" not in m:          # needs no turning (the Bedded Field): any speed, no power
            return 0
        (v0, p0), (v1, p1) = next((a, b) for a, b in zip([[0, 0], *m["speed_curve"]], m["speed_curve"]) if a[0] < speed <= b[0])
        return m["power_w"] * (p0 + (p1 - p0) * (speed - v0) / (v1 - v0)) / 100

    def join_up(self, transport, a, out, b, into, **more):
        self.do("PlaceLine", transport=transport, **{"from": [a[1], self.port(a[0], out)]}, to=[b[1], self.port(b[0], into)], **more)

    def chest_at(self, machine, x, z, port, into):
        """A chest two metres in front of this port, and a belt between them."""
        px, pz = self.spot_of(machine[0], port)
        level = self.look()["things"][str(machine[1])]["pos"][1]
        chest = ("chest", self.put_up("chest", x + px, z + pz + (-3500 if into else 3500), level))
        if into:
            self.join_up("belt_1", chest, "belt_out_1", machine, port)
        else:
            self.join_up("belt_1", machine, port, chest, "belt_in_1")
        return chest[1]

    def afford(self, kinds, more):
        cost = Counter(more)
        for kind in kinds:
            cost += Counter(amounts(self.d["machines"][kind]["build_cost"]))
        for item in sorted(cost, key=lambda i: (i == "plank", i == "peg", i)):
            self.obtain(item, cost[item])
            self.kept[item] += cost[item]
        self.kept -= cost

    def build_group(self, cells, side, row, slot):
        hz = self.home[2]
        # What needs no turning stands west of the rest, so that the shaft only runs between those that do.
        driven = lambda k: "speed_curve" in self.d["machines"][k]
        cells = sorted(cells, key=lambda c: driven(c.recipe["machines"][0]))
        kinds = [c.recipe["machines"][0] for c in cells]
        chests = sum(len(c.fed) for c in cells) + sum(len(self.belts(k, "out")) for k in kinds) + 1
        self.afford([*kinds, "horse_mill", *["chest"] * chests], {"plank": 4 * chests + 12 * len(cells), "peg": 6 * len(cells), "rope": 2 * chests})
        z = hz + row
        # The shaft of a horse mill comes out in the west, so it stands at the eastern end.
        first = self.first_slot(side) + slot * PITCH
        last = None
        for k, (cell, kind) in enumerate(zip(cells, kinds)):
            x = first + k * PITCH
            self.to_aisle(x, z - 12 * M)
            machine = (kind, self.put_up(kind, x, z))
            for item, port in zip(cell.fed, self.belts(kind, "in")):
                cell.chests[item] = self.chest_at(machine, x, z, port, True)
            cell.outs = [self.chest_at(machine, x, z, port, False) for port in self.belts(kind, "out")]
            # Within reach of the machine, in the gap beside it.
            self.go(x + PITCH // 2, z - 12 * M, 500)
            self.go(x + PITCH // 2, z - 5 * M, 500)
            self.begin(machine, cell)
            self.go(x + PITCH // 2, z - 12 * M, 500)
            if driven(kind):
                if last:
                    self.join_up("shaft_1", last, "drive_2", machine, "drive")
                last = machine
            cell.front, cell.back = (x, z - 12 * M), (x, z + 12 * M)
        x = first + len(cells) * PITCH
        self.to_aisle(x, z - 12 * M)
        if last:
            self.mills.append((self.mill_at(x, z, last), (x, z - 12 * M)))

    def mill_at(self, x, z, machine):
        mill = ("horse_mill", self.put_up("horse_mill", x, z))
        chest = self.chest_at(mill, x, z, "belt_in_1", True)
        self.join_up("shaft_1", mill, "drive", machine, "drive_2")
        return chest

    def extractor(self, item, neighbour=None):
        """On its ore, with a chest behind it. A horse mill beside it, or a long shaft from the one before it in the east."""
        kind = self.raw[item]
        self.afford([kind, "chest"] if neighbour else [kind, "horse_mill", "chest", "chest"], {"plank": 60, "peg": 30, "rope": 6})
        x, _, z = next(d["pos"] for d in self.near(item) if self.is_free(d["pos"]))
        half = self.d["machines"][kind]["size_cm"][0] * 5
        x -= min(4 * M, half - 1500)                    # the ore has to stay under it
        stand = (x + 7500, z - 11 * M)
        self.leave_aisle(stand)
        machine = (kind, self.put_up(kind, x, z))
        out = self.chest_at(machine, x, z, "belt_out_1", False)
        mill = None
        if neighbour:
            (other, other_x) = neighbour
            east, west = other_x - self.d["machines"][other[0]]["size_cm"][0] * 5, x + half
            posts = max(2, (east - west) // 4000)
            line = [[east + (west - east) * k // posts, z] for k in range(1, posts)]
            self.join_up("shaft_1", other, "drive", machine, "drive_2", via=[[a, y + 1500, b] for (a, b), y in zip(line, self.w.ask(ground=line))])
        else:
            mill = self.mill_at(x + half + 7 * M, z, machine)
        self.wells[item] = (out, mill, stand, self.look()["things"][str(out)]["pos"])
        self.hours(f"{kind} for {item}")
        return machine, x

    def near(self, item):
        here = [d for d in self.deposits if d["item"] == item and abs(d["pos"][0] - self.home[0]) < 125 * M]  # our own site
        return sorted(here, key=lambda d: (abs(d["pos"][2] - self.home[2]), abs(d["pos"][0] - self.home[0])))

    def is_free(self, place):
        """No shaft from one extractor to the next goes over it, and nothing stands there."""
        things, (x, _, z) = self.look()["things"], place
        for t in things.values():
            ends = [t["pos"]] if "pos" in t else [things[str(e)]["pos"] for e, _ in (t["from"], t["to"])]
            (x0, x1), (z0, z1) = (sorted((ends[0][i], ends[-1][i])) for i in (0, 2))
            if x0 - 6 * M < x < x1 + 6 * M and z0 - 6 * M < z < z1 + 6 * M:
                return False
        return True

    def extractors(self):
        """From east to west, north and south of the start: only the first of each row has a horse mill."""
        for north in (True, False):
            last = None
            here = [i for i in self.raw if (self.near(i)[0]["pos"][2] > self.home[2]) == north]
            for item in sorted(here, key=lambda i: -self.near(i)[0]["pos"][0]):
                last = self.extractor(item, last)

    # ---- walking between rows ----
    def to_aisle(self, x, z):
        """Along the aisles, and from one to the next through the corridors beside the workshop."""
        hx, _, hz = self.home
        px, _, pz = self.look()["pos"]
        side = 1 if x > hx else -1
        if abs(pz - z) > 1500 or (px > hx) != (x > hx) or abs(px - hx) < CORRIDOR - 1500:
            at = 1 if px > hx else -1
            self.go(hx + at * CORRIDOR, max(hz - 50 * M, min(hz + 50 * M, pz)), 800)
            if at != side:
                self.go(hx + at * CORRIDOR, hz + 50 * M, 800)
                self.go(hx + side * CORRIDOR, hz + 50 * M, 800)
            self.go(hx + side * CORRIDOR, z, 800)
        self.go(x, z, 800)

    def leave_aisle(self, to):
        """To somewhere outside the rows, north or south of them."""
        hx, _, hz = self.home
        px, _, pz = self.look()["pos"]
        if abs(pz - hz) < 49 * M:
            self.to_aisle(hx + (1 if px > hx else -1) * CORRIDOR, pz)
            self.go(hx + (1 if px > hx else -1) * CORRIDOR, hz + (50 if to[1] > hz else -50) * M, 800)
        elif (pz > hz) != (to[1] > hz):
            self.go(hx + CORRIDOR, hz + (50 if pz > hz else -50) * M, 800)
            self.go(hx + CORRIDOR, hz + (50 if to[1] > hz else -50) * M, 800)
        self.go(*to, 800)

    # ---- running it ----
    def wanted(self, cell, item):
        """How much of an ingredient its chest should get now, so that it goes on until long after the next visit."""
        per_run, seconds = amounts(cell.recipe["inputs"])[item], cell.recipe["duration_ms"] / 1000
        return max(0, min(int(FEED_S / seconds + 1) * per_run - self.inside(cell.chests[item]), cell.runs * per_run - cell.fed[item]))

    def take_all(self, chest):
        """What the cells ask for, and goods to deliver. The rest can wait in the chest: the bag is small."""
        for item, n in self.look()["things"][str(chest)].get("inside", {}).items():
            if item == "barley":
                n = min(n, BARLEY - self.have(item))
            elif item not in self.delivery:
                n = min(n, MOST_CARRIED - self.have(item), sum(self.wanted(c, item) for c in self.cells if item in c.fed) - self.have(item))
            if n <= 0:
                continue
            why = self.wish("Take", entity=chest, item=item, amount=n)
            if why == "Busy" and self.back_after_a_fall(lies=True):     # struck down: walked back to the chest
                why = self.wish("Take", entity=chest, item=item, amount=n)
            if why not in (None, "NoRoom"):
                raise Broken(f"taking {n} {item}: {why}")

    def inside(self, chest):
        return sum(self.look()["things"][str(chest)].get("inside", {}).values())

    def feed(self, cell):
        """Ingredients for the next hour, as far as they are in the bag and still needed."""
        per_run = amounts(cell.recipe["inputs"])
        for item, chest in cell.chests.items():
            want = self.wanted(cell, item)
            # What several cells need is shared out.
            others = sum(item in c.fed and c.fed[item] < c.runs * amounts(c.recipe["inputs"])[item] for c in self.cells)
            n = min(want, max(per_run[item], -(-self.have(item) // max(1, others))), self.have(item))
            if n > 0:
                cell.fed[item] += self.put(chest, item, n)

    def round(self):
        """Once along all cells and all horses."""
        stops = [(c.front, "feed", c) for c in self.cells] + [(c.back, "take", c) for c in self.cells] + [(at, "horse", m) for m, at in self.mills]
        side = lambda s: s[0][0] > self.home[0]
        for (x, z), what, it in sorted(stops, key=lambda s: (side(s), s[0][1], s[0][0], s[1] != "take")):
            self.to_aisle(x, z)
            if what == "feed":
                self.feed(it)
            elif what == "take":
                for chest in it.outs:
                    self.take_all(chest)
            else:
                self.fuel(it)

    def fuel(self, chest):
        """Chaff first: horses eat it, and nothing else needs it."""
        for item in ("chaff", "barley"):
            if (short := min(self.have(item), 300 - self.inside(chest))) > 0:
                self.put(chest, item, short)

    def fetch(self):
        """Raw goods from the extractors, and barley for their horses. Without barley the farm that grows it stands still too."""
        if (have := self.have("barley")) < BARLEY:
            field = self.near("barley")[0]
            self.leave_aisle(self.wells["barley"][2])
            if (room := 100 * (BAG_SLOTS - 1 - sum(-(-n // 100) for n in self.look()["bag"].values()))) > 0:
                self.gather(field, min(room, BARLEY - have))
        for item, (out, mill, stand, behind) in sorted(self.wells.items(), key=lambda w: (w[1][2][1], w[1][2][0])):
            self.leave_aisle(stand)
            if mill:
                self.fuel(mill)
            east = stand[0] + 10 * M
            self.go(east, stand[1], 1000)
            self.go(east, behind[2] + 2 * M, 1000)
            self.go(behind[0] + 3500, behind[2] + 2 * M, 700)
            self.take_all(out)
            self.go(east, behind[2] + 2 * M, 1000)
            self.go(east, stand[1], 1000)

    def deliver(self, delivery):
        for item in delivery:
            while (n := min(100, self.have(item), self.w.ask(player=self.me, wants=None).get(item, 0))) > 0 and not self.finished():
                self.do("GiveForStage", item=item, amount=n)

    def finished(self):
        return self.over(self.w.ask(player=self.me, wants=None))

    def run_works(self, hours=2):
        self.play()
        self.build_works(hours)
        rounds, before, idle = 0, None, 0
        while not self.finished():
            self.fetch()
            self.round()
            self.deliver(self.delivery)
            rounds += 1
            wants = self.w.ask(player=self.me, wants=None)
            fed = [sum(c.fed.values()) for c in self.cells]
            idle, before = (idle + 1 if fed == before else 0), fed
            if idle > 15:
                raise Broken(self.standstill())
            self.hours(f"round {rounds}: still to deliver {json.dumps(wants)}")
        self.add_up()

    def standstill(self):
        return "the factory stands still: " + ", ".join(f"{c.recipe['id']} {c.fed} of {c.runs} runs" for c in self.cells)

    def add_up(self):
        if wrong := self.w.ask(check=True):
            raise Broken(f"items came from nowhere or were lost: {wrong}")

    def build_works(self, hours):
        self.delivery = delivery = amounts(self.d["stages"]["settlement"]["delivery"])
        runs, made = self.needs(delivery)
        self.cells, self.mills, self.wells = [], [], {}
        self.extractors()
        for group, side, row, slot in self.rows(self.plan(runs, hours)):
            self.build_group(group, side, row, slot)
            self.cells += group
            self.hours("cells for " + ", ".join(c.recipe["id"] for c in group))


def play(say=print):
    world = Alone(build())
    try:
        player = Works(world, tables(ROOT / "content/data"), say=say)
        player.run_works()
        return world.step / HOUR, player
    finally:
        world.close()


if __name__ == "__main__":
    hours, player = play()
    print(f"the first stage after {hours:.1f} hours: " + ", ".join(f"{what} {t / HOUR:.1f}" for what, t in player.time.most_common()))

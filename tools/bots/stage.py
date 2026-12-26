"""The two players of `pair.py` play the whole first stage on the real server.

    python3 tools/bots/stage.py [--line mobile] [--drop 60] [--kill 180] [--faster 60]

Server, game clients, encryption, log and saves are the real ones; only the clock runs faster
(`ff-stage` in tools/player). On the way the players' programs die, the line loses packets, and
the server loses its power and starts again from its files. In the end the stage is done, no
item was lost or doubled, and no client ever had a wrong copy of the factory.
"""
import argparse
import json
import math
import tempfile
from pathlib import Path

from alone import HOUR, SECOND, Alone
from pair import Partner, Plan, Turns
from real import ROOT, Broken, build
from standin import amounts, tables


class Stubborn(Partner):
    """Dropping out ends what the hands and feet were doing. So this one looks, and goes on."""

    goal = None                             # where it went last

    def wish(self, what, **body):
        for closer in range(1, 6):
            back = self.w.ask(player=self.me, send=what, **body)
            if back["refused"] != "TooFar" or not self.goal:
                break
            x, z, near = self.goal          # the server set it back after it had arrived
            self.go(x, z, near / (1 + closer / 2))
            self.goal = x, z, near
        return back["refused"]

    def do(self, what, **body):
        if not what.startswith("GiveFor"):
            return super().do(what, **body)
        while why := self.wish(what, **body):
            self.w.wait(SECOND)             # was the other one faster? Then only the rest is needed
            missing = self.w.ask(player=self.me, wants=body.get("unlock")).get(body["item"], 0)
            if body.get("unlock") in self.look()["unlocked"] or not missing:
                return
            if missing >= body["amount"]:
                raise Broken(f"{self.name}: {what} {body} was refused: {why}")
            body["amount"] = missing

    def is_at(self, x, z, near):
        pos = self.look()["pos"]
        return math.dist((pos[0], pos[2]), (x, z)) <= near + 500

    def add_up(self):
        report = self.w.ask(check=True)
        if report["wrong items"] or report["wrong copies"]:
            raise Broken(f"something is wrong: {json.dumps(report)}")

    def go(self, x, z, near=1500):
        """On a slow line its own game shows it arriving, and then the server sets it back some
        metres, because steps came too late. So it looks again once it stands still."""
        begin, self.goal = self.w.step, (x, z, near)
        for _ in range(20):
            self.w.ask(player=self.me, walk=[x, z], near=near)
            if self.w.wait(120 * SECOND, arrived=self.me):
                self.w.wait(SECOND // 2)
                if self.is_at(x, z, near):
                    break
        else:
            raise Broken(f"{self.name}: no way to {x}, {z}: stands at {self.look()['pos']}")
        self.time["walking"] += self.w.step - begin

    def until_bag(self, item, want, start, patience):
        """Begins again whenever nothing has come for a while."""
        had, idle = self.look()["bag"].get(item, 0), 0
        start()
        while not self.w.wait(patience, bag=[self.me, item, want]):
            now = self.look()["bag"].get(item, 0)
            idle = idle + 1 if now <= had else 0
            if now <= had:
                if idle > 20:
                    raise Broken(f"{self.name}: no more {item} after {now} of {want}")
                if not start():
                    return
            had = now

    def gather(self, place, n):
        self.go(place["pos"][0], place["pos"][2], 3000)
        begin, item = self.w.step, place["item"]

        def mine():
            self.do("Mine", deposit=place["id"])
            return True

        self.until_bag(item, self.look()["bag"].get(item, 0) + n, mine, 5 * SECOND)
        self.time["gathering"] += self.w.step - begin

    def craft(self, recipe, item, n):
        while (times := self.runs(recipe, item, n)) > 0:
            times = min(times, 90)
            needs = self.with_inputs(recipe, times)
            if kind := recipe.get("hand_at"):
                self.to_bench(kind)
            self.kept.subtract(needs)
            begun, begin = [], self.w.step

            def make():
                """Once. What was lost on the way is counted again by the loop outside."""
                if not begun:
                    self.do("StopCrafting")         # what still waits there from before would block the way
                    self.do("CraftByHand", recipe=recipe["id"], times=times)
                    begun.append(True)
                    return True
                return False

            want = self.look()["bag"].get(item, 0) + times * amounts(recipe["outputs"])[item]
            self.until_bag(item, want, make, recipe["duration_ms"] * 0.12 + 3 * SECOND)
            self.time["making by hand"] += self.w.step - begin


def play(line=None, drop=0, kill=0, faster=60, seed=1, say=print, until="great_foundations", stage=True):
    with tempfile.TemporaryDirectory() as folder:
        more = ["--folder", Path(folder) / "world", "--faster", faster, "--drop", drop, "--kill", kill, "--seed", seed,
                "--balance", "raise_by_hand=0", "--balance", "tools_needed=0"]       # it tries the network and the saves
        world = Alone(build(), program="ff-stage", more=[*more, *(["--line", line] if line else [])])
        try:
            turns, plan, data = Turns(world), Plan(), tables(ROOT / "content/data")
            anna, bert = (Stubborn(turns, data, name, plan, say=lambda what, name=name: say(f"{what}  ({name})")) for name in ("anna", "bert"))
            turns.play({"anna": anna.anna, "bert": bert.bert} if stage else {p.name: lambda p=p: p.unlock_all(p is bert, until) for p in (anna, bert)})
            anna.add_up()
            report = world.ask(check=True)
            world.process.stdin.close()
            if world.process.wait(120):
                raise Broken("the server didn't end well, or its last save is wrong")
            return turns.step / HOUR, report, anna, bert
        finally:
            world.close()


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--line", choices=("home", "mobile", "awful"))
    p.add_argument("--drop", type=int, default=0, help="minutes of play after which a player drops out, on average")
    p.add_argument("--kill", type=int, default=0, help="minutes of play after which the server loses its power, on average")
    p.add_argument("--faster", type=int, default=60)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--until", default="great_foundations")
    p.add_argument("--unlocks", action="store_true", help="only the unlocks, without the factory and the delivery")
    a = p.parse_args()
    hours, report, *_ = play(a.line, a.drop, a.kill, a.faster, a.seed, until=a.until, stage=not a.unlocks)
    print(f"done after {hours:.1f} hours of play: {json.dumps(report)}")

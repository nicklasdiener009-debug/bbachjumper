"""Several bots of one team build one factory, drop out at random moments and come back.

    python3 team.py ../../content/data --bots 4 --stages 2 --crash-hours 0.5
"""
import argparse
import random
from collections import Counter

from brain import StageBot, Team
from client import LocalClient, play
from record import the_map
from standin import TICKS, World, tables

HOUR = 3600 * TICKS
STAGES = ("settlement", "walls", "windows")


def team_game(data, bots, stages=1, hours=250, crash_hours=0, seed=1, log=None, habits=(), spread=1, full=False):
    """Plays until the stages are done. Bots drop out on average every `crash_hours`, stay away for
    up to ten minutes and forget everything. A small team delivers its share, unless `full`. Gives the world, whether it was finished, and the crashes."""
    places = the_map(data, stages)
    for place in places:
        place["pos"] = [round(v * spread) for v in place["pos"]]
    pct = 100 if full else data["balance"][f"team_delivery_pct_{bots}"]["value"]
    world = World(data, places, strict=True, delivery_pct=pct)
    team, chance, crashes = Team(habits), random.Random(seed), Counter()

    def seat(name):
        while True:
            game = StageBot.through(LocalClient(world, name), data, STAGES[:stages], log, team)
            end = world.tick + int(chance.expovariate(1 / (crash_hours * HOUR))) if crash_hours else None
            for wait in game:
                yield wait
                if end is not None and world.tick >= end:
                    break
            else:
                return
            game.close()
            crashes[name] += 1
            team.left(name)
            yield TICKS * chance.randint(1, 600)

    finished = play(world, [seat(f"bot{k}") for k in range(bots)], int(hours * HOUR))
    world.check()                 # nothing copied, nothing lost
    return world, finished, crashes


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("content")
    p.add_argument("--bots", type=int, default=2)
    p.add_argument("--stages", type=int, choices=(1, 2, 3), default=1)
    p.add_argument("--crash-hours", type=float, default=0)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--habits", default="", help="yard, horse, kit and lean (one line for each thing delivered), joined by commas")
    p.add_argument("--spread", type=float, default=1, help="how many times as far apart the ore places are")
    p.add_argument("--full", action="store_true", help="deliver the full amount, whatever the size of the team")
    a = p.parse_args()
    say = lambda what, tick: print(f"{tick / HOUR:6.2f} h  {what}")
    world, finished, crashes = team_game(tables(a.content), a.bots, a.stages, crash_hours=a.crash_hours, seed=a.seed, log=say,
                                         habits=filter(None, a.habits.split(",")), spread=a.spread, full=a.full)
    print(f"{'finished' if finished else 'NOT FINISHED'} after {world.tick / HOUR:.1f} hours, "
          f"{len(world.things)} things built, {sum(crashes.values())} drop-outs")

"""Two players of two teams go through the whole loop on the real server: build, raid, fight, rejoin.

    python3 tools/bots/loop.py

Anna pays the first unlock by hand and builds a wall and a door. Both teams sign up for the
raid hour, Bert walks over, breaks the wall and strikes Anna with a sword. In between one player
loses the line and the server is killed, and what stood, broke and hurt has to be there after.

The rules would let a team raid from stage 3 and after 30 hours of play. Both limits are lowered
here, and the wall is weaker, so that the run takes a few minutes. Not in the game yet, so not
here: expeditions, stealing, raids on other worlds.
"""
import tempfile
from collections import Counter
from pathlib import Path

from alone import SECOND, Alone, Player
from real import ROOT, Broken, build
from standin import amounts, tables

HIT = {"yaw": -70_000, "pitch": 30_000, "strike": True, "steps": 20}
SWORD = {"oak_log": 4, "plank": 2}
BALANCE = {"raid_first_stage": 1, "raid_first_played_hours": 0, "raid_sign_up_closes_seconds": 75,
           "raid_length_seconds": 900, "raid_present_seconds": 30, "raid_ram_health_1": 400, "raise_by_hand": 0, "tools_needed": 0}


def check(what, say, so):
    if not so:
        raise Broken(what)
    say(f"ok: {what}")


def until(world, what, so, seconds=600):
    for _ in range(seconds * 2):
        if so():
            return
        world.wait(SECOND // 2)
    raise Broken(f"no {what} after {seconds} seconds")


def life(world, player):
    return world.ask(life=player.me)["life"]


def run(world, data, say):
    anna, bert = Player(world, data, "anna"), Player(world, data, "bert", team=1)

    # build
    unlock = data["unlocks"]["first_tools"]
    anna.unlock(unlock)
    for item, n in (Counter(amounts(data["structures"]["timber_wall"]["build_cost"], 1))
                    + Counter(amounts(data["structures"]["timber_door"]["build_cost"], 1))).items():
        anna.obtain(item, n)
        anna.kept[item] += n
    hx, _, hz = anna.home
    anna.go(hx, hz, 500)

    def put_up(kind, x, z):
        before = set(anna.look()["things"])
        anna.do("Place", structure=kind, pos=[x, world.ask(ground=[[x, z]])[0], z], turn=0)
        return next(int(e) for e in anna.look()["things"] if e not in before)

    wall, door = put_up("timber_wall", hx + 2000, hz + 3000), put_up("timber_door", hx + 2000, hz - 3000)
    anna.do("SetDoor", entity=door, shut=True)
    anna.kept.clear()
    check("anna has unlocked, built a wall and a shut door", say, {str(wall), str(door)} <= set(anna.look()["things"]))

    # In a new world everybody has bare hands. An oak blade is all the wood around the house gives.
    for item, n in SWORD.items():
        bert.obtain(item, n)
        bert.kept[item] += n
    had = Counter(bert.look()["bag"])
    bert.do("Forge", make=0, parts=1)
    bert.kept.clear()
    check("bert smithed a sword of oak", say, had - Counter(bert.look()["bag"]) == SWORD)

    # raid
    hour = world.ask(hour_in=120)["hour"]
    world.wait(2 * SECOND)
    for p in (anna, bert):
        p.do("SignUp", hour=hour)
    until(world, "raid", lambda: 0 in world.ask(raid=True)["raided"])
    check("both teams signed up and the raid opened", say, True)
    bert.go(hx + 2000, hz + 1000, 700)
    until(world, "a raider on the land", lambda: world.ask(raid=True)["visitors"] >= 1, 30)
    for blow in range(60):
        if world.ask(broken=wall)["broken"]:
            break
        bert.wish("Damage", entity=wall)
        world.wait(2 * SECOND)
    check(f"bert broke the wall with {blow} blows", say, world.ask(broken=wall)["broken"])

    # a drop-out and a power cut in the middle of the raid
    world.ask(drop=anna.me, steps=5 * SECOND)
    world.wait(10 * SECOND)
    check("anna came back after a drop-out and sees her door", say, str(door) in anna.look()["things"])
    world.ask(restart=True)
    world.wait(10 * SECOND)
    check("after a power cut the wall is still broken and the raid goes on", say,
          world.ask(broken=wall)["broken"] and 0 in world.ask(raid=True)["raided"])

    # fight
    ax, _, az = anna.look()["pos"]
    bert.go(ax, az - 1100, 200)
    for p in (anna, bert):
        p.do("Draw")
    before = life(world, anna)
    for _ in range(4):
        world.ask(player=bert.me, fight=HIT)
        world.wait(20)
        world.ask(player=bert.me, fight={**HIT, "strike": False, "steps": 90})
        world.wait(90)
        if life(world, anna) < before:
            break
    hurt = life(world, anna)
    check(f"bert struck anna, who has {hurt / 1000:.0f} of 100 life left", say, hurt < before)
    world.ask(restart=True)
    world.wait(5 * SECOND)
    after = life(world, anna)
    # A cut bleeds until it is bandaged: 0.2 points a second, so one point in the five seconds. Nothing heals it.
    check(f"the wound is still there after a power cut ({after / 1000:.0f})", say, hurt - 1000 <= after <= hurt)

    # home again
    until(world, "end of the raid", lambda: 0 not in world.ask(raid=True)["raided"], 1500)
    check("the raid ended", say, True)
    if wrong := world.ask(check=True):
        if wrong["wrong items"] or wrong["wrong copies"]:
            raise Broken(f"something is wrong: {wrong}")
    say(f"ok: nothing lost or doubled: {wrong}")


def play(say=print, faster=30):
    with tempfile.TemporaryDirectory() as folder:
        more = ["--folder", Path(folder) / "world", "--faster", faster, "--raids"]
        for key, value in BALANCE.items():
            more += ["--balance", f"{key}={value}"]
        world = Alone(build(), program="ff-stage", more=more)
        try:
            data = tables(ROOT / "content/data")
            for item in data["items"].values():        # as BALANCE has it: hands get everything
                item.pop("by_tool", None)
            run(world, data, say)
            world.process.stdin.close()
            if world.process.wait(120):
                raise Broken("the server didn't end well, or its last save is wrong")
        finally:
            world.close()


if __name__ == "__main__":
    play(lambda what: print(what, flush=True))

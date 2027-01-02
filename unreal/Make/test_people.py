"""People who aren't fighting, without Unreal: feet stand, nothing jumps, everybody sees a blow at the same moment.

The movements are made up here, simple ones on a simple skeleton: the real ones are in the pack `people-1`.
"""
import json
import math
import re
import shutil
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
UNREAL = HERE.parent
SOURCE = UNREAL / "Source/FFPeople/Private"
RATE = 30
# bone: (parent, place in the body for the left side, how it is turned at rest)
BONES = {"root": (None, (0, 0, 0), (1, 0, 0, -1.57)), "pelvis": ("root", (0, 0.95, 0), (1, 0, 0, 0.3)),
         "spine_01": ("pelvis", (0, 1.05, -0.02), (1, 0, 0, 0.1)), "spine_02": ("spine_01", (0, 1.17, -0.01), (1, 0, 0, -0.1)),
         "spine_03": ("spine_02", (0, 1.3, -0.02), (1, 0, 0, 0)), "neck_01": ("spine_03", (0, 1.5, 0), (1, 0, 0, 0.2)), "head": ("neck_01", (0, 1.6, 0.04), (1, 0, 0, 0))}
SIDES = {"upperarm": ("spine_03", (0.2, 1.42, 0), (0, 0, 1, -2.9)), "lowerarm": ("upperarm", (0.25, 1.15, 0), (0, 0, 1, -2.8)),
         "hand": ("lowerarm", (0.28, 0.9, 0.05), (0, 0, 1, 3)), "index_01": ("hand", (0.28, 0.81, 0.09), (0, 0, 1, 3)),
         "middle_01": ("hand", (0.28, 0.8, 0.06), (0, 0, 1, 3)), "pinky_01": ("hand", (0.28, 0.82, 0.01), (0, 0, 1, 3)),
         "thigh": ("pelvis", (0.1, 0.92, 0), (1, 0, 0, 3.1)), "calf": ("thigh", (0.1, 0.5, 0.02), (1, 0, 0, 3.2)),
         "foot": ("calf", (0.1, 0.09, 0), (1, 0, 0, 1.1)), "ball": ("foot", (0.1, 0.02, 0.13), (1, 0, 0, 1.5)),
         "apron_01": ("pelvis", (0.1, 0.98, 0.12), (0, 1, 0, 0.4)), "apron_02": ("apron_01", (0.11, 0.62, 0.15), (0, 1, 0, 0.2))}
for bone, (parent, place, turn) in SIDES.items():
    for end, sign in (("_l", 1), ("_r", -1)):
        BONES[bone + end] = (parent if parent in ("pelvis", "spine_03") else parent + end, (place[0] * sign, *place[1:]), turn)
NAMES = list(BONES)
WALKS = {"walk_slow": (0.7, 1.24), "walk": (1.3, 1.04), "walk_fast": (1.9, 0.94), "jog": (2.9, 0.74), "run": (4.6, 0.64), "carry": (1.2, 1.04)}


def times(a, b):
    (ax, ay, az, aw), (bx, by, bz, bw) = a, b
    return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)


def back(q):
    return (-q[0], -q[1], -q[2], q[3])


def turned(q, v):
    return times(times(q, (*v, 0)), back(q))[:3]


def about(x, y, z, angle):
    s = math.sin(angle / 2)
    return (x * s, y * s, z * s, math.cos(angle / 2))


def picture(swings, hip):
    """Every bone's turn beside its parent, where `swings` turn it in the body, and the pelvis."""
    whole, out = {}, []
    for name, (parent, _, rest) in BONES.items():
        own = times(swings.get(name, whole[parent][0] if parent else (0, 0, 0, 1)), about(*rest))
        out.append(times(back(whole[parent][1]), own) if parent else own)
        whole[name] = (times(own, back(about(*rest))), own)
    return out, turned(back(about(*BONES["root"][2])), hip)


def leg(ankle, hip):
    """How far thigh and calf turn so that the ankle is at (up, forward), with the hip joint at `hip` (up)."""
    upper, lower = math.dist((0.92, 0), (0.5, 0.02)), math.dist((0.5, 0.02), (0.09, 0))
    up, ahead = ankle[0] - hip, ankle[1]
    far = min(math.hypot(up, ahead), (upper + lower) * 0.998)
    way = math.atan2(ahead, -up)
    a = math.acos((upper ** 2 + far ** 2 - lower ** 2) / (2 * upper * far))
    knee = (upper * math.cos(way + a), upper * math.sin(way + a))
    calf = math.atan2(ahead - knee[1], -up - knee[0])
    return way + a - math.atan2(0.02, 0.42), calf - math.atan2(-0.02, 0.41)


def walk(speed, seconds, arms=0.0):
    """Every foot stands flat, then on its toes, and swings on as fast as it left the ground."""
    pictures = []
    many = round(seconds * RATE)
    stand = min(0.6, 0.78 / (speed * seconds))  # no longer than the legs reach
    half = speed * seconds * stand / 2
    for i in range(many):
        phase, swings, feet, hip = i / many, {}, 0, 0.90 if speed < 2.5 else 0.88
        for side, (end, late) in enumerate((("_l", 0.0), ("_r", 0.5))):
            t = (phase - late) % 1
            up, heel = 0.02, 0.9 * max(0.0, t / stand * 2 - 1) ** 2
            if t < stand:
                ahead, feet = half - 2 * half * t / stand, feet | 1 << side
            else:
                u = (t - stand) / (1 - stand)
                up += 0.10 * math.sin(math.pi * u) ** 2
                ahead = -half + 2 * half * u * u * (3 - 2 * u) - 2 * half * (1 - stand) / stand * (2 * u ** 3 - 3 * u * u + u)
                heel = 0.9 * (1 - u * u * (3 - 2 * u))
            c, s = math.cos(heel), math.sin(heel)
            thigh, calf = leg((up + 0.07 * c + 0.13 * s, ahead + 0.07 * s - 0.13 * c), hip - 0.03)
            swings["thigh" + end], swings["calf" + end], swings["foot" + end] = about(1, 0, 0, -thigh), about(1, 0, 0, -calf), about(1, 0, 0, heel)
            swings["upperarm" + end] = about(1, 0, 0, 0.4 * math.sin(2 * math.pi * t) * (1 - arms) - arms)
            swings["lowerarm" + end] = about(1, 0, 0, -0.2 - arms * 1.5)
        pictures.append((*picture(swings, (0, hip, 0)), feet))
    return pictures


def stand(seconds, hands, hip=0.94, still=False):
    """Standing, with the right arm lifted by `hands(time)`."""
    pictures = []
    many = round(seconds * RATE)
    for i in range(many):
        thigh, calf = leg((0.09, 0), hip - 0.03)
        lift, other = hands(i / many)
        swings = {f"{b}{e}": about(1, 0, 0, -a) for b, a in (("thigh", thigh), ("calf", calf), ("foot", 0)) for e in ("_l", "_r")}
        swings |= {"upperarm_r": about(1, 0, 0, -lift * 0.5), "lowerarm_r": about(1, 0, 0, -lift), "upperarm_l": about(1, 0, 0, -other), "lowerarm_l": about(1, 0, 0, -1.4 * other)}
        pictures.append((*picture(swings, (0, hip, 0)), 3 if not still else 0))
    return pictures


# The clips of the single acts, with the seconds that each takes.
SINGLE_ACTS = {"door": 1.1, "lever": 1.1, "handle": 1.0, "drink": 2.8, "bandage": 1.6, "mount": 1.2, "stoop": 1.5,
               "dress": 1.8, "draw": 0.8, "stow": 1.1, "whistle": 1.3, "smith": 1.8, "bite": 1.3, "eat": 2.8}


def clips():
    beat = lambda t: 0.5 - 0.5 * math.cos(2 * math.pi * t)  # noqa: E731
    made = {name: (walk(speed, seconds, 1.0 if name == "carry" else 0.0), 1, speed, -1, 0) for name, (speed, seconds) in WALKS.items()}
    made |= {"idle": (stand(4, lambda t: (0.05 * beat(t), 0)), 1, 0, -1, 0), "hold": (stand(2, lambda t: (1.4, 0.7)), 1, 0, -1, 0),
             "air": (stand(1, lambda t: (0.5, 0.3), 0.86, True), 1, 0, -1, 0)}
    for name, seconds, mark in (("build", 1.0, 0.45), ("take", 1.2, 0.5), ("crank", 1.5, -1), ("gather", 1.4, 0.7), ("chop", 1.5, 0.66), ("mine", 1.7, 0.78), ("craft", 1.2, 0.3)):
        made[name] = (stand(seconds, lambda t: (1.2 + 1.2 * beat(t + 0.1), 0.6), 0.90), 1, 0, mark, 1)
    for name, seconds in SINGLE_ACTS.items():
        made[name] = (stand(seconds, lambda t: (1.2 * beat(t), 0.6 * beat(t))), 1, 0, -1, 1)
    return made


def written(made=None, version=1, **changed):
    out = [struct.pack("<4sIII", b"FFMO", version, len(BONES), len(made := {**(made or clips()), **changed}))]
    named = lambda name: struct.pack("<B", len(name)) + name.encode()  # noqa: E731
    for name, (parent, place, rest) in BONES.items():
        own, at = about(*rest), place
        if parent:
            above = back(about(*BONES[parent][2]))
            own, at = times(above, own), turned(above, [a - b for a, b in zip(place, BONES[parent][1])])
        out.append(named(name) + struct.pack("<i7f", NAMES.index(parent) if parent else -1, *own, *at))
    for name, (pictures, loop, forward, mark, part) in made.items():
        out.append(named(name) + struct.pack("<IfIfffI", len(pictures), RATE, loop, forward, 0, mark, part))
        out += [struct.pack("<4f", *turn) for turns, _, _ in pictures for turn in turns]
        out += [struct.pack("<3f", *hip) for _, hip, _ in pictures]
        out.append(bytes(feet for _, _, feet in pictures))
    return b"".join(out)


class People(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.program, cls.file = Path(cls.folder.name) / "run", Path(cls.folder.name) / "motion.bin"
        subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", f"-I{UNREAL / 'Source/FFLink/Public'}", f"-I{UNREAL.parent / 'crates/client-core/include'}",
                        HERE / "people_test/run.cpp", *(SOURCE / f"{name}.cpp" for name in ("FFMoves", "FFPersonPose")), "-o", cls.program], check=True)
        cls.file.write_bytes(written())

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def ran(self, what, rate=60, file=None):
        return subprocess.run([self.program, file or self.file, what, str(rate)], capture_output=True, text=True)

    def measured(self, what, rate=60):
        done = self.ran(what, rate)
        self.assertEqual(done.returncode, 0, done.stderr)
        return json.loads(done.stdout)

    def test_a_weapon_is_where_the_rules_have_it(self):
        fought = self.measured("fight")
        self.assertLess(fought["off"], 0.03)     # the grip, metres
        self.assertLess(fought["turned"], 0.02)  # the blade, radians
        self.assertLess(fought["hands"], 0.35)   # both hands on one weapon
        rules = {row["id"]: row["value"] for row in json.loads((UNREAL.parent / "content/data/balance/fights.json").read_text())}
        code = (SOURCE / "FFDoings.h").read_text()
        for name, key, part in (("ShoulderHigh", "shoulder_height", 1000), ("HandAway", "hand_distance", 1000), ("HandTurn", "hand_yaw_pct", 100),
                                ("HandRise", "hand_pitch_pct", 100), ("HandLower", "hand_pitch_offset", 1)):
            found = re.search(rf"\b{name} = (-?[0-9.]+)f?[,;]", code)
            self.assertEqual(float(found.group(1)), rules[f"fight_arms_{key}"] / part, name)

    def test_every_spade_and_sickle_is_known_by_its_name(self):
        """The drawing tells digging and reaping apart by the end of the item's name, see FFDoings.h."""
        kinds = {}
        for file in (UNREAL.parent / "content/data/items").glob("*.json"):
            told = json.loads(file.read_text())
            for item in told if isinstance(told, list) else told["items"]:
                kinds[item["id"]] = (item.get("tool") or {}).get("kind")
        for kind in ("spade", "sickle"):
            named = {name for name in kinds if name.endswith("_" + kind)}
            self.assertEqual(named, {name for name, is_ in kinds.items() if is_ == kind})
            self.assertTrue(named)

    def test_knocked_down_and_joined(self):
        measured = self.measured("grapple")
        self.assertLess(measured["most"], 0.25)       # no hand jumps from one doing to the next
        self.assertGreater(measured["reach"], 0.2)    # who is held has hands on the other one
        self.assertGreater(measured["covers"], -0.2)  # forearms before the head

    def test_ducking_kicking_and_shoving(self):
        measured = self.measured("kick")
        self.assertGreater(measured["down"], 0.25)    # the head goes down
        self.assertGreater(measured["aside"], 0.08)   # left and right are apart
        self.assertGreater(measured["foot"], 0.6)     # the kick is up
        self.assertGreater(measured["ahead"], 0.4)    # and out
        self.assertGreater(measured["hands"], 0.35)   # both hands out

    def test_the_next_arrow_is_taken(self):
        measured = self.measured("loose")
        self.assertLess(measured["low"], 1.2)                  # down to the quiver
        self.assertGreater(measured["up"], measured["low"] + 0.15)  # and back up
        self.assertLess(measured["most"], 0.2)                 # without a jump

    def test_a_long_walk(self):
        """Starts, stops, curves, sideways, back, work, a load and a leap."""
        for rate in (30, 60, 144):
            with self.subTest(rate=rate):
                got = self.measured("walk", rate)
                self.assertLess(got["slide_worst"], 0.02, "standing feet slide (metres a second)")
                self.assertGreater(got["low"], -0.01, "a foot sinks into the ground")
                self.assertLess(got["limbs"], 0.001, "a leg is stretched")
                self.assertGreater(got["knees"], -0.001, "a knee bends the wrong way")
                self.assertLess(got["turn_99"], 14, "bones turn too fast (radians a second)")
                self.assertLess(got["turn_worst"], 40, "a bone jumps")
                self.assertGreater(got["apron"], 0.09, "the apron is inside the thigh, which is this thick (metres)")

    def test_every_single_act(self):
        for rate in (30, 144):
            with self.subTest(rate=rate):
                got = self.measured("acts", rate)
                self.assertLess(got["slide"], 0.02, "standing feet slide (metres a second)")
                self.assertLess(got["limbs"], 0.001, "a leg is stretched")
                self.assertGreater(got["knees"], -0.001, "a knee bends the wrong way")
                self.assertLess(got["fast"], 7, "a hand jumps (metres a second)")
                self.assertGreater(got["stepping"], 0.4, "who eats on the way stops walking")
                self.assertLess(got["starts"], 0.15, "who gets on a horse does not start beside it (metres)")
                self.assertLess(got["sits"], 0.12, "not in the saddle at the end (metres)")
                self.assertGreater(got["raised"], 1.35, "no swing over the saddle")
                self.assertLess(got["reins"], 0.01, "the hands are not at the reins (metres)")
                self.assertLess(got["open"], 0.13, "a hand on the reins is open (metres from the wrist to the last joint)")
                self.assertGreater(got["still"], 1.15, "getting off does not start in the saddle")
                self.assertLess(got["down"], 1.0, "not on the ground again")

    def test_an_older_file_still_moves_everybody(self):
        older = Path(self.folder.name) / "older.bin"
        older.write_bytes(written({k: v for k, v in clips().items() if k not in SINGLE_ACTS}))
        self.assertEqual(self.ran("acts", file=older).returncode, 0)

    def test_feet_stand_as_long_as_in_the_clips(self):
        """A foot that may let go whenever it likes would never slide, so it is measured how long they stand, too."""
        for rate in (30, 60, 144):
            for got in self.measured("steady", rate):
                with self.subTest(rate=rate, speed=got["speed"]):
                    self.assertLess(got["slide_worst"], 0.02, "standing feet slide (metres a second)")
                    self.assertLess(got["drags"], 0.04, "a foot is dragged over the ground")
                    self.assertGreater(got["stands"], 0.25 if got["speed"] > 3 else 0.42)

    def test_from_standing_to_a_run_and_back(self):
        """No joint jumps where clips take over from each other, or where the step phase begins anew. A jump would show as a
        speed that grows with the picture rate."""
        for rate in (60, 144):
            with self.subTest(rate=rate):
                got = self.measured("speeds", rate)
                self.assertGreater(got["wraps"], 50)
                self.assertLess(got["worst"], 9, "a joint changes its speed at once (metres a second)")
                self.assertLess(got["at_wrap"], 6, "a joint jumps where the step begins anew")

    def test_the_apron_follows_its_formula(self):
        """The formula of the pack once more, from thigh and rest alone."""
        most = 0
        for rest, now, upper, lower in self.measured("apron"):
            ahead = lambda v: math.atan2(v[2], -v[1])  # noqa: E731
            aside = lambda v: math.atan2(v[0], math.hypot(v[1], v[2]))  # noqa: E731
            fw, out = ahead(now) - ahead(rest), aside(now) - aside(rest)
            soft = (fw + math.sqrt(fw * fw + 0.006)) / 2
            lift = 1.06 * soft + 0.10 * (fw - soft) + 0.02
            first = times(about(0, 0, 1, out), about(1, 0, 0, -lift))
            second = times(first, about(1, 0, 0, 0.55 * max(lift, 0)))
            most = max(most, lift)
            for want, got in ((first, upper), (second, lower)):
                self.assertGreater(abs(sum(a * b for a, b in zip(want, got))), 1 - 1e-5)
        self.assertGreater(most, 0.5, "nobody lifted a thigh, so nothing was tested")

    def test_nobody_stands_like_a_post(self):
        got = self.measured("idle")
        self.assertGreater(got["turns"], 0.1)
        self.assertLess(got["fast"], 2)
        self.assertGreater(got["goes"], 0.01)
        self.assertLess(got["goes"], 0.05)
        self.assertGreater(got["unlike"], 0.05, "two people look the same way all the time")
        self.assertLess(got["slide"], 0.02)

    def test_they_look_at_who_comes_near(self):
        for rate in (30, 144):
            got = self.measured("meets", rate)
            self.assertTrue(0.4 < got["at"] < 0.95, f"looks at them {got['at']:.0%} of the time")
            self.assertGreater(got["walks"], 0.3, "not while walking")
            self.assertLess(got["most"], 1.3)
            self.assertLess(got["fast"], 6, "the head jerks round (radians a second)")
            self.assertLess(got["behind"], 0.5, "an owl")

    def test_they_talk_with_their_hands_and_wave(self):
        for rate in (30, 144):
            got = self.measured("talks", rate)
            self.assertGreater(got["speaks"], 0.25, "the hands stay down")
            self.assertGreater(got["rests"], 0.1, "the hands stay up")
            self.assertGreater(got["high"], 1.45, "nobody waves")
            self.assertGreater(got["nods"], 0.05)
            self.assertLess(got["fast"], 4.5, "a hand jumps (metres a second)")
            self.assertLess(got["limbs"], 0.001)

    def test_gestures(self):
        # As in ff_client.h: what each has to show, all without a jump, with feet that stand and hands that come back.
        shows = {"FF_WAVES": lambda g: g["high"][1] > 1.5 > 1.3 > g["high"][0],
                 "FF_BECKONS": lambda g: g["ahead"][1] > 0.35 > g["ahead"][0],
                 "FF_CHEERS": lambda g: min(g["high"]) > 1.75,
                 "FF_CLAPS": lambda g: 0.05 < g["near"] < 0.16 and min(g["ahead"]) > 0.28,
                 "FF_NODS": lambda g: g["low"] < -0.15 and max(g["high"]) < 1.2,
                 "FF_SHAKES_HEAD": lambda g: g["turns"] > 0.25 and max(g["high"]) < 1.2,
                 "FF_BOWS": lambda g: g["low"] < -0.7,
                 "FF_DANCES": lambda g: min(g["high"]) > 1.65,
                 "FF_POINTS": lambda g: g["ahead"][1] > 0.45 and 1.3 < g["high"][1] < 1.5}
        header = (UNREAL.parent / "crates/client-core/include/ff_client.h").read_text()
        for name, right in shows.items():
            number = re.search(rf"\b{name} = (\d+)", header).group(1)
            for rate in (30, 144):
                with self.subTest(name=name, rate=rate):
                    got = self.measured(f"gesture_{number}", rate)
                    self.assertTrue(right(got), got)
                    self.assertLess(got["fast"], 7, got)
                    self.assertLess(got["back"], 0.05, got)
                    self.assertLess(got["slide"], 0.03, got)
                    self.assertLess(got["limbs"], 0.001, got)

    def test_hands_go_to_the_machine(self):
        got = self.measured("reach")
        self.assertAlmostEqual(got["ahead"], 0.5, delta=0.15)
        self.assertLess(got["height"], got["free"] - 0.05, "the hands stay above a low machine")
        self.assertLessEqual(got["led"], 0.451)
        self.assertLess(got["back"], 0.001, "a machine that is too far away still pulls")
        self.assertLess(got["arms"], 0.001)
        self.assertLess(got["turn_worst"], 20)

    def test_a_ladder(self):
        for rate in (30, 144):
            got = self.measured("climb", rate)
            self.assertLess(got["slip"], 0.01, "a hand or foot slips on its rung (metres)")
            self.assertLess(got["stopped"], 0.0001, "somebody who stops halfway moves on")
            self.assertGreaterEqual(got["least_held"], 2, "fewer than two of hands and feet hold on")
            self.assertGreater(got["knees"], -0.001)

    def test_a_rower_sits(self):
        got = self.measured("row")
        self.assertLess(got["hands"], 0.12, "the hands are not at the oars (metres)")
        self.assertLess(got["hips"], 0.001)
        self.assertGreater(got["soles"], 0.0, "the feet go through the boat")
        self.assertGreater(got["knees"], 0.5, "the legs are not bent")
        self.assertLessEqual(got["pulls"], 0.0, "a blade goes forward in the water")
        self.assertGreater(got["wet"], 0.2, "the blades are hardly ever in the water")

    def test_the_own_hands_wait_in_the_picture(self):
        for rate in (30, 144):
            got = self.measured("own", rate)
            self.assertGreater(got["low"], -50, "a wrist hangs far below the picture, also behind a step (degrees)")
            self.assertLess(got["high"], -8, "a hand is where the player aims")
            self.assertLess(got["side"], 46, "a hand is out of the picture")
            self.assertLess(got["quickest"], 7, "a hand jumps (metres a second)")
            self.assertLess(got["arms"], 0.002, "an arm grows")
            self.assertEqual(got["hammers"], 1, "a chosen hammer waits on land, is away in the water, and empty hands have none")
            self.assertEqual((got["fists"], got["tool"]), (1212, 1111), "the fists strike in turn, a tool is in the right hand")
            self.assertLess(got["fast"], 12, "a hand jumps in a blow (metres a second)")
            self.assertGreater(got["seen"], 0.35, "somebody works and sees neither hand")
            self.assertLess(got["work"], 9, "a hand jumps at work or between two kinds of it (metres a second)")

    def test_who_crouches_is_lower(self):
        for rate in (30, 144):
            got = self.measured("crouch", rate)
            for low in ("still", "goes"):
                self.assertAlmostEqual(got["tall"] - got[low], 0.45, delta=0.12)
            self.assertAlmostEqual(got["after"], got["tall"], delta=0.03)
            self.assertGreater(got["low"], -0.01, "a foot goes through the ground (metres)")
            self.assertGreater(got["knees"], -0.001, "a knee bends the wrong way")

    def test_feet_stand_on_every_way_a_player_goes(self):
        """Starts, stops, taps, turns, sidesteps and slopes at the speeds of the rules, which change at once."""
        for rate in (30, 60, 144):
            for route, got in self.measured("routes", rate).items():
                with self.subTest(route=route, rate=rate):
                    self.assertLess(got["slide"], 0.03, "a standing foot slides (metres a second)")
                    self.assertGreater(got["low"], 0, "a foot goes through the ground (metres)")
                    self.assertLess(got["limbs"], 0.001, "a leg grows (metres)")
                    self.assertGreater(got["knees"], 0, "a knee bends the wrong way")
                    self.assertLess(got["drags"], 0.03, "a foot is dragged over the ground")
                    self.assertLess(got["air"], 0.15 if route == "eight" else 0.55, "the feet hardly ever stand")

    def test_the_ways_for_films_stay_in_the_picture(self):
        for name, got in self.measured("filmed").items():
            with self.subTest(way=name):
                script = json.loads((UNREAL / f"Data/routes_{name}.json").read_text())
                self.assertEqual(script["with"], [f"-FFRoutes={name}"])
                self.assertGreater(script["seconds"], got["seconds"] + 2)
                self.assertGreater(got["back"], -2)
                self.assertLess(got["ahead"], 14)
                self.assertLess(got["side"], 4)
                self.assertLess(got["apart"], 0.05, "another rate of pictures, another way (metres)")
                self.assertAlmostEqual(got["size"], 1)
                self.assertEqual(got["ate"] >= 0, name == "sizes")

    def test_a_body_changes_its_size_about_its_feet(self):
        for rate in (30, 60, 144):
            got = self.measured("sizes", rate)
            with self.subTest(rate=rate):
                self.assertAlmostEqual(got["small"], got["tall"] / 12, delta=0.002)
                self.assertAlmostEqual(got["again"], got["tall"], delta=0.02)
                self.assertLess(got["off"], 1e-6, "the feet leave their place (metres)")
                self.assertLess(got["slides"], 0.03, "a standing foot slides (the body's metres a second)")
                self.assertLess(max(got["rises"], got["falls"]), 0.002, "the head goes up and down on the way (metres)")
                self.assertLess(got["quick"], 9, "the change of size makes the legs run (the body's metres a second)")
                self.assertGreater(got["steps"], 3, "somebody small makes no steps")

    def test_a_swimmer_keeps_the_head_out(self):
        for rate in (30, 144):
            got = self.measured("swim", rate)
            self.assertGreater(got["head_low"], 1.35, "the head goes under (the water is at 1.4 m)")
            self.assertLess(got["head_high"], 1.75)
            self.assertLess(got["flat"], 1.0, "who swims does not lie in the water")
            self.assertGreater(got["upright"], 1.1, "who stays in one place lies down")
            self.assertEqual(got["out"], 1)
            # A knee may change its bend at once where the feet find the ground, still under water.
            self.assertLess(got["quickest"] / rate, 0.18 + 5 / rate, "something jumps on the way in or out (metres)")

    def test_between_the_poses(self):
        """30 poses a second near, 10 far; what is drawn in between is as steady as the poses."""
        for rate in (60, 144):
            with self.subTest(rate=rate):
                got = self.measured("between", rate)
                self.assertAlmostEqual(got["near"]["poses"], 30, delta=2)
                self.assertAlmostEqual(got["far"]["poses"], 10, delta=1)
                self.assertLess(got["near"]["slide_95"], 0.02)
                self.assertLess(got["far"]["mean"], 0.02)
                for one in got.values():
                    self.assertLess(one["head"], 5.5, "a head jumps (metres a second)")

    def test_40_people(self):
        """A pose for each takes far less than a picture. The limit is wide: this may run beside other work."""
        self.assertLess(self.measured("cost")["poses"], 3, "milliseconds")

    def test_same_every_time(self):
        self.assertEqual(self.measured("walk"), self.measured("walk"))

    def test_everybody_sees_a_blow_at_the_same_moment(self):
        for rate in (15, 23, 144):
            with self.subTest(rate=rate):
                got = self.measured("works", rate)
                self.assertAlmostEqual(got["first"], 0.45, delta=1 / 60 + 1e-3)
                for apart in got["apart"]:
                    self.assertLess(abs(apart), 1 / min(rate, 60) + 1e-3)
                self.assertLess(got["hands"], 0.005, "the hammers are not at the same place (metres)")
                self.assertGreaterEqual(got["at_mark"], 0, "no picture at the mark")
                self.assertLess(got["at_mark"], 0.005, "the hammer is not where the clip has it when it lands (metres)")

    def test_what_is_told_becomes_work(self):
        self.assertEqual(self.ran("doings").returncode, 0)

    def test_plates_come_off_and_lie_flat(self):
        done = self.ran("shed")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_the_tool_arm_reaches_and_folds(self):
        done = self.ran("arm")
        self.assertEqual(done.returncode, 0, done.stderr)

    def test_broken_files_are_refused(self):
        whole, made = self.file.read_bytes(), clips()
        idle = made["idle"]
        crooked = bytearray(whole)
        crooked[-200:-196] = struct.pack("<f", math.nan)  # in the place of a pelvis or a turn
        broken = {"empty": b"", "other": b"glTF" + whole[4:], "version": written(made, 2), "cut": whole[:-1], "half": whole[:len(whole) // 2], "long": whole + b"\0",
                  "without a clip": written({k: v for k, v in made.items() if k != "gather"}), "without pictures": written(made, idle=([], *idle[1:])),
                  "walks out of order": written(made, jog=(*made["jog"][:2], 9.0, -1, 0)), "no number": bytes(crooked), "endless": whole[:12] + b"\xff" * 4 + whole[16:], "without an arm": whole.replace(b"\x0aupperarm_l", b"\x0aupperarm_x"),
                  "head": whole[:40]}
        for name, data in broken.items():
            with self.subTest(name):
                file = Path(self.folder.name) / "broken.bin"
                file.write_bytes(data)
                done = self.ran("read", file=file)
                self.assertEqual(done.returncode, 2, done.stderr)
                self.assertTrue(done.stderr.strip())
        self.assertEqual(self.ran("read").returncode, 0)


class Animals(unittest.TestCase):
    def test_they_stay_in_their_yards_and_never_jump(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "animals"
            subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", HERE / "people_test/animals.cpp", "-o", program], check=True)
            yards = json.loads(subprocess.run([program], capture_output=True, text=True, check=True).stdout)
        for got in yards:
            self.assertLessEqual(got["out"], 0.001, "an animal leaves its yard (metres)")
            self.assertLess(got["fastest"], 1.01, "faster than it walks, or a jump")
            self.assertLess(got["turning"], 5, "turns at once (radians a second)")
            self.assertLess(got["gait"], 1.01)
            self.assertTrue(0.1 < got["walking"] < 0.8, f"walks {got['walking']:.0%} of the time")
            self.assertTrue(0.1 < got["rests"] < 0.5, f"lies {got['rests']:.0%} of the time")
            self.assertGreater(got["early"], 3, "goes before it has got up (seconds)")


class Beasts(unittest.TestCase):
    """Bones as in the pack: people_test/beasts.txt is written by characters/person/src/beasts in the shared folder."""

    def test_they_stand_walk_gallop_and_fall(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "beasts"
            subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", HERE / "people_test/beasts.cpp", SOURCE / "FFBeast.cpp", "-o", program], check=True)
            leaps = subprocess.run([program, HERE / "people_test/beasts.txt", "leaps"], capture_output=True, text=True)
            self.assertEqual(leaps.returncode, 0, leaps.stderr)
            flies = subprocess.run([program, HERE / "people_test/beasts.txt", "flies"], capture_output=True, text=True)
            self.assertEqual(flies.returncode, 0, flies.stderr)
            rests = json.loads(subprocess.run([program, HERE / "people_test/beasts.txt", "rest"], capture_output=True, text=True, check=True).stdout)
            ran = [subprocess.run([program, HERE / "people_test/beasts.txt"], capture_output=True, text=True, check=True).stdout for _ in range(2)]
        self.assertEqual(*ran, "not the same every time")
        kinds = json.loads(ran[0])
        self.assertEqual(len(kinds), 13)
        for got in kinds:
            with self.subTest(got["name"]):
                self.assertLess(got["slides"], 0.001, "a standing foot slides (metres a picture)")
                self.assertLess(got["slips"], 0.08, "a leg doesn't reach its foot (of the height of the hip)")
                self.assertLess(got["spins"], 90, "a joint snaps (radians a second)")
                self.assertLess(got["sinks"], 0.2, "something is under the ground (of the height of the hip)")
                self.assertGreater(got["airborne"], 60, "a gallop without a moment in the air")
                self.assertGreater(got["stands"], 0.2, "standing still, a foot hangs in the air")
                self.assertLess(got["head"], 0.8, "grazes without lowering its head")
                self.assertLess(got["lies"], 0.45, "doesn't lie down")
        self.assertEqual([got["name"] for got in rests], ["sheep", "dog", "goose", "clockhound"])
        for got in rests:
            with self.subTest(got["name"], resting=True):
                self.assertLess(got["off"], 0.05, "a leg doesn't reach its foot (of the height of the hip)")
                self.assertLess(got["sinks"], 0.06, "something is under the ground (of the height of the hip)")
                self.assertGreater(got["mouth"], -0.02, "the mouth is under the ground (of the height of the hip)")
                self.assertLess(got["jumps"], 16, "something jumps (heights of the hip a second)")
                self.assertLess(got["lies"], 0.6, "doesn't lie down")
                self.assertAlmostEqual(got["after"], 1, delta=0.03, msg="doesn't stand again as before")


def to_wall(a, b, box):
    """How near the walk from a to b comes to a box, both seen from above, sampled every 10 cm."""
    x0, z0, x1, z1 = box
    steps = int(math.dist(a, b) / 0.1) + 1
    near = 1e9
    for k in range(steps + 1):
        x, z = (a[i] + (b[i] - a[i]) * k / steps for i in (0, 1))
        near = min(near, math.hypot(max(x0 - x, 0, x - x1), max(z0 - z, 0, z - z1)))
    return near


class Villagers(unittest.TestCase):
    def test_they_walk_round_what_stands_in_their_places(self):
        import sys
        sys.path.insert(0, str(UNREAL.parent / "world"))
        import places_blocks
        import small_places
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "villagers"
            subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", HERE / "people_test/villagers.cpp", "-o", program], check=True)
            places = json.loads(subprocess.run([program], capture_output=True, text=True, check=True).stdout)
        for kind, got in zip(("village", "town", "farmstead"), places):
            if kind == "farmstead":
                turned = [{"kind": kind, "x": 0, "z": 0, "turn": k} for k in range(4)]
                blocks, _ = small_places.build(turned, lambda x, z: 0.0)
            else:
                blocks, _ = places_blocks.build([(kind, 0, 0, 2)], lambda x, z: 0.0)
            # What stands between the knees and the head.
            boxes = [(a[0] / 1000, a[2] / 1000, a[3] / 1000, a[5] / 1000) for _, a in blocks if a[4] > 300 and a[1] < 1800]
            for number, round_ in enumerate(got["rounds"]):
                for i, start in enumerate(round_):
                    end = round_[(i + 1) % len(round_)]
                    near = min(to_wall(start, end, box) for box in boxes)
                    self.assertGreater(near, 0.3, f"{kind}, villager {number}: walks into something between {start} and {end}")
            for number, way in enumerate(got["evenings"]):
                near = min(to_wall(a, b, box) for a, b in zip(way, way[1:]) for box in boxes)
                self.assertGreater(near, 0.3, f"{kind}, villager {number}: walks into something in the evening")
            for part in (got, got["day"]):
                self.assertLess(part["fastest"], 1.31, "faster than a walk, or a jump")
                self.assertLess(part["turning"], 4.5, "turns at once (radians a second)")
            self.assertEqual(got["alike"], 0, f"{kind}: two wear the same")
            many = len(got["rounds"])
            self.assertEqual((got["day"]["noon"], got["day"]["night"]), (many, 1), "out by day, and only the watch by night")
            self.assertGreaterEqual(got["day"]["talk"], (many - 1) * 2 // 3, "together in the evening")
            self.assertTrue(0.2 < got["walking"] < 0.8, f"walks {got['walking']:.0%} of the time")


class Pens(unittest.TestCase):
    def test_the_animals_of_the_villages_have_room(self):
        import re
        import sys
        sys.path.insert(0, str(UNREAL.parent / "world"))
        import places_blocks
        import small_places
        code = (SOURCE / "FFAnimals.cpp").read_text("utf-8")
        pens = re.findall(r"\{(\d), Kind::(\w+), ([-\d.]+), ([-\d.]+), ([\d.]+)\}", code)
        self.assertGreater(len(pens), 6)
        walls = {"Sheep": 1.3, "Goose": 0.95, "Dog": 1.1}
        for where, kind, east, north, half in pens:
            if where == "2":
                blocks, _ = small_places.build([{"kind": "farmstead", "x": 0, "z": 0, "turn": k} for k in range(4)], lambda x, z: 0.0)
            else:
                blocks, _ = places_blocks.build([(("village", "town")[int(where)], 0, 0, 2)], lambda x, z: 0.0)
            reach = float(half) - walls[kind] + 0.35
            east, north = float(east), float(north)
            for _, a in blocks:
                x0, z0, x1, z1 = (a[i] / 1000 for i in (0, 2, 3, 5))
                hit = a[1] < 1200 and a[4] > 100 and x0 < east + reach and x1 > east - reach and z0 < north + reach and z1 > north - reach
                self.assertFalse(hit, f"{kind} of {where} at {east} {north} walk into {x0} {z0} {x1} {z1}")


class Birds(unittest.TestCase):
    def test_they_fly_like_birds_and_crows_get_away(self):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "flocks"
            subprocess.run(["c++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", HERE / "people_test/flocks.cpp", "-o", program], check=True)
            got = json.loads(subprocess.run([program], capture_output=True, text=True, check=True).stdout)
        none, small, crows, geese = got["has"]
        self.assertTrue(300 < none < 800 and small > 300 and crows > 300 and geese > 60, got["has"])
        small, crows, geese = got["kinds"]
        self.assertTrue(small["fastest"] < 22 and small["lowest"] > 8, small)
        self.assertTrue(crows["fastest"] < 6 and crows["lowest"] >= 0, crows)
        self.assertTrue(geese["fastest"] < 18 and geese["lowest"] > 50, geese)
        self.assertEqual(got["sits"], 7)
        self.assertGreater(got["away"], 80, "crows that were frightened are still there (metres)")
        self.assertLess(got["flight"], 20)


class Tools(unittest.TestCase):
    """Tools that are put together from parts: Source/FFPeople/Private/FFToolParts.h knows as many as the content has."""

    def test_every_part_of_the_content_is_known(self):
        listed = json.loads(self.ran("list"))
        parts = [part for file in sorted((UNREAL.parent / "content/data/tool_parts").glob("*.json")) for part in json.loads(file.read_text("utf-8"))]

        def of(slot, tool=None):
            return [p["id"] for p in sorted(parts, key=lambda p: p["number"]) if p["part"] == slot and (tool is None or tool in p["tools"])]
        self.assertEqual(listed["metals"], of("metal"))
        self.assertEqual([f"haft_{one}" for one in listed["hafts"]], of("haft"))
        self.assertEqual(["bare", *(f"bind_{one}" for one in listed["wraps"][1:])], of("binding"))
        self.assertEqual(listed["heads"], [of("head", tool) for tool in ("axe", "pick", "spade", "sickle", "rod")])
        goods = {item["id"] for file in (UNREAL.parent / "content/data/items").glob("*.json") for item in json.loads(file.read_text("utf-8"))}
        self.assertLessEqual({*listed["items"]}, goods)
        maker = (UNREAL.parent / "assets/source/models/fine/tool_hands.py").read_text("utf-8")
        kinds = {slot: re.findall(r'"(\w+)"', of_) for slot, of_ in re.findall(r'"(haft|wrap)": \(([^)]*)\)', maker)}
        self.assertEqual((sorted(listed["hafts"]), listed["wraps"][1:]), (sorted(kinds["haft"]), kinds["wrap"]))

    def ran(self, how):
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder) / "tools"
            subprocess.run(["c++", "-std=c++20", "-Wall", "-Wextra", "-Wshadow", "-Werror", f"-I{SOURCE}", HERE / "people_test/tools.cpp", "-o", program], check=True)
            return subprocess.run([program, how], capture_output=True, text=True, check=True).stdout

    @unittest.skipUnless(shutil.which("glslangValidator"), "glslangValidator is not installed")
    def test_their_looks_compile(self):
        import tool_look
        with tempfile.TemporaryDirectory() as folder:
            for edge in (True, False):
                for name, node in tool_look.nodes(edge).items():
                    ins = ", ".join([f"{kind} {pin}" for pin, kind in node["in"].items()] + [f"inout {kind} {pin}" for pin, kind in node["out"].items()])
                    call = ", ".join([f"({kind})X.x" for kind in node["in"].values()] + list(node["out"]))
                    outs = "".join(f"  {kind} {pin} = 0;\n" for pin, kind in node["out"].items())
                    file = Path(folder) / f"{name}.frag"
                    file.write_text(f"float3 Node({ins})\n{{\n{node['code']}\n}}\nfloat4 main(float4 X : TEXCOORD0) : SV_Target\n{{\n{outs}"
                                    f"  float3 Made = Node({call});\n  return {' + '.join(['Made.x', *node['out']])};\n}}\n", "utf-8")
                    done = subprocess.run(["glslangValidator", "-D", "-V", "-e", "main", "-o", f"{file}.spv", file], capture_output=True, text=True)
                    self.assertEqual(done.returncode, 0, f"{name}:\n{done.stdout}")


class Files(unittest.TestCase):
    def test_a_pack_with_other_bones_is_refused(self):
        try:
            import people_files
            import turn
        except ImportError:
            self.skipTest("needs numpy")
        with tempfile.TemporaryDirectory() as folder:
            pack, target = Path(folder) / "pack", Path(folder) / "made"
            (pack / "tex").mkdir(parents=True)
            (pack / "tex/cloth_colour.png").write_bytes(b"x")
            (pack / "motion.bin").write_bytes(written())
            with self.assertRaises(FileNotFoundError):
                people_files.make(pack, target)
            for name in people_files.BODIES:
                turn.write(pack / f"{name}.glb", {"nodes": [{"name": n} for n in NAMES], "skins": [{"joints": list(range(len(NAMES)))}]}, b"")
            people_files.make(pack, target)
            self.assertEqual(sorted(f.name for f in target.iterdir()), ["arms.glb", "cloth_colour.png", "motion.bin", "worker.glb"])
            turn.write(pack / "worker_1.glb", {"nodes": [{"name": n} for n in NAMES[1:]], "skins": [{"joints": list(range(len(NAMES) - 1))}]}, b"")
            with self.assertRaisesRegex(ValueError, "worker_1.*root"):
                people_files.make(pack, target)

    def test_bones_are_known_however_the_engine_spells_them(self):
        """A packaged game keeps one spelling of a name for everybody: "head" is "Head" there."""
        beasts = (SOURCE / "FFBeast.cpp").read_text()
        names = re.findall(r'"(\w+)"', re.search(r"TrunkNames\[Trunks\] = \{(.*?)\}", beasts)[1])
        self.assertIn("head", names)
        self.assertEqual([n for n in names + NAMES if n != n.lower()], [])
        raw = [f"{file.name}: {line.strip()}" for file in (UNREAL / "Source").rglob("*.cpp") for line in file.read_text(encoding="utf-8").splitlines()
               if re.search(r"GetBoneName\([^;]*ToString\(\)(?!\.ToLower)", line)]
        self.assertEqual(raw, [])


if __name__ == "__main__":
    unittest.main()

"""Each check must turn red on a deliberate mistake, and stay quiet without one."""
import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import check
import old_worlds

RULES = '[internal]\nbase = []\nfactory = ["base"]\ncombat = ["base"]\n[outside]\nzstd = ["base"]\n'


class Checks(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.root = Path(self.folder.name)
        self.write("tools/ci/dependencies.toml", RULES)
        for crate in ("base", "factory", "combat"):
            self.write(f"crates/{crate}/Cargo.toml", "[dependencies]\n")
            self.write(f"crates/{crate}/src/lib.rs", "//! Nothing yet.\n")

    def write(self, name, text):
        file = self.root / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, "utf-8")

    def test_simulation(self):
        self.assertEqual(check.check_simulation(self.root), [])
        fine = '// f64 and 1.5 in a comment\nlet a = "1.5 f32 HashMap"; let b = x.0.1; for i in 0..10 {}\nlet t = pair.0;\n'
        self.write("crates/factory/src/lib.rs", fine)
        self.assertEqual(check.check_simulation(self.root), [])
        for bad in ("let a: f32 = b;", "let a = 1.5;", "use std::collections::HashMap;",
                    "let t = Instant::now();", "rand::random()"):
            with self.subTest(bad):
                self.write("crates/factory/src/lib.rs", "\n" + bad)
                problems = check.check_simulation(self.root)
                self.assertTrue(problems and problems[0].startswith("crates/factory/src/lib.rs:2:"), problems)

    def test_dependencies(self):
        self.assertEqual(check.check_deps(self.root), [])
        self.write("crates/base/Cargo.toml", '[dependencies]\nzstd = "1"\n')
        self.assertEqual(check.check_deps(self.root), [])
        for bad in ('ff-combat = { path = "../combat" }', 'zstd = "1"', 'fight = { package = "ff-combat", path = "../combat" }'):
            for table in ("dependencies", "dev-dependencies", "target.'cfg(unix)'.dependencies"):
                with self.subTest(bad, table=table):
                    self.write("crates/factory/Cargo.toml", f"[{table}]\n{bad}\n")
                    self.assertEqual(len(check.check_deps(self.root)), 1)
        self.write("crates/factory/Cargo.toml", "[dependencies]\n")
        self.write("crates/surprise/Cargo.toml", "[dependencies]\n")
        self.assertIn("surprise", check.check_deps(self.root)[0])

    def test_files(self):
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        self.write("a.md", "[good](tools/ci/dependencies.toml) [web](https://example.com) [here](#part)")
        self.assertEqual(check.check_files(self.root), [])
        self.write("a.md", "[bad](missing.md)")
        self.write("big.bin", "x" * (check.LIMIT_BYTES + 1))
        self.write("server.key", "x")
        found = " ".join(check.check_files(self.root))
        for expected in ("missing.md", "big.bin", "server.key"):
            self.assertIn(expected, found)
        self.write("left.md", "kept\n" + "<" * 7 + " HEAD\nmine\n" + "=" * 7 + "\n" + ">" * 7 + " other\n")
        found = " ".join(check.check_files(self.root))
        self.assertIn("left.md:2: a marker", found)
        self.assertIn("left.md:5: a marker", found)

    def test_secrets(self):
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        self.write("a.md", "token = tokens[0]; noreply@anthropic.com https://example.com/home/page password: ask")
        self.assertEqual(check.check_secrets(self.root), [])
        # Put together here, so this file itself stays clean.
        for bad in ("gh" + "p_" + "a" * 36, "-----BEGIN RSA " + "PRIVATE KEY-----", "sk" + "-ant-" + "b" * 30,
                    "AKIA" + "C" * 16, "api_key" + " = 'abcdefgh1234'", "https://me" + ":word@example.com",
                    "someone" + "@gmail.com", "/Users" + "/someone/game", "/mnt" + "/project-files/x", "Security" + "Token=1A2B3C"):
            with self.subTest(bad):
                self.write("a.md", "fine\n" + bad)
                problems = check.check_secrets(self.root)
                self.assertTrue(problems and problems[0].startswith("a.md:2:"), problems)
                self.assertNotIn(bad, " ".join(problems))

    def test_assets(self):
        entry = {"path": "a.glb", "sha256": "0", "size": 1, "pack": "p", "source": "s", "author": "a", "licence": "CC0-1.0"}
        self.write("NOTICE.txt", "This permission\nnotice shall be included in all copies")
        self.write("empty.txt", "")
        for change, count in (({}, 0), ({"licence": ""}, 1), ({"licence": "CC-BY-NC-4.0"}, 1), ({"source": ""}, 1),
                              ({"licence": "OFL-1.1"}, 1), ({"licence": "OFL-1.1", "path": "a.ttf"}, 0),
                              ({"licence": "MIT"}, 1), ({"licence": "MIT", "notice": "empty.txt"}, 1), ({"licence": "MIT", "notice": "NOTICE.txt"}, 0)):
            with self.subTest(change):
                self.write("assets/assets.json", json.dumps({"files": [{**entry, **change}]}))
                self.assertEqual(len(check.check_assets(self.root)), count)

    def test_engine(self):
        self.write("assets/assets.json", '{"files": [{"path": "horse.glb"}]}')
        self.write("client/game/main.gd", "extends Node3D\n")
        self.assertEqual(check.check_engine(self.root), [])
        self.write("client/game/main.gd", 'extends CharacterBody3D\n@rpc("any_peer")\nvar a = load("res://content/data/items.json")\n')
        self.write("assets/horse.tres", "")
        self.write("unreal/Source/A.h", "UPROPERTY(ReplicatedUsing=OnRep_Gold)\nUFUNCTION(Server, Reliable)\nUFUNCTION(BlueprintCallable)\n")
        self.write("assets/assets.json", '{"files": [{"path": "horse.uasset"}]}')
        self.assertEqual(len(check.check_engine(self.root)), 7)

    def test_unreal(self):
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.write("unreal/FactoryFighter.uproject", '{"FileVersion": 3}')
        self.write("unreal/Source/FFLink/FFLink.cpp", "// Loads the library of the game.\n")
        self.write("unreal/Source/FFWorld/Fabric.cpp", "// Cloth.\n")
        self.assertEqual(check.check_unreal(self.root), [])
        for name, text in (("unreal/Content/Yard.umap", "x"), ("world/Rock.uasset", "x"), ("unreal/Saved/a.txt", "x"),
                           ("unreal/Content/World/Generated/a.json", "{}"), ("unreal/Content/StarterContent/a.txt", "x"),
                           ("unreal/Source/A.h", "// Copy" + "right Epic Games, Inc. All Rights Reserved.\n"), ("unreal/B.uproject", "{")):
            with self.subTest(name):
                self.write(name, text)
                self.assertEqual(len(check.check_unreal(self.root)), 1)
                (self.root / name).unlink()

    def test_unreal_binary_with_owner(self):
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        self.write("unreal/Content/Rig.uasset", "x")
        for entry, count in (({"owner": "art", "why": "cannot be scripted"}, 0), ({"owner": "art"}, 1)):
            with self.subTest(entry):
                self.write("unreal/binary-files.json", json.dumps({"unreal/Content/Rig.uasset": entry}))
                self.assertEqual(len(check.check_unreal(self.root)), count)

    def test_github_runs_every_step(self):
        """The machines divide the steps: none forgotten, none twice, and GitHub starts them all."""
        divided = [step for steps in check.MACHINES.values() for step in steps]
        self.assertEqual(sorted(divided), sorted(check.STEPS))
        text = (check.ROOT / ".github/workflows/checks.yml").read_text("utf-8")
        self.assertIn("check.py --plan $SINCE >> ", text)
        self.assertIn("machine: ${{ fromJSON(needs.plan.outputs.machines) }}\n", text)
        self.assertIn("check.py --machine ${{ matrix.machine }} $SINCE\n", text)
        asked = text.split("\n  fast:\n")[1]
        for part in ("name: fast checks", "needs: [plan, machine, map, game]", "if: always()", '= "success success $GAME $GAME"'):
            self.assertIn(part, asked)
        nightly = (check.ROOT / ".github/workflows/nightly.yml").read_text("utf-8")
        self.assertIn("uses: ./.github/workflows/checks.yml\n", nightly)
        self.assertIn("\n  workflow_call:", text)

    def test_one_machine_runs_only_its_steps(self):
        ran = []
        steps = {name: lambda name=name: ran.append(name) or [] for name in ("a", "b", "netsim")}
        with mock.patch.object(check, "STEPS", steps), mock.patch.object(check, "MACHINES", {"x": ("a", "netsim"), "y": ("b",)}), \
                mock.patch("builtins.print"):
            self.assertFalse(check.main(["--machine", "x"]))
        self.assertEqual(ran, ["a", "netsim"])

    def test_what_a_change_can_affect(self):
        light = set(check.ALWAYS)
        self.assertEqual(set(check.affected(["assets/source/models/build.py", "docs/a/b.md", "README.md"])), light)
        self.assertEqual(set(check.affected(["unreal/Make/yard.py"])), light | {"tools"})
        self.assertEqual(set(check.affected(["docs/proofs/x.py"])), light | {"proofs"})
        for path in ("crates/base/src/lib.rs", "content/data/a.json", "tools/ci/check.py", ".github/workflows/checks.yml",
                     "Cargo.lock", "assets/assets.json", "unreal/Data/factory.json", "a new place/x", "tools/bots/README.md"):
            self.assertEqual(check.affected(["README.md", path]), list(check.STEPS), path)

    def test_what_the_real_game_depends_on(self):
        def planned(*paths):
            with mock.patch.object(check, "changed_since", lambda _: paths), mock.patch("builtins.print") as said:
                check.main(["--plan", "--since", "main"])
            return said.call_args_list[-1].args[0]
        for path in ("crates/world/src/lib.rs", "content/data/recipes/a.json", "world/build_map.py", "world/map.json",
                     "docs/plan/world-art/map/tools/mapgen.py", "Cargo.lock", ".github/workflows/checks.yml"):
            self.assertEqual(planned("README.md", path), "game=true", path)
        for path in ("docs/a.md", "unreal/Source/a.cpp", "assets/source/a.py", "client/a.rs"):
            self.assertEqual(planned(path), "game=false", path)

    def test_no_rust_reads_a_file_that_counts_as_harmless(self):
        for folder in ("crates", "client", "tools"):
            for file in (check.ROOT / folder).rglob("*.rs"):
                if "target" in file.parts:
                    continue
                code = file.read_text("utf-8")
                for name in re.findall(r'include(?:_str|_bytes)?!\(\s*"([^"]+)"', code):
                    read = (file.parent / name).resolve()
                    if read.is_relative_to(check.ROOT):
                        self.assertEqual(check.affected([str(read.relative_to(check.ROOT))]), list(check.STEPS), f"{file}: {name}")
                for name in re.findall(r'"((?:\.\./)+(?:docs|assets|unreal|world)/[^"]*)"', code):
                    path = name.replace("../", "")
                    self.assertEqual(check.affected([path]), list(check.STEPS), f"{file}: {name}")

    def test_the_server_parts_divide_the_programs(self):
        programs = check.server_programs()
        parts = [[p for p in programs if check.in_part(p, part)] for part in range(len(check.SERVER_PARTS) + 1)]
        self.assertEqual(sorted(sum(parts, [])), sorted(programs))
        names = [p[-1] for p in programs]
        for name in sum(check.SERVER_PARTS, ()):
            self.assertIn(name, names, "a program that is gone or renamed")

    def test_every_test_program_of_the_server_runs(self):
        programs = check.server_programs()
        files = [f.stem if f.is_file() else f.name for f in (check.ROOT / "crates/server/tests").iterdir()
                 if f.suffix == ".rs" or (f / "main.rs").exists()]
        self.assertEqual(sorted(p[1] for p in programs if p[0] == "--test"), sorted(files))
        for other in (["--lib"], ["--bins"]):
            self.assertIn(other, programs)

    def test_what_old_worlds_hold_stays(self):
        def content(ports, *names):
            entries = [{"id": n, "ports": [{"kind": k, "flow": f} for k, f in ports]} for n in names]
            return old_worlds.held([("machines/a.json", json.dumps(entries)), ("balance/b.json", "[]")])
        belt, shaft = ("belt", "in"), ("shaft", "in")
        old = content([belt, shaft], "mill", "press")
        self.assertEqual(old_worlds.lost(old, content([belt, shaft, belt], "mill", "new", "press")), [])
        self.assertIn("machines/press is gone", old_worlds.lost(old, content([belt, shaft], "mill"))[0])
        for ports in ([belt], [shaft, belt], []):
            self.assertEqual(len(old_worlds.lost(old, content(ports, "mill", "press"))), 2, ports)

    def test_failing_command_is_red(self):
        self.assertEqual(check.run("git", "--version"), [])
        self.assertTrue(check.run("git", "no-such-command"))


if __name__ == "__main__":
    unittest.main()
